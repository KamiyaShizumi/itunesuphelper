// SPDX-License-Identifier: GPL-3.0-or-later

import { useMemo } from "react";
import { getDictionary, interpolate, type Language } from "@/i18n/index.ts";
import { effectivePreset, type QueueEntry } from "@/state/useAppController.ts";
import type { Preset } from "@ipc/types.ts";
import { AppButton } from "./ui/AppButton.tsx";
import { AppSegmentedControl } from "./ui/AppSegmentedControl.tsx";
import { FolderIcon } from "./ui/Icons.tsx";

export interface ActionDockProps {
  queue: QueueEntry[];
  outputDirectory: string | null;
  planning: boolean;
  discovering: boolean;
  lang: Language;
  onBatchPreset: (preset: Preset) => void;
  onChangeOutputDir: () => void;
  onExport: () => void;
}

type TopMode = "lossless" | "lossy";
type LossyTier = "aac_low" | "aac_high";

export function ActionDock({
  queue,
  outputDirectory,
  planning,
  discovering,
  lang,
  onBatchPreset,
  onChangeOutputDir,
  onExport,
}: ActionDockProps) {
  const dict = getDictionary(lang);
  const effectiveSet = useMemo(() => new Set(queue.map(effectivePreset)), [queue]);
  const hasLossless = effectiveSet.has("lossless");
  const hasLow = effectiveSet.has("aac_low");
  const hasHigh = effectiveSet.has("aac_high");
  const hasLossy = hasLow || hasHigh;
  const isMixed = hasLossless && hasLossy;

  const topModeValue: TopMode | null =
    queue.length === 0 ? "lossless" : isMixed ? null : hasLossy ? "lossy" : "lossless";

  const lossyTierValue: LossyTier | null =
    hasLow && hasHigh ? null : hasHigh ? "aac_high" : hasLow ? "aac_low" : null;

  return (
    <footer className="action-dock">
      <div className="action-dock__controls">
        <span className="action-dock__label">{dict.queue.presetLabel}</span>
        <AppSegmentedControl<TopMode>
          ariaLabel={dict.queue.presetLabel}
          disabled={queue.length === 0}
          value={topModeValue}
          options={[
            { value: "lossless", label: dict.presets.losslessShort },
            { value: "lossy", label: dict.presets.lossyShort },
          ]}
          onChange={(mode) => onBatchPreset(mode === "lossless" ? "lossless" : "aac_low")}
        />

        {isMixed ? <span className="app-badge app-badge--accent">{dict.presets.mixed}</span> : null}

        {hasLossy ? (
          <AppSegmentedControl<LossyTier>
            ariaLabel={dict.queue.lossyTierLabel}
            value={lossyTierValue}
            options={[
              { value: "aac_low", label: dict.presets.aacLowShort },
              { value: "aac_high", label: dict.presets.aacHighShort },
            ]}
            onChange={(tier) => onBatchPreset(tier)}
          />
        ) : null}
      </div>

      <div className="action-dock__export">
        <button
          type="button"
          className="output-chip-btn"
          title={`${dict.queue.outputDirLabel}: ${outputDirectory ?? dict.queue.outputDirUnset}`}
          onClick={onChangeOutputDir}
        >
          <FolderIcon size={14} />
          <span className="output-chip__label">{dict.queue.outputDirLabel}</span>
          <span className="output-chip__path mono">
            {outputDirectory ?? dict.queue.outputDirUnset}
          </span>
          <span className="output-chip__action">{dict.queue.changeDir}</span>
        </button>

        <AppButton
          variant="primary"
          disabled={queue.length === 0 || planning || discovering}
          onClick={onExport}
        >
          {planning
            ? dict.queue.planning
            : queue.length === 0
              ? dict.queue.exportBtnEmpty
              : interpolate(dict.queue.exportBtn, { count: queue.length })}
        </AppButton>
      </div>
    </footer>
  );
}
