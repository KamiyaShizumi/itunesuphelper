// SPDX-License-Identifier: GPL-3.0-or-later

use std::{path::PathBuf, time::SystemTime};

use serde::{Deserialize, Serialize};

pub const IPC_VERSION: u16 = 1;
pub const SIZE_LIMIT: u64 = 200_000_000;
pub const MAX_HIGH_ATTEMPTS: u8 = 6;

pub type Result<T> = std::result::Result<T, Failure>;

#[derive(Clone, Debug, Serialize)]
pub struct Failure {
    pub code: &'static str,
    pub message: String,
}

impl Failure {
    pub(crate) fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for Failure {}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    Lossless,
    AacLow,
    AacHigh,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    Lossless,
    Lossy,
    Unknown,
}

impl SourceKind {
    pub fn recommend(self, automatic: bool) -> Preset {
        if automatic && self == Self::Lossy {
            Preset::AacLow
        } else {
            Preset::Lossless
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Audio {
    pub codec: String,
    pub profile: Option<String>,
    pub sample_format: Option<String>,
    pub sample_rate: u32,
    pub effective_bits: Option<u8>,
    pub channels: u32,
    pub channel_layout: Option<String>,
    pub duration_seconds: Option<f64>,
    pub bitrate: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Source {
    pub id: String,
    pub path: PathBuf,
    pub relative_path: PathBuf,
    pub bytes: u64,
    pub kind: SourceKind,
    pub audio: Audio,
    pub tag_count: usize,
    pub cover_count: usize,
    #[serde(skip)]
    pub(crate) tag_bytes: u64,
    #[serde(skip)]
    pub(crate) modified: SystemTime,
    #[serde(skip)]
    pub(crate) sha256: String,
    #[serde(skip)]
    pub(crate) chapters: usize,
    #[serde(skip)]
    pub(crate) picture_streams: usize,
    #[serde(skip)]
    pub(crate) auxiliary_streams: usize,
}

#[derive(Debug, Serialize)]
pub struct DiscoveryIssue {
    pub path: PathBuf,
    pub error: Failure,
}

#[derive(Debug, Default, Serialize)]
pub struct Discovery {
    pub inputs: Vec<Source>,
    pub skipped: usize,
    pub issues: Vec<DiscoveryIssue>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    CopyAudioStream,
    EncodeAlac,
    EncodeAac,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConfirmationKind {
    SizeLimit,
    AlacPrecision,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Warning {
    pub kind: ConfirmationKind,
    pub message: String,
    pub suggested_preset: Option<Preset>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ExportPlan {
    pub(crate) id: String,
    pub(crate) revision: u32,
    pub(crate) source: Source,
    pub(crate) output_directory: PathBuf,
    pub(crate) preset: Preset,
    pub(crate) strategy: Strategy,
    pub(crate) target_bitrate: Option<u64>,
    pub(crate) estimated_bytes: Option<u64>,
    pub(crate) warnings: Vec<Warning>,
}

impl ExportPlan {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn revision(&self) -> u32 {
        self.revision
    }
    pub fn warnings(&self) -> &[Warning] {
        &self.warnings
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Confirmation {
    pub plan_id: String,
    pub revision: u32,
    pub kind: ConfirmationKind,
}

#[derive(Clone, Debug, Serialize)]
pub struct CommandRecord {
    pub executable: PathBuf,
    pub argv: Vec<String>,
    pub exit_code: Option<i32>,
    pub stderr: String,
    pub stderr_truncated: bool,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LosslessVerification {
    Verified,
    Degraded,
    Unverified,
    NotApplicable,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Encoding,
    WritingTags,
    Verifying,
    Committing,
}

#[derive(Clone, Debug, Serialize)]
pub struct Progress {
    pub sequence: u32,
    pub stage: Stage,
    pub attempt: u8,
}

#[derive(Clone, Debug, Serialize)]
pub struct TagReport {
    pub preserved_text_values: usize,
    pub preserved_covers: usize,
    pub missing: Vec<String>,
    pub unverified: Vec<String>,
}

impl TagReport {
    pub(crate) fn has_warnings(&self) -> bool {
        !(self.missing.is_empty() && self.unverified.is_empty())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Attempt {
    pub number: u8,
    pub strategy: Strategy,
    pub target_bitrate: Option<u64>,
    pub final_bytes: Option<u64>,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ExportState {
    Completed,
    CompletedWithWarnings,
    NeedsConfirmation,
    Failed,
    Cancelled,
}

#[derive(Debug, Serialize)]
pub struct ExportReport {
    pub plan_id: String,
    pub revision: u32,
    pub state: ExportState,
    pub input_audio: Audio,
    pub output_audio: Option<Audio>,
    pub output_path: Option<PathBuf>,
    pub estimated_bytes: Option<u64>,
    pub actual_bytes: Option<u64>,
    pub input_samples_per_channel: Option<u64>,
    pub output_samples_per_channel: Option<u64>,
    pub lossless: LosslessVerification,
    pub tags: Option<TagReport>,
    pub warnings: Vec<String>,
    pub required_confirmation: Option<Warning>,
    pub accepted_confirmations: Vec<ConfirmationKind>,
    pub error: Option<Failure>,
    pub attempts: Vec<Attempt>,
    pub commands: Vec<CommandRecord>,
    pub tools_version: String,
}
