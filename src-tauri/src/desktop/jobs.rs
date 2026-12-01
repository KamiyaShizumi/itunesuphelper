// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, mpsc},
    thread,
    time::Instant,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{
    AudioService, Cancellation,
    model::{
        Confirmation, ExportPlan, ExportReport, ExportState, Failure, Progress, Result, Stage,
        Warning,
    },
    storage::{checked_directory, io_error},
};

use super::{
    DesktopBackend, MAX_BATCH_ITEMS,
    files::{read_json, write_json},
    protocol::*,
    result_json,
};

const JOB_SCHEMA: u16 = 1;
const STATE_FILE_LIMIT: u64 = 8 * 1024 * 1024;
const RESULT_FILE_LIMIT: u64 = 4 * 1024 * 1024;
const RECENT_JOBS: usize = 128;

#[derive(Deserialize, Serialize)]
struct Journal {
    schema: u16,
    request: StartRequest,
    snapshot: JobSnapshot,
    seeds: Vec<ItemAuditSeed>,
}

struct AwaitingDecision {
    confirmation: ScopedConfirmation,
    send: mpsc::SyncSender<Decision>,
}

pub(super) struct Job {
    journal: Journal,
    location: PathBuf,
    cancellation: Cancellation,
    pending: Option<AwaitingDecision>,
    unsaved_results: BTreeMap<usize, Value>,
}

struct Task {
    plan: ExportPlan,
    confirmations: Vec<Confirmation>,
}

impl Job {
    fn new(location: PathBuf, journal: Journal) -> Self {
        Self {
            journal,
            location,
            cancellation: Cancellation::default(),
            pending: None,
            unsaved_results: BTreeMap::new(),
        }
    }

    pub fn snapshot(&self) -> &JobSnapshot {
        &self.journal.snapshot
    }

    pub fn cancel(&mut self) {
        if self.snapshot().state.active() {
            self.cancellation.cancel();
            if let Some(pending) = self.pending.take() {
                let _ = pending.send.send(Decision::Skip);
            }
        }
    }

    fn changed(&mut self) -> JobSnapshot {
        self.journal.snapshot.sequence += 1;
        self.journal.snapshot.clone()
    }

    fn save(&self) -> Result<()> {
        write_json(&self.location.join("state.json"), &self.journal)
    }

    fn save_after_progress(&self) {
        if let Err(error) = self.save() {
            eprintln!("{error}");
        }
    }

    fn result_path(&self, index: usize) -> PathBuf {
        self.location.join(format!("result-{index}.json"))
    }

    pub fn result_details(&self, plan_id: &str) -> Result<Value> {
        let Some((index, item)) = self
            .snapshot()
            .items
            .iter()
            .enumerate()
            .find(|(_, item)| item.plan.plan_id == plan_id && item.state.terminal())
        else {
            return Err(Failure::new(
                "result_unavailable",
                "The result is unavailable.",
            ));
        };
        if let Some(result) = self.unsaved_results.get(&index) {
            return Ok(result.clone());
        }
        if let Some(result) = read_json(&self.result_path(index), RESULT_FILE_LIMIT)? {
            return Ok(result);
        }
        let seed = &self.journal.seeds[index];
        Ok(json!({
            "report": {
                "plan_id": item.plan.plan_id, "revision": item.plan.revision, "state": item.state,
                "input_audio": seed.input_audio, "output_audio": null, "output_path": item.output_path,
                "estimated_bytes": seed.estimated_bytes, "actual_bytes": null,
                "input_samples_per_channel": null, "output_samples_per_channel": null,
                "lossless": "not_applicable", "tags": null, "warnings": [],
                "required_confirmation": null, "accepted_confirmations": [], "attempts": [], "commands": [],
                "error": item.error, "tools_version": seed.tools_version,
            },
            "display_commands": [], "elapsed_ms": null, "simulated": false,
        }))
    }
}

pub(super) fn recover(directory: &Path) -> Result<(BTreeMap<String, Job>, u64)> {
    let mut found = Vec::new();
    let mut last = 0;
    for entry in
        fs::read_dir(directory).map_err(|error| io_error("read_state", directory, error))?
    {
        let entry = entry.map_err(|error| io_error("read_state", directory, error))?;
        let Some(id) = entry.file_name().into_string().ok() else {
            continue;
        };
        let Some(number) = id
            .strip_prefix("job-")
            .filter(|suffix| suffix.len() == 16)
            .and_then(|suffix| u64::from_str_radix(suffix, 16).ok())
        else {
            continue;
        };
        let location = checked_directory(&entry.path())?;
        if location.parent() != Some(directory) {
            continue;
        }
        last = last.max(number);
        found.push((number, id, location));
    }
    found.sort_by_key(|entry| entry.0);
    let mut jobs = BTreeMap::new();
    for (_, id, location) in found.into_iter().rev().take(RECENT_JOBS).rev() {
        let Some(journal): Option<Journal> =
            read_json(&location.join("state.json"), STATE_FILE_LIMIT)?
        else {
            continue;
        };
        if journal.schema != JOB_SCHEMA
            || journal.snapshot.id != id
            || journal.snapshot.items.len() != journal.seeds.len()
        {
            return Err(Failure::new(
                "read_state",
                format!("Invalid task record: {}", location.display()),
            ));
        }
        let mut job = Job::new(location, journal);
        if job.snapshot().state.active() {
            recover_interrupted(&mut job)?;
        }
        jobs.insert(id, job);
    }
    let next = last
        .checked_add(1)
        .ok_or_else(|| Failure::new("read_state", "The job ID limit was reached."))?;
    Ok((jobs, next))
}

#[derive(Deserialize)]
struct SavedReport {
    report: SavedItem,
}

#[cfg(windows)]
pub(super) fn purge_owned_records(directory: &Path) -> Result<()> {
    use std::io::ErrorKind;

    let entries = match fs::read_dir(directory) {
        Ok(entries) => {
            checked_directory(directory)?;
            entries
        }
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(io_error("uninstall", directory, error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| io_error("uninstall", directory, error))?;
        let path = entry.path();
        let name = entry.file_name();
        let is_job = name
            .to_str()
            .and_then(|name| name.strip_prefix("job-"))
            .is_some_and(|suffix| {
                suffix.len() == 16 && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
            });
        if !is_job || checked_directory(&path).is_err() {
            continue;
        }
        let state = path.join("state.json");
        let Ok(Some(journal)) = read_json::<Journal>(&state, STATE_FILE_LIMIT) else {
            continue;
        };
        if journal.schema != JOB_SCHEMA
            || name != std::ffi::OsStr::new(&journal.snapshot.id)
            || journal.snapshot.items.len() != journal.seeds.len()
        {
            continue;
        }
        for (index, item) in journal.snapshot.items.iter().enumerate() {
            let report = path.join(format!("result-{index}.json"));
            if read_json::<SavedReport>(&report, RESULT_FILE_LIMIT).is_ok_and(|saved| {
                saved.is_some_and(|saved| {
                    saved.report.plan_id == item.plan.plan_id
                        && saved.report.revision == item.plan.revision
                })
            }) {
                fs::remove_file(&report).map_err(|error| io_error("uninstall", &report, error))?;
            }
        }
        fs::remove_file(&state).map_err(|error| io_error("uninstall", &state, error))?;
        match fs::remove_dir(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == ErrorKind::DirectoryNotEmpty => {}
            Err(error) => return Err(io_error("uninstall", &path, error)),
        }
    }
    Ok(())
}

#[derive(Deserialize)]
struct SavedItem {
    plan_id: String,
    revision: u32,
    state: ItemState,
    output_path: Option<PathBuf>,
    error: Option<Diagnostic>,
    attempts: Vec<SavedAttempt>,
}

#[derive(Deserialize)]
struct SavedAttempt {
    number: u8,
}

fn recover_interrupted(job: &mut Job) -> Result<()> {
    for index in 0..job.snapshot().items.len() {
        let saved: Option<SavedReport> = read_json(&job.result_path(index), RESULT_FILE_LIMIT)?;
        let item = &mut job.journal.snapshot.items[index];
        if let Some(saved) = saved.filter(|entry| {
            entry.report.plan_id == item.plan.plan_id
                && entry.report.revision == item.plan.revision
                && entry.report.state.terminal()
        }) {
            item.state = saved.report.state;
            item.output_path = saved.report.output_path;
            item.error = saved.report.error;
            item.attempt = saved
                .report
                .attempts
                .last()
                .map_or(0, |attempt| attempt.number);
        } else if !item.state.terminal() {
            item.state = ItemState::Failed;
            item.error = Some(Diagnostic {
                code: "job_interrupted".into(),
                message:
                    "The previous run ended before this item finished. Plan a new export to retry."
                        .into(),
            });
        }
        item.confirmation = None;
    }
    job.journal.snapshot.state = JobState::Finished;
    job.changed();
    job.save()
}

impl DesktopBackend {
    pub(super) fn start_export(&self, request: StartRequest) -> Result<JobSnapshot> {
        if request.request_id.is_empty()
            || request.request_id.len() > 128
            || !(1..=MAX_BATCH_ITEMS).contains(&request.plans.len())
            || request.confirmations.len() > MAX_BATCH_ITEMS * 2
        {
            return Err(Failure::new(
                "invalid_plan",
                "Supply a request ID and a valid batch of plans.",
            ));
        }
        let mut state = self.state()?;
        if let Some(existing) = state
            .jobs
            .values()
            .find(|job| job.journal.request.request_id == request.request_id)
        {
            if existing.journal.request != request {
                return Err(Failure::new(
                    "request_conflict",
                    "This request ID belongs to another export.",
                ));
            }
            return Ok(existing.snapshot().clone());
        }
        if state.active_job.is_some() {
            return Err(Failure::new(
                "job_active",
                "Finish the current export before starting another.",
            ));
        }
        let media = self.media()?.clone();
        let mut selected = HashSet::new();
        let mut prepared = Vec::new();
        for reference in &request.plans {
            let Some(plan) = state
                .plans
                .get(&reference.plan_id)
                .filter(|plan| plan.plan.revision == reference.revision)
            else {
                return Err(Failure::new(
                    "stale_plan",
                    "Plan the export again before starting.",
                ));
            };
            if !selected.insert(&reference.plan_id) {
                return Err(Failure::new(
                    "duplicate_selection",
                    "Select each export plan only once.",
                ));
            }
            prepared.push(plan);
        }
        let directory = self
            .0
            .directories
            .output_directory(&prepared[0].plan.output_directory)?;
        if prepared
            .iter()
            .any(|entry| entry.plan.output_directory != directory)
        {
            return Err(Failure::new(
                "invalid_plan",
                "Every plan in a batch must use the same output folder.",
            ));
        }
        let expected = prepared
            .iter()
            .flat_map(|entry| &entry.confirmations)
            .collect::<Vec<_>>();
        let mut approvals = HashSet::new();
        for decision in &request.confirmations {
            if decision.decision != Decision::Allow
                || !approvals.insert(decision.confirmation_id.as_str())
                || !expected.iter().any(|warning| decision.matches(warning))
            {
                return Err(Failure::new(
                    "stale_confirmation",
                    "The confirmation does not match the current plan and warning.",
                ));
            }
        }
        if expected
            .iter()
            .any(|warning| !approvals.contains(warning.confirmation_id.as_str()))
        {
            return Err(Failure::new(
                "confirmation_required",
                "Confirm each warning for the selected files.",
            ));
        }
        let mut tasks = Vec::new();
        let mut seeds = Vec::new();
        let mut items = Vec::new();
        for entry in prepared {
            let plan = &entry.plan;
            seeds.push(ItemAuditSeed {
                input_audio: plan.source.audio.clone(),
                estimated_bytes: plan.estimated_bytes,
                tools_version: media.tools_version().into(),
            });
            items.push(JobItem {
                plan: PlanRef::from(plan),
                source_id: plan.source.id.clone(),
                state: ItemState::Queued,
                attempt: 0,
                confirmation: None,
                output_path: None,
                error: None,
            });
            tasks.push(Task {
                plan: plan.clone(),
                confirmations: entry
                    .confirmations
                    .iter()
                    .map(|warning| Confirmation {
                        plan_id: warning.plan.plan_id.clone(),
                        revision: warning.plan.revision,
                        kind: warning.warning.kind,
                    })
                    .collect(),
            });
        }
        let id = format!("job-{:016x}", state.next_job_number);
        state.next_job_number = state
            .next_job_number
            .checked_add(1)
            .ok_or_else(|| Failure::new("write_state", "The job ID limit was reached."))?;
        let location = self.0.directories.jobs.join(&id);
        fs::create_dir(&location).map_err(|error| io_error("write_state", &location, error))?;
        let location = checked_directory(&location)?;
        let snapshot = JobSnapshot {
            id: id.clone(),
            sequence: 1,
            state: JobState::Queued,
            output_directory: directory,
            items,
        };
        let job = Job::new(
            location,
            Journal {
                schema: JOB_SCHEMA,
                request,
                snapshot: snapshot.clone(),
                seeds,
            },
        );
        job.save()?;
        let cancel = job.cancellation.clone();
        for reference in &job.journal.request.plans {
            state.plans.remove(&reference.plan_id);
        }
        state.jobs.insert(id.clone(), job);
        state.active_job = Some(id.clone());
        while state.jobs.len() > RECENT_JOBS {
            state.jobs.pop_first();
        }
        drop(state);
        self.publish(snapshot.clone());

        let backend = self.clone();
        let worker_id = id.clone();
        if let Err(error) = thread::Builder::new()
            .name("audio-export".into())
            .spawn(move || {
                backend.run_job(&worker_id, tasks, media, cancel);
            })
        {
            let error = Failure::new("job_start_failed", error.to_string());
            self.finish_job(&id, false, Some(&error));
            return Err(error);
        }
        Ok(snapshot)
    }

    pub(super) fn resolve_confirmation(&self, request: ResolveRequest) -> Result<JobSnapshot> {
        let mut state = self.state()?;
        let job = state.get_job_mut(&request.job_id)?;
        let valid = job
            .pending
            .as_ref()
            .is_some_and(|pending| request.confirmation.matches(&pending.confirmation));
        if !valid {
            return Err(Failure::new(
                "stale_confirmation",
                "The job has no matching final confirmation.",
            ));
        }
        let pending = job.pending.take().expect("validated pending decision");
        for item in &mut job.journal.snapshot.items {
            if item.plan == pending.confirmation.plan {
                item.confirmation = None;
                item.state = ItemState::Verifying;
                break;
            }
        }
        job.journal.snapshot.state = JobState::Running;
        let snapshot = job.changed();
        pending
            .send
            .send(request.confirmation.decision)
            .map_err(|_| {
                Failure::new(
                    "job_interrupted",
                    "The export ended before receiving this decision.",
                )
            })?;
        drop(state);
        self.publish(snapshot.clone());
        Ok(snapshot)
    }

    fn run_job(&self, id: &str, tasks: Vec<Task>, media: Arc<AudioService>, cancel: Cancellation) {
        self.change_job(id, |job| job.journal.snapshot.state = JobState::Running);
        for (index, task) in tasks.into_iter().enumerate() {
            if cancel.check().is_err() {
                break;
            }
            let started = Instant::now();
            let mut report = media.export_with_confirmation(
                &task.plan,
                &task.confirmations,
                &cancel,
                |progress| self.change_job(id, |job| update_stage(job, index, progress)),
                |warning, bytes| {
                    self.wait_for_confirmation(id, index, &task.plan, warning, bytes, &cancel)
                        .map(Some)
                },
            );
            if report.state == ExportState::NeedsConfirmation {
                report.state = ExportState::Failed;
                report.error = Some(Failure::new(
                    "confirmation_required",
                    "The required confirmation was unavailable.",
                ));
            }
            self.save_result(id, index, report, started);
        }
        self.finish_job(id, cancel.check().is_err(), None);
    }

    fn change_job(&self, id: &str, change: impl FnOnce(&mut Job)) {
        let snapshot = (|| {
            let mut state = self.state()?;
            let job = state.get_job_mut(id)?;
            change(job);
            Ok::<_, Failure>(job.changed())
        })();
        match snapshot {
            Ok(snapshot) => self.publish(snapshot),
            Err(error) => eprintln!("{}", error),
        }
    }

    fn wait_for_confirmation(
        &self,
        id: &str,
        index: usize,
        plan: &ExportPlan,
        warning: &Warning,
        bytes: u64,
        cancel: &Cancellation,
    ) -> Result<bool> {
        let confirmation =
            ScopedConfirmation::new(plan, warning, ConfirmationPhase::Final, Some(bytes));
        let (send, receive) = mpsc::sync_channel(1);
        let snapshot = {
            let mut state = self.state()?;
            cancel.check()?;
            let job = state.get_job_mut(id)?;
            job.pending = Some(AwaitingDecision {
                confirmation: confirmation.clone(),
                send,
            });
            job.journal.snapshot.state = JobState::AwaitingConfirmation;
            let item = &mut job.journal.snapshot.items[index];
            item.state = ItemState::AwaitingFinalConfirmation;
            item.confirmation = Some(confirmation);
            job.changed()
        };
        self.publish(snapshot);
        let decision = receive
            .recv()
            .map_err(|_| Failure::new("job_interrupted", "The confirmation channel closed."))?;
        cancel.check()?;
        Ok(decision == Decision::Allow)
    }

    fn save_result(&self, id: &str, index: usize, report: ExportReport, started: Instant) {
        self.change_job(id, |job| {
            let display_commands = report
                .commands
                .iter()
                .map(|command| {
                    std::iter::once(command.executable.to_string_lossy().as_ref().to_owned())
                        .chain(command.argv.iter().cloned())
                        .map(|value| command_arg(&value))
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .map(|command| {
                    if cfg!(windows) {
                        format!("& {command}")
                    } else {
                        command
                    }
                })
                .collect();
            let mut details = ResultDetails {
                report,
                elapsed_ms: u64::try_from(started.elapsed().as_millis()).ok(),
                display_commands,
                simulated: false,
            };
            if let Err(error) = write_json(&job.result_path(index), &details) {
                if details.report.state == ExportState::Completed {
                    details.report.state = ExportState::CompletedWithWarnings;
                }
                details
                    .report
                    .warnings
                    .push(format!("The audit record could not be saved: {error}"));
                match result_json(&details) {
                    Ok(value) => {
                        job.unsaved_results.insert(index, value);
                    }
                    Err(error) => eprintln!("{error}"),
                }
            }
            let item = &mut job.journal.snapshot.items[index];
            item.state = match details.report.state {
                ExportState::Completed => ItemState::Completed,
                ExportState::CompletedWithWarnings => ItemState::CompletedWithWarnings,
                ExportState::Cancelled => ItemState::Cancelled,
                ExportState::Failed | ExportState::NeedsConfirmation => ItemState::Failed,
            };
            item.attempt = details
                .report
                .attempts
                .last()
                .map_or(0, |attempt| attempt.number);
            item.error = details.report.error.as_ref().map(Diagnostic::from);
            item.output_path = details.report.output_path;
            item.confirmation = None;
        });
    }

    fn finish_job(&self, id: &str, cancelled: bool, error: Option<&Failure>) {
        let snapshot = (|| {
            let mut state = self.state()?;
            let job = state.get_job_mut(id)?;
            for item in &mut job.journal.snapshot.items {
                if !item.state.terminal() {
                    item.state = if cancelled {
                        ItemState::Cancelled
                    } else {
                        ItemState::Failed
                    };
                    item.error = error.map(Diagnostic::from);
                    item.confirmation = None;
                }
            }
            job.pending = None;
            job.journal.snapshot.state = if cancelled {
                JobState::Cancelled
            } else {
                JobState::Finished
            };
            let snapshot = job.changed();
            job.save_after_progress();
            state.active_job = None;
            Ok::<_, Failure>(snapshot)
        })();
        match snapshot {
            Ok(snapshot) => self.publish(snapshot),
            Err(error) => eprintln!("{error}"),
        }
    }
}

fn update_stage(job: &mut Job, index: usize, progress: Progress) {
    let item = &mut job.journal.snapshot.items[index];
    item.state = match progress.stage {
        Stage::Encoding => ItemState::Encoding,
        Stage::WritingTags => ItemState::WritingTags,
        Stage::Verifying => ItemState::Verifying,
        Stage::Committing => ItemState::Committing,
    };
    item.attempt = progress.attempt;
}

fn command_arg(value: &str) -> String {
    let escaped = if cfg!(windows) {
        value.replace('\'', "''")
    } else {
        value.replace('\'', "'\\''")
    };
    format!("'{escaped}'")
}
