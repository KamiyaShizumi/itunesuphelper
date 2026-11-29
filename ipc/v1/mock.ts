// SPDX-License-Identifier: GPL-3.0-or-later

import { BASE_CASES, FIXTURES, MOCK_PATHS, sizeWarning } from "./fixtures.ts";
import type { FixtureCase } from "./fixtures.ts";
import { IPC_VERSION } from "./types.ts";
import type {
  Backend, CommandName, ConfirmationDecision, ConfirmationKind, DirectoryListing, ExportReport,
  Failure, JobEvent, JobItem, JobItemState, JobSnapshot, PlanRef, PreparedPlan, Request,
  Response, ResultDetails, ScopedConfirmation, Settings, StorageUsage, Warning,
} from "./types.ts";

export { MOCK_PATHS };

interface Plan extends PreparedPlan {
  fixture: FixtureCase;
}

interface Task {
  plan: Plan;
  item: JobItem;
  accepted: ConfirmationKind[];
}

interface Job {
  snapshot: JobSnapshot;
  tasks: Task[];
  reports: Map<string, ResultDetails>;
  waiting: { confirmation: ScopedConfirmation; apply: (allow: boolean) => void } | null;
}

type Handlers = { [K in CommandName]: (request: Request<K>) => Response<K> };

function fail(code: string, message: string): never {
  throw { code, message } satisfies Failure;
}

function terminal(state: JobItemState): boolean {
  return state === "completed" || state === "completed_with_warnings" || state === "failed" || state === "cancelled";
}

function scope(plan: PreparedPlan["plan"], warning: Warning, phase: ScopedConfirmation["phase"], actual_bytes: number | null = null): ScopedConfirmation {
  return {
    plan_id: plan.id, revision: plan.revision, source_id: plan.source.id,
    confirmation_id: [plan.id, phase, warning.kind].join(":"), phase, actual_bytes, warning,
  };
}

function matches(decision: ConfirmationDecision, confirmation: ScopedConfirmation): boolean {
  return decision.confirmation_id === confirmation.confirmation_id
    && decision.plan_id === confirmation.plan_id && decision.revision === confirmation.revision;
}

function listing(path: string | null, purpose: Request<"browse_directory">["purpose"]): DirectoryListing {
  let children: string[];
  let parent_path: string | null = null;
  switch (path) {
    case null:
      children = purpose === "output" ? [MOCK_PATHS.output] : [MOCK_PATHS.input];
      break;
    case MOCK_PATHS.input:
      children = [MOCK_PATHS.mixed, MOCK_PATHS.limits];
      break;
    case MOCK_PATHS.output:
      children = [];
      break;
    case MOCK_PATHS.mixed:
    case MOCK_PATHS.limits:
      children = purpose === "output" ? [] : FIXTURES.map(({ source }) => source.path).filter((file) => file.startsWith(path + "/"));
      if (path === MOCK_PATHS.mixed && purpose === "input") {
        children.push(MOCK_PATHS.unreadable);
      }
      parent_path = MOCK_PATHS.input;
      break;
    default:
      fail("directory_unavailable", "This directory is unavailable in the mock catalog.");
  }
  return {
    path, parent_path, writable: path === MOCK_PATHS.output,
    entries: children.map((child) => ({
      path: child, name: child.slice(child.lastIndexOf("/") + 1),
      kind: child === MOCK_PATHS.unreadable || FIXTURES.some(({ source }) => source.path === child) ? "file" : "directory",
    })),
  };
}

function details(task: Task): ResultDetails {
  const { item, plan: { plan, fixture }, accepted } = task;
  if (item.state !== "completed" && item.state !== "completed_with_warnings"
      && item.state !== "failed" && item.state !== "cancelled") {
    return fail("result_unavailable", "A result is available when the item finishes.");
  }
  const success = item.output_path !== null;
  const complete_attempt = success || item.state === "failed";
  const use_alac = plan.preset === "lossless";
  const source = plan.source;
  const target = item.attempt > 1 ? fixture.retry?.target_bitrate ?? plan.target_bitrate : plan.target_bitrate;
  const output_audio: ExportReport["output_audio"] = success ? {
    ...source.audio, codec: use_alac ? "alac" : "aac", profile: use_alac ? null : "LC",
    sample_format: use_alac ? fixture.effective_bits ? "s32p" : "s16p" : "fltp",
    effective_bits: use_alac ? fixture.effective_bits ?? source.audio.effective_bits : null,
    bitrate: target,
  } : null;
  const report: ExportReport = {
    plan_id: item.plan_id, revision: item.revision, state: item.state, input_audio: source.audio,
    output_audio, output_path: item.output_path, estimated_bytes: plan.estimated_bytes,
    actual_bytes: complete_attempt ? fixture.final_bytes : null,
    input_samples_per_channel: null, output_samples_per_channel: null,
    lossless: use_alac && success ? fixture.effective_bits ? "degraded" : "verified" : "not_applicable",
    tags: success ? {
      preserved_text_values: source.tag_count - (fixture.missing_tag ? 1 : 0), preserved_covers: source.cover_count,
      missing: fixture.missing_tag ? [fixture.missing_tag] : [], unverified: [],
    } : null,
    warnings: success && accepted.length ? ["Simulated warning. Review the accepted confirmation."] : [],
    required_confirmation: null, accepted_confirmations: accepted, error: item.error,
    attempts: item.attempt ? [{
      number: 1, strategy: plan.strategy, target_bitrate: plan.target_bitrate,
      final_bytes: complete_attempt ? fixture.retry?.bytes ?? fixture.final_bytes : null,
    }] : [],
    commands: [], tools_version: "mock",
  };
  if (item.attempt > 1) {
    report.attempts.push({
      number: item.attempt, strategy: plan.strategy, target_bitrate: target,
      final_bytes: complete_attempt ? fixture.final_bytes : null,
    });
  }
  const argv = ["-i", source.path, "-c:a", use_alac ? "alac" : "aac", "mock-output.m4a"];
  if (complete_attempt) {
    report.commands.push({ executable: "mock-ffmpeg", argv, exit_code: 0, stderr: "", stderr_truncated: false });
  }
  return {
    report, elapsed_ms: null, simulated: true,
    display_commands: complete_attempt ? ["mock-ffmpeg " + argv.map((arg) => JSON.stringify(arg)).join(" ")] : [],
  };
}

/** Development-only backend. Every path and media result comes from fixtures. */
export function createMockBackend({ stageDelayMs = 180 }: { stageDelayMs?: number } = {}): Backend {
  let settings: Settings = { revision: 1, language: "zh-CN", automatic_preset: true, output_directory: null };
  let planCount = 0;
  let jobCount = 0;
  const listeners = new Set<(event: JobEvent) => void>();
  const currentPlans = new Map<string, Plan>();
  const started = new Set<string>();
  const jobs = new Map<string, Job>();
  const requests = new Map<string, { identity: string; job: Job }>();
  const storage: StorageUsage = {
    app_directory: "C:/Mock App",
    categories: [
      { category: "probe_cache", bytes: 900_300, cleanable_bytes: 900_300 },
      { category: "cover_cache", bytes: 310_100, cleanable_bytes: 310_100 },
      { category: "runtime_cache", bytes: 2_414_400, cleanable_bytes: 0 },
      { category: "expired_logs", bytes: 64_023, cleanable_bytes: 12_000 },
      { category: "orphaned_temp", bytes: 1_200, cleanable_bytes: 1_200 },
    ],
  };
  const delay = () => new Promise<void>((resolve) => setTimeout(resolve, stageDelayMs));

  function publish(job: Job): void {
    job.snapshot.sequence += 1;
    const snapshot = structuredClone(job.snapshot);
    for (const listener of listeners) {
      queueMicrotask(() => {
        if (listeners.has(listener)) {
          listener({ ipc_version: IPC_VERSION, snapshot: structuredClone(snapshot) });
        }
      });
    }
  }

  function findJob(id: string): Job {
    return jobs.get(id) ?? fail("job_not_found", "The job is unavailable.");
  }

  function activePlan(ref: PlanRef): Plan {
    for (const entry of currentPlans.values()) {
      if (entry.plan.id === ref.plan_id && entry.plan.revision === ref.revision && !started.has(ref.plan_id)) {
        return entry;
      }
    }
    return fail("stale_plan", "Plan again before starting this export.");
  }

  function finish(job: Job, task: Task, state: "completed" | "completed_with_warnings" | "failed" | "cancelled"): void {
    const { item, plan: { plan } } = task;
    item.state = state;
    if (state === "completed" || state === "completed_with_warnings") {
      item.output_path = plan.output_directory + "/" + plan.source.relative_path.replace(/\.[^./]+$/, ".m4a");
    }
    if (state === "failed") {
      item.error = { code: "size_target_unreachable", message: "The simulated high-compression result exceeds the size limit." };
    }
    item.confirmation = null;
    job.reports.set(item.plan_id, details(task));
  }

  async function stage(job: Job, task: Task, state: JobItemState, attempt = task.item.attempt): Promise<boolean> {
    if (isCancelled(job)) {
      return false;
    }
    if (task.item.state !== state || task.item.attempt !== attempt) {
      task.item.state = state;
      task.item.attempt = attempt;
      publish(job);
    }
    await delay();
    return !isCancelled(job);
  }

  function isCancelled(job: Job): boolean {
    return job.snapshot.state === "cancelled";
  }

  function waitForFinalConfirmation(job: Job, task: Task): Promise<boolean> {
    const plan = task.plan.plan;
    const confirmation = scope(plan, sizeWarning(plan.source, plan.preset), "final", task.plan.fixture.final_bytes);
    return new Promise((resolve) => {
      job.waiting = { confirmation, apply: resolve };
      task.item.confirmation = confirmation;
      task.item.state = "awaiting_final_confirmation";
      job.snapshot.state = "awaiting_confirmation";
      publish(job);
    });
  }

  async function run(job: Job): Promise<void> {
    await delay();
    if (job.snapshot.state === "cancelled") {
      return;
    }
    job.snapshot.state = "running";
    for (const task of job.tasks) {
      const { plan: { fixture } } = task;
      if (!await stage(job, task, "encoding", 1) || !await stage(job, task, "writing_tags")) {
        return;
      }
      if (fixture.retry && (!await stage(job, task, "encoding", 2) || !await stage(job, task, "writing_tags"))) {
        return;
      }
      if (fixture.fails) {
        finish(job, task, "failed");
        publish(job);
        if (job.snapshot.state !== "running") {
          return;
        }
        continue;
      }
      if (!await stage(job, task, "verifying")) {
        return;
      }
      if (fixture.final_confirmation && !await waitForFinalConfirmation(job, task)) {
        if (job.snapshot.state !== "running") {
          return;
        }
        continue;
      }
      if (!await stage(job, task, "committing")) {
        return;
      }
      finish(job, task, task.accepted.length || fixture.missing_tag ? "completed_with_warnings" : "completed");
      publish(job);
    }
    job.snapshot.state = "finished";
    publish(job);
  }

  const handlers: Handlers = {
    get_backend_info: () => ({ ipc_version: IPC_VERSION, mode: "mock" }),
    get_settings: () => settings,
    update_settings({ expected_revision, changes }) {
      if (expected_revision !== settings.revision) {
        fail("stale_settings", "Read the current settings before saving.");
      }
      if (changes.output_directory != null && changes.output_directory !== MOCK_PATHS.output) {
        fail("directory_unavailable", "Use the writable mock output directory.");
      }
      settings = { ...settings, ...changes, revision: settings.revision + 1 };
      return settings;
    },
    discover_inputs({ paths }) {
      const inputs: Response<"discover_inputs">["inputs"] = [];
      const issues: Response<"discover_inputs">["issues"] = [];
      const seen = new Set<string>();
      let skipped = 0;
      for (const path of paths) {
        const matches = FIXTURES.filter(({ source }) => source.path === path || source.path.startsWith(path + "/"));
        for (const { source, automatic } of matches) {
          if (seen.has(source.id)) {
            skipped += 1;
          } else {
            inputs.push({ source, recommended_preset: settings.automatic_preset ? automatic : "lossless" });
            seen.add(source.id);
          }
        }
        if (MOCK_PATHS.unreadable === path || MOCK_PATHS.unreadable.startsWith(path + "/")) {
          issues.push({ path: MOCK_PATHS.unreadable, error: { code: "read_file", message: "This fixture is unreadable." } });
        } else if (matches.length === 0) {
          issues.push({ path, error: { code: "read_file", message: "No readable fixture at this path." } });
        }
      }
      return { inputs, issues, skipped };
    },
    plan_export({ selections, output_directory }) {
      if (output_directory !== MOCK_PATHS.output) {
        fail("directory_unavailable", "Use the writable mock output directory.");
      }
      const batch: Response<"plan_export"> = { plans: [], issues: [] };
      if (new Set(selections.map(({ source_id }) => source_id)).size !== selections.length) {
        fail("duplicate_selection", "Each source can appear once per plan request.");
      }
      for (const { source_id, preset: selected } of selections) {
        const input = FIXTURES.find(({ source }) => source.id === source_id);
        if (!input) {
          batch.issues.push({ source_id, error: { code: "source_not_found", message: "Choose a discovered mock source." } });
          continue;
        }
        const preset = selected ?? (settings.automatic_preset ? input.automatic : "lossless");
        const fixture = input.cases[preset] ?? BASE_CASES[preset];
        const { source } = input;
        const warnings: Warning[] = [];
        if (fixture.preflight === "size") {
          warnings.push(sizeWarning(source, preset));
        }
        if (fixture.preflight === "precision") {
          warnings.push({ kind: "alac_precision", message: "The mock ALAC output reduces decoded sample precision.", suggested_preset: null });
        }
        const alac = preset === "lossless";
        const plan: Plan["plan"] = {
          id: "mock-plan-" + ++planCount, revision: 1, source, output_directory, preset,
          strategy: alac ? "encode_alac" : "encode_aac", estimated_bytes: fixture.estimate,
          target_bitrate: alac ? null : fixture.target_bitrate ?? (preset === "aac_low" ? 320_000 : 96_000), warnings,
        };
        const prepared: PreparedPlan = {
          plan,
          estimate_basis: fixture.estimate === null ? "unknown" : alac ? "pcm_based" : "encoder_target",
          expected_changes: fixture.effective_bits ? [{
            field: "effective_bits", before: source.audio.effective_bits, after: fixture.effective_bits,
          }] : [],
          confirmations: warnings.map((warning) => scope(plan, warning, "preflight")),
        };
        currentPlans.set(source_id, { ...prepared, fixture });
        batch.plans.push(prepared);
      }
      return batch;
    },
    start_export(request) {
      const { request_id, plans, confirmations } = request;
      const identity = JSON.stringify([plans, confirmations]);
      const existing = requests.get(request_id);
      if (existing) {
        if (existing.identity !== identity) {
          fail("request_conflict", "A request ID may only be reused for the same export.");
        }
        return existing.job.snapshot;
      }
      if (!request_id || plans.length === 0 || new Set(plans.map(({ plan_id }) => plan_id)).size !== plans.length) {
        fail("invalid_plan", "Supply a request ID and at least one distinct plan.");
      }
      const entries = plans.map(activePlan);
      const directory = entries[0]?.plan.output_directory ?? fail("invalid_plan", "No output directory.");
      const expected = entries.flatMap(({ confirmations }) => confirmations);
      if (new Set(confirmations.map(({ confirmation_id }) => confirmation_id)).size !== confirmations.length) {
        fail("duplicate_confirmation", "Supply one decision for each confirmation.");
      }
      if (confirmations.some((decision) => !expected.some((warning) => matches(decision, warning)))) {
        fail("stale_confirmation", "Confirmations must match an active plan and warning.");
      }
      if (expected.some((warning) => !confirmations.some((decision) => decision.decision === "allow" && matches(decision, warning)))) {
        fail("confirmation_required", "Allow each warning for the selected files before export.");
      }
      const tasks: Task[] = entries.map((entry) => ({
        plan: entry,
        accepted: entry.confirmations.map(({ warning }) => warning.kind),
        item: {
          plan_id: entry.plan.id, revision: entry.plan.revision, source_id: entry.plan.source.id,
          state: "queued", attempt: 0, confirmation: null, output_path: null, error: null,
        },
      }));
      const id = "mock-job-" + ++jobCount;
      const job: Job = {
        snapshot: { id, sequence: 0, state: "queued", output_directory: directory, items: tasks.map(({ item }) => item) },
        tasks, reports: new Map(), waiting: null,
      };
      jobs.set(id, job);
      requests.set(request_id, { identity, job });
      for (const { plan_id } of plans) {
        started.add(plan_id);
      }
      publish(job);
      void run(job);
      return job.snapshot;
    },
    list_jobs: () => [...jobs.values()].map(({ snapshot }) => snapshot),
    get_job: ({ job_id }) => findJob(job_id).snapshot,
    resolve_confirmation({ job_id, confirmation }) {
      const job = findJob(job_id);
      const waiting = job.waiting;
      if (!waiting || !matches(confirmation, waiting.confirmation)) {
        return fail("stale_confirmation", "The job has no matching final confirmation.");
      }
      const task = job.tasks.find(({ item }) => item.plan_id === confirmation.plan_id)
        ?? fail("stale_confirmation", "The specified export is unavailable.");
      job.waiting = null;
      job.snapshot.state = "running";
      const allow = confirmation.decision === "allow";
      if (allow) {
        task.accepted.push(waiting.confirmation.warning.kind);
        task.item.confirmation = null;
        task.item.state = "committing";
      } else {
        finish(job, task, "cancelled");
      }
      publish(job);
      waiting.apply(allow);
      return job.snapshot;
    },
    cancel_job({ job_id }) {
      const job = findJob(job_id);
      if (job.snapshot.state === "finished" || job.snapshot.state === "cancelled") {
        return job.snapshot;
      }
      const waiting = job.waiting;
      job.waiting = null;
      job.snapshot.state = "cancelled";
      for (const task of job.tasks) {
        if (!terminal(task.item.state)) {
          finish(job, task, "cancelled");
        }
      }
      publish(job);
      waiting?.apply(false);
      return job.snapshot;
    },
    get_result_details({ job_id, plan_id }) {
      return findJob(job_id).reports.get(plan_id) ?? fail("result_unavailable", "The result is not ready.");
    },
    browse_directory: ({ path, purpose }) => listing(path, purpose),
    open_output_directory: ({ job_id }) => ({ path: findJob(job_id).snapshot.output_directory }),
    get_storage_usage: () => storage,
    clean_storage({ categories }) {
      let removed_bytes = 0;
      for (const item of storage.categories) {
        if (categories.includes(item.category)) {
          removed_bytes += item.cleanable_bytes;
          item.bytes -= item.cleanable_bytes;
          item.cleanable_bytes = 0;
        }
      }
      return { usage: storage, removed_bytes, issues: [] };
    },
    get_about: () => ({
      name: "iTunes Upload Helper", version: null, build_week_utc: null, built_at_utc: null, commit: null,
      build_type: null, target: null, developer: "KamiyaShizumi", developer_url: "https://github.com/KamiyaShizumi",
      license: "GPL-3.0-or-later", dependencies: [],
    }),
  };

  return {
    mode: "mock",
    async invoke<K extends CommandName>(command: K, request: Request<K>): Promise<Response<K>> {
      return structuredClone(handlers[command](request));
    },
    async subscribe(listener) {
      listeners.add(listener);
      return () => { listeners.delete(listener); };
    },
  };
}
