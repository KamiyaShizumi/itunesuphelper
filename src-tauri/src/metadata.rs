// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    borrow::Cow,
    fs::{File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    ops::Range,
    path::Path,
};

use lofty::{
    config::{ParseOptions, WriteOptions},
    mp4::{Atom, AtomData, AtomIdent, DataType, Ilst, Mp4File},
    picture::{MimeType, Picture, PictureType},
    prelude::{AudioFile, TagExt, TaggedFileExt},
    probe::Probe as TagProbe,
    tag::{ItemKey, ItemValue, Tag, TagItem, TagType, items::UNKNOWN_LANGUAGE},
};

use crate::{
    media::Probe,
    model::{Failure, Result, TagReport},
    storage::io_error,
};

const NAMESPACE: &str = "org.kamiyashizumi.itunes-upload-helper";
const TAG_LIMIT: usize = 24 * 1024 * 1024;
const MOVIE_LIMIT: u64 = 64 * 1024 * 1024;

pub(crate) struct Tags {
    expected: Ilst,
    pub text_values: usize,
    pub covers: usize,
    pub estimated_bytes: u64,
    missing: Vec<String>,
    unverified: Vec<String>,
}

impl Tags {
    pub fn collect(source: &Path, probe: &Probe) -> Result<Self> {
        let mut expected = Ilst::new();
        let mut missing = Vec::new();
        let mut unverified = Vec::new();
        let mut imported_covers = 0;
        if probe.is_mp4 {
            match read_mp4(source) {
                Ok(tag) => {
                    expected = tag;
                    imported_covers = expected.pictures().map_or(0, Iterator::count);
                }
                Err(error) => unverified.push(format!("Source MP4 tag read: {error}")),
            }
        } else {
            let generic = TagProbe::open(source)
                .and_then(|reader| Ok(reader.guess_file_type()?))
                .and_then(|reader| reader.options(tag_options()).read());
            match generic {
                Ok(tagged) => {
                    let mut standard = Tag::new(TagType::Mp4Ilst);
                    let mut extras = Ilst::new();
                    for tag in tagged.tags() {
                        for item in tag.items() {
                            map_item(tag.tag_type(), item, &mut standard, &mut extras);
                        }
                        for image in tag.pictures() {
                            imported_covers += 1;
                            map_picture(image, imported_covers, &mut extras, &mut missing);
                        }
                    }
                    // Convert number pairs such as track and disc before inserting freeform values.
                    for atom in Ilst::from(standard).into_iter().chain(extras) {
                        expected.insert(atom);
                    }
                }
                Err(error) => unverified.push(format!("Format-specific source tags: {error}")),
            }
        }
        for (scope, fields) in [
            ("container", &probe.format_tags),
            ("audio", &probe.stream_tags),
        ] {
            for (key, value) in fields {
                let technical = scope == "container"
                    && probe.is_mp4
                    && matches!(
                        key.as_str(),
                        "major_brand" | "minor_version" | "compatible_brands"
                    )
                    || scope == "audio" && matches!(key.as_str(), "handler_name" | "vendor_id");
                if technical || expected_has_text(&expected, key, value) {
                    continue;
                }
                let mapped = ItemKey::from_key(TagType::VorbisComments, &key.to_ascii_uppercase());
                if let Ok(ident) = AtomIdent::try_from(&mapped) {
                    let mut fallback = Tag::new(TagType::Mp4Ilst);
                    fallback.push_unchecked(TagItem::new(
                        mapped.clone(),
                        ItemValue::Text(value.clone()),
                    ));
                    let mut atoms = Ilst::from(fallback).into_iter();
                    if expected.get(&ident).is_none() {
                        if let Some(atom) = atoms.next() {
                            expected.insert(atom);
                            continue;
                        }
                    }
                }
                expected.insert(freeform(
                    format!("FFPROBE:{scope}:{key}"),
                    AtomData::UTF8(value.clone()),
                ));
            }
        }
        if probe.picture_streams > imported_covers {
            missing.push(format!(
                "Unmapped attached pictures: {}",
                probe.picture_streams - imported_covers
            ));
        }
        if probe.chapters != 0 {
            missing.push(format!(
                "Chapters not carried into this export: {}",
                probe.chapters
            ));
        }
        if probe.auxiliary_streams != 0 {
            missing.push(format!(
                "Non-audio auxiliary streams not carried into this export: {}",
                probe.auxiliary_streams
            ));
        }
        let text_values = (&expected)
            .into_iter()
            .flat_map(Atom::data)
            .filter(|data| matches!(data, AtomData::UTF8(_) | AtomData::UTF16(_)))
            .count();
        let covers = expected.pictures().map_or(0, Iterator::count);
        let estimated_bytes = serialized_tag_size(&expected)? as u64;
        Ok(Self {
            expected,
            text_values,
            covers,
            estimated_bytes,
            missing,
            unverified,
        })
    }

    pub fn write(&self, output: &Path) -> Result<()> {
        if self.expected.is_empty() {
            return Ok(());
        }
        replace_trailing_moov(output, self.estimated_bytes as usize, |file| {
            self.expected
                .dump_to(file, WriteOptions::default())
                .map_err(|error| io::Error::other(error.to_string()))
        })
        .map_err(|error| io_error("write_tags", output, error))
    }

    pub fn verify(&self, output: &Path) -> TagReport {
        let mut report = TagReport {
            preserved_text_values: 0,
            preserved_covers: 0,
            missing: self.missing.clone(),
            unverified: self.unverified.clone(),
        };
        if self.expected.is_empty() {
            return report;
        }
        let actual = match read_mp4(output) {
            Ok(tag) => tag,
            Err(error) => {
                report
                    .unverified
                    .push(format!("Output tags could not be read: {error}"));
                return report;
            }
        };
        for atom in &self.expected {
            let mut actual_values = actual.get(atom.ident()).into_iter().flat_map(Atom::data);
            for (index, expected) in atom.data().enumerate() {
                if actual_values
                    .next()
                    .is_some_and(|value| is_same_value(expected, value))
                {
                    match expected {
                        AtomData::UTF8(_) | AtomData::UTF16(_) => report.preserved_text_values += 1,
                        AtomData::Picture(_) => report.preserved_covers += 1,
                        _ => {}
                    }
                } else {
                    report
                        .missing
                        .push(format!("{} [{}]", atom_label(atom.ident()), index + 1));
                }
            }
        }
        report
    }
}

fn tag_options() -> ParseOptions {
    ParseOptions::new().read_properties(false)
}

fn read_mp4(path: &Path) -> std::result::Result<Ilst, lofty::error::LoftyError> {
    let mut file = File::open(path)?;
    Ok(Mp4File::read_from(&mut file, tag_options())?
        .remove_ilst()
        .unwrap_or_default())
}

fn atom_label(ident: &AtomIdent<'_>) -> String {
    match ident {
        AtomIdent::Fourcc(code) => code.iter().map(|&byte| char::from(byte)).collect(),
        AtomIdent::Freeform { mean, name } => format!("{mean}:{name}"),
    }
}

fn freeform(name: String, data: AtomData) -> Atom<'static> {
    Atom::new(
        AtomIdent::Freeform {
            mean: Cow::Borrowed(NAMESPACE),
            name: Cow::Owned(name),
        },
        data,
    )
}

fn map_item(source_type: TagType, item: &TagItem, standard: &mut Tag, extras: &mut Ilst) {
    let key = item.key();
    let raw_key = key
        .map_key(source_type, true)
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{key:?}"));
    let key_name = format!("{source_type:?}:{raw_key}");
    match item.value() {
        ItemValue::Text(value) if key.map_key(TagType::Mp4Ilst, false).is_some() => {
            standard.push_unchecked(item.clone());
            if !item.description().is_empty() || item.lang() != &UNKNOWN_LANGUAGE {
                let details = serde_json::json!({
                    "field": raw_key, "description": item.description(), "language": item.lang(), "value": value,
                });
                extras.insert(freeform(
                    format!("DETAIL:{key_name}"),
                    AtomData::UTF8(details.to_string()),
                ));
            }
        }
        ItemValue::Text(value) => {
            extras.insert(freeform(
                format!("TEXT:{key_name}"),
                AtomData::UTF8(value.clone()),
            ));
        }
        ItemValue::Locator(value) => {
            extras.insert(freeform(
                format!("LINK:{key_name}"),
                AtomData::UTF8(value.clone()),
            ));
        }
        ItemValue::Binary(value) => {
            extras.insert(freeform(format!("BINARY:{key_name}"), binary(value)));
        }
    }
}

fn map_picture(image: &Picture, index: usize, extras: &mut Ilst, missing: &mut Vec<String>) {
    if matches!(image.mime_type(), Some(MimeType::Jpeg | MimeType::Png)) {
        extras.insert_picture(image.clone());
    } else {
        extras.insert(freeform(
            format!("COVER:{index}:ORIGINAL"),
            binary(image.data()),
        ));
        missing.push(format!(
            "Cover {index} retained as original bytes without an iTunes display image."
        ));
    }
    if image.pic_type() != PictureType::Other || image.description().is_some() {
        let details = serde_json::json!({
            "role": format!("{:?}", image.pic_type()), "description": image.description(),
            "mime_type": image.mime_type().map(|mime| format!("{mime:?}")),
        });
        extras.insert(freeform(
            format!("COVER:{index}:DETAIL"),
            AtomData::UTF8(details.to_string()),
        ));
    }
}

fn binary(bytes: &[u8]) -> AtomData {
    AtomData::Unknown {
        code: DataType::Reserved,
        data: bytes.to_vec(),
    }
}

fn expected_has_text(expected: &Ilst, raw_key: &str, value: &str) -> bool {
    let mapped = ItemKey::from_key(TagType::VorbisComments, &raw_key.to_ascii_uppercase());
    if let Ok(ident) = AtomIdent::try_from(&mapped) {
        if expected.get(&ident).is_some_and(|atom| {
            atom.data().any(|entry| {
            matches!(entry, AtomData::UTF8(text) | AtomData::UTF16(text) if text == value)
        })
        }) {
            return true;
        }
    }
    expected.into_iter().any(|atom| {
        matches!(atom.ident(), AtomIdent::Freeform { name, .. }
            if name.rsplit(':').next().is_some_and(|name| name.eq_ignore_ascii_case(raw_key)))
            && atom.data().any(|entry| matches!(entry, AtomData::UTF8(text) | AtomData::UTF16(text) if text == value))
    })
}

fn is_same_value(expected: &AtomData, actual: &AtomData) -> bool {
    match (expected, actual) {
        (AtomData::Picture(left), AtomData::Picture(right)) => left.data() == right.data(),
        _ => expected == actual,
    }
}

fn serialized_tag_size(tags: &Ilst) -> Result<usize> {
    #[derive(Default)]
    struct ByteCount(usize);
    impl Write for ByteCount {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 += bytes.len();
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut size = ByteCount::default();
    tags.dump_to(&mut size, WriteOptions::default())
        .map_err(|error| Failure::new("tag_serialization", error.to_string()))?;
    if size.0 > TAG_LIMIT {
        return Err(Failure::new(
            "tag_size_limit",
            "The recognized tag payload exceeds this build's 24 MiB limit.",
        ));
    }
    Ok(size.0)
}

// Only the last, small moov box in our own staged output is read and rewritten.
// All offsets to the preceding media data are kept unchanged.
fn replace_trailing_moov(
    path: &Path,
    tag_size: usize,
    write_tags: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    let length = file.metadata()?.len();
    let mut offset = 0;
    while offset < length {
        file.seek(SeekFrom::Start(offset))?;
        let mut header = [0u8; 8];
        file.read_exact(&mut header)?;
        let mut size = u64::from(u32::from_be_bytes(header[..4].try_into().unwrap()));
        let mut header_size = 8;
        if size == 1 {
            let mut extended = [0u8; 8];
            file.read_exact(&mut extended)?;
            size = u64::from_be_bytes(extended);
            header_size = 16;
        }
        if size < header_size || size > length - offset {
            return Err(invalid_movie());
        }
        if &header[4..] == b"moov" {
            if size != length - offset || size > MOVIE_LIMIT {
                return Err(invalid_movie());
            }
            let mut movie = vec![0; (size - header_size) as usize];
            file.read_exact(&mut movie)?;
            let (replace, prefix) = prepare_tag_edit(&mut movie, tag_size)?;
            let body_size = movie.len() - replace.len() + prefix.len() + tag_size;
            file.seek(SeekFrom::Start(offset))?;
            write_box_header(&mut file, b"moov", body_size)?;
            file.write_all(&movie[..replace.start])?;
            file.write_all(&prefix)?;
            write_tags(&mut file)?;
            if file.stream_position()?
                != offset + 8 + (replace.start + prefix.len() + tag_size) as u64
            {
                return Err(invalid_movie());
            }
            file.write_all(&movie[replace.end..])?;
            return file.set_len(offset + 8 + body_size as u64);
        }
        offset += size;
    }
    Err(invalid_movie())
}

// Find one child and validate all its siblings before editing the staged file.
fn find_box(movie: &[u8], range: Range<usize>, name: &[u8; 4]) -> io::Result<Option<Range<usize>>> {
    let mut boxes = movie.get(range.clone()).ok_or_else(invalid_movie)?;
    let mut start = range.start;
    let mut found = None;
    while !boxes.is_empty() {
        let (size, _) = split_box(boxes)?;
        if &boxes[4..8] == name && found.replace(start..start + size).is_some() {
            return Err(invalid_movie());
        }
        start += size;
        boxes = &boxes[size..];
    }
    Ok(found)
}

fn prepare_tag_edit(movie: &mut [u8], tag_size: usize) -> io::Result<(Range<usize>, Vec<u8>)> {
    if !(8..=TAG_LIMIT).contains(&tag_size) {
        return Err(invalid_movie());
    }

    let udta = find_box(movie, 0..movie.len(), b"udta")?;
    let meta = match &udta {
        Some(range) => find_box(movie, range.start + 8..range.end, b"meta")?,
        None => None,
    };
    let replace = match &meta {
        Some(range) => {
            find_box(movie, range.start + 12..range.end, b"ilst")?.unwrap_or(range.end..range.end)
        }
        None => {
            let end = udta.as_ref().map_or(movie.len(), |range| range.end);
            end..end
        }
    };

    let mut prefix = Vec::new();
    if meta.is_none() {
        const HANDLER: &[u8] = b"\0\0\0\0\0\0\0\0mdirappl\0\0\0\0\0\0\0\0\0";
        let meta_body_size = 4 + 8 + HANDLER.len() + tag_size;
        if udta.is_none() {
            write_box_header(&mut prefix, b"udta", 8 + meta_body_size)?;
        }
        write_box_header(&mut prefix, b"meta", meta_body_size)?;
        prefix.extend_from_slice(&[0; 4]);
        write_box_header(&mut prefix, b"hdlr", HANDLER.len())?;
        prefix.extend_from_slice(HANDLER);
    }

    let inserted = prefix.len() + tag_size;
    for range in udta.into_iter().chain(meta) {
        let size =
            u32::try_from(range.len() - replace.len() + inserted).map_err(|_| invalid_movie())?;
        movie[range.start..range.start + 4].copy_from_slice(&size.to_be_bytes());
    }
    Ok((replace, prefix))
}

fn split_box(bytes: &[u8]) -> io::Result<(usize, &[u8])> {
    let size = u32::from_be_bytes(
        bytes
            .get(..4)
            .ok_or_else(invalid_movie)?
            .try_into()
            .unwrap(),
    ) as usize;
    if size < 8 || size > bytes.len() {
        return Err(invalid_movie());
    }
    Ok((size, &bytes[8..size]))
}

fn write_box_header(output: &mut impl Write, name: &[u8; 4], body_size: usize) -> io::Result<()> {
    let size = u32::try_from(body_size + 8).map_err(|_| invalid_movie())?;
    let mut header = [0; 8];
    header[..4].copy_from_slice(&size.to_be_bytes());
    header[4..].copy_from_slice(name);
    output.write_all(&header)
}

fn invalid_movie() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "Unexpected staged M4A metadata layout.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn atom(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut output = Vec::new();
        write_box_header(&mut output, name, body.len()).unwrap();
        output.extend_from_slice(body);
        output
    }

    #[test]
    fn replacing_tags_preserves_surrounding_atoms() {
        let staged = tempfile::NamedTempFile::new().unwrap();
        let media = atom(b"mdat", b"sample data");
        let tracks = atom(b"trak", b"audio index");
        let custom = atom(b"uuid", b"custom metadata");
        let new_tags = atom(b"ilst", b"new tags of a different length");
        let old_tags = atom(b"ilst", b"old tags");
        let movie = |tags: &[u8]| {
            let meta = atom(b"meta", &[&[0; 4], tags, custom.as_slice()].concat());
            let user_data = atom(b"udta", &meta);
            atom(b"moov", &[tracks.as_slice(), user_data.as_slice()].concat())
        };
        std::fs::write(
            staged.path(),
            [media.as_slice(), movie(&old_tags).as_slice()].concat(),
        )
        .unwrap();
        replace_trailing_moov(staged.path(), new_tags.len(), |file| {
            file.write_all(&new_tags)
        })
        .unwrap();
        assert_eq!(
            std::fs::read(staged.path()).unwrap(),
            [media.as_slice(), movie(&new_tags).as_slice()].concat()
        );
    }

    #[test]
    fn duplicate_tag_atoms_are_rejected_before_any_write() {
        let staged = tempfile::NamedTempFile::new().unwrap();
        let tags = atom(b"ilst", b"existing tags");
        let meta = atom(
            b"meta",
            &[&[0; 4], tags.as_slice(), tags.as_slice()].concat(),
        );
        let content = atom(b"moov", &atom(b"udta", &meta));
        std::fs::write(staged.path(), &content).unwrap();
        let error = replace_trailing_moov(staged.path(), tags.len(), |file| file.write_all(&tags))
            .unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::InvalidData);
        assert_eq!(std::fs::read(staged.path()).unwrap(), content);
    }
}
