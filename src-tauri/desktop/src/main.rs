// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{error::Error, path::PathBuf, time::Duration};

use itunes_upload_helper_core::desktop::{BuildInfo, DesktopBackend};
use serde_json::{Value, json};
use tauri::{
    DragDropEvent, Emitter, Manager, State, WebviewEvent, WebviewWindowBuilder, WindowEvent, Wry,
    webview::NewWindowResponse,
};

include!("../commands.rs");

const DEVELOPER_PAGE: &str = "https://github.com/KamiyaShizumi";
const TRANSPORT_SCRIPT: &str = include_str!("../transport.js");

macro_rules! register_desktop_commands {
    ($($name:ident),+ $(,)?) => {
        $(
            #[tauri::command]
            async fn $name(request: Value, state: State<'_, DesktopBackend>) -> Result<Value, Value> {
                let backend = state.inner().clone();
                tauri::async_runtime::spawn_blocking(move || {
                    backend.invoke(stringify!($name), request).map_err(|error| {
                        json!({ "code": error.code, "message": error.message })
                    })
                }).await.map_err(|error| {
                    json!({ "code": "worker_error", "message": error.to_string() })
                })?
            }
        )+

        fn register(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
            builder.invoke_handler(tauri::generate_handler![$($name),+])
        }
    };
}

ipc_commands!(register_desktop_commands);

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let program = executable_directory()?;
    #[cfg(windows)]
    let root = itunes_upload_helper_core::maintenance::application_root(&program)?;
    #[cfg(not(windows))]
    let root = program.clone();
    // User-supplied media tools stay outside the replaceable program directory.
    let packaged_bin = program.join("bin");
    let media_bin = if root != program && !packaged_bin.try_exists()? {
        root.join("bin")
    } else {
        packaged_bin
    };
    register(tauri::Builder::default())
        .setup(move |app| {
            let handle = app.handle().clone();
            let backend = DesktopBackend::open_with_media(
                &root,
                &media_bin,
                BuildInfo {
                    version: option_env!("ITUNES_BUILD_VERSION"),
                    build_week_utc: option_env!("ITUNES_BUILD_WEEK_UTC"),
                    built_at_utc: option_env!("ITUNES_BUILT_AT_UTC"),
                    commit: option_env!("ITUNES_BUILD_COMMIT"),
                    build_type: option_env!("ITUNES_BUILD_TYPE"),
                    target: option_env!("ITUNES_TARGET"),
                    tauri_version: Some(tauri::VERSION),
                },
                move |event| {
                    let _ = handle.emit_to("main", "job-event", event);
                },
            )?;
            #[cfg(windows)]
            unsafe {
                // Windows synchronizes process environment access. WebView2 inherits the app's staging location.
                std::env::set_var("TEMP", backend.temp_directory());
                std::env::set_var("TMP", backend.temp_directory());
            }
            let runtime = backend.runtime_directory().join("webview2");
            app.manage(backend.clone());
            let config = &app.config().app.windows[0];
            WebviewWindowBuilder::from_config(app.handle(), config)?
                .data_directory(runtime)
                .initialization_script(TRANSPORT_SCRIPT)
                .on_navigation(|url| {
                    matches!(
                        (url.scheme(), url.host_str()),
                        ("tauri", Some("localhost")) | ("http" | "https", Some("tauri.localhost"))
                    )
                })
                .on_new_window(|url, _| {
                    if url.as_str() == DEVELOPER_PAGE {
                        open_developer_page();
                    }
                    NewWindowResponse::Deny
                })
                .build()?;
            tauri::async_runtime::spawn_blocking(move || {
                if let Err(error) = backend.check_media() {
                    eprintln!("{error}");
                }
            });
            Ok(())
        })
        .on_webview_event(|webview, event| {
            if let WebviewEvent::DragDrop(drag) = event {
                match drag {
                    DragDropEvent::Enter { paths, .. } => {
                        let _ = webview.emit_to(
                            "main",
                            "input-drag",
                            json!({ "active": !paths.is_empty() }),
                        );
                    }
                    DragDropEvent::Leave => {
                        let _ = webview.emit_to("main", "input-drag", json!({ "active": false }));
                    }
                    DragDropEvent::Drop { paths, .. } => {
                        let _ = webview.emit_to("main", "input-drag", json!({ "active": false }));
                        let paths = paths
                            .iter()
                            .filter_map(|path| path.to_str())
                            .collect::<Vec<_>>();
                        if !paths.is_empty() {
                            let _ =
                                webview.emit_to("main", "input-drop", json!({ "paths": paths }));
                        }
                    }
                    _ => {}
                }
            }
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let backend = window.state::<DesktopBackend>().inner().clone();
                if backend.active() {
                    api.prevent_close();
                    backend.cancel_active();
                    let window = window.clone();
                    std::thread::spawn(move || {
                        while backend.active() {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                        let _ = window.close();
                    });
                }
            }
        })
        .run(tauri::generate_context!())?;
    Ok(())
}

fn executable_directory() -> std::io::Result<PathBuf> {
    let executable = std::env::current_exe()?;
    executable
        .parent()
        .map(std::path::Path::to_owned)
        .ok_or_else(|| {
            std::io::Error::other("The application installation directory is unavailable.")
        })
}

fn open_developer_page() {
    #[cfg(windows)]
    {
        use std::ptr::null;
        use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let uri = DEVELOPER_PAGE.encode_utf16().chain([0]).collect::<Vec<_>>();
        // Only the fixed developer URL, as a terminated UTF-16 buffer, reaches the system shell.
        unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                null(),
                uri.as_ptr(),
                null(),
                null(),
                SW_SHOWNORMAL,
            );
        }
    }
}
