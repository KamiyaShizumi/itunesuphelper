// SPDX-License-Identifier: GPL-3.0-or-later

mod files;
mod jobs;
mod protocol;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, OnceLock},
};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

use crate::{
    AudioService, Cancellation,
    model::{ConfirmationKind, DiscoveryIssue, Failure, IPC_VERSION, Result, Source, Strategy},
    storage::checked_directory,
};

use self::{
    files::{Directories, local_path, read_json, write_json},
    jobs::Job,
    protocol::*,
};

const MEDIA_PIN: &[u8] = include_bytes!("../../../tooling/media-tools.windows-x64.json");
const MAX_SELECTED_PATHS: usize = 128;
pub(super) const MAX_BATCH_ITEMS: usize = 512;
const MAX_SOURCE_CATALOG: usize = 25_000;
const SETTINGS_LIMIT: u64 = 32 * 1024;

#[cfg(windows)]
pub(crate) fn purge_owned_records(root: &Path) -> Result<()> {
    use std::fs;

    let data = root.join("data");
    checked_directory(&data)?;
    let settings = data.join("settings.json");
    if matches!(
        read_json::<Settings>(&settings, SETTINGS_LIMIT),
        Ok(Some(_))
    ) {
        fs::remove_file(&settings)
            .map_err(|error| crate::storage::io_error("uninstall", &settings, error))?;
    }
    jobs::purge_owned_records(&data.join("jobs"))
}

#[cfg(windows)]
pub(crate) fn purge_owned_staging(root: &Path) -> Result<()> {
    files::purge_owned_staging(&root.join("temp"))
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BuildInfo {
    pub version: Option<&'static str>,
    pub build_week_utc: Option<&'static str>,
    pub built_at_utc: Option<&'static str>,
    pub commit: Option<&'static str>,
    pub build_type: Option<&'static str>,
    pub target: Option<&'static str>,
    pub tauri_version: Option<&'static str>,
}

#[derive(Clone)]
pub struct DesktopBackend(Arc<Shared>);

struct Shared {
    directories: Directories,
    media_bin: PathBuf,
    media: OnceLock<Result<Arc<AudioService>>>,
    build: BuildInfo,
    state: Mutex<State>,
    emit: Box<dyn Fn(Value) + Send + Sync>,
}

struct State {
    settings: Settings,
    sources: HashMap<String, Source>,
    plans: HashMap<String, PreparedPlan>,
    next_plan_revision: u32,
    jobs: BTreeMap<String, Job>,
    next_job_number: u64,
    active_job: Option<String>,
}

impl DesktopBackend {
    /// The caller supplies the app's own installation or unpack directory, never a UI path.
    pub fn open(
        root: &Path,
        build: BuildInfo,
        emit: impl Fn(Value) + Send + Sync + 'static,
    ) -> Result<Self> {
        Self::open_with_media(root, &root.join("bin"), build, emit)
    }

    pub fn open_with_media(
        root: &Path,
        media_bin: &Path,
        build: BuildInfo,
        emit: impl Fn(Value) + Send + Sync + 'static,
    ) -> Result<Self> {
        let directories = Directories::create(root)?;
        let settings =
            read_json(&directories.data.join("settings.json"), SETTINGS_LIMIT)?.unwrap_or_default();
        let (jobs, next_job_number) = jobs::recover(&directories.jobs)?;
        Ok(Self(Arc::new(Shared {
            directories,
            media_bin: media_bin.to_owned(),
            media: OnceLock::new(),
            build,
            state: Mutex::new(State {
                settings,
                jobs,
                next_job_number,
                sources: HashMap::new(),
                plans: HashMap::new(),
                next_plan_revision: 1,
                active_job: None,
            }),
            emit: Box::new(emit),
        })))
    }

    pub fn runtime_directory(&self) -> &Path {
        &self.0.directories.runtime
    }

    pub fn temp_directory(&self) -> &Path {
        &self.0.directories.temp
    }

    pub fn check_media(&self) -> Result<()> {
        self.media().map(|_| ())
    }

    pub fn active(&self) -> bool {
        self.state().is_ok_and(|state| state.active_job.is_some())
    }

    pub fn cancel_active(&self) {
        if let Ok(mut state) = self.state() {
            let active = state.active_job.clone();
            if let Some(job) = active.as_deref().and_then(|id| state.jobs.get_mut(id)) {
                job.cancel();
            }
        }
    }

    pub fn invoke(&self, command: &str, request: Value) -> Result<Value> {
        let request: Envelope = parse(request)?;
        if request.ipc_version != IPC_VERSION {
            return Err(Failure::new(
                "ipc_version_mismatch",
                format!("IPC version {IPC_VERSION} is required."),
            ));
        }
        let payload = request.payload;
        match command {
            "get_backend_info" => {
                empty(payload)?;
                Ok(json!({ "ipc_version": IPC_VERSION, "mode": "desktop" }))
            }
            "get_settings" => {
                empty(payload)?;
                self.get_settings()
            }
            "update_settings" => self.update_settings(parse(payload)?),
            "discover_inputs" => self.discover_inputs(parse(payload)?),
            "plan_export" => self.plan_export(parse(payload)?),
            "start_export" => result_json(self.start_export(parse(payload)?)?),
            "list_jobs" => {
                empty(payload)?;
                let state = self.state()?;
                result_json(state.jobs.values().map(Job::snapshot).collect::<Vec<_>>())
            }
            "get_job" => {
                let input: JobRequest = parse(payload)?;
                result_json(self.state()?.get_job(&input.job_id)?.snapshot())
            }
            "cancel_job" => {
                let input: JobRequest = parse(payload)?;
                let mut state = self.state()?;
                let job = state.get_job_mut(&input.job_id)?;
                job.cancel();
                result_json(job.snapshot())
            }
            "resolve_confirmation" => result_json(self.resolve_confirmation(parse(payload)?)?),
            "get_result_details" => {
                let input: ResultRequest = parse(payload)?;
                self.state()?
                    .get_job(&input.job_id)?
                    .result_details(&input.plan_id)
            }
            "browse_directory" => self.0.directories.browse(parse(payload)?),
            "open_output_directory" => {
                let input: JobRequest = parse(payload)?;
                let dir = self
                    .state()?
                    .get_job(&input.job_id)?
                    .snapshot()
                    .output_directory
                    .clone();
                files::open_directory(&dir)?;
                result_json(json!({ "path": dir }))
            }
            "get_storage_usage" => {
                empty(payload)?;
                let state = self.state()?;
                self.0.directories.storage_usage(state.active_job.is_some())
            }
            "clean_storage" => {
                let input: CleanRequest = parse(payload)?;
                let state = self.state()?;
                self.0
                    .directories
                    .clean_storage(&input.categories, state.active_job.is_some())
            }
            "get_about" => {
                empty(payload)?;
                Ok(self.about())
            }
            _ => Err(Failure::new(
                "unknown_command",
                "This command is unavailable in IPC v1.",
            )),
        }
    }

    fn state(&self) -> Result<MutexGuard<'_, State>> {
        self.0.state.lock().map_err(|_| {
            Failure::new(
                "state_unavailable",
                "The desktop service state is unavailable.",
            )
        })
    }

    fn media(&self) -> Result<&Arc<AudioService>> {
        self.0
            .media
            .get_or_init(|| {
                AudioService::from_bundled_pin(
                    &self.0.directories.root,
                    &self.0.media_bin,
                    MEDIA_PIN,
                )
                .map(Arc::new)
                .map_err(|error| Failure::new("media_pin", error.message))
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    fn get_settings(&self) -> Result<Value> {
        let mut settings = self.state()?.settings.clone();
        if settings
            .output_directory
            .as_deref()
            .is_some_and(|dir| self.0.directories.output_directory(dir).is_err())
        {
            settings.output_directory = None;
        }
        result_json(settings)
    }

    fn update_settings(&self, request: UpdateSettings) -> Result<Value> {
        let mut state = self.state()?;
        if request.expected_revision != state.settings.revision {
            return Err(Failure::new(
                "stale_settings",
                "Read current settings before saving.",
            ));
        }
        let mut settings = state.settings.clone();
        settings.revision = settings.revision.checked_add(1).ok_or_else(|| {
            Failure::new("write_state", "The settings revision limit was reached.")
        })?;
        if let Some(language) = request.changes.language {
            settings.language = language;
        }
        if let Some(automatic) = request.changes.automatic_preset {
            settings.automatic_preset = automatic;
        }
        if let Some(directory) = request.changes.output_directory {
            settings.output_directory = directory
                .as_deref()
                .map(|path| self.0.directories.output_directory(path))
                .transpose()?;
        }
        write_json(&self.0.directories.data.join("settings.json"), &settings)?;
        if state.settings.automatic_preset != settings.automatic_preset
            || state.settings.output_directory != settings.output_directory
        {
            state.plans.clear();
        }
        state.settings = settings.clone();
        result_json(settings)
    }

    fn discover_inputs(&self, request: DiscoverRequest) -> Result<Value> {
        if !(1..=MAX_SELECTED_PATHS).contains(&request.paths.len()) {
            return Err(Failure::new(
                "selection_limit",
                format!("Select 1 to {MAX_SELECTED_PATHS} paths."),
            ));
        }
        let media = self.media()?;
        let mut issues = Vec::new();
        let mut paths = Vec::new();
        for path in request.paths {
            let safe_path = local_path(&path).and_then(|()| {
                if let Some(parent) = path.parent() {
                    checked_directory(parent)?;
                }
                Ok(())
            });
            match safe_path {
                Ok(()) => paths.push(path),
                Err(error) => issues.push(DiscoveryIssue { path, error }),
            }
        }
        let mut discovery = if paths.is_empty() {
            Default::default()
        } else {
            media.discover_inputs(&paths, &Cancellation::default())?
        };
        issues.append(&mut discovery.issues);
        let mut state = self.state()?;
        let additional = discovery
            .inputs
            .iter()
            .filter(|source| !state.sources.contains_key(&source.id))
            .count();
        if state.sources.len() + additional > MAX_SOURCE_CATALOG {
            return Err(Failure::new(
                "selection_limit",
                "The application has reached its source catalog limit.",
            ));
        }
        let mut inputs = Vec::new();
        for mut source in discovery.inputs {
            if let Some(previous) = state.sources.get(&source.id) {
                source.relative_path = previous.relative_path.clone();
            }
            if state
                .sources
                .get(&source.id)
                .is_some_and(|old| old.sha256 != source.sha256)
            {
                state
                    .plans
                    .retain(|_, plan| plan.plan.source.id != source.id);
            }
            state.sources.insert(source.id.clone(), source.clone());
            inputs.push(DiscoveredInput {
                recommended_preset: source.kind.recommend(state.settings.automatic_preset),
                source,
            });
        }
        result_json(json!({ "inputs": inputs, "skipped": discovery.skipped, "issues": issues }))
    }

    fn plan_export(&self, request: PlanRequest) -> Result<Value> {
        if !(1..=MAX_BATCH_ITEMS).contains(&request.selections.len()) {
            return Err(Failure::new(
                "selection_limit",
                format!("Select 1 to {MAX_BATCH_ITEMS} items for an export."),
            ));
        }
        let selected: HashSet<_> = request
            .selections
            .iter()
            .map(|entry| entry.source_id.as_str())
            .collect();
        if selected.len() != request.selections.len() {
            return Err(Failure::new(
                "duplicate_selection",
                "Select each source only once.",
            ));
        }
        let media = self.media()?;
        let directory = self
            .0
            .directories
            .output_directory(&request.output_directory)?;
        let mut state = self.state()?;
        state
            .plans
            .retain(|_, entry| !selected.contains(entry.plan.source.id.as_str()));
        let mut plans = Vec::new();
        let mut issues = Vec::new();
        for selection in request.selections {
            let current = state.sources.get(&selection.source_id);
            let prepared = current
                .ok_or_else(|| Failure::new("source_not_found", "Add the source file again."))
                .and_then(|source| {
                    media.plan_export(
                        source,
                        &directory,
                        state.settings.automatic_preset,
                        selection.preset,
                        &Cancellation::default(),
                    )
                });
            let mut plan = match prepared {
                Ok(plan) => plan,
                Err(error) => {
                    issues.push(PlanIssue {
                        source_id: selection.source_id,
                        error,
                    });
                    continue;
                }
            };
            plan.revision = state.next_plan_revision;
            state.next_plan_revision =
                state.next_plan_revision.checked_add(1).ok_or_else(|| {
                    Failure::new("invalid_plan", "The plan revision limit was reached.")
                })?;
            let prepared = PreparedPlan {
                estimate_basis: if plan.estimated_bytes.is_none() {
                    "unknown"
                } else {
                    match plan.strategy {
                        Strategy::CopyAudioStream => "stream_bitrate",
                        Strategy::EncodeAlac => "pcm_based",
                        Strategy::EncodeAac => "encoder_target",
                    }
                },
                expected_changes: plan
                    .warnings
                    .iter()
                    .filter(|warning| warning.kind == ConfirmationKind::AlacPrecision)
                    .map(|_| ParameterChange {
                        field: "effective_bits",
                        before: plan.source.audio.effective_bits,
                        after: Some(24),
                    })
                    .collect(),
                confirmations: plan
                    .warnings
                    .iter()
                    .map(|warning| {
                        ScopedConfirmation::new(&plan, warning, ConfirmationPhase::Preflight, None)
                    })
                    .collect(),
                plan,
            };
            state
                .plans
                .insert(prepared.plan.id.clone(), prepared.clone());
            plans.push(prepared);
        }
        result_json(json!({ "plans": plans, "issues": issues }))
    }

    fn about(&self) -> Value {
        let info = self.0.build;
        let mut dependencies = Vec::new();
        if let Ok(media) = self.media() {
            for name in ["FFmpeg", "ffprobe"] {
                dependencies.push(
                    json!({ "name": name, "version": media.tools_version(), "license": "GPL-3.0-or-later" }),
                );
            }
        }
        if let Some(version) = info.tauri_version {
            dependencies.push(
                json!({ "name": "Tauri", "version": version, "license": "MIT OR Apache-2.0" }),
            );
        }
        json!({
            "name": "iTunes Upload Helper", "version": info.version, "build_week_utc": info.build_week_utc,
            "built_at_utc": info.built_at_utc, "commit": info.commit, "build_type": info.build_type, "target": info.target,
            "developer": "KamiyaShizumi", "developer_url": "https://github.com/KamiyaShizumi",
            "license": "GPL-3.0-or-later", "dependencies": dependencies,
        })
    }

    fn publish(&self, snapshot: JobSnapshot) {
        (self.0.emit)(json!({ "ipc_version": IPC_VERSION, "snapshot": snapshot }));
    }
}

fn parse<T: DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value)
        .map_err(|error| Failure::new("invalid_request", error.to_string()))
}

fn empty(value: Value) -> Result<()> {
    if value.as_object().is_some_and(serde_json::Map::is_empty) {
        Ok(())
    } else {
        Err(Failure::new(
            "invalid_request",
            "This command expects an empty payload.",
        ))
    }
}

fn result_json(value: impl Serialize) -> Result<Value> {
    serde_json::to_value(value).map_err(|error| Failure::new("invalid_response", error.to_string()))
}

impl State {
    fn get_job(&self, id: &str) -> Result<&Job> {
        self.jobs
            .get(id)
            .ok_or_else(|| Failure::new("job_not_found", "The job is unavailable."))
    }

    fn get_job_mut(&mut self, id: &str) -> Result<&mut Job> {
        self.jobs
            .get_mut(id)
            .ok_or_else(|| Failure::new("job_not_found", "The job is unavailable."))
    }
}
