// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Read, Write},
    path::{Component, Path, PathBuf},
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    model::{Failure, MAX_HIGH_ATTEMPTS, Result},
    service::{STAGE_MARKER, STAGE_MARKER_CONTENT},
    storage::{checked_directory, checked_file, created_directory, io_error, is_link},
};

use super::protocol::{BrowsePurpose, BrowseRequest, StorageCategory};

const MAX_BROWSE_ENTRIES: usize = 10_000;
const MAX_SCAN_ENTRIES: usize = 20_000;

pub(super) struct Directories {
    pub root: PathBuf,
    pub data: PathBuf,
    pub jobs: PathBuf,
    pub temp: PathBuf,
    pub runtime: PathBuf,
    _instance_lock: File,
}

impl Directories {
    pub fn create(root: &Path) -> Result<Self> {
        let root = local_directory(root)?;
        let data = created_directory(&root, "data".as_ref())?;
        // A Windows exclusive file handle is released by the OS even after an interrupted run.
        let lock_path = data.join("instance.lock");
        optional_file(&lock_path)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(0);
        }
        let lock = options
            .open(&lock_path)
            .map_err(|error| io_error("app_data_lock", &lock_path, error))?;
        let jobs = created_directory(&data, "jobs".as_ref())?;
        let temp = created_directory(&root, "temp".as_ref())?;
        let runtime = created_directory(&root, "runtime".as_ref())?;
        Ok(Self {
            root,
            data,
            jobs,
            temp,
            runtime,
            _instance_lock: lock,
        })
    }

    pub fn output_directory(&self, path: &Path) -> Result<PathBuf> {
        let dir = local_directory(path)
            .map_err(|error| Failure::new("directory_unavailable", error.message))?;
        if dir.starts_with(&self.temp) || !writable(&dir) {
            return Err(Failure::new(
                "directory_unavailable",
                "Select a writable folder outside the app's staging directory.",
            ));
        }
        Ok(dir)
    }

    pub fn browse(&self, request: BrowseRequest) -> Result<Value> {
        let dirs_only = matches!(request.purpose, BrowsePurpose::Output);
        let Some(path) = request.path else {
            let entries = drive_roots()
                .into_iter()
                .map(|path| {
                    json!({
                        "name": path.to_string_lossy(), "path": path, "kind": "directory",
                    })
                })
                .collect::<Vec<_>>();
            return Ok(
                json!({ "path": null, "parent_path": null, "writable": false, "entries": entries }),
            );
        };
        let path = local_directory(&path)?;
        let entries =
            fs::read_dir(&path).map_err(|error| io_error("directory_unavailable", &path, error))?;
        let mut visible = Vec::new();
        for (index, entry) in entries.enumerate() {
            if index >= MAX_BROWSE_ENTRIES {
                return Err(Failure::new(
                    "scan_limit",
                    "This directory has too many entries to browse at once.",
                ));
            }
            let entry = entry.map_err(|error| io_error("directory_unavailable", &path, error))?;
            let child = entry.path();
            let info = match fs::symlink_metadata(&child) {
                Ok(info) => info,
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::NotFound | ErrorKind::PermissionDenied
                    ) =>
                {
                    continue;
                }
                Err(error) => return Err(io_error("directory_unavailable", &child, error)),
            };
            if is_link(&info) || !(info.is_dir() || !dirs_only && info.is_file()) {
                continue;
            }
            if let Some(name) = entry.file_name().into_string().ok() {
                visible.push((!info.is_dir(), name, child));
            }
        }
        visible.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
                .then(a.1.cmp(&b.1))
        });
        let entries = visible
            .into_iter()
            .map(|(file, name, path)| {
                json!({
                    "path": path, "name": name, "kind": if file { "file" } else { "directory" },
                })
            })
            .collect::<Vec<_>>();
        Ok(json!({
            "parent_path": path.parent(), "writable": self.output_directory(&path).is_ok(),
            "entries": entries, "path": path,
        }))
    }

    pub fn storage_usage(&self, busy: bool) -> Result<Value> {
        let mut categories = Vec::new();
        for (category, path) in [
            (
                StorageCategory::ProbeCache,
                self.root.join("cache").join("probe"),
            ),
            (
                StorageCategory::CoverCache,
                self.root.join("cache").join("covers"),
            ),
            (StorageCategory::RuntimeCache, self.runtime.clone()),
            (StorageCategory::ExpiredLogs, self.root.join("logs")),
            (StorageCategory::OrphanedTemp, self.temp.clone()),
        ] {
            let bytes = tree_bytes(&path)?;
            let cleanable_bytes = if category == StorageCategory::OrphanedTemp && !busy {
                marked_stages(&self.temp)?
                    .iter()
                    .map(|stage| stage.bytes)
                    .sum()
            } else {
                0
            };
            categories.push(
                json!({ "category": category, "bytes": bytes, "cleanable_bytes": cleanable_bytes }),
            );
        }
        Ok(json!({ "app_directory": self.root, "categories": categories }))
    }

    pub fn clean_storage(&self, categories: &[StorageCategory], busy: bool) -> Result<Value> {
        let mut removed_bytes = 0;
        let mut issues = Vec::new();
        if categories.contains(&StorageCategory::OrphanedTemp) && !busy {
            for stage in marked_stages(&self.temp)? {
                match stage.remove() {
                    Ok(bytes) => removed_bytes += bytes,
                    Err(error) => issues
                        .push(json!({ "category": StorageCategory::OrphanedTemp, "error": error })),
                }
            }
        }
        Ok(json!({
            "usage": self.storage_usage(busy)?, "removed_bytes": removed_bytes, "issues": issues,
        }))
    }
}

pub(super) fn local_directory(path: &Path) -> Result<PathBuf> {
    local_path(path)?;
    checked_directory(path)
}

pub(super) fn local_path(path: &Path) -> Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|part| matches!(part, Component::ParentDir))
    {
        return Err(Failure::new(
            "invalid_path",
            "Use an absolute local path without parent components.",
        ));
    }
    #[cfg(windows)]
    {
        use std::path::Prefix;
        let Some(Component::Prefix(prefix)) = path.components().next() else {
            return Err(Failure::new("invalid_path", "Select a local drive path."));
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return Err(Failure::new("invalid_path", "Select a local drive path."));
        };
        if !local_drive(letter) {
            return Err(Failure::new(
                "directory_unavailable",
                "The local drive is unavailable.",
            ));
        }
    }
    Ok(())
}

#[cfg(windows)]
fn local_drive(letter: u8) -> bool {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    let name = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    // The NUL-terminated, four-unit buffer lives through the call.
    matches!(unsafe { GetDriveTypeW(name.as_ptr()) }, 2 | 3 | 5 | 6)
}

fn drive_roots() -> Vec<PathBuf> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Storage::FileSystem::GetLogicalDrives;
        // There are no buffers or handles for this query.
        let mask = unsafe { GetLogicalDrives() };
        (b'A'..=b'Z')
            .filter(|&letter| mask & (1 << (letter - b'A')) != 0 && local_drive(letter))
            .map(|letter| PathBuf::from(format!("{}:\\", char::from(letter))))
            .collect()
    }
    #[cfg(not(windows))]
    {
        vec![PathBuf::from("/")]
    }
}

fn writable(path: &Path) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_ADD_FILE, FILE_ADD_SUBDIRECTORY, FILE_FLAG_BACKUP_SEMANTICS,
        };
        OpenOptions::new()
            .access_mode(FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
            .open(path)
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        fs::metadata(path).is_ok_and(|metadata| !metadata.permissions().readonly())
    }
}

pub(super) fn open_directory(path: &Path) -> Result<()> {
    use std::process::Command;
    let path = local_directory(path)?;
    #[cfg(windows)]
    let executable = std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .ok_or_else(|| Failure::new("open_directory", "Windows Explorer is unavailable."))?
        .join("explorer.exe");
    #[cfg(target_os = "macos")]
    let executable = PathBuf::from("/usr/bin/open");
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let executable = PathBuf::from("/usr/bin/xdg-open");
    checked_file(&executable)?;
    Command::new(executable)
        .arg(&path)
        .spawn()
        .map_err(|error| io_error("open_directory", &path, error))?;
    Ok(())
}

fn optional_file(path: &Path) -> Result<Option<File>> {
    match fs::symlink_metadata(path) {
        Ok(info) if info.is_file() && !is_link(&info) => File::open(path)
            .map(Some)
            .map_err(|error| io_error("read_state", path, error)),
        Ok(_) => Err(Failure::new(
            "unsafe_file",
            format!("Expected a regular file: {}", path.display()),
        )),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error("read_state", path, error)),
    }
}

pub(super) fn read_json<T: DeserializeOwned>(path: &Path, limit: u64) -> Result<Option<T>> {
    let Some(file) = optional_file(path)? else {
        return Ok(None);
    };
    let mut bytes = Vec::new();
    file.take(limit + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| io_error("read_state", path, error))?;
    if bytes.len() as u64 > limit {
        return Err(Failure::new(
            "read_state",
            format!("State file is too large: {}", path.display()),
        ));
    }
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|error| Failure::new("read_state", format!("{}: {error}", path.display())))
}

pub(super) fn write_json(path: &Path, data: &impl Serialize) -> Result<()> {
    optional_file(path)?;
    let directory = path
        .parent()
        .ok_or_else(|| Failure::new("write_state", "Missing state directory."))?;
    let directory = checked_directory(directory)?;
    let mut temp = tempfile::Builder::new()
        .prefix(".write-")
        .tempfile_in(&directory)
        .map_err(|error| io_error("write_state", path, error))?;
    serde_json::to_writer(temp.as_file_mut(), data)
        .map_err(|error| Failure::new("write_state", format!("{}: {error}", path.display())))?;
    temp.write_all(b"\n")
        .and_then(|()| temp.as_file().sync_all())
        .map_err(|error| io_error("write_state", path, error))?;
    temp.persist(path)
        .map_err(|error| io_error("write_state", path, error.error))?;
    Ok(())
}

fn tree_bytes(path: &Path) -> Result<u64> {
    let mut paths = vec![path.to_owned()];
    let mut total = 0u64;
    let mut count = 0;
    while let Some(path) = paths.pop() {
        let info = match fs::symlink_metadata(&path) {
            Ok(info) => info,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(io_error("read_storage", &path, error)),
        };
        if is_link(&info) {
            continue;
        }
        if info.is_file() {
            total = total.saturating_add(info.len());
        } else if info.is_dir() {
            for entry in
                fs::read_dir(&path).map_err(|error| io_error("read_storage", &path, error))?
            {
                count += 1;
                if count > MAX_SCAN_ENTRIES {
                    return Err(Failure::new(
                        "scan_limit",
                        "Storage usage contains too many entries to count at once.",
                    ));
                }
                paths.push(
                    entry
                        .map_err(|error| io_error("read_storage", &path, error))?
                        .path(),
                );
            }
        }
    }
    Ok(total)
}

struct MarkedStage {
    path: PathBuf,
    files: Vec<PathBuf>,
    bytes: u64,
}

impl MarkedStage {
    fn inspect(path: PathBuf) -> Result<Option<Self>> {
        let marker = path.join(STAGE_MARKER);
        let Ok(marker_info) = checked_file(&marker) else {
            return Ok(None);
        };
        if marker_info.len() != STAGE_MARKER_CONTENT.len() as u64
            || fs::read(&marker).as_deref().ok() != Some(STAGE_MARKER_CONTENT)
        {
            return Ok(None);
        }
        let entries =
            fs::read_dir(&path).map_err(|error| io_error("read_storage", &path, error))?;
        let mut files = Vec::new();
        let mut bytes = marker_info.len();
        for entry in entries {
            let entry = entry.map_err(|error| io_error("read_storage", &path, error))?;
            if entry.file_name() == STAGE_MARKER {
                continue;
            }
            let child = entry.path();
            let recognized = entry
                .file_name()
                .to_str()
                .and_then(|name| name.strip_prefix("attempt-")?.strip_suffix(".m4a"))
                .and_then(|n| n.parse::<u8>().ok())
                .is_some_and(|n| (1..=MAX_HIGH_ATTEMPTS).contains(&n));
            let Ok(info) = checked_file(&child) else {
                return Ok(None);
            };
            if !recognized {
                return Ok(None);
            }
            bytes = bytes.saturating_add(info.len());
            files.push(child);
        }
        Ok(Some(Self { path, files, bytes }))
    }

    fn remove(self) -> Result<u64> {
        for path in self.files {
            fs::remove_file(&path).map_err(|error| io_error("clean_storage", &path, error))?;
        }
        let marker = self.path.join(STAGE_MARKER);
        fs::remove_file(&marker)
            .and_then(|()| fs::remove_dir(&self.path))
            .map_err(|error| io_error("clean_storage", &self.path, error))?;
        Ok(self.bytes)
    }
}

fn marked_stages(temp: &Path) -> Result<Vec<MarkedStage>> {
    let temp = checked_directory(temp)?;
    let mut stages = Vec::new();
    for (index, entry) in fs::read_dir(&temp)
        .map_err(|error| io_error("read_storage", &temp, error))?
        .enumerate()
    {
        if index >= MAX_SCAN_ENTRIES {
            return Err(Failure::new(
                "scan_limit",
                "The staging directory contains too many entries.",
            ));
        }
        let entry = entry.map_err(|error| io_error("read_storage", &temp, error))?;
        if !entry.file_name().to_string_lossy().starts_with("job-") {
            continue;
        }
        let path = entry.path();
        let Ok(dir) = checked_directory(&path) else {
            continue;
        };
        if dir.parent() != Some(&temp) {
            continue;
        }
        if let Some(stage) = MarkedStage::inspect(dir)? {
            stages.push(stage);
        }
    }
    Ok(stages)
}

#[cfg(windows)]
pub(super) fn purge_owned_staging(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() && !is_link(&metadata) => {
            for stage in marked_stages(path)? {
                stage.remove()?;
            }
        }
        Ok(_) => {}
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(io_error("uninstall", path, error)),
    }
    Ok(())
}
