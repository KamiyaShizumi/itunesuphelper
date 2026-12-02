// SPDX-License-Identifier: GPL-3.0-or-later

import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import { connectDesktopBackend } from "../ipc/v1/desktop.ts";
import { createMockBackend, MOCK_PATHS } from "../ipc/v1/mock.ts";
import { INPUT_DRAG_EVENT, INPUT_DROP_EVENT, IPC_VERSION, JOB_EVENT } from "../ipc/v1/types.ts";

const createBackend = () => createMockBackend({ stageDelayMs: 2 });

async function plan(backend, path, preset = null) {
  const discovery = await backend.invoke("discover_inputs", { paths: [path] });
  assert.equal(discovery.inputs.length, 1);
  const batch = await backend.invoke("plan_export", {
    selections: [{ source_id: discovery.inputs[0].source.id, preset }],
    output_directory: MOCK_PATHS.output,
  });
  assert.deepEqual(batch.issues, []);
  return batch.plans[0];
}

function decision({ confirmation_id, plan_id, revision }, response = "allow") {
  return { confirmation_id, plan_id, revision, decision: response };
}

function exportRequest(id, plans, confirmations = []) {
  return {
    request_id: id, plans: plans.map(({ plan }) => ({ plan_id: plan.id, revision: plan.revision })),
    confirmations: confirmations.map((confirmation) => decision(confirmation)),
  };
}

function waitFor(backend, job, predicate) {
  return new Promise((resolve, reject) => {
    let stop;
    const timeout = setTimeout(() => {
      stop?.();
      reject(new Error("Mock job did not reach the expected state."));
    }, 2_000);
    const receive = (snapshot) => {
      if (snapshot.id === job.id && predicate(snapshot)) {
        clearTimeout(timeout);
        stop?.();
        resolve(snapshot);
      }
    };
    void backend.subscribe(({ snapshot }) => receive(snapshot)).then((unlisten) => {
      stop = unlisten;
      return backend.invoke("get_job", { job_id: job.id });
    }).then(receive, (error) => {
      clearTimeout(timeout);
      stop?.();
      reject(error);
    });
  });
}

test("settings, custom directory picker and mixed import provide predictable data", async () => {
  const app = createBackend();
  assert.deepEqual(await app.invoke("get_backend_info", {}), { ipc_version: IPC_VERSION, mode: "mock" });
  const initial = await app.invoke("get_settings", {});
  assert.equal(initial.output_directory, null);
  const root = await app.invoke("browse_directory", { path: null, purpose: "output" });
  assert.equal(root.entries[0].path, MOCK_PATHS.output);
  assert.equal((await app.invoke("browse_directory", { path: MOCK_PATHS.output, purpose: "output" })).writable, true);
  const discovery = await app.invoke("discover_inputs", { paths: [MOCK_PATHS.mixed, MOCK_PATHS.studio] });
  assert.deepEqual(discovery.inputs.map((entry) => entry.recommended_preset), ["lossless", "aac_low", "lossless"]);
  assert.equal(discovery.skipped, 1);
  assert.equal(discovery.issues[0].path, MOCK_PATHS.unreadable);
  const saved = await app.invoke("update_settings", {
    expected_revision: initial.revision,
    changes: { language: "en", automatic_preset: false, output_directory: MOCK_PATHS.output },
  });
  assert.deepEqual(await app.invoke("get_settings", {}), saved);
  await assert.rejects(app.invoke("update_settings", { expected_revision: initial.revision, changes: { language: "zh-CN" } }),
    { code: "stale_settings" });
  assert.equal((await plan(app, MOCK_PATHS.interlude)).plan.preset, "lossless");
  assert.equal((await plan(app, MOCK_PATHS.interlude, "aac_high")).plan.estimated_bytes, null);
});

test("batch event order, diagnostics and repeat submission share a stable job", async () => {
  const app = createBackend();
  const first = await plan(app, MOCK_PATHS.studio);
  const second = await plan(app, MOCK_PATHS.interlude);
  const events = [];
  const unlisten = await app.subscribe((event) => events.push(event));
  const request = exportRequest("mixed-batch", [first, second]);
  const started = await app.invoke("start_export", request);
  assert.equal(started.state, "queued");
  assert.equal((await app.invoke("start_export", request)).id, started.id);
  const completed = await waitFor(app, started, ({ state }) => state === "finished");
  unlisten();
  assert.deepEqual(completed.items.map(({ state }) => state), ["completed", "completed_with_warnings"]);
  assert.ok(events.some(({ snapshot }) => snapshot.items.some(({ state }) => state === "writing_tags")));
  assert.ok(events.every(({ ipc_version }, i) => ipc_version === IPC_VERSION &&
    (i === 0 || events[i - 1].snapshot.sequence < events[i].snapshot.sequence)));
  assert.equal((await app.invoke("list_jobs", {})).length, 1);
  const result = await app.invoke("get_result_details", { job_id: completed.id, plan_id: second.plan.id });
  assert.equal(result.simulated, true);
  assert.deepEqual(result.report.tags.missing, ["CUSTOM_NOTE"]);
  assert.equal(result.report.commands[0].executable, "mock-ffmpeg");
  assert.match(result.display_commands[0], /^mock-ffmpeg /);
  const opened = await app.invoke("open_output_directory", { job_id: completed.id });
  assert.equal(opened.path, MOCK_PATHS.output);
});

test("size prompts use the exact copy and stale approvals cannot authorize a new plan", async () => {
  const app = createBackend();
  const lossless = await plan(app, MOCK_PATHS.long, "lossless");
  assert.equal(lossless.confirmations[0].warning.message,
    '"Long session.flac"音频文件超出iTunes单份音频文件的200MB大小限制，我们建议你调整至有损模式。但你若坚持，我们也会为你转换。');
  const low = await plan(app, MOCK_PATHS.long, "aac_low");
  assert.equal(low.confirmations[0].warning.message,
    '"Long session.flac"音频文件超出iTunes单份音频文件的200MB大小限制，我们建议你调整至有损高压缩率模式。但你若坚持，我们也会为你转换。');
  const high = await plan(app, MOCK_PATHS.long, "aac_high");
  assert.equal(high.confirmations[0].warning.message,
    '"Long session.flac"音频文件超出iTunes单份音频文件的200MB大小限制，我们无法提供更多建议。但你若坚持，我们也会为你转换。');
  assert.equal(high.confirmations[0].warning.suggested_preset, null);
  await assert.rejects(app.invoke("start_export", exportRequest("old-plan", [low], low.confirmations)), { code: "stale_plan" });
  await assert.rejects(app.invoke("start_export", exportRequest("old-confirmation", [high], low.confirmations)), { code: "stale_confirmation" });
  await assert.rejects(app.invoke("start_export", exportRequest("missing", [high])), { code: "confirmation_required" });
  const precision = await plan(app, MOCK_PATHS.precision);
  assert.equal(precision.confirmations[0].warning.kind, "alac_precision");
  assert.deepEqual(precision.expected_changes, [{ field: "effective_bits", before: 32, after: 24 }]);
  const job = await app.invoke("start_export", exportRequest("precision", [precision], precision.confirmations));
  const end = await waitFor(app, job, ({ state }) => state === "finished");
  const result = await app.invoke("get_result_details", { job_id: end.id, plan_id: precision.plan.id });
  assert.equal(result.report.lossless, "degraded");
});

test("high compression can retry, and a confirmed oversized result still fails per file", async () => {
  const app = createBackend();
  const oversize = await plan(app, MOCK_PATHS.long, "aac_high");
  const retry = await plan(app, MOCK_PATHS.final, "aac_high");
  const job = await app.invoke("start_export", exportRequest("high", [oversize, retry], oversize.confirmations));
  const end = await waitFor(app, job, ({ state }) => state === "finished");
  assert.deepEqual(end.items.map(({ state }) => state), ["failed", "completed"]);
  const bad = await app.invoke("get_result_details", { job_id: job.id, plan_id: oversize.plan.id });
  const good = await app.invoke("get_result_details", { job_id: job.id, plan_id: retry.plan.id });
  assert.equal(bad.report.error.code, "size_target_unreachable");
  assert.equal(bad.report.output_path, null);
  assert.ok(bad.report.actual_bytes >= 200_000_000);
  assert.equal(good.report.attempts.length, 2);
  assert.ok(good.report.attempts[0].final_bytes >= 200_000_000);
  assert.ok(good.report.actual_bytes < 200_000_000);
});

test("final confirmation can allow, skip, and recover the paused snapshot", async () => {
  for (const choice of ["allow", "skip"]) {
    const app = createBackend();
    const concert = await plan(app, MOCK_PATHS.final, "lossless");
    assert.deepEqual(concert.confirmations, []);
    const job = await app.invoke("start_export", exportRequest("final-" + choice, [concert]));
    const pending = await waitFor(app, job, ({ state }) => state === "awaiting_confirmation");
    assert.deepEqual(await app.invoke("list_jobs", {}), [pending]);
    const warning = pending.items[0].confirmation;
    assert.equal(warning.phase, "final");
    assert.ok(warning.actual_bytes >= 200_000_000);
    await assert.rejects(app.invoke("resolve_confirmation", {
      job_id: job.id, confirmation: { ...decision(warning), revision: warning.revision + 1 },
    }), { code: "stale_confirmation" });
    await app.invoke("resolve_confirmation", { job_id: job.id, confirmation: decision(warning, choice) });
    const end = await waitFor(app, job, ({ state }) => state === "finished");
    assert.equal(end.items[0].state, choice === "allow" ? "completed_with_warnings" : "cancelled");
    assert.equal(end.items[0].output_path !== null, choice === "allow");
  }
});

test("cancelling a paused batch preserves committed outputs and emits one terminal state", async () => {
  const app = createBackend();
  const studio = await plan(app, MOCK_PATHS.studio);
  const concert = await plan(app, MOCK_PATHS.final);
  const job = await app.invoke("start_export", exportRequest("cancel-batch", [studio, concert]));
  const paused = await waitFor(app, job, ({ state }) => state === "awaiting_confirmation");
  const observed = [];
  const dispose = await app.subscribe(({ snapshot }) => observed.push(snapshot.state));
  const stop = await app.invoke("cancel_job", { job_id: job.id });
  assert.equal(stop.state, "cancelled");
  assert.deepEqual(stop.items.map(({ state }) => state), ["completed", "cancelled"]);
  assert.equal(stop.items[0].output_path, paused.items[0].output_path);
  assert.deepEqual(await app.invoke("cancel_job", { job_id: job.id }), stop);
  await new Promise((resolve) => setTimeout(resolve, 12));
  assert.deepEqual(await app.invoke("get_job", { job_id: job.id }), stop);
  assert.deepEqual(observed, ["cancelled"]);
  dispose();
});

test("desktop adapter envelopes requests, handles errors and filters event versions", async () => {
  const calls = [];
  let receive;
  let disposed = false;
  const backend = await connectDesktopBackend({
    async invoke(command, args) {
      calls.push([command, args]);
      if (command === "get_backend_info") {
        return { ipc_version: IPC_VERSION, mode: "desktop" };
      }
      throw { code: "job_not_found", message: "Missing job" };
    },
    async listen(event, callback) {
      assert.equal(event, JOB_EVENT);
      receive = callback;
      return () => { disposed = true; };
    },
  });
  await assert.rejects(backend.invoke("get_job", { job_id: "example" }), { code: "job_not_found" });
  assert.deepEqual(calls[1], ["get_job", { request: { ipc_version: 1, payload: { job_id: "example" } } }]);
  const events = [];
  const unlisten = await backend.subscribe((event) => events.push(event));
  const sample = { snapshot: { id: "example", sequence: 2 } };
  receive({ payload: { ipc_version: 2, ...sample } });
  receive({ payload: null });
  receive({ payload: { ipc_version: 1, ...sample } });
  unlisten();
  assert.equal(disposed, true);
  assert.equal(events.length, 1);
  await assert.rejects(connectDesktopBackend({ invoke: async () => ({ ipc_version: 2, mode: "desktop" }) }),
    { code: "ipc_version_mismatch" });
});

test("cleanup acts only on fixture-owned bytes and About marks unavailable build data", async () => {
  const app = createBackend();
  const before = await app.invoke("get_storage_usage", {});
  const result = await app.invoke("clean_storage", { categories: ["probe_cache", "runtime_cache"] });
  assert.equal(result.removed_bytes, before.categories[0].cleanable_bytes);
  assert.deepEqual(result.usage.categories[2], before.categories[2]);
  assert.equal((await app.invoke("clean_storage", { categories: ["probe_cache"] })).removed_bytes, 0);
  const about = await app.invoke("get_about", {});
  assert.equal(about.version, null);
  assert.equal(about.license, "GPL-3.0-or-later");
});

test("desktop file drops forward the native path list", async () => {
  const observed = [];
  let receive;
  let disposed = false;
  const backend = await connectDesktopBackend({
    invoke: async () => ({ ipc_version: IPC_VERSION, mode: "desktop" }),
    async listen(event, handler) {
      assert.equal(event, INPUT_DROP_EVENT);
      receive = handler;
      return () => { disposed = true; };
    },
  });
  const unlisten = await backend.subscribeInputDrop((paths) => observed.push(paths));
  receive({ payload: null });
  receive({ payload: { paths: [] } });
  receive({ payload: { paths: ["C:\\one.wav", 55] } });
  receive({ payload: { paths: ["C:\\样本.wav", "C:\\Audio"] } });
  unlisten();
  assert.deepEqual(observed, [["C:\\样本.wav", "C:\\Audio"]]);
  assert.equal(disposed, true);
});

test("native drag feedback only accepts boolean activity", async () => {
  let receive;
  let disposed = false;
  const backend = await connectDesktopBackend({
    invoke: async () => ({ ipc_version: IPC_VERSION, mode: "desktop" }),
    async listen(event, handler) {
      assert.equal(event, INPUT_DRAG_EVENT);
      receive = handler;
      return () => { disposed = true; };
    },
  });
  const states = [];
  const unlisten = await backend.subscribeInputDrag((active) => states.push(active));
  receive({ payload: null });
  receive({ payload: { active: "true" } });
  receive({ payload: { active: true } });
  receive({ payload: { active: false } });
  unlisten();
  assert.deepEqual(states, [true, false]);
  assert.equal(disposed, true);
});

const ipcSample = process.env.ITUNES_IPC_SAMPLE;
test("shared models match actual Rust CLI serialization", { skip: !ipcSample && "Set ITUNES_IPC_SAMPLE to a captured synthetic sample." }, async () => {
  const actual = JSON.parse(await readFile(ipcSample, "utf8"));
  assert.equal(actual.ipc_version, IPC_VERSION);
  const app = createBackend();
  const { plan: mocked } = await plan(app, MOCK_PATHS.studio);
  const job = await app.invoke("start_export", exportRequest("rust-parity", [{ plan: mocked }]));
  await waitFor(app, job, ({ state }) => state === "finished");
  const { report } = await app.invoke("get_result_details", { job_id: job.id, plan_id: mocked.id });
  const keys = (value) => Object.keys(value).sort();
  assert.deepEqual(keys(actual.source), keys(mocked.source));
  assert.deepEqual(keys(actual.source.audio), keys(mocked.source.audio));
  assert.deepEqual(keys(actual.plan), keys(mocked));
  assert.deepEqual(keys(actual.report), keys(report));
  assert.deepEqual(keys(actual.report.attempts[0]), keys(report.attempts[0]));
  assert.deepEqual(keys(actual.report.commands[0]), keys(report.commands[0]));
  assert.deepEqual(keys(actual.report.tags), keys(report.tags));
});
