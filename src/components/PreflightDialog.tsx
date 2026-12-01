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
import type { PreflightState } from "@/state/useAppController.ts";
import type { Preset } from "@ipc/types.ts";
import { AppButton } from "./ui/AppButton.tsx";
import { AppDialog } from "./ui/AppDialog.tsx";

export interface PreflightDialogProps {
  preflight: PreflightState | null;
  planning: boolean;
  lang: Language;
  onClose: () => void;
  onSwitchSuggested: (sourceId: string, preset: Preset) => void;
  onSetDecision: (confirmationId: string, decision: "allow" | "skip") => void;
  onConfirmExport: () => void;
}

export function PreflightDialog({
  preflight,
  planning,
  lang,
  onClose,
  onSwitchSuggested,
  onSetDecision,
  onConfirmExport,
}: PreflightDialogProps) {
  const dict = getDictionary(lang);
  if (!preflight) return null;

  const { batch, decisions } = preflight;
  const allConfirmations = batch.plans.flatMap((p) => p.confirmations);
  const allDecided = allConfirmations.every((c) => decisions[c.confirmation_id] !== undefined);
  const pendingCount = allConfirmations.filter((c) => decisions[c.confirmation_id] === undefined).length;
  const passedCount = batch.plans.filter((p) => p.confirmations.length === 0).length;

  const skippedSourceIds = new Set<string>();
  for (const c of allConfirmations) {
    if (decisions[c.confirmation_id] === "skip") {
      skippedSourceIds.add(c.source_id);
    }
  }
  const exportCount = batch.plans.filter((p) => !skippedSourceIds.has(p.plan.source.id)).length;
  const skipCount = batch.plans.length - exportCount;

  const footer = (
    <>
      <span className="preflight-footer-status num">
        {pendingCount > 0
          ? interpolate(dict.preflight.pendingStatus, { pending: pendingCount, exportCount, skipCount })
          : interpolate(dict.preflight.summaryWillExport, { exportCount, skipCount })}
      </span>
      <AppButton variant="ghost" onClick={onClose}>
        {dict.app.cancel}
      </AppButton>
      <AppButton
        variant="primary"
        disabled={!allDecided || exportCount === 0 || planning}
        onClick={onConfirmExport}
      >
        {interpolate(dict.preflight.startExport, { count: exportCount })}
      </AppButton>
    </>
  );

  return (
    <AppDialog
      open={Boolean(preflight)}
      title={dict.preflight.title}
      size="lg"
      closeLabel={dict.app.close}
      onClose={onClose}
      footer={footer}
    >
      <p className="preflight-intro">{dict.preflight.intro}</p>

      {passedCount > 0 ? (
        <div className="app-banner app-banner--ok" role="status">
          <span>{interpolate(dict.preflight.passedOthers, { count: passedCount })}</span>
        </div>
      ) : null}

      {batch.issues.length > 0 ? (
        <div className="app-banner app-banner--error" role="alert">
          <div className="app-banner__body">
            <strong>{dict.preflight.issuesHeader}</strong>
            <ul className="app-banner__list">
              {batch.issues.map((issue) => (
                <li key={issue.source_id}>
                  {issue.source_id}: {localizeError(issue.error, lang)}
                </li>
              ))}
            </ul>
          </div>
        </div>
      ) : null}

      {batch.plans
        .filter((prepared) => prepared.confirmations.length > 0)
        .map((prepared) => {
          const { plan, expected_changes, confirmations } = prepared;
          const filename = extractFilename(plan.source.path);
          return confirmations.map((conf) => {
            const decision = decisions[conf.confirmation_id];
            const isSize = conf.warning.kind === "size_limit";
            const messageText = isSize
              ? formatSizeWarningMessage(filename, plan.preset, conf.warning, lang)
              : lang === "zh-CN" &&
                  conf.warning.message === "The mock ALAC output reduces decoded sample precision."
                ? "ALAC 编码会调整此文件的位深，无法与源文件逐样本完全一致。"
                : conf.warning.message;

            const itemClass =
              decision === "allow"
                ? "preflight-item preflight-item--decided"
                : decision === "skip"
                  ? "preflight-item preflight-item--skipped"
                  : "preflight-item preflight-item--pending";

            return (
              <div key={conf.confirmation_id} className={itemClass}>
                <div className="preflight-item__title">
                  <span>{filename}</span>
                  <span className="app-badge">{dict.presets[plan.preset]}</span>
                </div>

                <p className="preflight-item__msg">{messageText}</p>

                {isSize ? (
                  <div className="preflight-kv-grid num">
                    <div className="preflight-kv">
                      <span className="preflight-kv__k">{dict.preflight.estimatedSize}</span>
                      <strong className="preflight-kv__v">
                        {formatDecimalBytes(plan.estimated_bytes, lang, true)}
                      </strong>
                    </div>
                    <div className="preflight-kv">
                      <span className="preflight-kv__k">{dict.preflight.threshold}</span>
                      <strong className="preflight-kv__v">200,000,000 B (200 MB)</strong>
                    </div>
                  </div>
                ) : null}

                {isSize && plan.preset === "aac_high" ? (
                  <div className="preflight-note">{dict.preflight.highCompressionNote}</div>
                ) : null}

                {!isSize && expected_changes.length > 0 ? (
                  <div className="preflight-note">
                    <strong>{dict.preflight.expectedChanges}: </strong>
                    {expected_changes
                      .map(
                        (ch) =>
                          `${dict.preflight.fieldLabels[ch.field]}: ${ch.before ?? dict.app.unknown} → ${ch.after ?? dict.app.unknown}`,
                      )
                      .join(lang === "zh-CN" ? "、" : ", ")}
                    <div>{dict.preflight.precisionNote}</div>
                  </div>
                ) : null}

                <div className="preflight-item__actions">
                  {conf.warning.suggested_preset ? (
                    <AppButton
                      size="sm"
                      variant="primary"
                      disabled={planning}
                      onClick={() => onSwitchSuggested(plan.source.id, conf.warning.suggested_preset!)}
                    >
                      {dict.preflight.switchSuggested} ({dict.presets[conf.warning.suggested_preset]})
                    </AppButton>
                  ) : null}
                  <AppButton
                    size="sm"
                    variant={decision === "allow" ? "primary" : "secondary"}
                    onClick={() => onSetDecision(conf.confirmation_id, "allow")}
                  >
                    {dict.preflight.allowContinue}
                  </AppButton>
                  <AppButton
                    size="sm"
                    variant={decision === "skip" ? "danger" : "ghost"}
                    onClick={() => onSetDecision(conf.confirmation_id, "skip")}
                  >
                    {dict.preflight.skipFile}
                  </AppButton>
                  {decision ? (
                    <span className={decision === "allow" ? "app-badge app-badge--warn" : "app-badge"}>
                      {decision === "allow" ? dict.preflight.decisionAllowed : dict.preflight.decisionSkipped}
                    </span>
                  ) : null}
                </div>
              </div>
            );
          });
        })}

      {allConfirmations.some((c) => c.warning.kind === "size_limit") ? (
        <div className="preflight-footnote">{dict.preflight.limitExplain}</div>
      ) : null}
    </AppDialog>
  );
}
