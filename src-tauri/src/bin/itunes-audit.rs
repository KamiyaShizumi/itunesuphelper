// SPDX-License-Identifier: GPL-3.0-or-later

use std::{env, path::PathBuf, process::ExitCode};

use itunes_upload_helper_core::{
    AudioService, Cancellation,
    model::{Confirmation, ConfirmationKind, ExportState, IPC_VERSION, Preset},
};
use serde_json::{Value, json};

const USAGE: &str = "itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN probe PATH... | plan OUTPUT PRESET PATH... | export OUTPUT PRESET [--approve=PLAN_ID:size_limit|alac_precision] PATH...";

fn main() -> ExitCode {
    match run() {
        Ok((code, result)) => {
            println!(
                "{}",
                serde_json::to_string_pretty(&result).expect("serializable audit result")
            );
            ExitCode::from(code)
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(u8, Value), Box<dyn std::error::Error>> {
    let mut args = env::args_os().skip(1);
    let app_root = PathBuf::from(args.next().ok_or(USAGE)?);
    let media_bin = PathBuf::from(args.next().ok_or(USAGE)?);
    let pin = PathBuf::from(args.next().ok_or(USAGE)?);
    let operation = args
        .next()
        .and_then(|value| value.into_string().ok())
        .ok_or(USAGE)?;
    let (output, manual) = match operation.as_str() {
        "probe" => (None, None),
        "plan" | "export" => {
            let output = PathBuf::from(args.next().ok_or(USAGE)?);
            let manual = match args
                .next()
                .and_then(|value| value.into_string().ok())
                .as_deref()
            {
                Some("auto") => None,
                Some("lossless") => Some(Preset::Lossless),
                Some("aac_low") => Some(Preset::AacLow),
                Some("aac_high") => Some(Preset::AacHigh),
                _ => return Err("Preset must be auto, lossless, aac_low or aac_high.".into()),
            };
            (Some(output), manual)
        }
        _ => return Err(USAGE.into()),
    };
    let mut paths = Vec::new();
    let mut approvals = Vec::new();
    let mut automatic = true;
    for arg in args {
        match arg.to_str() {
            Some("--no-auto") if operation != "probe" => automatic = false,
            Some(value) if operation == "export" && value.starts_with("--approve=") => {
                let (plan_id, kind) = value["--approve=".len()..].split_once(':').ok_or(USAGE)?;
                let kind = match kind {
                    "size_limit" => ConfirmationKind::SizeLimit,
                    "alac_precision" => ConfirmationKind::AlacPrecision,
                    _ => return Err("Unknown approval kind.".into()),
                };
                approvals.push(Confirmation {
                    plan_id: plan_id.into(),
                    revision: 1,
                    kind,
                });
            }
            _ => paths.push(PathBuf::from(arg)),
        }
    }

    let service = AudioService::new(&app_root, &media_bin, &pin)?;
    let cancel = Cancellation::default();
    let mut code = 0;
    let discovery = service.discover_inputs(&paths, &cancel)?;
    if discovery.inputs.is_empty() || !discovery.issues.is_empty() {
        code = 2;
    }
    let Some(output) = output else {
        return Ok((
            code,
            json!({ "ipc_version": IPC_VERSION, "discovery": discovery }),
        ));
    };
    let mut entries = Vec::new();
    for source in &discovery.inputs {
        let plan = match service.plan_export(source, &output, automatic, manual, &cancel) {
            Ok(plan) => plan,
            Err(error) => {
                code = 2;
                entries.push(json!({ "source_id": source.id, "error": error }));
                continue;
            }
        };
        if operation == "plan" {
            entries.push(serde_json::to_value(plan)?);
            continue;
        }
        let matching = approvals
            .iter()
            .filter(|item| item.plan_id == plan.id())
            .cloned()
            .collect::<Vec<_>>();
        let report = service.start_export(&plan, &matching, &cancel, |event| {
            eprintln!("{}", json!({ "plan_id": plan.id(), "progress": event }));
        });
        match report.state {
            ExportState::Failed | ExportState::Cancelled => code = 2,
            ExportState::NeedsConfirmation if code == 0 => code = 3,
            _ => {}
        }
        entries.push(serde_json::to_value(report)?);
    }
    Ok((
        code,
        json!({ "ipc_version": IPC_VERSION, "discovery": discovery, "entries": entries }),
    ))
}
