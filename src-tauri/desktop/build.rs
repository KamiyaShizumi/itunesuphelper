// SPDX-License-Identifier: GPL-3.0-or-later

include!("commands.rs");

macro_rules! command_names {
    ($($name:ident),+ $(,)?) => {
        const COMMANDS: &[&str] = &[$(stringify!($name)),+];
    };
}

ipc_commands!(command_names);

fn main() {
    println!("cargo:rerun-if-changed=../../dist");
    for (name, source) in [
        ("ITUNES_TARGET", "TARGET"),
        ("ITUNES_BUILD_TYPE", "PROFILE"),
    ] {
        if let Ok(value) = std::env::var(source) {
            println!("cargo:rustc-env={name}={value}");
        }
    }
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("build the Tauri application manifest");
}
