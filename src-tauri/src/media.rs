// SPDX-License-Identifier: GPL-3.0-or-later

use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

use crate::{
    model::{Audio, CommandRecord, Failure, Result, SourceKind, Strategy},
    process::{Cancellation, MediaTools, Tool, path_argument},
};

const DEMUXERS: &str =
    "aac,aiff,ape,asf,caf,dsf,flac,matroska,webm,mov,mp4,m4a,3gp,3g2,mj2,mp3,ogg,tta,w64,wav,wv";
const AUDIO_ENTRIES: &str = concat!(
    "stream=codec_name,codec_tag_string,codec_type,profile,sample_fmt,sample_rate,",
    "bits_per_sample,bits_per_raw_sample,channels,channel_layout,duration,bit_rate:",
    "stream_disposition=attached_pic:format=format_name,duration"
);

#[derive(Default, Deserialize)]
struct Stream {
    codec_name: Option<String>,
    codec_tag_string: Option<String>,
    codec_type: Option<String>,
    profile: Option<String>,
    sample_fmt: Option<String>,
    sample_rate: Option<String>,
    bits_per_sample: Option<u8>,
    bits_per_raw_sample: Option<String>,
    channels: Option<u32>,
    channel_layout: Option<String>,
    duration: Option<String>,
    bit_rate: Option<String>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
    #[serde(default)]
    disposition: Disposition,
}

#[derive(Default, Deserialize)]
struct Disposition {
    attached_pic: u8,
}

#[derive(Default, Deserialize)]
struct Format {
    format_name: Option<String>,
    duration: Option<String>,
    #[serde(default)]
    tags: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct ProbeOutput {
    #[serde(default)]
    streams: Vec<Stream>,
    #[serde(default)]
    format: Format,
    #[serde(default)]
    chapters: Vec<serde::de::IgnoredAny>,
}

pub(crate) struct Probe {
    pub audio: Audio,
    pub kind: SourceKind,
    pub is_mp4: bool,
    pub chapters: usize,
    pub picture_streams: usize,
    pub auxiliary_streams: usize,
    pub format_tags: BTreeMap<String, String>,
    pub stream_tags: BTreeMap<String, String>,
}

fn local_input() -> Vec<String> {
    ["-protocol_whitelist", "file", "-format_whitelist", DEMUXERS]
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(crate) fn probe(
    path: &Path,
    tools: &MediaTools,
    scratch: &Path,
    cancel: &Cancellation,
    audit: &mut Vec<CommandRecord>,
) -> Result<Probe> {
    let entries = format!("{AUDIO_ENTRIES}:stream_tags:format_tags:chapter=id");
    probe_entries(path, tools, scratch, cancel, audit, &entries)
}

pub(crate) fn probe_audio(
    path: &Path,
    tools: &MediaTools,
    scratch: &Path,
    cancel: &Cancellation,
    audit: &mut Vec<CommandRecord>,
) -> Result<Audio> {
    Ok(probe_entries(path, tools, scratch, cancel, audit, AUDIO_ENTRIES)?.audio)
}

fn probe_entries(
    path: &Path,
    tools: &MediaTools,
    scratch: &Path,
    cancel: &Cancellation,
    audit: &mut Vec<CommandRecord>,
    entries: &str,
) -> Result<Probe> {
    let mut args = vec!["-v".into(), "error".into()];
    args.extend(local_input());
    args.extend(["-show_entries", entries, "-of", "json", "-i"].map(str::to_owned));
    args.push(path_argument(path)?);
    let json = tools.capture(Tool::Probe, &args, scratch, cancel, audit)?;
    let mut result: ProbeOutput = serde_json::from_slice(&json)
        .map_err(|error| Failure::new("invalid_probe_output", error.to_string()))?;
    let is_audio = |stream: &Stream| stream.codec_type.as_deref() == Some("audio");
    let audio_index = result
        .streams
        .iter()
        .position(is_audio)
        .ok_or_else(|| Failure::new("no_audio", "The input has no audio stream."))?;
    let stream = result.streams.remove(audio_index);
    if result.streams.iter().any(is_audio) {
        return Err(Failure::new(
            "multiple_audio_streams",
            "The input has multiple audio streams.",
        ));
    }
    if ["enca", "drms"].contains(&stream.codec_tag_string.as_deref().unwrap_or_default()) {
        return Err(Failure::new(
            "encrypted_audio",
            "The media reports encrypted audio.",
        ));
    }
    let codec = stream
        .codec_name
        .filter(|value| value != "unknown")
        .ok_or_else(|| {
            Failure::new(
                "unknown_audio_codec",
                "The audio codec could not be identified.",
            )
        })?;
    let sample_rate = stream
        .sample_rate
        .as_deref()
        .and_then(|rate| rate.parse::<u32>().ok())
        .filter(|rate| *rate != 0)
        .ok_or_else(|| Failure::new("unknown_audio_rate", "The sampling rate is unavailable."))?;
    let channels = stream.channels.filter(|count| *count != 0).ok_or_else(|| {
        Failure::new(
            "unknown_audio_channels",
            "The audio channel count is unavailable.",
        )
    })?;
    let parse_duration = |value: Option<&str>| {
        value
            .and_then(|seconds| seconds.parse::<f64>().ok())
            .filter(|seconds| seconds.is_finite() && *seconds > 0.0)
    };
    let duration_seconds = parse_duration(stream.duration.as_deref())
        .or_else(|| parse_duration(result.format.duration.as_deref()));
    let kind = classify(&codec);
    let valid_bits = |bits: &u8| *bits > 0 && *bits <= 64;
    let integer_audio =
        kind != SourceKind::Lossy && !is_noninteger(&codec, stream.sample_fmt.as_deref());
    let effective_bits = if integer_audio {
        stream
            .bits_per_raw_sample
            .as_deref()
            .and_then(|bits| bits.parse().ok())
            .filter(valid_bits)
            .or(stream.bits_per_sample.filter(valid_bits))
    } else {
        None
    };
    let audio = Audio {
        codec,
        profile: stream.profile,
        sample_format: stream.sample_fmt,
        sample_rate,
        effective_bits,
        channels,
        channel_layout: stream.channel_layout.filter(|layout| layout != "unknown"),
        duration_seconds,
        bitrate: stream.bit_rate.and_then(|bitrate| bitrate.parse().ok()),
    };
    let picture_streams = result
        .streams
        .iter()
        .filter(|stream| stream.disposition.attached_pic == 1)
        .count();
    let is_mp4 = result
        .format
        .format_name
        .as_deref()
        .unwrap_or_default()
        .split(',')
        .any(|name| name == "m4a");
    Ok(Probe {
        audio,
        kind,
        is_mp4,
        chapters: result.chapters.len(),
        picture_streams,
        auxiliary_streams: result.streams.len() - picture_streams,
        format_tags: result.format.tags,
        stream_tags: stream.tags,
    })
}

fn classify(codec: &str) -> SourceKind {
    match codec {
        "pcm_alaw" | "pcm_mulaw" | "aac" | "aac_latm" | "mp2" | "mp3" | "opus" | "vorbis"
        | "ac3" | "eac3" | "amr_nb" | "amr_wb" | "wmav1" | "wmav2" | "wmapro" => SourceKind::Lossy,
        "alac" | "flac" | "ape" | "tta" | "wmalossless" => SourceKind::Lossless,
        codec if codec.starts_with("pcm_") => SourceKind::Lossless,
        _ => SourceKind::Unknown,
    }
}

pub(crate) fn is_noninteger(codec: &str, sample_format: Option<&str>) -> bool {
    codec.starts_with("dsd_")
        || sample_format.is_some_and(|value| value.starts_with("flt") || value.starts_with("dbl"))
}

pub(crate) fn normal_layout(audio: &Audio) -> Option<&str> {
    audio.channel_layout.as_deref().or(match audio.channels {
        1 => Some("mono"),
        2 => Some("stereo"),
        _ => None,
    })
}

fn input_args(path: &Path) -> Result<Vec<String>> {
    let mut args = [
        "-hide_banner",
        "-v",
        "error",
        "-nostdin",
        "-xerror",
        "-err_detect",
        "explode",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect::<Vec<_>>();
    args.extend(local_input());
    args.push("-i".into());
    args.push(path_argument(path)?);
    args.extend(
        [
            "-map",
            "0:a:0",
            "-map_metadata",
            "-1",
            "-map_chapters",
            "-1",
        ]
        .map(str::to_owned),
    );
    Ok(args)
}

pub(crate) fn encode_args(
    path: &Path,
    target: &Path,
    audio: &Audio,
    strategy: Strategy,
    bitrate: Option<u64>,
) -> Result<Vec<String>> {
    let mut args = input_args(path)?;
    match strategy {
        Strategy::CopyAudioStream => args.extend(["-c:a", "copy"].map(str::to_owned)),
        Strategy::EncodeAlac => {
            let format = if audio.effective_bits.is_some_and(|bits| bits <= 16) {
                "s16p"
            } else {
                "s32p"
            };
            args.extend(["-c:a", "alac", "-sample_fmt", format].map(str::to_owned));
        }
        Strategy::EncodeAac => {
            args.extend(["-c:a", "aac", "-profile:a", "aac_low", "-b:a"].map(str::to_owned));
            args.push(
                bitrate
                    .ok_or_else(|| Failure::new("invalid_plan", "AAC requires a target bitrate."))?
                    .to_string(),
            );
        }
    }
    // Default MP4 layout puts moov last, so metadata can be updated without moving the audio.
    args.extend(["-f", "ipod", "-n"].map(str::to_owned));
    args.push(path_argument(target)?);
    Ok(args)
}

pub(crate) struct Pcm {
    pub samples: u64,
    pub digest: Option<String>,
}

pub(crate) fn decode(
    path: &Path,
    audio: &Audio,
    exact_samples: bool,
    tools: &MediaTools,
    scratch: &Path,
    cancel: &Cancellation,
    audit: &mut Vec<CommandRecord>,
) -> Result<Pcm> {
    let mut args = input_args(path)?;
    let (bytes, digest, sample_bytes) = if exact_samples {
        // Binary64 retains every 32-bit integer PCM sample and every float32 value exactly.
        args.extend(["-c:a", "pcm_f64le", "-f", "f64le", "pipe:1"].map(str::to_owned));
        let (bytes, digest) = tools.digest(&args, scratch, cancel, audit)?;
        (bytes, Some(digest), 8)
    } else {
        // AAC still gets a full decode. Only its sample count is used in verification.
        args.extend(["-c:a", "pcm_s16le", "-f", "s16le", "pipe:1"].map(str::to_owned));
        let bytes = tools.count_pcm_bytes(&args, scratch, cancel, audit)?;
        (bytes, None, 2)
    };
    let frame_bytes = u64::from(audio.channels) * sample_bytes;
    if bytes == 0 || bytes % frame_bytes != 0 {
        return Err(Failure::new(
            "invalid_pcm",
            "Decoded PCM was empty or had an incomplete sample frame.",
        ));
    }
    Ok(Pcm {
        samples: bytes / frame_bytes,
        digest,
    })
}
