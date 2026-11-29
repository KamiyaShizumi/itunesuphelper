// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::{Component, Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::model::{Failure, Result};

pub(crate) fn io_error(code: &'static str, path: &Path, error: io::Error) -> Failure {
    Failure::new(code, format!("{}: {error}", path.display()))
}

pub(crate) fn is_link(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return true;
        }
    }
    metadata.is_symlink()
}

pub(crate) fn file_digest(path: &Path, check: impl Fn() -> Result<()>) -> Result<String> {
    use io::Read;

    let mut file = File::open(path).map_err(|error| io_error("read_file", path, error))?;
    let mut digest = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        check()?;
        let count = file
            .read(&mut buffer)
            .map_err(|error| io_error("read_file", path, error))?;
        if count == 0 {
            return Ok(format!("{:x}", digest.finalize()));
        }
        digest.update(&buffer[..count]);
    }
}

pub(crate) fn checked_file(path: &Path) -> Result<Metadata> {
    let metadata =
        fs::symlink_metadata(path).map_err(|error| io_error("read_file", path, error))?;
    if !metadata.is_file() || is_link(&metadata) {
        return Err(Failure::new(
            "unsafe_file",
            format!("Expected a regular file: {}", path.display()),
        ));
    }
    Ok(metadata)
}

pub(crate) fn checked_directory(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(Failure::new(
            "invalid_path",
            format!("Use an absolute path: {}", path.display()),
        ));
    }
    for ancestor in path.ancestors().filter(|ancestor| ancestor.has_root()) {
        let metadata = fs::symlink_metadata(ancestor)
            .map_err(|error| io_error("directory_unavailable", ancestor, error))?;
        if !metadata.is_dir() || is_link(&metadata) {
            return Err(Failure::new(
                "unsafe_directory",
                format!("Expected a real directory: {}", ancestor.display()),
            ));
        }
    }
    dunce::canonicalize(path).map_err(|error| io_error("directory_unavailable", path, error))
}

pub(crate) fn created_directory(parent: &Path, name: &std::ffi::OsStr) -> Result<PathBuf> {
    if !matches!(
        Path::new(name).components().collect::<Vec<_>>().as_slice(),
        [Component::Normal(_)]
    ) {
        return Err(Failure::new(
            "invalid_path",
            "Directory name is not a single path component.",
        ));
    }
    let path = parent.join(name);
    match fs::create_dir(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(error) => return Err(io_error("create_directory", &path, error)),
    }
    let canonical = checked_directory(&path)?;
    if !canonical.starts_with(parent) {
        return Err(Failure::new(
            "unsafe_directory",
            format!("Directory escaped output path: {}", path.display()),
        ));
    }
    Ok(canonical)
}

pub(crate) fn commit(
    staged: &Path,
    root: &Path,
    relative: &Path,
    bytes: u64,
    check: impl Fn() -> Result<()>,
) -> Result<PathBuf> {
    let mut directory = checked_directory(root)?;
    for part in relative.parent().unwrap_or(Path::new("")).components() {
        let Component::Normal(directory_name) = part else {
            return Err(Failure::new(
                "invalid_path",
                "Invalid relative output path.",
            ));
        };
        check()?;
        directory = created_directory(&directory, directory_name)?;
    }
    let stem = relative
        .file_stem()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Failure::new("invalid_path", "The source file has no output name."))?;
    let staged_file = OpenOptions::new()
        .write(true)
        .open(staged)
        .map_err(|error| io_error("flush_output", staged, error))?;
    staged_file
        .sync_all()
        .map_err(|error| io_error("flush_output", staged, error))?;
    for suffix in 1..=1_000 {
        check()?;
        checked_directory(&directory)?;
        let mut name = stem.to_os_string();
        if suffix > 1 {
            name.push(format!(" ({suffix})"));
        }
        name.push(".m4a");
        let target = directory.join(name);
        match fs::hard_link(staged, &target) {
            Ok(()) => return Ok(target),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error)
                if error.kind() == io::ErrorKind::CrossesDevices
                    || error.kind() == io::ErrorKind::Unsupported => {}
            Err(error) => return Err(io_error("commit_output", &target, error)),
        }
        if copy_exclusive(staged, &target, bytes, &check)? {
            return Ok(target);
        }
    }
    Err(Failure::new(
        "output_collision",
        "No unused output name was available.",
    ))
}

fn copy_exclusive(
    staged: &Path,
    target: &Path,
    bytes: u64,
    check: impl Fn() -> Result<()>,
) -> Result<bool> {
    use io::{Read, Write};

    let mut source = File::open(staged).map_err(|error| io_error("read_file", staged, error))?;
    let mut options = OpenOptions::new();
    options.create_new(true).read(true).write(true);
    let mut destination = match options.open(target) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(io_error("commit_output", target, error)),
    };
    let identity = destination
        .try_clone()
        .ok()
        .and_then(|file| same_file::Handle::from_file(file).ok());
    let copy = (|| {
        let mut buffer = vec![0; 256 * 1024];
        let mut copied = 0u64;
        loop {
            check()?;
            let count = source
                .read(&mut buffer)
                .map_err(|error| io_error("read_file", staged, error))?;
            if count == 0 {
                break;
            }
            destination
                .write_all(&buffer[..count])
                .map_err(|error| io_error("commit_output", target, error))?;
            copied += count as u64;
        }
        destination
            .sync_all()
            .map_err(|error| io_error("flush_output", target, error))?;
        if copied != bytes || file_digest(staged, &check)? != file_digest(target, &check)? {
            return Err(Failure::new(
                "output_verification",
                "The copy does not match the verified file.",
            ));
        }
        Ok(())
    })();
    drop(destination);
    if let Err(error) = copy {
        if identity.as_ref().is_some_and(|handle| {
            same_file::Handle::from_path(target).as_ref().ok() == Some(handle)
        }) {
            fs::remove_file(target)
                .map_err(|cleanup| io_error("output_cleanup", target, cleanup))?;
            return Err(error);
        }
        return Err(Failure::new(
            "output_cleanup",
            format!("Inspect the interrupted copy at {}.", target.display()),
        ));
    }
    Ok(true)
}
