// SPDX-License-Identifier: GPL-3.0-or-later

import {
  extractFilename,
  formatDecimalBytes,
  formatSizeWarningMessage,
  getDictionary,
  interpolate,
  localizeError,
  type Language,
} from "@/i18n/index.ts";
import { effectivePreset, type QueueEntry } from "@/state/useAppController.ts";
import type { JobItem, JobSnapshot, Preset, ScopedConfirmation } from "@ipc/types.ts";
import { AppButton } from "./ui/AppButton.tsx";
import { AppDialog } from "./ui/AppDialog.tsx";
import { AppProgressBar } from "./ui/AppProgressBar.tsx";

export interface ExportProgressViewProps {
  job: JobSnapshot;
  queue: QueueEntry[];
  cancelling: boolean;
  lang: Language;
  onCancel: () => void;
  onResolveFinal: (confirmation: ScopedConfirmation, decision: "allow" | "skip") => void;
}

function isTerminal(item: JobItem): boolean {
  return (
    item.state === "completed" ||
    item.state === "completed_with_warnings" ||
    item.state === "failed" ||
    item.state === "cancelled"
  );
}

function stageBadgeClass(state: JobItem["state"]): string {
  switch (state) {
    case "completed":
      return "app-badge app-badge--ok";
    case "completed_with_warnings":
    case "awaiting_final_confirmation":
      return "app-badge app-badge--warn";
    case "failed":
      return "app-badge app-badge--error";
    case "encoding":
    case "writing_tags":
    case "verifying":
    case "committing":
      return "app-badge app-badge--accent";
    default:
      return "app-badge";
  }
}

export function ExportProgressView({
  job,
  queue,
  cancelling,
  lang,
  onCancel,
  onResolveFinal,
}: ExportProgressViewProps) {
  const dict = getDictionary(lang);
  const doneCount = job.items.filter(isTerminal).length;
  const total = job.items.length;
  const waitingItem = job.items.find((i) => i.confirmation !== null);
  const waitingConfirmation = waitingItem?.confirmation ?? null;

  const sourceMap = new Map(queue.map((q) => [q.source.id, q]));

  const title = job.state === "awaiting_confirmation" ? dict.job.titleAwaiting : dict.job.titleRunning;

  const waitingSource = waitingConfirmation ? sourceMap.get(waitingConfirmation.source_id) : undefined;
  const waitingFilename = waitingSource ? extractFilename(waitingSource.source.path) : waitingConfirmation?.source_id ?? "";
  const waitingPreset: Preset = waitingSource ? effectivePreset(waitingSource) : "lossless";

  return (
    <div className="panel-card">
      <div className="completion-header">
        <div>
          <h2 className="completion-header__title">{title}</h2>
          <div className="completion-header__path num">
            {interpolate(dict.job.completedProgress, { done: doneCount, total })}
            {lang === "zh-CN" ? "，" : ", "}
            {dict.job.outputDir}{" "}
            <span className="mono">{job.output_directory}</span>
          </div>
        </div>
        <AppButton variant="danger" size="sm" disabled={cancelling} onClick={onCancel}>
          {cancelling ? dict.job.cancelling : dict.job.cancelJob}
        </AppButton>
      </div>

      <AppProgressBar ariaLabel={title} />

      <div className="queue-list" role="list">
        {job.items.map((item) => {
          const entry = sourceMap.get(item.source_id);
          const name = entry ? extractFilename(entry.source.path) : item.source_id;
          const preset = entry ? effectivePreset(entry) : null;
          return (
            <div key={item.plan_id} className="job-row" role="listitem">
              <div className="queue-row__file">
                <div className="queue-row__name">{name}</div>
                {item.error ? (
                  <div className="queue-row__sub text-error">{localizeError(item.error, lang)}</div>
                ) : null}
              </div>

              <div className="job-row__meta num">
                {preset ? <span className="app-badge">{dict.presets[preset]}</span> : null}
                {item.attempt > 1 ? (
                  <span className="app-badge">{interpolate(dict.job.attemptBadge, { n: item.attempt })}</span>
                ) : null}
              </div>

              <span className={stageBadgeClass(item.state)}>{dict.job.stages[item.state]}</span>
            </div>
          );
        })}
      </div>

      {waitingConfirmation ? (
        <AppDialog
          open={true}
          dismissible={false}
          title={dict.job.finalDialogTitle}
          closeLabel={dict.app.close}
          footer={
            <>
              <AppButton variant="ghost" onClick={() => onResolveFinal(waitingConfirmation, "skip")}>
                {dict.job.skipCommit}
              </AppButton>
              <AppButton variant="primary" onClick={() => onResolveFinal(waitingConfirmation, "allow")}>
                {dict.job.allowCommit}
              </AppButton>
            </>
          }
        >
          <div className="preflight-item__title">
            <span>{waitingFilename}</span>
            <span className="app-badge">{dict.presets[waitingPreset]}</span>
          </div>
          <p className="preflight-item__msg">
            {formatSizeWarningMessage(
              waitingFilename,
              waitingPreset,
              waitingConfirmation.warning,
              lang,
            )}
          </p>
          <div className="preflight-kv-grid num">
            <div className="preflight-kv">
              <span className="preflight-kv__k">{dict.job.actualSize}</span>
              <strong className="preflight-kv__v">
                {formatDecimalBytes(waitingConfirmation.actual_bytes, lang, true)}
              </strong>
            </div>
            <div className="preflight-kv">
              <span className="preflight-kv__k">{dict.preflight.threshold}</span>
              <strong className="preflight-kv__v">200,000,000 B (200 MB)</strong>
            </div>
          </div>
          <div className="preflight-footnote">{dict.preflight.limitExplain}</div>
        </AppDialog>
      ) : null}
    </div>
  );
}
