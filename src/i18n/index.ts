// SPDX-License-Identifier: GPL-3.0-or-later

import type { Audio, Failure, Preset, Warning } from "@ipc/types.ts";
import { en } from "./en.ts";
import { zhCN } from "./zh-CN.ts";

export type Language = "zh-CN" | "en";

export const dictionaries = {
  "zh-CN": zhCN,
  en,
} as const;

export function getDictionary(lang: Language) {
  return dictionaries[lang];
}

export function interpolate(template: string, vars: Record<string, string | number>): string {
  return template.replace(/\{(\w+)\}/g, (_, key: string) =>
    Object.prototype.hasOwnProperty.call(vars, key) ? String(vars[key]) : `{${key}}`,
  );
}

export function extractFilename(path: string): string {
  const normalized = path.replace(/\\/g, "/");
  const idx = normalized.lastIndexOf("/");
  return idx >= 0 ? normalized.slice(idx + 1) : normalized;
}

export function formatDecimalBytes(bytes: number | null, lang: Language, showExactNearLimit = false): string {
  const dict = getDictionary(lang);
  if (bytes === null) {
    return dict.app.unknown;
  }
  const exact = `${bytes.toLocaleString(lang === "zh-CN" ? "zh-CN" : "en-US")} B`;
  if (bytes < 1_000) {
    return exact;
  }
  let formatted: string;
  if (bytes < 1_000_000) {
    formatted = `${(bytes / 1_000).toFixed(1)} KB`;
  } else if (bytes < 1_000_000_000) {
    // Avoid misleadingly rounding 199,999,999 up to 200.00 MB
    const mb = bytes / 1_000_000;
    const str = bytes >= 199_990_000 && bytes < 200_000_000 ? mb.toFixed(6) : mb.toFixed(2);
    formatted = `${str} MB`;
  } else {
    formatted = `${(bytes / 1_000_000_000).toFixed(2)} GB`;
  }
  return showExactNearLimit ? `${formatted} (${exact})` : formatted;
}

export function formatBitrate(bps: number | null, lang: Language): string {
  if (bps === null) {
    return getDictionary(lang).app.unknown;
  }
  return `${Math.round(bps / 1_000)} kbps`;
}

export function formatSampleRate(hz: number): string {
  const khz = hz / 1_000;
  return Number.isInteger(khz) ? `${khz} kHz` : `${khz.toFixed(1)} kHz`;
}

export function formatDuration(seconds: number | null, lang: Language): string {
  if (seconds === null) {
    return getDictionary(lang).app.unknown;
  }
  const total = Math.max(0, Math.round(seconds));
  const hrs = Math.floor(total / 3600);
  const mins = Math.floor((total % 3600) / 60);
  const secs = total % 60;
  if (hrs > 0) {
    return `${hrs}:${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  }
  return `${mins}:${String(secs).padStart(2, "0")}`;
}

export function formatChannelLayout(channels: number, layout: string | null, lang: Language): string {
  if (layout === "mono" || channels === 1) {
    return lang === "zh-CN" ? "单声道" : "Mono";
  }
  if (layout === "stereo" || channels === 2) {
    return lang === "zh-CN" ? "立体声" : "Stereo";
  }
  return layout ? `${channels}ch (${layout})` : `${channels}ch`;
}

export function formatCodecDisplay(audio: Audio): string {
  const base = audio.codec.toUpperCase();
  if (audio.profile) {
    return `${base} (${audio.profile})`;
  }
  return audio.effective_bits !== null ? `${base} ${audio.effective_bits}-bit` : base;
}

export function formatAudioSummary(audio: Audio, lang: Language): string {
  const parts: string[] = [
    formatSampleRate(audio.sample_rate),
    formatChannelLayout(audio.channels, audio.channel_layout, lang),
  ];
  if (audio.bitrate !== null) {
    parts.push(formatBitrate(audio.bitrate, lang));
  }
  if (audio.duration_seconds !== null) {
    parts.push(formatDuration(audio.duration_seconds, lang));
  }
  return parts.join(lang === "zh-CN" ? "、" : ", ");
}

export function formatTagsAndCovers(tagCount: number, coverCount: number, lang: Language): string {
  const dict = getDictionary(lang);
  if (tagCount === 0 && coverCount === 0) {
    return dict.queue.noTags;
  }
  const parts: string[] = [];
  if (tagCount > 0) {
    parts.push(
      lang === "en" && tagCount === 1
        ? "1 tag"
        : interpolate(dict.queue.tagsCount, { count: tagCount }),
    );
  }
  if (coverCount > 0) {
    parts.push(
      lang === "en" && coverCount === 1
        ? "1 cover"
        : interpolate(dict.queue.coversCount, { count: coverCount }),
    );
  }
  return parts.join(lang === "zh-CN" ? "、" : ", ");
}

export function formatSizeWarningMessage(
  filename: string,
  preset: Preset,
  warning: Warning,
  lang: Language,
): string {
  if (lang === "zh-CN") {
    // Preserve exact SPEC §6 verbatim Chinese message from backend/spec
    return warning.message;
  }
  return interpolate(en.preflight.sizeLimitEnTemplate[preset], { filename });
}

export function localizeError(error: Failure, lang: Language): string {
  const dict = getDictionary(lang);
  const mapped = (dict.errors as Record<string, string>)[error.code];
  if (mapped) {
    return mapped;
  }
  return `[${error.code}] ${error.message}`;
}
