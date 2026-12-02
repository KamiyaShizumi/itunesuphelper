// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    time::Duration,
};

use serde_json::{Value, json};

use crate::{
    model::{IPC_VERSION, Result},
    service::{STAGE_MARKER, STAGE_MARKER_CONTENT},
    storage::file_digest,
};

use super::{BuildInfo, DesktopBackend};

fn call(app: &DesktopBackend, name: &str, payload: Value) -> Value {
    invoke(app, name, payload).unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn invoke(app: &DesktopBackend, name: &str, payload: Value) -> Result<Value> {
    app.invoke(
        name,
        json!({ "ipc_version": IPC_VERSION, "payload": payload }),
    )
}

#[test]
fn settings_persist_and_only_marked_audio_staging_is_cleanable() {
    let root = tempfile::tempdir().unwrap();
    let output = root.path().join("user-exports");
    fs::create_dir(&output).unwrap();
    let app = DesktopBackend::open(root.path(), BuildInfo::default(), |_| {}).unwrap();
    assert_eq!(call(&app, "get_backend_info", json!({}))["mode"], "desktop");
    assert_eq!(
        app.invoke("get_settings", json!({ "ipc_version": 2, "payload": {} }))
            .unwrap_err()
            .code,
        "ipc_version_mismatch"
    );
    assert_eq!(
        invoke(&app, "get_settings", json!({ "unknown": true }))
            .unwrap_err()
            .code,
        "invalid_request"
    );
    assert_eq!(call(&app, "get_settings", json!({}))["revision"], 1);
    let settings = call(
        &app,
        "update_settings",
        json!({
            "expected_revision": 1, "changes": { "language": "en", "output_directory": output },
        }),
    );
    assert_eq!(settings["output_directory"], json!(output));
    assert_eq!(
        invoke(
            &app,
            "update_settings",
            json!({
                "expected_revision": 1, "changes": { "automatic_preset": false },
            })
        )
        .unwrap_err()
        .code,
        "stale_settings"
    );
    let listing = call(
        &app,
        "browse_directory",
        json!({ "path": root.path(), "purpose": "output" }),
    );
    assert!(
        listing["entries"]
            .as_array()
            .unwrap()
            .iter()
            .any(|entry| entry["path"] == json!(output))
    );
    assert_eq!(
        call(
            &app,
            "browse_directory",
            json!({ "path": output, "purpose": "output" })
        )["writable"],
        true
    );

    let orphan = app.temp_directory().join("job-owned");
    let protected = app.temp_directory().join("job-unrecognized");
    fs::create_dir(&orphan).unwrap();
    fs::create_dir(&protected).unwrap();
    fs::write(orphan.join(STAGE_MARKER), STAGE_MARKER_CONTENT).unwrap();
    fs::write(orphan.join("attempt-1.m4a"), b"staged data").unwrap();
    fs::write(protected.join("attempt-1.m4a"), b"unowned data").unwrap();
    let retained = output.join("user-track.m4a");
    fs::write(&retained, b"user file").unwrap();
    let cleaned = call(
        &app,
        "clean_storage",
        json!({ "categories": ["orphaned_temp", "runtime_cache"] }),
    );
    assert_eq!(
        cleaned["removed_bytes"],
        STAGE_MARKER_CONTENT.len() + b"staged data".len()
    );
    assert!(!orphan.exists());
    assert_eq!(
        fs::read(protected.join("attempt-1.m4a")).unwrap(),
        b"unowned data"
    );
    assert_eq!(fs::read(retained).unwrap(), b"user file");

    drop(app);
    let app = DesktopBackend::open(root.path(), BuildInfo::default(), |_| {}).unwrap();
    assert_eq!(call(&app, "get_settings", json!({})), settings);
    let cleared = call(
        &app,
        "update_settings",
        json!({
            "expected_revision": 2, "changes": { "output_directory": null },
        }),
    );
    assert_eq!(cleared["output_directory"], Value::Null);
    assert_eq!(cleared["language"], "en");
}

#[test]
#[ignore = "requires ITUNES_TEST_MEDIA_BIN with the locked Windows FFmpeg build"]
fn desktop_exports_verified_audio_and_resumes_the_same_staged_file_after_final_approval() {
    let root = tempfile::tempdir().unwrap();
    let bin = root.path().join("bin");
    let output = root.path().join("out");
    fs::create_dir(&bin).unwrap();
    fs::create_dir(&output).unwrap();
    let tools =
        PathBuf::from(std::env::var_os("ITUNES_TEST_MEDIA_BIN").expect("pinned tools directory"));
    for name in ["ffmpeg.exe", "ffprobe.exe"] {
        fs::hard_link(tools.join(name), bin.join(name)).unwrap();
    }
    let source = root.path().join("交接 sample.wav");
    write_wav(&source);
    let source_hash = file_digest(&source, || Ok(())).unwrap();
    let (send, receive) = mpsc::channel();
    let mut app = DesktopBackend::open(root.path(), BuildInfo::default(), move |event| {
        send.send(event).unwrap()
    })
    .unwrap();
    app.check_media().unwrap();
    let shared = Arc::get_mut(&mut app.0).unwrap();
    let media = Arc::get_mut(shared.media.get_mut().unwrap().as_mut().unwrap()).unwrap();
    media.output_test_limit = Some(1);

    let discovery = call(&app, "discover_inputs", json!({ "paths": [source] }));
    let source_id = &discovery["inputs"][0]["source"]["id"];
    assert_eq!(discovery["inputs"][0]["recommended_preset"], "lossless");
    let selection = json!({ "selections": [{ "source_id": source_id, "preset": null }], "output_directory": output });
    let before = call(&app, "plan_export", selection.clone())["plans"][0]["plan"].clone();
    let plan = call(&app, "plan_export", selection)["plans"][0]["plan"].clone();
    assert_eq!(before["id"], plan["id"]);
    assert_ne!(before["revision"], plan["revision"]);
    let start = |plan: &Value| {
        json!({ "request_id": "desktop-export-1",
            "plans": [{ "plan_id": plan["id"], "revision": plan["revision"] }], "confirmations": [],
        })
    };
    assert_eq!(
        invoke(&app, "start_export", start(&before))
            .unwrap_err()
            .code,
        "stale_plan"
    );
    let queued = call(&app, "start_export", start(&plan));
    let job_id = &queued["id"];
    assert_eq!(call(&app, "start_export", start(&plan))["id"], *job_id);

    let pending = wait_state(&receive, "awaiting_confirmation");
    let confirmation = &pending["items"][0]["confirmation"];
    assert_eq!(confirmation["phase"], "final");
    let stage = fs::read_dir(app.temp_directory())
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("attempt-1.m4a");
    let staged_hash = file_digest(&stage, || Ok(())).unwrap();
    assert_eq!(
        confirmation["actual_bytes"],
        fs::metadata(&stage).unwrap().len()
    );
    let usage = call(&app, "get_storage_usage", json!({}));
    let staging = usage["categories"]
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["category"] == "orphaned_temp")
        .unwrap();
    assert_eq!(staging["cleanable_bytes"], 0);

    let allow = |revision: &Value| {
        json!({ "job_id": job_id, "confirmation": {
            "plan_id": confirmation["plan_id"], "revision": revision,
            "confirmation_id": confirmation["confirmation_id"], "decision": "allow",
        }})
    };
    assert_eq!(
        invoke(&app, "resolve_confirmation", allow(&before["revision"]))
            .unwrap_err()
            .code,
        "stale_confirmation"
    );
    call(&app, "resolve_confirmation", allow(&plan["revision"]));
    let finished = wait_state(&receive, "finished");
    let result = &finished["items"][0];
    assert_eq!(result["state"], "completed_with_warnings");
    let saved = PathBuf::from(result["output_path"].as_str().unwrap());
    assert_eq!(file_digest(&saved, || Ok(())).unwrap(), staged_hash);
    assert_eq!(file_digest(&source, || Ok(())).unwrap(), source_hash);
    let request = json!({ "job_id": job_id, "plan_id": plan["id"] });
    let details = call(&app, "get_result_details", request.clone());
    assert_eq!(details["simulated"], false);
    assert_eq!(details["report"]["lossless"], "verified");
    assert_eq!(details["report"]["commands"].as_array().unwrap().len(), 5);
    assert_eq!(
        details["report"]["accepted_confirmations"],
        json!(["size_limit"])
    );
    assert!(
        details["display_commands"][0]
            .as_str()
            .unwrap()
            .starts_with("& '")
    );
    assert!(!stage.exists(), "owned staging is closed before completion");

    drop(app);
    let app = DesktopBackend::open(root.path(), BuildInfo::default(), |_| {}).unwrap();
    assert_eq!(call(&app, "get_job", json!({ "job_id": job_id })), finished);
    assert_eq!(call(&app, "get_result_details", request), details);
}

fn wait_state(events: &mpsc::Receiver<Value>, state: &str) -> Value {
    loop {
        let event = events
            .recv_timeout(Duration::from_secs(20))
            .expect("timely desktop event");
        assert_eq!(event["ipc_version"], IPC_VERSION);
        if event["snapshot"]["state"] == state {
            return event["snapshot"].clone();
        }
    }
}

fn write_wav(path: &Path) {
    let data = (0..4_410)
        .flat_map(|sample: i32| {
            let value = ((sample * 173) % 20_000) as i16;
            [value.to_le_bytes(), (-value).to_le_bytes()].concat()
        })
        .collect::<Vec<_>>();
    let length = u32::try_from(data.len()).unwrap();
    let mut wave = b"RIFF".to_vec();
    wave.extend((36 + length).to_le_bytes());
    wave.extend(b"WAVEfmt ");
    wave.extend(16u32.to_le_bytes());
    wave.extend(1u16.to_le_bytes());
    wave.extend(2u16.to_le_bytes());
    wave.extend(44_100u32.to_le_bytes());
    wave.extend(176_400u32.to_le_bytes());
    wave.extend(4u16.to_le_bytes());
    wave.extend(16u16.to_le_bytes());
    wave.extend(b"data");
    wave.extend(length.to_le_bytes());
    wave.extend(data);
    fs::write(path, wave).unwrap();
}
