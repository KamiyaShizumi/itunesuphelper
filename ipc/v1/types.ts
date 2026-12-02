// SPDX-License-Identifier: GPL-3.0-or-later

export const IPC_VERSION = 1;
export const JOB_EVENT = "job-event";
export const INPUT_DROP_EVENT = "input-drop";
export const INPUT_DRAG_EVENT = "input-drag";

export type Preset = "lossless" | "aac_low" | "aac_high";
export type SourceKind = "lossless" | "lossy" | "unknown";
export type Strategy = "copy_audio_stream" | "encode_alac" | "encode_aac";
export type ConfirmationKind = "size_limit" | "alac_precision";
export type LosslessVerification = "verified" | "degraded" | "unverified" | "not_applicable";

export interface Failure {
  code: string;
  message: string;
}

// Rust model.rs DTOs for reuse by the desktop transport.
export interface Audio {
  codec: string;
  profile: string | null;
  sample_format: string | null;
  sample_rate: number;
  effective_bits: number | null;
  channels: number;
  channel_layout: string | null;
  duration_seconds: number | null;
  bitrate: number | null;
}

export interface Source {
  id: string;
  path: string;
  relative_path: string;
  bytes: number;
  kind: SourceKind;
  audio: Audio;
  tag_count: number;
  cover_count: number;
}

export interface Warning {
  kind: ConfirmationKind;
  message: string;
  suggested_preset: Preset | null;
}

export interface ExportPlan {
  id: string;
  revision: number;
  source: Source;
  output_directory: string;
  preset: Preset;
  strategy: Strategy;
  target_bitrate: number | null;
  estimated_bytes: number | null;
  warnings: Warning[];
}

export interface CommandRecord {
  executable: string;
  argv: string[];
  exit_code: number | null;
  stderr: string;
  stderr_truncated: boolean;
}

export interface TagReport {
  preserved_text_values: number;
  preserved_covers: number;
  missing: string[];
  unverified: string[];
}

export interface Attempt {
  number: number;
  strategy: Strategy;
  target_bitrate: number | null;
  final_bytes: number | null;
}

export type ExportState = "completed" | "completed_with_warnings" | "needs_confirmation" | "failed" | "cancelled";

export interface ExportReport {
  plan_id: string;
  revision: number;
  state: ExportState;
  input_audio: Audio;
  output_audio: Audio | null;
  output_path: string | null;
  estimated_bytes: number | null;
  actual_bytes: number | null;
  input_samples_per_channel: number | null;
  output_samples_per_channel: number | null;
  lossless: LosslessVerification;
  tags: TagReport | null;
  warnings: string[];
  required_confirmation: Warning | null;
  accepted_confirmations: ConfirmationKind[];
  error: Failure | null;
  attempts: Attempt[];
  commands: CommandRecord[];
  tools_version: string;
}

// Desktop orchestration wraps the core DTOs. All byte counts are decimal bytes.
export interface SettingsValues {
  language: "en" | "zh-CN";
  automatic_preset: boolean;
  output_directory: string | null;
}

export interface Settings extends SettingsValues {
  revision: number;
}

export interface DiscoveredInput {
  source: Source;
  recommended_preset: Preset;
}

export interface Discovery {
  inputs: DiscoveredInput[];
  skipped: number;
  issues: { path: string; error: Failure }[];
}

export interface PlanRef {
  plan_id: string;
  revision: number;
}

export interface ScopedConfirmation extends PlanRef {
  confirmation_id: string;
  source_id: string;
  phase: "preflight" | "final";
  actual_bytes: number | null;
  warning: Warning;
}

export interface PreparedPlan {
  plan: ExportPlan;
  estimate_basis: "pcm_based" | "encoder_target" | "stream_bitrate" | "unknown";
  expected_changes: {
    field: "effective_bits" | "sample_rate" | "channel_layout";
    before: string | number | null;
    after: string | number | null;
  }[];
  confirmations: ScopedConfirmation[];
}

export interface PlanBatch {
  plans: PreparedPlan[];
  issues: { source_id: string; error: Failure }[];
}

export interface ConfirmationDecision extends PlanRef {
  confirmation_id: string;
  decision: "allow" | "skip";
}

export type JobItemState = "queued" | "encoding" | "writing_tags" | "verifying" | "awaiting_final_confirmation" | "committing" | Exclude<ExportState, "needs_confirmation">;

export interface JobItem extends PlanRef {
  source_id: string;
  state: JobItemState;
  attempt: number;
  confirmation: ScopedConfirmation | null;
  output_path: string | null;
  error: Failure | null;
}

export interface JobSnapshot {
  id: string;
  sequence: number;
  state: "queued" | "running" | "awaiting_confirmation" | "finished" | "cancelled";
  output_directory: string;
  items: JobItem[];
}

export interface JobEvent {
  ipc_version: typeof IPC_VERSION;
  snapshot: JobSnapshot;
}

export interface ResultDetails {
  report: ExportReport;
  elapsed_ms: number | null;
  display_commands: string[];
  simulated: boolean;
}

export interface DirectoryListing {
  path: string | null;
  parent_path: string | null;
  writable: boolean;
  entries: { path: string; name: string; kind: "directory" | "file" }[];
}

export type StorageCategory = "probe_cache" | "cover_cache" | "runtime_cache" | "expired_logs" | "orphaned_temp";

export interface StorageUsage {
  app_directory: string;
  categories: { category: StorageCategory; bytes: number; cleanable_bytes: number }[];
}

export interface About {
  name: string;
  version: string | null;
  build_week_utc: string | null;
  built_at_utc: string | null;
  commit: string | null;
  build_type: string | null;
  target: string | null;
  developer: string;
  developer_url: string;
  license: "GPL-3.0-or-later";
  dependencies: { name: string; version: string | null; license: string | null }[];
}

type Command<Input, Output> = { input: Input; output: Output };
type NoArgs = Record<string, never>;

interface Commands {
  get_backend_info: Command<NoArgs, { ipc_version: typeof IPC_VERSION; mode: "mock" | "desktop" }>;
  get_settings: Command<NoArgs, Settings>;
  update_settings: Command<{ expected_revision: number; changes: Partial<SettingsValues> }, Settings>;
  discover_inputs: Command<{ paths: string[] }, Discovery>;
  plan_export: Command<{ selections: { source_id: string; preset: Preset | null }[]; output_directory: string }, PlanBatch>;
  start_export: Command<{ request_id: string; plans: PlanRef[]; confirmations: ConfirmationDecision[] }, JobSnapshot>;
  list_jobs: Command<NoArgs, JobSnapshot[]>;
  get_job: Command<{ job_id: string }, JobSnapshot>;
  resolve_confirmation: Command<{ job_id: string; confirmation: ConfirmationDecision }, JobSnapshot>;
  cancel_job: Command<{ job_id: string }, JobSnapshot>;
  get_result_details: Command<{ job_id: string; plan_id: string }, ResultDetails>;
  browse_directory: Command<{ path: string | null; purpose: "input" | "output" }, DirectoryListing>;
  open_output_directory: Command<{ job_id: string }, { path: string }>;
  get_storage_usage: Command<NoArgs, StorageUsage>;
  clean_storage: Command<{ categories: StorageCategory[] }, {
    usage: StorageUsage;
    removed_bytes: number;
    issues: { category: StorageCategory; error: Failure }[];
  }>;
  get_about: Command<NoArgs, About>;
}

export type CommandName = keyof Commands;
export type Request<K extends CommandName> = Commands[K]["input"];
export type Response<K extends CommandName> = Commands[K]["output"];

export interface Backend {
  mode: "mock" | "desktop";
  invoke<K extends CommandName>(command: K, request: Request<K>): Promise<Response<K>>;
  subscribe(listener: (event: JobEvent) => void): Promise<() => void>;
  subscribeInputDrop?(listener: (paths: string[]) => void): Promise<() => void>;
  subscribeInputDrag?(listener: (active: boolean) => void): Promise<() => void>;
}
