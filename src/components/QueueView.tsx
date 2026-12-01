// SPDX-License-Identifier: GPL-3.0-or-later

import { useRef, useState, type DragEvent } from "react";
import {
  extractFilename,
  formatAudioSummary,
  formatCodecDisplay,
  formatDecimalBytes,
  formatTagsAndCovers,
  getDictionary,
  interpolate,
  localizeError,
  type Language,
} from "@/i18n/index.ts";
import type { DiscoveryNotice, QueueEntry } from "@/state/useAppController.ts";
import { MOCK_PATHS } from "@ipc/mock.ts";
import type { Backend, Preset } from "@ipc/types.ts";
import iconPng from "../../art/icon/final/icon.png";
import { AppButton } from "./ui/AppButton.tsx";
import { AppDropdown } from "./ui/AppDropdown.tsx";
import { CloseIcon } from "./ui/Icons.tsx";

export interface QueueViewProps {
  backendMode: Backend["mode"];
  queue: QueueEntry[];
  discoveryNotice: DiscoveryNotice | null;
  lang: Language;
  onDismissNotice: () => void;
  onOpenInputBrowser: () => void;
  onDiscoverPaths: (paths: string[]) => void;
  onSetItemPreset: (sourceId: string, preset: Preset | null) => void;
  onRemoveItem: (sourceId: string) => void;
  onClearQueue: () => void;
  onRestoreAuto: () => void;
}

type PresetChoice = Preset | "auto";

function extractDroppedPaths(event: DragEvent<HTMLElement>): { paths: string[]; hadFilesWithoutPaths: boolean } {
  const paths: string[] = [];
  let hadFilesWithoutPaths = false;
  const files = event.dataTransfer?.files;
  if (files && files.length > 0) {
    for (const file of Array.from(files)) {
      const maybePath = (file as File & { path?: string }).path;
      if (maybePath) {
        paths.push(maybePath);
      } else {
        hadFilesWithoutPaths = true;
      }
    }
  }
  const uriList = event.dataTransfer?.getData("text/uri-list") || event.dataTransfer?.getData("text/plain");
  if (paths.length === 0 && uriList) {
    for (const line of uriList.split(/\r?\n/)) {
      const trimmed = line.trim();
      if (trimmed && !trimmed.startsWith("#")) {
        paths.push(trimmed.startsWith("file:///") ? decodeURIComponent(trimmed.slice(8)) : trimmed);
        hadFilesWithoutPaths = false;
      }
    }
  }
  return { paths, hadFilesWithoutPaths };
}

export function QueueView({
  backendMode,
  queue,
  discoveryNotice,
  lang,
  onDismissNotice,
  onOpenInputBrowser,
  onDiscoverPaths,
  onSetItemPreset,
  onRemoveItem,
  onClearQueue,
  onRestoreAuto,
}: QueueViewProps) {
  const dict = getDictionary(lang);
  const [dragActive, setDragActive] = useState(false);
  const [dropHintNotice, setDropHintNotice] = useState<string | null>(null);
  const dragDepthRef = useRef(0);
  const hasManual = queue.some((q) => q.manualPreset !== null);

  const handleDragEnter = (event: DragEvent<HTMLElement>) => {
    event.preventDefault();
    dragDepthRef.current += 1;
    setDragActive(true);
  };

  const handleDragOver = (event: DragEvent<HTMLElement>) => {
    event.preventDefault();
  };

  const handleDragLeave = () => {
    dragDepthRef.current = Math.max(0, dragDepthRef.current - 1);
    if (dragDepthRef.current === 0) {
      setDragActive(false);
    }
  };

  const handleDrop = (event: DragEvent<HTMLElement>) => {
    event.preventDefault();
    dragDepthRef.current = 0;
    setDragActive(false);
    const { paths, hadFilesWithoutPaths } = extractDroppedPaths(event);
    if (paths.length > 0) {
      setDropHintNotice(null);
      onDiscoverPaths(paths);
    } else if (hadFilesWithoutPaths) {
      setDropHintNotice(dict.queue.browserDropUnsupported);
    }
  };

  const noticeEl = (
    <>
      {dropHintNotice ? (
        <div className="app-banner app-banner--warn" role="status">
          <span>{dropHintNotice}</span>
          <AppButton variant="ghost" size="sm" onClick={() => setDropHintNotice(null)}>
            {dict.app.dismiss}
          </AppButton>
        </div>
      ) : null}
      {discoveryNotice ? (
        <div className="app-banner app-banner--warn" role="status">
          <div className="app-banner__body">
            {discoveryNotice.skipped > 0 ? (
              <span>{interpolate(dict.queue.skippedNotice, { count: discoveryNotice.skipped })}</span>
            ) : null}
            {discoveryNotice.issues.length > 0 ? (
              <div>
                <strong>{dict.queue.issuesTitle}</strong>
                <ul className="app-banner__list">
                  {discoveryNotice.issues.map((issue) => (
                    <li key={issue.path}>
                      <span className="mono">{issue.path}</span> — {localizeError(issue.error, lang)}
                    </li>
                  ))}
                </ul>
              </div>
            ) : null}
          </div>
          <AppButton variant="ghost" size="sm" onClick={onDismissNotice}>
            {dict.app.dismiss}
          </AppButton>
        </div>
      ) : null}
    </>
  );

  if (queue.length === 0) {
    return (
      <>
        {noticeEl}
        <section
          className={dragActive ? "drop-well drop-well--active" : "drop-well"}
          onDragEnter={handleDragEnter}
          onDragOver={handleDragOver}
          onDragLeave={handleDragLeave}
          onDrop={handleDrop}
          aria-label={dict.queue.emptyTitle}
        >
          <img src={iconPng} alt="" className="drop-well__icon" />
          <h2 className="drop-well__title">{dict.queue.emptyTitle}</h2>
          <p className="drop-well__desc">{dict.queue.emptyDesc}</p>
          <div className="drop-well__actions">
            <AppButton variant="primary" onClick={onOpenInputBrowser}>
              {dict.queue.addFilesOrFolders}
            </AppButton>
          </div>
          {backendMode === "mock" ? (
            <div className="mock-strip">
              <span>{dict.queue.mockQuickLoad}</span>
              <AppButton size="sm" variant="ghost" onClick={() => onDiscoverPaths([MOCK_PATHS.mixed])}>
                {dict.queue.mockMixed}
              </AppButton>
              <AppButton size="sm" variant="ghost" onClick={() => onDiscoverPaths([MOCK_PATHS.limits])}>
                {dict.queue.mockLimits}
              </AppButton>
              <AppButton size="sm" variant="ghost" onClick={() => onDiscoverPaths([MOCK_PATHS.final])}>
                {dict.queue.mockSingle}
              </AppButton>
            </div>
          ) : null}
        </section>
      </>
    );
  }

  const presetOptions: { value: PresetChoice; label: string }[] = [
    { value: "auto", label: dict.presets.autoOption },
    { value: "lossless", label: dict.presets.lossless },
    { value: "aac_low", label: dict.presets.aac_low },
    { value: "aac_high", label: dict.presets.aac_high },
  ];

  return (
    <>
      {noticeEl}
      <div
        className={dragActive ? "queue-toolbar queue-toolbar--drag" : "queue-toolbar"}
        onDragEnter={handleDragEnter}
        onDragOver={handleDragOver}
        onDragLeave={handleDragLeave}
        onDrop={handleDrop}
      >
        <div className="queue-toolbar__group">
          <AppButton size="sm" variant="secondary" onClick={onOpenInputBrowser}>
            {dict.queue.addFilesOrFolders}
          </AppButton>
          <span className="queue-toolbar__hint">{dict.queue.dropHint}</span>
        </div>
        <div className="queue-toolbar__group">
          <span className="app-badge num">{interpolate(dict.queue.countLabel, { count: queue.length })}</span>
          {hasManual ? (
            <AppButton size="sm" variant="ghost" onClick={onRestoreAuto}>
              {dict.queue.restoreAuto}
            </AppButton>
          ) : null}
          <AppButton size="sm" variant="ghost" onClick={onClearQueue}>
            {dict.queue.clearQueue}
          </AppButton>
        </div>
      </div>

      <div className="queue-table">
        <div className="queue-table-head" aria-hidden="true">
          <span>{dict.queue.columns.file}</span>
          <span>{dict.queue.columns.specs}</span>
          <span className="queue-table-head__right">{dict.queue.columns.sizeTags}</span>
          <span>{dict.queue.columns.preset}</span>
          <span />
        </div>

        <div className="queue-list" role="list">
          {queue.map((entry) => {
            const { source, recommendedPreset, manualPreset } = entry;
            const filename = extractFilename(source.path);
            const effective = manualPreset ?? recommendedPreset;
            const dropdownValue: PresetChoice = manualPreset ?? "auto";
            const kindBadgeClass =
              source.kind === "lossless"
                ? "app-badge app-badge--ok"
                : source.kind === "lossy"
                  ? "app-badge"
                  : "app-badge app-badge--warn";

            return (
              <div key={source.id} className="queue-row" role="listitem">
                <div className="queue-row__file">
                  <div className="queue-row__name" title={source.path}>
                    {filename}
                  </div>
                  <div className="queue-row__sub" title={source.relative_path}>
                    {source.relative_path}
                  </div>
                </div>

                <div className="queue-row__specs">
                  <div className="queue-row__specs-top">
                    <span className={kindBadgeClass}>{dict.sourceKind[source.kind]}</span>
                    <span className="queue-row__codec">{formatCodecDisplay(source.audio)}</span>
                  </div>
                  <div className="queue-row__specs-sub num">{formatAudioSummary(source.audio, lang)}</div>
                </div>

                <div className="queue-row__size num">
                  <div className="queue-row__size-val">{formatDecimalBytes(source.bytes, lang)}</div>
                  <div className="queue-row__size-tags">
                    {formatTagsAndCovers(source.tag_count, source.cover_count, lang)}
                  </div>
                </div>

                <div className="queue-row__preset">
                  <AppDropdown<PresetChoice>
                    ariaLabel={interpolate(dict.queue.presetFor, { name: filename })}
                    options={presetOptions}
                    value={dropdownValue}
                    displayLabel={dict.presets[effective]}
                    badge={manualPreset ? dict.presets.manualTag : dict.presets.autoTag}
                    badgeAccent={Boolean(manualPreset)}
                    onChange={(choice) => onSetItemPreset(source.id, choice === "auto" ? null : choice)}
                  />
                </div>

                <AppButton
                  size="sm"
                  variant="ghost"
                  iconOnly
                  aria-label={interpolate(dict.queue.removeItem, { name: filename })}
                  onClick={() => onRemoveItem(source.id)}
                >
                  <CloseIcon size={13} />
                </AppButton>
              </div>
            );
          })}
        </div>
      </div>
    </>
  );
}
