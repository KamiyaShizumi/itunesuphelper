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
    for name in [
        "TAURI_CONFIG",
        "ITUNES_BUILD_VERSION",
        "ITUNES_BUILD_WEEK_UTC",
        "ITUNES_BUILT_AT_UTC",
        "ITUNES_BUILD_COMMIT",
    ] {
        println!("cargo:rerun-if-env-changed={name}");
        if name != "TAURI_CONFIG" {
            if let Ok(value) = std::env::var(name) {
                println!("cargo:rustc-env={name}={value}");
            }
        }
    }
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
            .windows_attributes(tauri_build::WindowsAttributes::new().static_vc_runtime(true))
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("build the Tauri application manifest");
}
