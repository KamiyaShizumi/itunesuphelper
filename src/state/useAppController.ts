// SPDX-License-Identifier: GPL-3.0-or-later

import { useCallback, useEffect, useRef, useState } from "react";
import { mergeJobSnapshot } from "@/backend/provider.ts";
import { localizeError, type Language } from "@/i18n/index.ts";
import type {
  Backend,
  ConfirmationDecision,
  Discovery,
  Failure,
  JobSnapshot,
  PlanBatch,
  PreparedPlan,
  Preset,
  ResultDetails,
  ScopedConfirmation,
  Settings,
  SettingsValues,
  Source,
} from "@ipc/types.ts";

export interface QueueEntry {
  source: Source;
  recommendedPreset: Preset;
  manualPreset: Preset | null;
}

export interface DiscoveryNotice {
  skipped: number;
  issues: Discovery["issues"];
}

export interface PreflightState {
  outputDirectory: string;
  batch: PlanBatch;
  decisions: Record<string, "allow" | "skip">;
}

export function effectivePreset(entry: QueueEntry): Preset {
  return entry.manualPreset ?? entry.recommendedPreset;
}

export function useAppController(backend: Backend, initialVersionError: Failure | null = null) {
  const [settings, setSettings] = useState<Settings>({
    revision: 0,
    language: "zh-CN",
    automatic_preset: true,
    output_directory: null,
  });
  const [ready, setReady] = useState(false);
  const [queue, setQueue] = useState<QueueEntry[]>([]);
  const [discoveryNotice, setDiscoveryNotice] = useState<DiscoveryNotice | null>(null);
  const [bannerError, setBannerError] = useState<string | null>(
    initialVersionError ? localizeError(initialVersionError, "zh-CN") : null,
  );
  const [planning, setPlanning] = useState(false);
  const [preflight, setPreflight] = useState<PreflightState | null>(null);
  const [activeJob, setActiveJob] = useState<JobSnapshot | null>(null);
  const [resultDetails, setResultDetails] = useState<Record<string, ResultDetails>>({});
  const [cancelling, setCancelling] = useState(false);
  const [browserState, setBrowserState] = useState<{
    open: boolean;
    purpose: "input" | "output";
    pendingExport: boolean;
  }>({ open: false, purpose: "input", pendingExport: false });
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [aboutOpen, setAboutOpen] = useState(false);

  const settingsRef = useRef(settings);
  settingsRef.current = settings;
  const queueRef = useRef(queue);
  queueRef.current = queue;

  const lang: Language = settings.language;

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  // Bootstrap: subscribe to job-event first, then fetch settings and list_jobs
  useEffect(() => {
    let active = true;
    let unlisten: (() => void) | null = null;

    async function init() {
      try {
        unlisten = await backend.subscribe(({ snapshot }) => {
          if (!active) return;
          setActiveJob((prev) => mergeJobSnapshot(prev, snapshot));
        });

        const [loadedSettings, jobs] = await Promise.all([
          backend.invoke("get_settings", {}),
          backend.invoke("list_jobs", {}),
        ]);
        if (!active) return;
        setSettings(loadedSettings);

        const resumable = [...jobs].reverse().find(
          (j) => j.state === "queued" || j.state === "running" || j.state === "awaiting_confirmation",
        );
        if (resumable) {
          setActiveJob((prev) => mergeJobSnapshot(prev, resumable));
        }
        setReady(true);
      } catch (error) {
        if (!active) return;
        setBannerError(localizeError(error as Failure, settingsRef.current.language));
        setReady(true);
      }
    }

    void init();
    return () => {
      active = false;
      unlisten?.();
    };
  }, [backend]);

  // Fetch ResultDetails automatically when activeJob reaches finished or cancelled
  useEffect(() => {
    if (!activeJob) return;
    if (activeJob.state !== "finished" && activeJob.state !== "cancelled") return;
    const jobId = activeJob.id;
    let cancelled = false;

    async function fetchDetails() {
      const missing = activeJob!.items.filter((item) => !resultDetails[item.plan_id]);
      if (missing.length === 0) return;
      const entries = await Promise.all(
        missing.map(async (item) => {
          try {
            const detail = await backend.invoke("get_result_details", {
              job_id: jobId,
              plan_id: item.plan_id,
            });
            return [item.plan_id, detail] as const;
          } catch {
            return null;
          }
        }),
      );
      if (cancelled) return;
      setResultDetails((prev) => {
        const next = { ...prev };
        for (const pair of entries) {
          if (pair) {
            next[pair[0]] = pair[1];
          }
        }
        return next;
      });
    }

    void fetchDetails();
    return () => {
      cancelled = true;
    };
  }, [activeJob, backend, resultDetails]);

  const discoverPaths = useCallback(
    async (paths: string[]) => {
      if (paths.length === 0) return;
      try {
        const res = await backend.invoke("discover_inputs", { paths });
        setQueue((prev) => {
          const map = new Map(prev.map((entry) => [entry.source.id, entry]));
          for (const item of res.inputs) {
            const existing = map.get(item.source.id);
            if (existing) {
              map.set(item.source.id, {
                ...existing,
                source: item.source,
                recommendedPreset: item.recommended_preset,
              });
            } else {
              map.set(item.source.id, {
                source: item.source,
                recommendedPreset: item.recommended_preset,
                manualPreset: null,
              });
            }
          }
          return Array.from(map.values());
        });
        if (res.skipped > 0 || res.issues.length > 0) {
          setDiscoveryNotice({ skipped: res.skipped, issues: res.issues });
        } else {
          setDiscoveryNotice(null);
        }
      } catch (error) {
        setBannerError(localizeError(error as Failure, settingsRef.current.language));
      }
    },
    [backend],
  );

  const updateSettings = useCallback(
    async (changes: Partial<SettingsValues>): Promise<Settings | null> => {
      try {
        const updated = await backend.invoke("update_settings", {
          expected_revision: settingsRef.current.revision,
          changes,
        });
        setSettings(updated);

        // If automatic_preset toggled, refresh backend recommendations for un-overridden items
        if (changes.automatic_preset !== undefined && queueRef.current.length > 0) {
          const paths = queueRef.current.map((q) => q.source.path);
          const refreshed = await backend.invoke("discover_inputs", { paths });
          const recMap = new Map(refreshed.inputs.map((i) => [i.source.id, i.recommended_preset]));
          setQueue((prev) =>
            prev.map((entry) => ({
              ...entry,
              recommendedPreset: recMap.get(entry.source.id) ?? entry.recommendedPreset,
            })),
          );
        }
        return updated;
      } catch (error) {
        const failure = error as Failure;
        if (failure.code === "stale_settings") {
          const fresh = await backend.invoke("get_settings", {});
          setSettings(fresh);
        }
        setBannerError(localizeError(failure, settingsRef.current.language));
        return null;
      }
    },
    [backend],
  );

  const submitExport = useCallback(
    async (plans: PreparedPlan[], decisions: Record<string, "allow" | "skip">) => {
      const skippedSourceIds = new Set<string>();
      for (const p of plans) {
        for (const c of p.confirmations) {
          if (decisions[c.confirmation_id] === "skip") {
            skippedSourceIds.add(p.plan.source.id);
          }
        }
      }
      const activePlans = plans.filter((p) => !skippedSourceIds.has(p.plan.source.id));
      if (activePlans.length === 0) {
        setPreflight(null);
        return;
      }

      const confirmations: ConfirmationDecision[] = activePlans.flatMap((p) =>
        p.confirmations.map((c) => ({
          plan_id: c.plan_id,
          revision: c.revision,
          confirmation_id: c.confirmation_id,
          decision: "allow" as const,
        })),
      );

      try {
        setResultDetails({});
        setCancelling(false);
        const requestId =
          typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
            ? crypto.randomUUID()
            : `req-${Date.now()}-${Math.random().toString(16).slice(2)}`;
        const snapshot = await backend.invoke("start_export", {
          request_id: requestId,
          plans: activePlans.map((p) => ({ plan_id: p.plan.id, revision: p.plan.revision })),
          confirmations,
        });
        setPreflight(null);
        setActiveJob((prev) => mergeJobSnapshot(prev, snapshot));
      } catch (error) {
        setBannerError(localizeError(error as Failure, settingsRef.current.language));
      }
    },
    [backend],
  );

  const runPreflight = useCallback(
    async (outputDirectory: string, overrideQueue?: QueueEntry[]) => {
      const items = overrideQueue ?? queueRef.current;
      if (items.length === 0) return;
      setPlanning(true);
      try {
        const batch = await backend.invoke("plan_export", {
          selections: items.map((entry) => ({
            source_id: entry.source.id,
            preset: entry.manualPreset,
          })),
          output_directory: outputDirectory,
        });

        const hasConfirmations = batch.plans.some((p) => p.confirmations.length > 0);
        if (!hasConfirmations && batch.issues.length === 0) {
          await submitExport(batch.plans, {});
        } else {
          setPreflight({
            outputDirectory,
            batch,
            decisions: {},
          });
        }
      } catch (error) {
        const failure = error as Failure;
        setBannerError(localizeError(failure, settingsRef.current.language));
        if (failure.code === "directory_unavailable") {
          setBrowserState({ open: true, purpose: "output", pendingExport: true });
        }
      } finally {
        setPlanning(false);
      }
    },
    [backend, submitExport],
  );

  const requestExport = useCallback(async () => {
    if (queueRef.current.length === 0) return;
    const dir = settingsRef.current.output_directory;
    if (!dir) {
      setBrowserState({ open: true, purpose: "output", pendingExport: true });
      return;
    }
    await runPreflight(dir);
  }, [runPreflight]);

  const setItemPreset = useCallback((sourceId: string, preset: Preset | null) => {
    setQueue((prev) =>
      prev.map((entry) => (entry.source.id === sourceId ? { ...entry, manualPreset: preset } : entry)),
    );
  }, []);

  const setBatchPreset = useCallback((preset: Preset) => {
    setQueue((prev) => prev.map((entry) => ({ ...entry, manualPreset: preset })));
  }, []);

  const restoreAutoPresets = useCallback(() => {
    setQueue((prev) => prev.map((entry) => ({ ...entry, manualPreset: null })));
  }, []);

  const removeQueueItem = useCallback((sourceId: string) => {
    setQueue((prev) => prev.filter((entry) => entry.source.id !== sourceId));
  }, []);

  const clearQueue = useCallback(() => {
    setQueue([]);
    setDiscoveryNotice(null);
  }, []);

  const switchPreflightSuggestedPreset = useCallback(
    async (sourceId: string, suggestedPreset: Preset) => {
      const nextQueue = queueRef.current.map((entry) =>
        entry.source.id === sourceId ? { ...entry, manualPreset: suggestedPreset } : entry,
      );
      setQueue(nextQueue);
      if (preflight) {
        await runPreflight(preflight.outputDirectory, nextQueue);
      }
    },
    [preflight, runPreflight],
  );

  const setPreflightDecision = useCallback((confirmationId: string, decision: "allow" | "skip") => {
    setPreflight((prev) =>
      prev ? { ...prev, decisions: { ...prev.decisions, [confirmationId]: decision } } : prev,
    );
  }, []);

  const confirmPreflightExport = useCallback(async () => {
    if (!preflight) return;
    await submitExport(preflight.batch.plans, preflight.decisions);
  }, [preflight, submitExport]);

  const resolveFinalConfirmation = useCallback(
    async (confirmation: ScopedConfirmation, decision: "allow" | "skip") => {
      if (!activeJob) return;
      try {
        const snapshot = await backend.invoke("resolve_confirmation", {
          job_id: activeJob.id,
          confirmation: {
            plan_id: confirmation.plan_id,
            revision: confirmation.revision,
            confirmation_id: confirmation.confirmation_id,
            decision,
          },
        });
        setActiveJob((prev) => mergeJobSnapshot(prev, snapshot));
      } catch (error) {
        setBannerError(localizeError(error as Failure, settingsRef.current.language));
      }
    },
    [activeJob, backend],
  );

  const cancelActiveJob = useCallback(async () => {
    if (!activeJob) return;
    setCancelling(true);
    try {
      const snapshot = await backend.invoke("cancel_job", { job_id: activeJob.id });
      setActiveJob((prev) => mergeJobSnapshot(prev, snapshot));
    } catch (error) {
      setBannerError(localizeError(error as Failure, settingsRef.current.language));
    } finally {
      setCancelling(false);
    }
  }, [activeJob, backend]);

  const dismissCompletedJob = useCallback(() => {
    setActiveJob(null);
    setResultDetails({});
  }, []);

  return {
    ready,
    settings,
    lang,
    queue,
    discoveryNotice,
    dismissDiscoveryNotice: () => setDiscoveryNotice(null),
    bannerError,
    dismissBannerError: () => setBannerError(null),
    setBannerError,
    planning,
    preflight,
    closePreflight: () => setPreflight(null),
    activeJob,
    resultDetails,
    cancelling,
    browserState,
    openInputBrowser: () => setBrowserState({ open: true, purpose: "input", pendingExport: false }),
    openOutputBrowser: (pendingExport = false) =>
      setBrowserState({ open: true, purpose: "output", pendingExport }),
    closeBrowser: () => setBrowserState((prev) => ({ ...prev, open: false, pendingExport: false })),
    settingsOpen,
    setSettingsOpen,
    aboutOpen,
    setAboutOpen,
    discoverPaths,
    updateSettings,
    requestExport,
    runPreflight,
    setItemPreset,
    setBatchPreset,
    restoreAutoPresets,
    removeQueueItem,
    clearQueue,
    switchPreflightSuggestedPreset,
    setPreflightDecision,
    confirmPreflightExport,
    resolveFinalConfirmation,
    cancelActiveJob,
    dismissCompletedJob,
  };
}
