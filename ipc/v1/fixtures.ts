// SPDX-License-Identifier: GPL-3.0-or-later

import type { Preset, Source, Warning } from "./types.ts";

export const MOCK_PATHS = {
  input: "C:/Mock Audio",
  output: "C:/Mock Exports",
  mixed: "C:/Mock Audio/Mixed",
  limits: "C:/Mock Audio/Size limits",
  studio: "C:/Mock Audio/Mixed/Studio.wav",
  interlude: "C:/Mock Audio/Mixed/Interlude.mp3",
  precision: "C:/Mock Audio/Mixed/Studio 32-bit.wav",
  long: "C:/Mock Audio/Size limits/Long session.flac",
  final: "C:/Mock Audio/Size limits/Concert.flac",
  unreadable: "C:/Mock Audio/Mixed/Unreadable.wav",
} as const;

export interface Fixture {
  source: Source;
  automatic: Preset;
  cases: Partial<Record<Preset, FixtureCase>>;
}

export interface FixtureCase {
  estimate: number | null;
  final_bytes: number;
  preflight?: "size" | "precision";
  final_confirmation?: true;
  retry?: { target_bitrate: number; bytes: number };
  target_bitrate?: number;
  fails?: true;
  effective_bits?: number;
  missing_tag?: string;
}

const pcm = {
  codec: "pcm_s16le", profile: null, sample_format: "s16",
  sample_rate: 48_000, effective_bits: 16, channels: 2,
  channel_layout: "stereo", duration_seconds: 95, bitrate: 1_536_000,
};

const studio: Source = {
  id: "mock-studio", path: MOCK_PATHS.studio, relative_path: "Mixed/Studio.wav",
  bytes: 18_240_044, kind: "lossless", audio: pcm, tag_count: 0, cover_count: 0,
};

export const FIXTURES: readonly Fixture[] = [
  { source: studio, automatic: "lossless", cases: {} },
  {
    source: {
      ...studio, id: "mock-interlude", path: MOCK_PATHS.interlude, relative_path: "Mixed/Interlude.mp3",
      bytes: 2_280_600, kind: "lossy", tag_count: 5, cover_count: 1,
      audio: { ...pcm, codec: "mp3", sample_format: "fltp", effective_bits: null, bitrate: 192_000 },
    },
    automatic: "aac_low",
    cases: {
      lossless: { estimate: 27_420_000, final_bytes: 21_200_000, preflight: "precision", effective_bits: 24 },
      aac_low: { estimate: 3_811_221, final_bytes: 3_729_101, missing_tag: "CUSTOM_NOTE" },
      aac_high: { estimate: null, final_bytes: 1_155_804 },
    },
  },
  {
    source: {
      ...studio, id: "mock-precision", path: MOCK_PATHS.precision, relative_path: "Mixed/Studio 32-bit.wav",
      bytes: 36_480_044, audio: { ...pcm, codec: "pcm_s32le", sample_format: "s32", effective_bits: 32, bitrate: 3_072_000 },
    },
    automatic: "lossless",
    cases: { lossless: { estimate: 27_420_000, final_bytes: 21_200_000, preflight: "precision", effective_bits: 24 } },
  },
  {
    source: {
      ...studio, id: "mock-long-session", path: MOCK_PATHS.long, relative_path: "Size limits/Long session.flac",
      bytes: 1_524_101_000, tag_count: 12, cover_count: 1,
      audio: { ...pcm, codec: "flac", duration_seconds: 96_000, bitrate: 127_000 },
    },
    automatic: "lossless",
    cases: {
      lossless: { estimate: 1_531_000_000, final_bytes: 1_531_000_511, preflight: "size" },
      aac_low: { estimate: 3_850_300_000, final_bytes: 3_838_182_904, preflight: "size" },
      aac_high: {
        estimate: 211_300_000, final_bytes: 201_410_251, preflight: "size", fails: true,
        target_bitrate: 17_000,
        retry: { target_bitrate: 16_000, bytes: 211_300_000 },
      },
    },
  },
  {
    source: {
      ...studio, id: "mock-concert", path: MOCK_PATHS.final, relative_path: "Size limits/Concert.flac",
      bytes: 201_300_000, tag_count: 9, cover_count: 1,
      audio: { ...pcm, codec: "flac", duration_seconds: 18_000, bitrate: 89_400 },
    },
    automatic: "lossless",
    cases: {
      lossless: { estimate: 194_000_000, final_bytes: 201_100_004, final_confirmation: true },
      aac_low: { estimate: 720_000_000, final_bytes: 713_100_001, preflight: "size" },
      aac_high: {
        estimate: 198_100_000, final_bytes: 196_855_804,
        retry: { target_bitrate: 86_000, bytes: 202_300_415 },
      },
    },
  },
];

export const BASE_CASES: Record<Preset, FixtureCase> = {
  lossless: { estimate: 18_320_000, final_bytes: 12_411_004 },
  aac_low: { estimate: 3_811_221, final_bytes: 3_729_101 },
  aac_high: { estimate: 1_180_000, final_bytes: 1_155_804 },
};

const LIMIT_TEXT: Record<Preset, string> = {
  lossless: "我们建议你调整至有损模式。但你若坚持，我们也会为你转换。",
  aac_low: "我们建议你调整至有损高压缩率模式。但你若坚持，我们也会为你转换。",
  aac_high: "我们无法提供更多建议。但你若坚持，我们也会为你转换。",
};
const SUGGESTIONS: Record<Preset, Preset | null> = { lossless: "aac_low", aac_low: "aac_high", aac_high: null };

export function sizeWarning(source: Source, preset: Preset): Warning {
  const filename = source.path.slice(source.path.lastIndexOf("/") + 1);
  return {
    kind: "size_limit",
    message: '"' + filename + '"音频文件超出iTunes单份音频文件的200MB大小限制，' + LIMIT_TEXT[preset],
    suggested_preset: SUGGESTIONS[preset],
  };
}
