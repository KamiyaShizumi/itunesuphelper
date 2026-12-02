// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

use sha2::{Digest, Sha256};

use crate::{
    media,
    metadata::Tags,
    model::{
        Attempt, Audio, Confirmation, ConfirmationKind, Discovery, DiscoveryIssue, ExportPlan,
        ExportReport, ExportState, Failure, LosslessVerification, MAX_HIGH_ATTEMPTS, Preset,
        Progress, Result, SIZE_LIMIT, Source, SourceKind, Stage, Strategy, Warning,
    },
    process::{Cancellation, MediaTools},
    storage::{self, checked_directory, checked_file, file_digest, io_error},
};

const MAX_SCAN_ENTRIES: usize = 10_000;
const MAX_SCAN_DEPTH: usize = 32;
const MAX_SELECTIONS: usize = 128;
const AAC_MIN_BITRATE_PER_CHANNEL: u64 = 8_000;
const MUX_RESERVE: u64 = 65_536;
pub(crate) const STAGE_MARKER: &str = ".itunes-stage-v1";
pub(crate) const STAGE_MARKER_CONTENT: &[u8] = b"iTunes Upload Helper audio staging v1\n";

pub struct AudioService {
    tools: MediaTools,
    scratch: PathBuf,
    #[cfg(test)]
    pub(crate) output_test_limit: Option<u64>,
}

impl AudioService {
    pub fn new(app_root: &Path, bin: &Path, media_pin: &Path) -> Result<Self> {
        let root = checked_directory(app_root)?;
        let scratch = storage::created_directory(&root, "temp".as_ref())?;
        let tools = MediaTools::load(bin, media_pin, &scratch)?;
        Ok(Self {
            tools,
            scratch,
            #[cfg(test)]
            output_test_limit: None,
        })
    }

    pub(crate) fn from_bundled_pin(root: &Path, media_bin: &Path, pin: &[u8]) -> Result<Self> {
        let scratch = storage::created_directory(root, "temp".as_ref())?;
        let tools = MediaTools::load_pin(media_bin, pin, &scratch)?;
        Ok(Self {
            tools,
            scratch,
            #[cfg(test)]
            output_test_limit: None,
        })
    }

    pub(crate) fn tools_version(&self) -> &str {
        &self.tools.version
    }

    fn output_reaches_limit(&self, bytes: u64) -> bool {
        #[cfg(test)]
        if let Some(limit) = self.output_test_limit {
            return bytes >= limit;
        }
        reaches_size_limit(bytes)
    }

    pub fn discover_inputs(&self, paths: &[PathBuf], cancel: &Cancellation) -> Result<Discovery> {
        if paths.is_empty() || paths.len() > MAX_SELECTIONS {
            return Err(Failure::new(
                "selection_limit",
                format!("Select 1 to {MAX_SELECTIONS} paths."),
            ));
        }
        let mut discoveries = Discovery::default();
        let mut visited = HashSet::new();
        let mut remaining = MAX_SCAN_ENTRIES;
        let mut candidates = Vec::new();
        for path in paths {
            cancel.check()?;
            let Some(name) = path.file_name() else {
                discoveries.issues.push(DiscoveryIssue {
                    path: path.clone(),
                    error: Failure::new("invalid_path", "Select a file or a named folder."),
                });
                continue;
            };
            scan(
                path,
                Path::new(name),
                0,
                &mut remaining,
                &mut candidates,
                &mut discoveries,
                cancel,
            )?;
        }
        for (path, relative, selected_file) in candidates {
            cancel.check()?;
            let canonical = match dunce::canonicalize(&path) {
                Ok(path) => path,
                Err(error) => {
                    discoveries.issues.push(DiscoveryIssue {
                        error: io_error("read_file", &path, error),
                        path,
                    });
                    continue;
                }
            };
            if !visited.insert(canonical.clone()) {
                discoveries.skipped += 1;
                continue;
            }
            match self.read_source(&canonical, &relative, cancel) {
                Ok(source) => discoveries.inputs.push(source),
                Err(error) if error.code == "cancelled" => return Err(error),
                Err(error)
                    if !selected_file
                        && (error.code == "no_audio"
                            || error.code == "media_command_failed"
                                && !looks_like_audio(&canonical)) =>
                {
                    discoveries.skipped += 1
                }
                Err(error) => discoveries.issues.push(DiscoveryIssue {
                    path: canonical,
                    error,
                }),
            }
        }
        Ok(discoveries)
    }

    fn read_source(&self, path: &Path, relative: &Path, cancel: &Cancellation) -> Result<Source> {
        let initial = checked_file(path)?;
        let modified = initial
            .modified()
            .map_err(|error| io_error("read_file", path, error))?;
        let mut audit = Vec::new();
        let probe = media::probe(path, &self.tools, &self.scratch, cancel, &mut audit)?;
        let tags = Tags::collect(path, &probe)?;
        let sha256 = file_digest(path, || cancel.check())?;
        let final_metadata = checked_file(path)?;
        if initial.len() != final_metadata.len() || final_metadata.modified().ok() != Some(modified)
        {
            return Err(Failure::new(
                "source_changed",
                "The source changed during discovery.",
            ));
        }
        let id = format!("{:x}", Sha256::digest(path.to_string_lossy().as_bytes()));
        Ok(Source {
            id,
            path: path.to_owned(),
            relative_path: relative.to_owned(),
            bytes: final_metadata.len(),
            kind: probe.kind,
            audio: probe.audio,
            modified,
            sha256,
            tag_count: tags.text_values,
            cover_count: tags.covers,
            tag_bytes: tags.estimated_bytes,
            chapters: probe.chapters,
            picture_streams: probe.picture_streams,
            auxiliary_streams: probe.auxiliary_streams,
        })
    }

    pub fn plan_export(
        &self,
        source: &Source,
        output_directory: &Path,
        automatic: bool,
        manual: Option<Preset>,
        cancel: &Cancellation,
    ) -> Result<ExportPlan> {
        cancel.check()?;
        ensure_source_stamp(source)?;
        let output_directory = checked_directory(output_directory)?;
        let preset = manual.unwrap_or_else(|| source.kind.recommend(automatic));
        let audio = &source.audio;
        if media::normal_layout(audio).is_none() {
            return Err(Failure::new(
                "unknown_channel_layout",
                "The multichannel order cannot be verified.",
            ));
        }
        let target_bitrate = match preset {
            Preset::Lossless => None,
            Preset::AacLow => Some(low_bitrate(audio.channels)),
            Preset::AacHigh => Some(high_bitrate(audio, source.tag_bytes)),
        };
        if target_bitrate.is_some() && !aac_rate_supported(audio.sample_rate) {
            return Err(Failure::new(
                "unsupported_aac_rate",
                "AAC-LC requires a sampling-rate change which this build cannot approve.",
            ));
        }
        let strategy = match preset {
            Preset::Lossless if audio.codec == "alac" => Strategy::CopyAudioStream,
            Preset::Lossless => Strategy::EncodeAlac,
            _ if audio.codec == "aac"
                && audio.profile.as_deref() == Some("LC")
                && audio
                    .bitrate
                    .zip(target_bitrate)
                    .is_some_and(|(current, target)| current <= target) =>
            {
                Strategy::CopyAudioStream
            }
            _ => Strategy::EncodeAac,
        };
        let estimated_bytes = estimate(source, strategy, target_bitrate, source.tag_bytes);
        let mut warnings = Vec::new();
        if estimated_bytes.is_some_and(reaches_size_limit) {
            warnings.push(size_warning(source, preset));
        }
        if strategy == Strategy::EncodeAlac
            && (audio.effective_bits.is_some_and(|bits| bits > 24)
                || media::is_noninteger(&audio.codec, audio.sample_format.as_deref()))
        {
            warnings.push(Warning {
                kind: ConfirmationKind::AlacPrecision,
                message: "The available ALAC encoder may reduce the precision of decoded samples."
                    .into(),
                suggested_preset: None,
            });
        }
        let identity = serde_json::to_vec(&(
            crate::model::IPC_VERSION,
            &source.id,
            &source.sha256,
            &source.relative_path,
            &output_directory,
            preset,
            strategy,
            target_bitrate,
            estimated_bytes,
        ))
        .map_err(|error| Failure::new("invalid_plan", error.to_string()))?;
        let id = format!("{:x}", Sha256::digest(identity));
        Ok(ExportPlan {
            id,
            revision: 1,
            source: source.clone(),
            output_directory,
            preset,
            strategy,
            target_bitrate,
            estimated_bytes,
            warnings,
        })
    }

    pub fn start_export(
        &self,
        plan: &ExportPlan,
        confirmations: &[Confirmation],
        cancel: &Cancellation,
        progress: impl FnMut(Progress),
    ) -> ExportReport {
        self.export_with_confirmation(plan, confirmations, cancel, progress, |_, _| Ok(None))
    }

    pub(crate) fn export_with_confirmation(
        &self,
        plan: &ExportPlan,
        confirmations: &[Confirmation],
        cancel: &Cancellation,
        progress: impl FnMut(Progress),
        confirm_final: impl FnMut(&Warning, u64) -> Result<Option<bool>>,
    ) -> ExportReport {
        let mut report = ExportReport {
            plan_id: plan.id.clone(),
            revision: plan.revision,
            state: ExportState::Failed,
            input_audio: plan.source.audio.clone(),
            output_audio: None,
            output_path: None,
            estimated_bytes: plan.estimated_bytes,
            actual_bytes: None,
            input_samples_per_channel: None,
            output_samples_per_channel: None,
            lossless: LosslessVerification::NotApplicable,
            tags: None,
            warnings: Vec::new(),
            required_confirmation: None,
            accepted_confirmations: Vec::new(),
            error: None,
            attempts: Vec::new(),
            commands: Vec::new(),
            tools_version: self.tools.version.clone(),
        };
        match self.export(
            plan,
            confirmations,
            cancel,
            progress,
            confirm_final,
            &mut report,
        ) {
            Ok(state) => report.state = state,
            Err(error) => {
                if error.code == "cancelled" {
                    report.state = ExportState::Cancelled;
                }
                report.error = Some(error);
            }
        }
        report
    }

    fn export(
        &self,
        plan: &ExportPlan,
        confirmations: &[Confirmation],
        cancel: &Cancellation,
        mut progress: impl FnMut(Progress),
        mut confirm_final: impl FnMut(&Warning, u64) -> Result<Option<bool>>,
        report: &mut ExportReport,
    ) -> Result<ExportState> {
        cancel.check()?;
        for confirmation in confirmations {
            if confirmation.plan_id != plan.id || confirmation.revision != plan.revision {
                return Err(Failure::new(
                    "stale_confirmation",
                    "Confirmation applies to a different export plan.",
                ));
            }
            if !report.accepted_confirmations.contains(&confirmation.kind) {
                report.accepted_confirmations.push(confirmation.kind);
            }
        }
        for warning in &plan.warnings {
            if !report.accepted_confirmations.contains(&warning.kind) {
                report.required_confirmation = Some(warning.clone());
                return Ok(ExportState::NeedsConfirmation);
            }
        }
        let source = &plan.source;
        ensure_source(source, cancel)?;
        let dir = checked_directory(&plan.output_directory)?;
        if dir != plan.output_directory {
            return Err(Failure::new(
                "output_changed",
                "The destination changed after planning.",
            ));
        }
        let working = tempfile::Builder::new()
            .prefix("job-")
            .tempdir_in(&self.scratch)
            .map_err(|error| io_error("create_temp", &self.scratch, error))?;
        let scratch = working.path();
        let marker = scratch.join(STAGE_MARKER);
        fs::write(&marker, STAGE_MARKER_CONTENT)
            .map_err(|error| io_error("create_temp", &marker, error))?;
        let probe = media::probe(
            &source.path,
            &self.tools,
            scratch,
            cancel,
            &mut report.commands,
        )?;
        if (
            probe.chapters,
            probe.picture_streams,
            probe.auxiliary_streams,
        ) != (
            source.chapters,
            source.picture_streams,
            source.auxiliary_streams,
        ) {
            return Err(Failure::new(
                "source_changed",
                "The source streams changed after planning.",
            ));
        }
        let tags = Tags::collect(&source.path, &probe)?;
        let exact_samples = plan.preset == Preset::Lossless || source.kind == SourceKind::Lossy;
        let input = media::decode(
            &source.path,
            &source.audio,
            exact_samples,
            &self.tools,
            scratch,
            cancel,
            &mut report.commands,
        )?;
        report.input_samples_per_channel = Some(input.samples);

        let mut sequence = 0;
        let mut notify = |stage, attempt| {
            sequence += 1;
            progress(Progress {
                sequence,
                stage,
                attempt,
            });
        };
        let mut strategy = plan.strategy;
        let mut bitrate = plan.target_bitrate;
        let max_attempts = if plan.preset == Preset::AacHigh {
            MAX_HIGH_ATTEMPTS
        } else {
            1
        };
        for number in 1..=max_attempts {
            cancel.check()?;
            let staged = scratch.join(format!("attempt-{number}.m4a"));
            report.attempts.push(Attempt {
                number,
                strategy,
                target_bitrate: bitrate,
                final_bytes: None,
            });
            notify(Stage::Encoding, number);
            let args = media::encode_args(&source.path, &staged, &source.audio, strategy, bitrate)?;
            self.tools
                .encode(&args, scratch, cancel, &mut report.commands)?;
            notify(Stage::WritingTags, number);
            tags.write(&staged)?;
            let actual_bytes = checked_file(&staged)?.len();
            report
                .attempts
                .last_mut()
                .expect("attempt was recorded")
                .final_bytes = Some(actual_bytes);
            report.actual_bytes = Some(actual_bytes);
            if self.output_reaches_limit(actual_bytes) && plan.preset == Preset::AacHigh {
                if number < max_attempts {
                    if let Some(next) = next_high_bitrate(
                        strategy,
                        bitrate,
                        actual_bytes,
                        tags.estimated_bytes,
                        source.audio.channels,
                    ) {
                        fs::remove_file(&staged)
                            .map_err(|error| io_error("output_cleanup", &staged, error))?;
                        strategy = Strategy::EncodeAac;
                        bitrate = Some(next);
                        continue;
                    }
                }
                report
                    .warnings
                    .push(size_warning(source, plan.preset).message);
                return Err(Failure::new(
                    "size_target_unreachable",
                    "High compression could not reach fewer than 200,000,000 bytes.",
                ));
            }
            notify(Stage::Verifying, number);
            let output =
                media::probe_audio(&staged, &self.tools, scratch, cancel, &mut report.commands)?;
            let decoded = media::decode(
                &staged,
                &output,
                exact_samples,
                &self.tools,
                scratch,
                cancel,
                &mut report.commands,
            )?;
            report.output_audio = Some(output.clone());
            report.output_samples_per_channel = Some(decoded.samples);
            report.lossless = verify_audio(
                plan.preset,
                source,
                &input,
                &output,
                &decoded,
                &mut report.warnings,
            )?;
            let tag_report = tags.verify(&staged);
            let tag_warning = tag_report.has_warnings();
            report.tags = Some(tag_report);
            if self.output_reaches_limit(actual_bytes) {
                if !report
                    .accepted_confirmations
                    .contains(&ConfirmationKind::SizeLimit)
                {
                    let warning = size_warning(source, plan.preset);
                    match confirm_final(&warning, actual_bytes)? {
                        Some(true) => report
                            .accepted_confirmations
                            .push(ConfirmationKind::SizeLimit),
                        Some(false) => return Ok(ExportState::Cancelled),
                        None => {
                            report.required_confirmation = Some(warning);
                            return Ok(ExportState::NeedsConfirmation);
                        }
                    }
                }
                report
                    .warnings
                    .push("The confirmed output exceeds the 200 MB threshold.".into());
            }
            ensure_source(source, cancel)?;
            notify(Stage::Committing, number);
            let output =
                storage::commit(&staged, &dir, &source.relative_path, actual_bytes, || {
                    cancel.check()
                })?;
            report.output_path = Some(output);
            return Ok(if tag_warning || !report.warnings.is_empty() {
                ExportState::CompletedWithWarnings
            } else {
                ExportState::Completed
            });
        }
        Err(Failure::new(
            "export_incomplete",
            "The export did not reach a final verification result.",
        ))
    }
}

fn scan(
    path: &Path,
    relative: &Path,
    depth: usize,
    remaining: &mut usize,
    candidates: &mut Vec<(PathBuf, PathBuf, bool)>,
    discoveries: &mut Discovery,
    cancel: &Cancellation,
) -> Result<()> {
    cancel.check()?;
    if *remaining == 0 || depth > MAX_SCAN_DEPTH {
        return Err(Failure::new(
            "scan_limit",
            "The selected paths exceed the scan entry or depth limit.",
        ));
    }
    *remaining -= 1;
    let info = match fs::symlink_metadata(path) {
        Ok(info) => info,
        Err(error) => {
            discoveries.issues.push(DiscoveryIssue {
                path: path.to_owned(),
                error: io_error("read_file", path, error),
            });
            return Ok(());
        }
    };
    if storage::is_link(&info) {
        discoveries.skipped += 1;
    } else if info.is_file() {
        candidates.push((path.to_owned(), relative.to_owned(), depth == 0));
    } else if info.is_dir() {
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error) => {
                discoveries.issues.push(DiscoveryIssue {
                    path: path.to_owned(),
                    error: io_error("read_directory", path, error),
                });
                return Ok(());
            }
        };
        for item in entries {
            match item {
                Ok(item) => scan(
                    &item.path(),
                    &relative.join(item.file_name()),
                    depth + 1,
                    remaining,
                    candidates,
                    discoveries,
                    cancel,
                )?,
                Err(error) => discoveries.issues.push(DiscoveryIssue {
                    path: path.to_owned(),
                    error: io_error("read_directory", path, error),
                }),
            }
        }
    } else {
        discoveries.skipped += 1;
    }
    Ok(())
}

fn looks_like_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "aac"
                    | "aif"
                    | "aifc"
                    | "aiff"
                    | "alac"
                    | "ape"
                    | "caf"
                    | "dsf"
                    | "flac"
                    | "m4a"
                    | "mka"
                    | "mp3"
                    | "mp4"
                    | "oga"
                    | "ogg"
                    | "opus"
                    | "tta"
                    | "wav"
                    | "wma"
                    | "wv"
            )
        })
}

fn ensure_source(source: &Source, cancel: &Cancellation) -> Result<()> {
    ensure_source_stamp(source)?;
    if file_digest(&source.path, || cancel.check())? != source.sha256 {
        return Err(source_changed());
    }
    ensure_source_stamp(source)
}

fn ensure_source_stamp(source: &Source) -> Result<()> {
    let info = checked_file(&source.path)?;
    if info.len() != source.bytes || info.modified().ok() != Some(source.modified) {
        return Err(source_changed());
    }
    Ok(())
}

fn source_changed() -> Failure {
    Failure::new(
        "source_changed",
        "The file changed after discovery. Run discovery again.",
    )
}

fn aac_rate_supported(rate: u32) -> bool {
    matches!(
        rate,
        7_350
            | 8_000
            | 11_025
            | 12_000
            | 16_000
            | 22_050
            | 24_000
            | 32_000
            | 44_100
            | 48_000
            | 64_000
            | 88_200
            | 96_000
    )
}

fn low_bitrate(channels: u32) -> u64 {
    u64::from(channels).saturating_mul(160_000).min(512_000)
}

fn aac_floor(channels: u32) -> u64 {
    u64::from(channels).saturating_mul(AAC_MIN_BITRATE_PER_CHANNEL)
}

fn high_bitrate(audio: &Audio, tag_bytes: u64) -> u64 {
    let start = u64::from(audio.channels) * 48_000;
    let Some(seconds) = audio.duration_seconds else {
        return start;
    };
    let budget = SIZE_LIMIT
        .saturating_sub(tag_bytes)
        .saturating_sub(mux_estimate(seconds));
    let available = (budget as f64 * 8.0 / seconds * 0.97) as u64;
    available.min(start).max(aac_floor(audio.channels))
}

fn estimate(
    source: &Source,
    strategy: Strategy,
    target: Option<u64>,
    tag_bytes: u64,
) -> Option<u64> {
    let audio = &source.audio;
    let seconds = audio.duration_seconds?;
    let bitrate = match strategy {
        Strategy::CopyAudioStream => audio.bitrate?,
        Strategy::EncodeAac => target?,
        Strategy::EncodeAlac => {
            u64::from(audio.sample_rate)
                * u64::from(audio.channels)
                * if audio.effective_bits.is_some_and(|bits| bits <= 16) {
                    16
                } else {
                    24
                }
        }
    };
    // The ALAC estimate uses uncompressed PCM size as a conservative starting point.
    Some(
        ((bitrate as f64 * seconds / 8.0).ceil() as u64)
            .saturating_add(tag_bytes)
            .saturating_add(mux_estimate(seconds)),
    )
}

fn mux_estimate(seconds: f64) -> u64 {
    MUX_RESERVE.saturating_add((seconds * 768.0) as u64)
}

fn reaches_size_limit(bytes: u64) -> bool {
    bytes >= SIZE_LIMIT
}

fn next_high_bitrate(
    strategy: Strategy,
    current: Option<u64>,
    actual: u64,
    tags: u64,
    channels: u32,
) -> Option<u64> {
    let current = current?;
    let floor = aac_floor(channels);
    if strategy == Strategy::CopyAudioStream {
        return Some(current);
    }
    if current <= floor {
        return None;
    }
    let overhead = tags.saturating_add(MUX_RESERVE);
    let used = actual.saturating_sub(overhead).max(1);
    let allowed = SIZE_LIMIT.saturating_sub(overhead);
    let reduced = (current as f64 * (0.95 * allowed as f64 / used as f64).min(0.90)) as u64;
    Some(reduced.max(floor))
}

fn size_warning(source: &Source, preset: Preset) -> Warning {
    let filename = source
        .path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy();
    let (tail, suggested_preset) = match preset {
        Preset::Lossless => (
            "我们建议你调整至有损模式。但你若坚持，我们也会为你转换。",
            Some(Preset::AacLow),
        ),
        Preset::AacLow => (
            "我们建议你调整至有损高压缩率模式。但你若坚持，我们也会为你转换。",
            Some(Preset::AacHigh),
        ),
        Preset::AacHigh => ("我们无法提供更多建议。但你若坚持，我们也会为你转换。", None),
    };
    Warning {
        kind: ConfirmationKind::SizeLimit,
        message: format!("\"{filename}\"音频文件超出iTunes单份音频文件的200MB大小限制，{tail}"),
        suggested_preset,
    }
}

fn verify_audio(
    preset: Preset,
    source: &Source,
    input: &media::Pcm,
    output: &Audio,
    decoded: &media::Pcm,
    warnings: &mut Vec<String>,
) -> Result<LosslessVerification> {
    let original = &source.audio;
    if original.sample_rate != output.sample_rate
        || original.channels != output.channels
        || media::normal_layout(original) != media::normal_layout(output)
    {
        return Err(Failure::new(
            "audio_parameters_changed",
            "The encoded rate, channel count or channel layout differs from the plan.",
        ));
    }
    if preset == Preset::Lossless {
        if output.codec != "alac" || input.samples != decoded.samples {
            return Err(Failure::new(
                "alac_verification",
                "Expected ALAC with the original number of decoded sample frames.",
            ));
        }
        let depth_changed = original
            .effective_bits
            .zip(output.effective_bits)
            .is_some_and(|(before, after)| after < before);
        let dsd = original.codec.starts_with("dsd_");
        if input.digest.is_none() || input.digest != decoded.digest || depth_changed || dsd {
            warnings.push(
                "Decoded audio or effective precision changed during ALAC conversion.".into(),
            );
            return Ok(LosslessVerification::Degraded);
        }
        if original.effective_bits.is_some_and(|depth| depth > 53)
            || (source.kind == SourceKind::Lossless
                && original.effective_bits.zip(output.effective_bits).is_none()
                && !media::is_noninteger(&original.codec, original.sample_format.as_deref()))
            || output.effective_bits.is_none()
        {
            warnings.push("The effective source or output precision could not be verified.".into());
            return Ok(LosslessVerification::Unverified);
        }
        if source.kind == SourceKind::Lossy {
            warnings.push(
                "The ALAC verification applies to decoded samples from a lossy source.".into(),
            );
        }
        return Ok(LosslessVerification::Verified);
    }
    if output.codec != "aac"
        || output.profile.as_deref() != Some("LC")
        || input.samples.abs_diff(decoded.samples) > 2048
    {
        return Err(Failure::new(
            "aac_verification",
            "AAC-LC profile or decoded length did not pass verification.",
        ));
    }
    if let Some((before, after)) = original.duration_seconds.zip(output.duration_seconds) {
        if (before - after).abs() > 2048.0 / f64::from(output.sample_rate) {
            return Err(Failure::new(
                "aac_duration",
                "The output duration exceeds the AAC padding allowance.",
            ));
        }
    }
    if source.kind == SourceKind::Lossy && input.digest != decoded.digest {
        warnings.push("Lossy source was re-encoded as AAC-LC.".into());
    }
    Ok(LosslessVerification::NotApplicable)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_high_compression_limit_is_strict_and_decimal() {
        assert!(!reaches_size_limit(199_999_999));
        assert!(reaches_size_limit(200_000_000));
        assert!(reaches_size_limit(200_000_001));
    }

    #[test]
    fn retry_stays_at_or_above_the_floor_and_stops_when_it_reaches_it() {
        assert_eq!(
            next_high_bitrate(Strategy::CopyAudioStream, Some(96_000), SIZE_LIMIT, 0, 2),
            Some(96_000)
        );
        let next = next_high_bitrate(Strategy::EncodeAac, Some(96_000), 215_000_000, 1_000_000, 2)
            .unwrap();
        assert!((16_000..96_000).contains(&next));
        assert_eq!(
            next_high_bitrate(
                Strategy::EncodeAac,
                Some(32_000),
                SIZE_LIMIT + 1,
                SIZE_LIMIT,
                2
            ),
            Some(16_000)
        );
        assert_eq!(
            next_high_bitrate(Strategy::EncodeAac, Some(16_000), SIZE_LIMIT, 0, 2),
            None
        );
    }
}
