// SPDX-License-Identifier: GPL-3.0-or-later

import { useState } from "react";
import {
  extractFilename,
  formatBitrate,
  formatChannelLayout,
  formatCodecDisplay,
  formatDecimalBytes,
  formatDuration,
  formatSampleRate,
  getDictionary,
  interpolate,
  localizeError,
  type Language,
} from "@/i18n/index.ts";
import type { QueueEntry } from "@/state/useAppController.ts";
import type { Backend, Failure, JobItem, JobSnapshot, ResultDetails } from "@ipc/types.ts";
import { AppButton } from "./ui/AppButton.tsx";
import { ChevronDownIcon, ChevronRightIcon } from "./ui/Icons.tsx";

export interface CompletionPanelProps {
  backend: Backend;
  job: JobSnapshot;
  queue: QueueEntry[];
  resultDetails: Record<string, ResultDetails>;
  lang: Language;
  onBackToQueue: () => void;
  onError: (msg: string) => void;
}

const LIMIT_BYTES = 200_000_000;

function statusBadgeClass(state: JobItem["state"]): string {
  switch (state) {
    case "completed":
      return "app-badge app-badge--ok";
    case "completed_with_warnings":
      return "app-badge app-badge--warn";
    case "failed":
      return "app-badge app-badge--error";
    default:
      return "app-badge";
  }
}

export function CompletionPanel({
  backend,
  job,
  queue,
  resultDetails,
  lang,
  onBackToQueue,
  onError,
}: CompletionPanelProps) {
  const dict = getDictionary(lang);
  const [expandedItems, setExpandedItems] = useState<Record<string, boolean>>({});
  const [expandedCommands, setExpandedCommands] = useState<Record<string, boolean>>({});
  const [openedPath, setOpenedPath] = useState<string | null>(null);
  const [copiedKey, setCopiedKey] = useState<string | null>(null);

  const sourceMap = new Map(queue.map((q) => [q.source.id, q.source]));
  const detailsList = job.items
    .map((item) => resultDetails[item.plan_id])
    .filter((d): d is ResultDetails => Boolean(d));

  const strictSuccess = job.items.filter((i) => i.state === "completed").length;
  const withWarnings = job.items.filter((i) => i.state === "completed_with_warnings").length;
  const failed = job.items.filter((i) => i.state === "failed").length;
  const cancelled = job.items.filter((i) => i.state === "cancelled").length;

  const totalInputBytes = job.items.reduce(
    (sum, item) => sum + (sourceMap.get(item.source_id)?.bytes ?? 0),
    0,
  );
  const totalOutputBytes = detailsList.reduce(
    (sum, d) => sum + (d.report.output_path ? d.report.actual_bytes ?? 0 : 0),
    0,
  );

  const knownElapsed = detailsList
    .map((d) => d.elapsed_ms)
    .filter((ms): ms is number => ms !== null);
  const totalElapsedMs =
    knownElapsed.length > 0 && knownElapsed.length === detailsList.length
      ? knownElapsed.reduce((a, b) => a + b, 0)
      : null;

  const losslessItems = detailsList.filter((d) => d.report.lossless !== "not_applicable");
  const verifiedLossless = losslessItems.filter((d) => d.report.lossless === "verified").length;
  const degradedLossless = losslessItems.filter((d) => d.report.lossless === "degraded").length;
  const unverifiedLossless = losslessItems.filter((d) => d.report.lossless === "unverified").length;

  const underLimit = detailsList.filter(
    (d) => d.report.output_path !== null && d.report.actual_bytes !== null && d.report.actual_bytes < LIMIT_BYTES,
  ).length;
  const authorizedOversize = detailsList.filter(
    (d) =>
      d.report.output_path !== null &&
      d.report.actual_bytes !== null &&
      d.report.actual_bytes >= LIMIT_BYTES &&
      d.report.accepted_confirmations.includes("size_limit"),
  ).length;
  const highCompSizeFailed = detailsList.filter(
    (d) => d.report.error?.code === "size_target_unreachable",
  ).length;

  const tagIssueItems = detailsList.filter(
    (d) => (d.report.tags?.missing.length ?? 0) > 0 || (d.report.tags?.unverified.length ?? 0) > 0,
  ).length;

  const hasSimulated = detailsList.some((d) => d.simulated) || backend.mode === "mock";
  const allExpanded = job.items.length > 0 && job.items.every((i) => expandedItems[i.plan_id]);

  const heading =
    job.state === "cancelled"
      ? dict.completion.finishedCancelled
      : failed > 0
        ? dict.completion.finishedWithFailures
        : withWarnings > 0 || cancelled > 0
          ? dict.completion.finishedWithWarnings
          : dict.completion.finishedOk;

  const handleOpenOutput = async () => {
    try {
      const res = await backend.invoke("open_output_directory", { job_id: job.id });
      setOpenedPath(res.path);
    } catch (err) {
      onError(localizeError(err as Failure, lang));
    }
  };

  const handleCopy = async (key: string, text: string) => {
    try {
      await navigator.clipboard?.writeText(text);
      setCopiedKey(key);
      setTimeout(() => setCopiedKey((prev) => (prev === key ? null : prev)), 1800);
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
  };

  const toggleAllItems = () => {
    const nextVal = !allExpanded;
    const next: Record<string, boolean> = {};
    for (const item of job.items) {
      next[item.plan_id] = nextVal;
    }
    setExpandedItems(next);
  };

  return (
    <div className="completion-stack">
      {hasSimulated ? (
        <div className="app-banner app-banner--warn" role="status">
          <span>{dict.app.mockBanner}</span>
        </div>
      ) : null}

      <section className="panel-card">
        <div className="completion-header">
          <div>
            <h2 className="completion-header__title">{heading}</h2>
            <div className="completion-header__path mono">{job.output_directory}</div>
          </div>
          <div className="completion-header__actions">
            <AppButton variant="secondary" onClick={onBackToQueue}>
              {dict.completion.backToQueue}
            </AppButton>
            <AppButton variant="primary" onClick={() => void handleOpenOutput()}>
              {dict.completion.openOutputDir}
            </AppButton>
          </div>
        </div>

        {openedPath ? (
          <div className="app-banner" role="status">
            <span>{interpolate(dict.completion.openedPathNotice, { path: openedPath })}</span>
          </div>
        ) : null}

        <div className="audit-strip num">
          <div className="audit-strip__outcomes">
            <span className={strictSuccess > 0 ? "app-badge app-badge--ok" : "app-badge"}>
              {dict.completion.stats.strictSuccess}: {strictSuccess}
            </span>
            <span className={withWarnings > 0 ? "app-badge app-badge--warn" : "app-badge"}>
              {dict.completion.stats.withWarnings}: {withWarnings}
            </span>
            <span className={failed > 0 ? "app-badge app-badge--error" : "app-badge"}>
              {dict.completion.stats.failed}: {failed}
            </span>
            <span className="app-badge">
              {dict.completion.stats.cancelled}: {cancelled}
            </span>
          </div>
          <div className="audit-strip__totals">
            <span>
              {dict.completion.stats.inputTotal}: <strong>{formatDecimalBytes(totalInputBytes, lang)}</strong>
              {" → "}
              {dict.completion.stats.outputTotal}: <strong>{formatDecimalBytes(totalOutputBytes, lang)}</strong>
            </span>
            <span>
              {dict.completion.stats.elapsed}:{" "}
              <strong>{totalElapsedMs !== null ? `${(totalElapsedMs / 1000).toFixed(2)} s` : dict.app.notProvided}</strong>
            </span>
          </div>
        </div>

        <div className="summary-grid num">
          <div className="summary-stat">
            <span className="summary-stat__label">{dict.completion.stats.losslessSummary}</span>
            <span className="summary-stat__value">
              {losslessItems.length === 0
                ? dict.completion.stats.noLosslessItems
                : [`${verifiedLossless} ✓`, `${degradedLossless} ⚠`, `${unverifiedLossless} ?`]
                    .join(lang === "zh-CN" ? "、" : ", ")}
            </span>
          </div>
          <div className="summary-stat">
            <span className="summary-stat__label">{dict.completion.stats.tagSummary}</span>
            <span className="summary-stat__value">
              {tagIssueItems === 0
                ? dict.completion.stats.allTagsOk
                : interpolate(dict.completion.stats.tagIssuesCount, { count: tagIssueItems })}
            </span>
          </div>
          <div className="summary-stat">
            <span className="summary-stat__label">{dict.completion.stats.size200mb}</span>
            <span className="summary-stat__value">
              {[
                interpolate(dict.completion.stats.underLimit, { count: underLimit }),
                authorizedOversize > 0
                  ? interpolate(dict.completion.stats.oversizedAuthorized, { count: authorizedOversize })
                  : null,
                highCompSizeFailed > 0
                  ? interpolate(dict.completion.stats.highCompFailed, { count: highCompSizeFailed })
                  : null,
              ]
                .filter(Boolean)
                .join(lang === "zh-CN" ? "、" : ", ")}
            </span>
          </div>
        </div>
      </section>

      {job.items.length > 0 ? (
        <div className="completion-list-bar">
          <span className="completion-list-bar__count num">
            {interpolate(dict.queue.countLabel, { count: job.items.length })}
          </span>
          <AppButton size="sm" variant="ghost" onClick={toggleAllItems}>
            {allExpanded ? dict.completion.collapseAll : dict.completion.expandAll}
          </AppButton>
        </div>
      ) : null}

      <section className="completion-items">
        {job.items.map((item) => {
          const detail = resultDetails[item.plan_id];
          const source = sourceMap.get(item.source_id);
          const filename = source ? extractFilename(source.path) : item.source_id;
          const isOpen = Boolean(expandedItems[item.plan_id]);
          const isCmdOpen = Boolean(expandedCommands[item.plan_id]);
          const report = detail?.report;

          const inputAudio = report?.input_audio;
          const outputAudio = report?.output_audio;
          const bitsDegraded =
            inputAudio?.effective_bits != null &&
            outputAudio?.effective_bits != null &&
            outputAudio.effective_bits < inputAudio.effective_bits;

          return (
            <div key={item.plan_id} className="result-item">
              <button
                type="button"
                className="result-item__header"
                aria-expanded={isOpen}
                onClick={() =>
                  setExpandedItems((prev) => ({ ...prev, [item.plan_id]: !prev[item.plan_id] }))
                }
              >
                <span className="result-item__title-wrap">
                  {isOpen ? <ChevronDownIcon /> : <ChevronRightIcon />}
                  <span className="result-item__name">{filename}</span>
                </span>
                <span className="result-item__badges">
                  {report ? (
                    <span className="app-badge num">{formatDecimalBytes(report.actual_bytes, lang)}</span>
                  ) : null}
                  {report && report.lossless !== "not_applicable" ? (
                    <span className={report.lossless === "verified" ? "app-badge app-badge--ok" : "app-badge app-badge--warn"}>
                      {dict.completion.losslessLabels[report.lossless]}
                    </span>
                  ) : null}
                  <span className={statusBadgeClass(item.state)}>{dict.job.stages[item.state]}</span>
                  <span className="result-item__toggle-text">
                    {isOpen ? dict.completion.collapseDetails : dict.completion.expandDetails}
                  </span>
                </span>
              </button>

              {isOpen && report ? (
                <div className="result-item__details">
                  <div className="comparison-table-wrap">
                    <table className="comparison-table num">
                      <thead>
                        <tr>
                          <th>{dict.completion.comparisonColumns.param}</th>
                          <th>{dict.completion.comparisonColumns.input}</th>
                          <th>{dict.completion.comparisonColumns.output}</th>
                        </tr>
                      </thead>
                      <tbody>
                        <tr>
                          <td>{dict.completion.paramRows.codec}</td>
                          <td>{formatCodecDisplay(report.input_audio)}</td>
                          <td>{outputAudio ? formatCodecDisplay(outputAudio) : dict.app.notProvided}</td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.sampleRate}</td>
                          <td>{formatSampleRate(report.input_audio.sample_rate)}</td>
                          <td>{outputAudio ? formatSampleRate(outputAudio.sample_rate) : dict.app.notProvided}</td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.bitDepth}</td>
                          <td>{report.input_audio.effective_bits !== null ? `${report.input_audio.effective_bits}-bit` : dict.app.unknown}</td>
                          <td className={bitsDegraded ? "cell-warn" : undefined}>
                            {outputAudio
                              ? outputAudio.effective_bits !== null
                                ? `${outputAudio.effective_bits}-bit`
                                : dict.app.notProvided
                              : dict.app.notProvided}
                          </td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.channels}</td>
                          <td>{formatChannelLayout(report.input_audio.channels, report.input_audio.channel_layout, lang)}</td>
                          <td>
                            {outputAudio
                              ? formatChannelLayout(outputAudio.channels, outputAudio.channel_layout, lang)
                              : dict.app.notProvided}
                          </td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.bitrate}</td>
                          <td>{formatBitrate(report.input_audio.bitrate, lang)}</td>
                          <td>{outputAudio ? formatBitrate(outputAudio.bitrate, lang) : dict.app.notProvided}</td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.duration}</td>
                          <td>{formatDuration(report.input_audio.duration_seconds, lang)}</td>
                          <td>{outputAudio ? formatDuration(outputAudio.duration_seconds, lang) : dict.app.notProvided}</td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.samples}</td>
                          <td>{report.input_samples_per_channel?.toLocaleString() ?? dict.app.unknown}</td>
                          <td>{report.output_samples_per_channel?.toLocaleString() ?? dict.app.unknown}</td>
                        </tr>
                        <tr>
                          <td>{dict.completion.paramRows.fileSize}</td>
                          <td>{source ? formatDecimalBytes(source.bytes, lang, true) : dict.app.unknown}</td>
                          <td>
                            {formatDecimalBytes(report.actual_bytes, lang, true)}
                            {report.estimated_bytes !== null
                              ? ` (${dict.completion.fields.estimatedBytes}: ${formatDecimalBytes(report.estimated_bytes, lang)})`
                              : ""}
                          </td>
                        </tr>
                      </tbody>
                    </table>
                  </div>

                  <div className="detail-grid num">
                    <div className="detail-kv">
                      <span className="detail-kv__k">{dict.completion.fields.strategy}</span>
                      <span className="detail-kv__v">
                        {report.attempts[0]
                          ? dict.completion.strategyLabels[report.attempts[0].strategy]
                          : dict.app.notProvided}
                      </span>
                    </div>
                    <div className="detail-kv">
                      <span className="detail-kv__k">{dict.completion.fields.toolsVersion}</span>
                      <span className="detail-kv__v mono">{report.tools_version}</span>
                    </div>
                    <div className="detail-kv">
                      <span className="detail-kv__k">{dict.completion.fields.losslessStatus}</span>
                      <span className="detail-kv__v">{dict.completion.losslessLabels[report.lossless]}</span>
                    </div>
                    {report.tags ? (
                      <div className="detail-kv">
                        <span className="detail-kv__k">{dict.completion.fields.tagStatus}</span>
                        <span className="detail-kv__v">
                          {interpolate(dict.completion.tagSummaryValue, {
                            texts: report.tags.preserved_text_values,
                            covers: report.tags.preserved_covers,
                          })}
                          {report.tags.missing.length > 0 ? (
                            <div className="text-warn">
                              {interpolate(dict.completion.tagMissing, { items: report.tags.missing.join(", ") })}
                            </div>
                          ) : null}
                          {report.tags.unverified.length > 0 ? (
                            <div className="text-warn">
                              {interpolate(dict.completion.tagUnverified, { items: report.tags.unverified.join(", ") })}
                            </div>
                          ) : null}
                        </span>
                      </div>
                    ) : null}
                  </div>

                  {report.accepted_confirmations.length > 0 ? (
                    <div className="detail-kv">
                      <span className="detail-kv__k">{dict.completion.fields.acceptedConfirmations}</span>
                      <div className="badge-row">
                        {report.accepted_confirmations.map((kind) => (
                          <span key={kind} className="app-badge app-badge--warn">
                            {dict.completion.confirmationLabels[kind]}
                          </span>
                        ))}
                      </div>
                    </div>
                  ) : null}

                  {report.attempts.length > 0 ? (
                    <div className="detail-kv num">
                      <span className="detail-kv__k">{dict.completion.fields.attempts}</span>
                      <table className="comparison-table comparison-table--compact">
                        <thead>
                          <tr>
                            <th>{dict.completion.attemptColumns.attempt}</th>
                            <th>{dict.completion.attemptColumns.strategy}</th>
                            <th>{dict.completion.attemptColumns.bitrate}</th>
                            <th>{dict.completion.attemptColumns.bytes}</th>
                            <th>{dict.completion.attemptColumns.limit}</th>
                          </tr>
                        </thead>
                        <tbody>
                          {report.attempts.map((att) => (
                            <tr key={att.number}>
                              <td>#{att.number}</td>
                              <td>{dict.completion.strategyLabels[att.strategy]}</td>
                              <td>{formatBitrate(att.target_bitrate, lang)}</td>
                              <td>{formatDecimalBytes(att.final_bytes, lang, true)}</td>
                              <td>
                                {att.final_bytes === null ? (
                                  dict.app.unknown
                                ) : att.final_bytes < LIMIT_BYTES ? (
                                  <span className="app-badge app-badge--ok">{dict.completion.withinLimit}</span>
                                ) : (
                                  <span className="app-badge app-badge--warn">{dict.completion.overLimit}</span>
                                )}
                              </td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  ) : null}

                  {report.output_path ? (
                    <div className="detail-path-row">
                      <div className="detail-kv" style={{ flex: 1, minWidth: 0 }}>
                        <span className="detail-kv__k">{dict.completion.fields.outputPath}</span>
                        <span className="detail-kv__v mono">{report.output_path}</span>
                      </div>
                      <AppButton
                        size="sm"
                        variant="ghost"
                        onClick={() => void handleCopy(`path:${item.plan_id}`, report.output_path!)}
                      >
                        {copiedKey === `path:${item.plan_id}` ? dict.app.copied : dict.completion.copyPath}
                      </AppButton>
                    </div>
                  ) : null}

                  {report.error ? (
                    <div className="app-banner app-banner--error">
                      <span>{localizeError(report.error, lang)}</span>
                    </div>
                  ) : null}

                  {report.warnings.length > 0 ? (
                    <div className="app-banner app-banner--warn">
                      <span>
                        {report.warnings
                          .map((w) =>
                            lang === "zh-CN" && w === "Simulated warning. Review the accepted confirmation."
                              ? "模拟提示：此文件包含已确认的例外项。"
                              : w,
                          )
                          .join(lang === "zh-CN" ? "、" : ", ")}
                      </span>
                    </div>
                  ) : null}

                  <div>
                    <AppButton
                      size="sm"
                      variant="secondary"
                      aria-expanded={isCmdOpen}
                      onClick={() =>
                        setExpandedCommands((prev) => ({
                          ...prev,
                          [item.plan_id]: !prev[item.plan_id],
                        }))
                      }
                    >
                      {isCmdOpen ? dict.completion.collapseCommands : dict.completion.expandCommands}
                    </AppButton>

                    {isCmdOpen ? (
                      <div className="cmd-panel">
                        {detail.display_commands.length === 0 ? (
                          <div className="cmd-empty">{dict.completion.noCommandsExecuted}</div>
                        ) : (
                          detail.display_commands.map((cmd, idx) => {
                            const rec = report.commands[idx];
                            return (
                              <div key={idx} className="cmd-entry">
                                <div className="cmd-card">
                                  <div className="cmd-card__head">
                                    <span className="cmd-card__label mono">
                                      {rec?.executable ?? "ffmpeg"}
                                    </span>
                                    {idx === 0 ? (
                                      <AppButton
                                        size="sm"
                                        variant="ghost"
                                        onClick={() =>
                                          void handleCopy(`cmd:${item.plan_id}`, detail.display_commands.join("\n"))
                                        }
                                      >
                                        {copiedKey === `cmd:${item.plan_id}` ? dict.app.copied : dict.app.copy}
                                      </AppButton>
                                    ) : null}
                                  </div>
                                  <div className="cmd-box">{cmd}</div>
                                </div>
                                {rec ? (
                                  <div className="cmd-meta num">
                                    <span
                                      className={
                                        rec.exit_code === 0 ? "app-badge app-badge--ok" : "app-badge app-badge--error"
                                      }
                                    >
                                      {dict.completion.fields.exitCode}: {rec.exit_code ?? dict.app.unknown}
                                    </span>
                                    {rec.stderr ? (
                                      <span className="cmd-stderr">
                                        {dict.completion.fields.stderr}
                                        {rec.stderr_truncated ? dict.completion.fields.stderrTruncated : ""}:{" "}
                                        <span className="mono">{rec.stderr}</span>
                                      </span>
                                    ) : null}
                                  </div>
                                ) : null}
                              </div>
                            );
                          })
                        )}
                      </div>
                    ) : null}
                  </div>
                </div>
              ) : null}
            </div>
          );
        })}
      </section>
    </div>
  );
}
