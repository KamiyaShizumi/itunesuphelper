// SPDX-License-Identifier: GPL-3.0-or-later

#[cfg(windows)]
fn main() {
    use itunes_upload_helper_core::maintenance;
    use std::{ffi::OsStr, path::Path};

    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let result = match arguments.as_slice() {
        [command, root, source] if command == "install" => {
            maintenance::install(Path::new(root), Path::new(source)).map(|()| false)
        }
        [command, root, source] if command == "portable" => {
            maintenance::promote_portable(Path::new(root), Path::new(source)).map(|()| false)
        }
        [command, root, clean] if command == "uninstall" => {
            maintenance::uninstall(Path::new(root), clean == OsStr::new("clear"))
        }
        _ => std::process::exit(64),
    };
    match result {
        Ok(remaining) => std::process::exit(if remaining { 10 } else { 0 }),
        Err(error) => {
            eprintln!("{}", error.message);
            std::process::exit(match error.code {
                "instance_busy" => 2,
                "disk_space" => 3,
                "install_location" | "unsafe_directory" | "invalid_path" => 4,
                "older_build" => 5,
                _ => 1,
            });
        }
    }
}

#[cfg(not(windows))]
fn main() {
    std::process::exit(64);
}
