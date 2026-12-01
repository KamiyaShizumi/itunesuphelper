// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{Audio, ExportPlan, ExportReport, Failure, Preset, Source, Warning};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Envelope {
    pub ipc_version: u16,
    pub payload: Value,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct Diagnostic {
    pub code: String,
    pub message: String,
}

impl From<&Failure> for Diagnostic {
    fn from(error: &Failure) -> Self {
        Self {
            code: error.code.into(),
            message: error.message.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub(super) enum Language {
    #[serde(rename = "en")]
    English,
    #[default]
    #[serde(rename = "zh-CN")]
    Chinese,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Settings {
    pub revision: u32,
    pub language: Language,
    pub automatic_preset: bool,
    pub output_directory: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            revision: 1,
            language: Language::default(),
            automatic_preset: true,
            output_directory: None,
        }
    }
}

fn nullable_path<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<Option<Option<PathBuf>>, D::Error> {
    Option::<PathBuf>::deserialize(deserializer).map(Some)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SettingsPatch {
    pub language: Option<Language>,
    pub automatic_preset: Option<bool>,
    #[serde(default, deserialize_with = "nullable_path")]
    pub output_directory: Option<Option<PathBuf>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateSettings {
    pub expected_revision: u32,
    pub changes: SettingsPatch,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DiscoverRequest {
    pub paths: Vec<PathBuf>,
}

#[derive(Serialize)]
pub(super) struct DiscoveredInput {
    pub source: Source,
    pub recommended_preset: Preset,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Selection {
    pub source_id: String,
    pub preset: Option<Preset>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct PlanRequest {
    pub selections: Vec<Selection>,
    pub output_directory: PathBuf,
}

#[derive(Clone, Serialize)]
pub(super) struct PreparedPlan {
    pub plan: ExportPlan,
    pub estimate_basis: &'static str,
    pub expected_changes: Vec<ParameterChange>,
    pub confirmations: Vec<ScopedConfirmation>,
}

#[derive(Clone, Serialize)]
pub(super) struct ParameterChange {
    pub field: &'static str,
    pub before: Option<u8>,
    pub after: Option<u8>,
}

#[derive(Serialize)]
pub(super) struct PlanIssue {
    pub source_id: String,
    pub error: Failure,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct PlanRef {
    pub plan_id: String,
    pub revision: u32,
}

impl From<&ExportPlan> for PlanRef {
    fn from(plan: &ExportPlan) -> Self {
        Self {
            plan_id: plan.id.clone(),
            revision: plan.revision,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ConfirmationPhase {
    Preflight,
    Final,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct ScopedConfirmation {
    #[serde(flatten)]
    pub plan: PlanRef,
    pub confirmation_id: String,
    pub source_id: String,
    pub phase: ConfirmationPhase,
    pub actual_bytes: Option<u64>,
    pub warning: Warning,
}

impl ScopedConfirmation {
    pub fn new(
        plan: &ExportPlan,
        warning: &Warning,
        phase: ConfirmationPhase,
        actual_bytes: Option<u64>,
    ) -> Self {
        Self {
            plan: PlanRef::from(plan),
            confirmation_id: format!("{}:{}:{phase:?}:{:?}", plan.id, plan.revision, warning.kind),
            source_id: plan.source.id.clone(),
            phase,
            actual_bytes,
            warning: warning.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Decision {
    Allow,
    Skip,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub(super) struct ConfirmationDecision {
    #[serde(flatten)]
    pub plan: PlanRef,
    pub confirmation_id: String,
    pub decision: Decision,
}

impl ConfirmationDecision {
    pub fn matches(&self, confirmation: &ScopedConfirmation) -> bool {
        self.plan == confirmation.plan && self.confirmation_id == confirmation.confirmation_id
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct StartRequest {
    pub request_id: String,
    pub plans: Vec<PlanRef>,
    pub confirmations: Vec<ConfirmationDecision>,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum JobState {
    Queued,
    Running,
    AwaitingConfirmation,
    Finished,
    Cancelled,
}

impl JobState {
    pub fn active(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Running | Self::AwaitingConfirmation
        )
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ItemState {
    Queued,
    Encoding,
    WritingTags,
    Verifying,
    AwaitingFinalConfirmation,
    Committing,
    Completed,
    CompletedWithWarnings,
    Failed,
    Cancelled,
}

impl ItemState {
    pub fn terminal(self) -> bool {
        matches!(
            self,
            Self::Completed | Self::CompletedWithWarnings | Self::Failed | Self::Cancelled
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct JobItem {
    #[serde(flatten)]
    pub plan: PlanRef,
    pub source_id: String,
    pub state: ItemState,
    pub attempt: u8,
    pub confirmation: Option<ScopedConfirmation>,
    pub output_path: Option<PathBuf>,
    pub error: Option<Diagnostic>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct JobSnapshot {
    pub id: String,
    pub sequence: u32,
    pub state: JobState,
    pub output_directory: PathBuf,
    pub items: Vec<JobItem>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct JobRequest {
    pub job_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ResultRequest {
    pub job_id: String,
    pub plan_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ResolveRequest {
    pub job_id: String,
    pub confirmation: ConfirmationDecision,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(super) struct ItemAuditSeed {
    pub input_audio: Audio,
    pub estimated_bytes: Option<u64>,
    pub tools_version: String,
}

#[derive(Serialize)]
pub(super) struct ResultDetails {
    pub report: ExportReport,
    pub elapsed_ms: Option<u64>,
    pub display_commands: Vec<String>,
    pub simulated: bool,
}

#[derive(Clone, Copy, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StorageCategory {
    ProbeCache,
    CoverCache,
    RuntimeCache,
    ExpiredLogs,
    OrphanedTemp,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CleanRequest {
    pub categories: Vec<StorageCategory>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum BrowsePurpose {
    Input,
    Output,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BrowseRequest {
    pub path: Option<PathBuf>,
    pub purpose: BrowsePurpose,
}
