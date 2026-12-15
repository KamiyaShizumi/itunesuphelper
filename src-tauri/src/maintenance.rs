// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::BTreeMap,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Component, Path, PathBuf, Prefix},
};

use serde::{Deserialize, Serialize};

use crate::{
    desktop,
    model::{Failure, Result},
    storage::{checked_directory, checked_file, created_directory, file_digest, io_error},
};

const MARKER: &str = ".itunes-upload-helper-install";
const MARKER_CONTENT: &[u8] = b"iTunes Upload Helper installation v1\n";
const PORTABLE_CONTENT: &[u8] = b"iTunes Upload Helper portable v1\n";
const PROGRAM: &str = "program";
const PREVIOUS: &str = ".previous-program";
const MANIFEST: &str = "install-files.json";
const EXTERNAL: &[&str] = &["FFMPEG-SETUP.md", "media-tools.windows-x64.json", "licenses/React.txt", "licenses/React-DOM.txt"];
const BUNDLED: &[&str] = &["bin/ffmpeg.exe", "bin/ffprobe.exe", "licenses/FFmpeg.txt"];
const PAYLOAD: &[&str] = &[
    "Uninstall.exe",
    "iTunesUploadHelper.exe",
    "manifest.json",
    "licenses/IBM-Plex-Mono.txt",
    "licenses/IBM-Plex-Sans.txt",
    "licenses/Noto-Sans-SC.txt",
    "licenses/iTunesUploadHelper.txt",
    "licenses/NSIS.txt",
];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Files {
    version: String,
    files: BTreeMap<String, String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Layout {
    Install,
    Portable,
}

impl Layout {
    fn marker(self) -> &'static [u8] {
        match self {
            Self::Install => MARKER_CONTENT,
            Self::Portable => PORTABLE_CONTENT,
        }
    }

    fn files(self, deployed: bool) -> impl Iterator<Item = &'static str> {
        PAYLOAD.iter().copied().filter(move |name| match *name {
            "Uninstall.exe" => self == Self::Install && deployed,
            "licenses/NSIS.txt" => self == Self::Install,
            _ => true,
        })
    }
}

pub fn application_root(executable_directory: &Path) -> Result<PathBuf> {
    if executable_directory
        .file_name()
        .is_some_and(|name| name == PROGRAM)
    {
        let parent = executable_directory
            .parent()
            .expect("absolute executable directory");
        if exists(&parent.join(MARKER))? {
            let root = checked_directory(parent)?;
            if owns_root(&root, Layout::Install) || owns_root(&root, Layout::Portable) {
                return Ok(root);
            }
            return Err(Failure::new(
                "install_location",
                "Invalid package directory marker.",
            ));
        }
    }
    Ok(executable_directory.to_owned())
}

pub fn install(destination: &Path, source: &Path) -> Result<()> {
    deploy(destination, source, Layout::Install)
}

pub fn promote_portable(destination: &Path, source: &Path) -> Result<()> {
    deploy(destination, source, Layout::Portable)
}

fn deploy(destination: &Path, source: &Path, layout: Layout) -> Result<()> {
    let source = checked_directory(source)?;
    let mut new = read_manifest(&source, layout, false)?;
    if layout == Layout::Install {
        let uninstaller = source.join("Uninstall.exe");
        checked_file(&uninstaller)?;
        new.files.insert(
            "Uninstall.exe".into(),
            file_digest(&uninstaller, || Ok(()))?,
        );
    }
    verify_payload(&source, &new, false)?;
    let root = prepare_root(destination, layout)?;
    let guard = lock_instance(&root)?;
    let program = root.join(PROGRAM);
    let previous = root.join(PREVIOUS);
    recover(&program, &previous, layout)?;
    if exists(&program)? {
        let current = read_manifest(&program, layout, true)?;
        verify_payload(&program, &current, true)?;
        let named = current
            .files
            .keys()
            .map(|path| program.join(path))
            .collect::<Vec<_>>();
        ensure_managed_tree(&program, &named)?;
        let next_version = build_parts(&new.version)?;
        let previous_version = build_parts(&current.version)?;
        if next_version < previous_version {
            return Err(Failure::new(
                "older_build",
                "This installer contains an older build.",
            ));
        }
        if next_version == previous_version {
            if current.files.get("iTunesUploadHelper.exe")
                != new.files.get("iTunesUploadHelper.exe")
            {
                return Err(Failure::new(
                    "install_manifest",
                    "The version is already associated with another executable.",
                ));
            }
            if current.files == new.files {
                return Ok(());
            }
        }
    }
    require_space(&root, &source, &new)?;
    // Copy and verify on the target volume before moving the active program directory.
    let stage = tempfile::Builder::new()
        .prefix(".program-setup-")
        .tempdir_in(&root)
        .map_err(|error| io_error("install_location", &root, error))?;
    let next = created_directory(stage.path(), PROGRAM.as_ref())?;
    for relative in new.files.keys().map(String::as_str) {
        let target = next.join(relative);
        if let Some(folder) = Path::new(relative)
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
        {
            created_directory(&next, folder.as_os_str())?;
        }
        fs::copy(source.join(relative), &target)
            .map_err(|error| io_error("install_write", &target, error))?;
        if matches!(relative, "bin/ffmpeg.exe" | "bin/ffprobe.exe") {
            compress_media_file(&target);
        }
    }
    let manifest = next.join(MANIFEST);
    let manifest_bytes = serde_json::to_vec_pretty(&new)
        .map_err(|error| Failure::new("install_manifest", error.to_string()))?;
    fs::write(&manifest, manifest_bytes)
        .map_err(|error| io_error("install_write", &manifest, error))?;
    verify_payload(&next, &new, false)?;
    let replacing = exists(&program)?;
    if replacing {
        rename(&program, &previous)?;
    }
    if let Err(error) = rename(&next, &program) {
        if replacing {
            rename(&previous, &program)?;
        }
        return Err(error);
    }
    if replacing {
        remove_previous(&previous, layout)?;
    }
    drop(guard);
    Ok(())
}

pub fn uninstall(destination: &Path, clear_data: bool) -> Result<bool> {
    let root = verify_root(destination, Layout::Install)?;
    let guard = lock_instance(&root)?;
    let program = root.join(PROGRAM);
    let previous = root.join(PREVIOUS);
    recover(&program, &previous, Layout::Install)?;
    if clear_data {
        desktop::purge_owned_records(&root)?;
    }
    desktop::purge_owned_staging(&root)?;
    if exists(&program)? {
        let current = read_manifest(&program, Layout::Install, true)?;
        remove_payload(&program, &current, true)?;
    }
    drop(guard);
    remove_regular_if_empty(&root.join("data/instance.lock"))?;
    for directory in ["data/jobs", "data", "runtime", "temp", "cache", "logs"] {
        prune_empty(&root.join(directory))?;
    }
    for entry in fs::read_dir(&root).map_err(|error| io_error("uninstall", &root, error))? {
        if entry
            .map_err(|error| io_error("uninstall", &root, error))?
            .file_name()
            != MARKER
        {
            return Ok(true);
        }
    }
    fs::remove_file(root.join(MARKER)).map_err(|error| io_error("uninstall", &root, error))?;
    fs::remove_dir(&root).map_err(|error| io_error("uninstall", &root, error))?;
    Ok(false)
}

fn exists(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(io_error("install_location", path, error)),
    }
}

fn local_path(path: &Path) -> Result<()> {
    let mut parts = path.components();
    let local_drive = matches!(parts.next(), Some(Component::Prefix(prefix)) if matches!(prefix.kind(), Prefix::Disk(_)));
    if !local_drive
        || parts.next() != Some(Component::RootDir)
        || parts.clone().next().is_none()
        || parts.any(|part| !matches!(part, Component::Normal(name) if !name.to_string_lossy().contains([':', '*', '?'])))
    {
        return Err(Failure::new("install_location", "Choose a dedicated folder on a local drive."));
    }
    Ok(())
}

fn verify_root(path: &Path, layout: Layout) -> Result<PathBuf> {
    local_path(path)?;
    let root = checked_directory(path)?;
    if owns_root(&root, layout) {
        return Ok(root);
    }
    Err(Failure::new(
        "install_location",
        "This directory is not a managed installation.",
    ))
}

fn owns_root(root: &Path, layout: Layout) -> bool {
    let marker = root.join(MARKER);
    let expected = layout.marker();
    checked_file(&marker).is_ok_and(|info| info.len() == expected.len() as u64)
        && fs::read(&marker).is_ok_and(|value| value == expected)
}

fn prepare_root(path: &Path, layout: Layout) -> Result<PathBuf> {
    local_path(path)?;
    let mut ancestor = path;
    while !exists(ancestor)? {
        ancestor = ancestor.parent().expect("a drive root exists");
    }
    let mut root = checked_directory(ancestor)?;
    for component in path
        .strip_prefix(ancestor)
        .expect("ancestor was selected from path")
        .components()
    {
        root = created_directory(&root, component.as_os_str())?;
    }
    if exists(&root.join(MARKER))? {
        return verify_root(&root, layout);
    }
    if fs::read_dir(&root)
        .map_err(|error| io_error("install_location", &root, error))?
        .next()
        .is_some()
    {
        return Err(Failure::new(
            "install_location",
            "Choose an empty installation folder.",
        ));
    }
    let marker = root.join(MARKER);
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&marker)
        .and_then(|mut file| file.write_all(layout.marker()))
        .map_err(|error| io_error("install_location", &marker, error))?;
    Ok(root)
}

fn lock_instance(root: &Path) -> Result<File> {
    let data = created_directory(root, "data".as_ref())?;
    let lock = data.join("instance.lock");
    if exists(&lock)? {
        checked_file(&lock)?;
    }
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(&lock)
        .map_err(|error| io_error("instance_busy", &lock, error))
}

fn require_space(root: &Path, source: &Path, payload: &Files) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;

    let mut required = 1024 * 1024u64;
    for name in payload.files.keys().map(String::as_str).chain([MANIFEST]) {
        required = required.saturating_add(checked_file(&source.join(name))?.len());
    }
    let path: Vec<_> = root.as_os_str().encode_wide().chain([0]).collect();
    let mut available = 0;
    // The wide path is terminated and the output pointer refers to a live u64.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut available,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if ok == 0 || available < required {
        return Err(Failure::new(
            "disk_space",
            "The selected volume has insufficient free space.",
        ));
    }
    Ok(())
}

fn compress_media_file(path: &Path) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::{
        Storage::FileSystem::COMPRESSION_FORMAT_DEFAULT,
        System::{IO::DeviceIoControl, Ioctl::FSCTL_SET_COMPRESSION},
    };

    let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
        return;
    };
    let format = COMPRESSION_FORMAT_DEFAULT;
    let mut returned = 0;
    // This only changes allocation for our new staging file. Its bytes are verified after copying.
    // Volumes without per-file compression keep the same uncompressed executable.
    unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_SET_COMPRESSION,
            std::ptr::from_ref(&format).cast(),
            size_of::<u16>() as u32,
            std::ptr::null_mut(),
            0,
            &mut returned,
            std::ptr::null_mut(),
        );
    }
}

fn build_parts(version: &str) -> Result<[u16; 4]> {
    let components = version.split('.').collect::<Vec<_>>();
    if components.len() == 4 && components[3].len() == 3 {
        let parts = components
            .iter()
            .map(|part| part.parse::<u16>())
            .collect::<std::result::Result<Vec<_>, _>>();
        if let Ok(parts) = parts {
            return Ok(parts.try_into().expect("exactly four version fields"));
        }
    }
    Err(Failure::new(
        "install_manifest",
        "The installation manifest has an invalid version.",
    ))
}

fn read_manifest(directory: &Path, layout: Layout, deployed: bool) -> Result<Files> {
    checked_directory(directory)?;
    let path = directory.join(MANIFEST);
    let failure = || {
        Failure::new(
            "install_manifest",
            format!("Invalid file manifest: {}", path.display()),
        )
    };
    if checked_file(&path)?.len() > 32 * 1024 {
        return Err(failure());
    }
    let bytes = fs::read(&path).map_err(|error| io_error("install_manifest", &path, error))?;
    let manifest: Files = serde_json::from_slice(&bytes).map_err(|_| failure())?;
    let matches_variant = |media_files: &'static [&'static str]| {
        manifest.files.len() == layout.files(deployed).count() + media_files.len()
            && layout.files(deployed).chain(media_files.iter().copied()).all(|name| {
                manifest.files.get(name).is_some_and(|value| {
                    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            })
    };
    if !matches_variant(BUNDLED)
        && (layout != Layout::Install || !matches_variant(EXTERNAL))
    {
        return Err(failure());
    }
    build_parts(&manifest.version)?;
    Ok(manifest)
}

fn verify_payload(directory: &Path, files: &Files, check_lock: bool) -> Result<()> {
    for (relative, expected) in &files.files {
        let path = directory.join(relative);
        checked_directory(path.parent().expect("program file has a parent"))?;
        checked_file(&path)?;
        if check_lock {
            OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .map_err(|error| io_error("instance_busy", &path, error))?;
        }
        if file_digest(&path, || Ok(()))? != *expected {
            return Err(Failure::new(
                "install_manifest",
                format!("Program file has changed: {}", path.display()),
            ));
        }
    }
    Ok(())
}

fn rename(from: &Path, to: &Path) -> Result<()> {
    fs::rename(from, to).map_err(|error| io_error("install_write", to, error))
}

fn recover(program: &Path, previous: &Path, layout: Layout) -> Result<()> {
    if exists(previous)? {
        if exists(program)? {
            remove_previous(previous, layout)?;
        } else {
            verify_payload(previous, &read_manifest(previous, layout, true)?, true)?;
            rename(previous, program)?;
        }
    }
    Ok(())
}

fn remove_previous(previous: &Path, layout: Layout) -> Result<()> {
    let manifest = read_manifest(previous, layout, true)?;
    remove_payload(previous, &manifest, false)
}

fn remove_payload(program: &Path, files: &Files, keep_unknown: bool) -> Result<()> {
    // Check every extant owned file before removing any, then allow a retry after interruption.
    let mut removable = Vec::new();
    for (relative, expected) in &files.files {
        let path = program.join(relative);
        if !exists(&path)? {
            continue;
        }
        checked_directory(path.parent().expect("program file has a parent"))?;
        checked_file(&path)?;
        if file_digest(&path, || Ok(()))? != *expected {
            return Err(Failure::new(
                "install_manifest",
                format!("Program file has changed: {}", path.display()),
            ));
        }
        OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&path)
            .map_err(|error| io_error("instance_busy", &path, error))?;
        removable.push(path);
    }
    // Leave Uninstall.exe and the manifest available if deletion fails partway.
    removable.sort_by_key(|path| path.file_name().is_some_and(|name| name == "Uninstall.exe"));
    if !keep_unknown {
        ensure_managed_tree(program, &removable)?;
    }
    for path in removable {
        fs::remove_file(&path).map_err(|error| io_error("uninstall", &path, error))?;
    }
    let manifest = program.join(MANIFEST);
    fs::remove_file(&manifest).map_err(|error| io_error("uninstall", &manifest, error))?;
    for child in ["bin", "licenses"] {
        prune_empty(&program.join(child))?;
    }
    if keep_unknown {
        prune_empty(program)
    } else {
        fs::remove_dir(program).map_err(|error| io_error("uninstall", program, error))
    }
}

fn ensure_managed_tree(program: &Path, files: &[PathBuf]) -> Result<()> {
    for directory in [
        program.to_owned(),
        program.join("bin"),
        program.join("licenses"),
    ] {
        if !exists(&directory)? {
            continue;
        }
        checked_directory(&directory)?;
        for entry in fs::read_dir(&directory)
            .map_err(|error| io_error("install_location", &directory, error))?
        {
            let entry = entry.map_err(|error| io_error("install_location", &directory, error))?;
            if (directory == program
                && ["bin", "licenses", MANIFEST]
                    .iter()
                    .any(|name| entry.file_name() == *name))
                || files.contains(&entry.path())
            {
                continue;
            }
            return Err(Failure::new(
                "install_location",
                format!(
                    "Move your file before upgrading: {}",
                    entry.path().display()
                ),
            ));
        }
    }
    Ok(())
}

fn remove_regular_if_empty(path: &Path) -> Result<()> {
    if exists(path)? && checked_file(path)?.len() == 0 {
        fs::remove_file(path).map_err(|error| io_error("uninstall", path, error))?;
    }
    Ok(())
}

fn prune_empty(path: &Path) -> Result<()> {
    if exists(path)? && checked_directory(path).is_ok() {
        match fs::remove_dir(path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::DirectoryNotEmpty => {}
            Err(error) => return Err(io_error("uninstall", path, error)),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(parent: &Path, version: &str, layout: Layout) -> PathBuf {
        let package = parent.join(version);
        fs::create_dir(&package).unwrap();
        let files = layout
            .files(false)
            .chain(BUNDLED.iter().copied())
            .map(|name| {
                let path = package.join(name);
                fs::create_dir_all(path.parent().unwrap()).unwrap();
                fs::write(&path, format!("{name} {version}")).unwrap();
                (name.to_owned(), file_digest(&path, || Ok(())).unwrap())
            })
            .collect();
        let manifest = Files {
            version: version.into(),
            files,
        };
        fs::write(
            package.join(MANIFEST),
            serde_json::to_vec(&manifest).unwrap(),
        )
        .unwrap();
        if layout == Layout::Install {
            fs::write(package.join("Uninstall.exe"), b"fixture").unwrap();
        }
        package
    }

    #[test]
    fn installed_data_is_preserved_unless_selected_for_removal() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("app");
        let initial = payload(fixture.path(), "0.1.0.001", Layout::Install);
        let update = payload(fixture.path(), "0.1.0.002", Layout::Install);
        install(&root, &initial).unwrap();
        let settings = root.join("data/settings.json");
        let settings_bytes =
            br#"{"revision":1,"language":"en","automatic_preset":true,"output_directory":null}"#;
        fs::write(&settings, settings_bytes).unwrap();
        let user_file = root.join("song.m4a");
        fs::write(&user_file, b"synthetic export").unwrap();
        let guard = lock_instance(&root).unwrap();
        assert_eq!(install(&root, &update).unwrap_err().code, "instance_busy");
        assert_eq!(uninstall(&root, false).unwrap_err().code, "instance_busy");
        drop(guard);
        install(&root, &update).unwrap();
        assert_eq!(install(&root, &initial).unwrap_err().code, "older_build");
        assert_eq!(
            application_root(&root.join(PROGRAM)).unwrap(),
            checked_directory(&root).unwrap()
        );
        assert!(uninstall(&root, false).unwrap());
        assert_eq!(fs::read(&settings).unwrap(), settings_bytes);
        assert!(!root.join(PROGRAM).exists());
        install(&root, &update).unwrap();
        assert!(uninstall(&root, true).unwrap());
        assert!(!settings.exists());
        assert_eq!(fs::read(user_file).unwrap(), b"synthetic export");
    }

    #[test]
    fn portable_refresh_reuses_its_root_and_preserves_records() {
        let fixture = tempfile::tempdir().unwrap();
        let root = fixture.path().join("portable");
        let initial = payload(fixture.path(), "0.1.0.001", Layout::Portable);
        let update = payload(fixture.path(), "0.1.0.002", Layout::Portable);
        promote_portable(&root, &initial).unwrap();
        let user_file = root.join("data/user-file.txt");
        fs::write(&user_file, b"retain this").unwrap();
        promote_portable(&root, &update).unwrap();
        promote_portable(&root, &update).unwrap();
        assert!(!root.join(PROGRAM).join("Uninstall.exe").exists());
        assert_eq!(
            application_root(&root.join(PROGRAM)).unwrap(),
            checked_directory(&root).unwrap()
        );
        assert_eq!(uninstall(&root, true).unwrap_err().code, "install_location");
        assert_eq!(fs::read(user_file).unwrap(), b"retain this");
    }
}
