// SPDX-License-Identifier: GPL-3.0-or-later

use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::{ChildStdout, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::{
    model::{CommandRecord, Failure, Result},
    storage::{checked_directory, checked_file, file_digest, io_error},
};

pub(crate) const PROBE_TIMEOUT: Duration = Duration::from_secs(45);
const MAX_STDOUT: usize = 8 * 1024 * 1024;
const MAX_STDERR: usize = 64 * 1024;

#[derive(Clone, Default)]
pub struct Cancellation(Arc<AtomicBool>);

impl Cancellation {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub(crate) fn check(&self) -> Result<()> {
        if self.0.load(Ordering::Relaxed) {
            return Err(Failure::new("cancelled", "The operation was cancelled."));
        }
        Ok(())
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Tool {
    Probe,
    Encode,
}

#[derive(Clone, Debug)]
pub struct MediaTools {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
    pub version: String,
}

#[derive(Deserialize)]
struct Pin {
    version: String,
    ffmpeg_sha256: String,
    ffprobe_sha256: String,
}

impl MediaTools {
    /// The caller is the trusted app bootstrap or the local audit CLI.
    pub fn load(bin_directory: &Path, manifest: &Path, scratch: &Path) -> Result<Self> {
        let pin_data =
            std::fs::read(manifest).map_err(|err| io_error("media_pin", manifest, err))?;
        Self::load_pin(bin_directory, &pin_data, scratch)
    }

    pub(crate) fn load_pin(bin_directory: &Path, pin_data: &[u8], scratch: &Path) -> Result<Self> {
        let directory = checked_directory(bin_directory)?;
        let pin: Pin = serde_json::from_slice(pin_data)
            .map_err(|err| Failure::new("media_pin", err.to_string()))?;
        let extension = std::env::consts::EXE_SUFFIX;
        let ffmpeg = directory.join(format!("ffmpeg{extension}"));
        let ffprobe = directory.join(format!("ffprobe{extension}"));
        for (path, expected) in [(&ffmpeg, pin.ffmpeg_sha256), (&ffprobe, pin.ffprobe_sha256)] {
            checked_file(path)?;
            if !file_digest(path, || Ok(()))?.eq_ignore_ascii_case(&expected) {
                return Err(Failure::new(
                    "media_pin",
                    format!("SHA-256 mismatch: {}", path.display()),
                ));
            }
        }
        let tools = Self {
            ffmpeg,
            ffprobe,
            version: pin.version,
        };
        let cancel = Cancellation::default();
        let mut audit = Vec::new();
        for (tool, prefix) in [(Tool::Encode, "ffmpeg"), (Tool::Probe, "ffprobe")] {
            let bytes = tools.capture(tool, &["-version".into()], scratch, &cancel, &mut audit)?;
            let actual = String::from_utf8_lossy(&bytes);
            let version = format!("{prefix} version {}", tools.version);
            let valid = actual.lines().next().is_some_and(|line| {
                line == version
                    || line
                        .strip_prefix(&version)
                        .is_some_and(|tail| tail.starts_with(' '))
            });
            if !valid || actual.contains("--enable-nonfree") {
                return Err(Failure::new(
                    "media_pin",
                    format!("Unexpected version or build options for {prefix}."),
                ));
            }
        }
        for (option, required) in [
            ("-encoders", ["aac", "alac"].as_slice()),
            ("-muxers", ["ipod"].as_slice()),
        ] {
            let bytes =
                tools.capture(Tool::Encode, &[option.into()], scratch, &cancel, &mut audit)?;
            let output = String::from_utf8_lossy(&bytes);
            for name in required {
                if !output
                    .lines()
                    .any(|line| line.split_whitespace().nth(1) == Some(name))
                {
                    return Err(Failure::new(
                        "media_capability",
                        format!("Required FFmpeg capability unavailable: {name}"),
                    ));
                }
            }
        }
        Ok(tools)
    }

    pub(crate) fn capture(
        &self,
        tool: Tool,
        argv: &[String],
        scratch: &Path,
        cancel: &Cancellation,
        audit: &mut Vec<CommandRecord>,
    ) -> Result<Vec<u8>> {
        let output = self.run(
            tool,
            argv,
            scratch,
            cancel,
            Some(PROBE_TIMEOUT),
            Some(|pipe| capped(pipe, MAX_STDOUT)),
            audit,
        )?;
        if output.truncated {
            return Err(Failure::new(
                "media_output_limit",
                "Media command response exceeded the limit.",
            ));
        }
        Ok(output.bytes)
    }

    pub(crate) fn encode(
        &self,
        argv: &[String],
        scratch: &Path,
        cancel: &Cancellation,
        audit: &mut Vec<CommandRecord>,
    ) -> Result<()> {
        self.run(
            Tool::Encode,
            argv,
            scratch,
            cancel,
            None,
            None::<fn(ChildStdout) -> io::Result<()>>,
            audit,
        )?;
        Ok(())
    }

    pub(crate) fn digest(
        &self,
        argv: &[String],
        scratch: &Path,
        cancel: &Cancellation,
        audit: &mut Vec<CommandRecord>,
    ) -> Result<(u64, String)> {
        self.run(
            Tool::Encode,
            argv,
            scratch,
            cancel,
            None,
            Some(|mut pipe: ChildStdout| {
                let mut count = 0u64;
                let mut digest = Sha256::new();
                let mut buffer = vec![0; 64 * 1024];
                loop {
                    let bytes = pipe.read(&mut buffer)?;
                    if bytes == 0 {
                        return Ok((count, format!("{:x}", digest.finalize())));
                    }
                    count += bytes as u64;
                    digest.update(&buffer[..bytes]);
                }
            }),
            audit,
        )
    }

    pub(crate) fn count_pcm_bytes(
        &self,
        argv: &[String],
        scratch: &Path,
        cancel: &Cancellation,
        audit: &mut Vec<CommandRecord>,
    ) -> Result<u64> {
        self.run(
            Tool::Encode,
            argv,
            scratch,
            cancel,
            None,
            Some(|mut pipe| io::copy(&mut pipe, &mut io::sink())),
            audit,
        )
    }

    fn run<T: Default + Send>(
        &self,
        tool: Tool,
        argv: &[String],
        scratch: &Path,
        cancel: &Cancellation,
        timeout: Option<Duration>,
        read_output: Option<impl FnOnce(ChildStdout) -> io::Result<T> + Send>,
        audit: &mut Vec<CommandRecord>,
    ) -> Result<T> {
        cancel.check()?;
        let exe = match tool {
            Tool::Encode => &self.ffmpeg,
            Tool::Probe => &self.ffprobe,
        };
        let mut command = Command::new(exe);
        command
            .args(argv)
            .current_dir(scratch)
            .env("TEMP", scratch)
            .env("TMP", scratch)
            .env("TMPDIR", scratch)
            .stdin(Stdio::null())
            .stdout(if read_output.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command
            .spawn()
            .map_err(|err| io_error("media_spawn", exe, err))?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take().expect("child stderr was configured");
        let begin = Instant::now();
        let (status, stopped, output, diagnostic) = thread::scope(|scope| {
            let read = read_output
                .zip(stdout)
                .map(|(read_output, stdout)| scope.spawn(move || read_output(stdout)));
            let log = scope.spawn(move || capped(stderr, MAX_STDERR));
            let mut stopped = None;
            let status = loop {
                match child.try_wait() {
                    Ok(Some(status)) => break Ok(status),
                    Ok(None) => {}
                    Err(err) => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break Err(err);
                    }
                }
                stopped = cancel.check().err().or_else(|| {
                    timeout
                        .filter(|limit| begin.elapsed() >= *limit)
                        .map(|_| Failure::new("media_timeout", "The media command timed out."))
                });
                if stopped.is_some() {
                    let _ = child.kill();
                    break child.wait();
                }
                thread::sleep(Duration::from_millis(20));
            };
            (
                status,
                stopped,
                read.map_or_else(
                    || Ok(T::default()),
                    |read| read.join().expect("stdout reader"),
                ),
                log.join().expect("stderr reader"),
            )
        });
        let diagnostic = diagnostic.map_err(|err| io_error("media_read", exe, err))?;
        let stderr = String::from_utf8_lossy(&diagnostic.bytes).into_owned();
        audit.push(CommandRecord {
            executable: exe.clone(),
            argv: argv.to_vec(),
            exit_code: status
                .as_ref()
                .ok()
                .and_then(std::process::ExitStatus::code),
            stderr,
            stderr_truncated: diagnostic.truncated,
        });
        if let Some(failure) = stopped {
            return Err(failure);
        }
        cancel.check()?;
        let status = status.map_err(|err| io_error("media_wait", exe, err))?;
        if !status.success() {
            return Err(Failure::new(
                "media_command_failed",
                format!("Media command exited with {status}."),
            ));
        }
        output.map_err(|err| io_error("media_read", exe, err))
    }
}

#[derive(Default)]
struct CappedOutput {
    bytes: Vec<u8>,
    truncated: bool,
}

fn capped(mut stream: impl Read, limit: usize) -> io::Result<CappedOutput> {
    let mut bytes = Vec::new();
    let mut buffer = [0; 8192];
    let mut truncated = false;
    loop {
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            return Ok(CappedOutput { bytes, truncated });
        }
        let keep = count.min(limit - bytes.len());
        bytes.extend_from_slice(&buffer[..keep]);
        truncated |= keep != count;
    }
}

pub(crate) fn path_argument(path: &Path) -> Result<String> {
    path.to_str().map(str::to_owned).ok_or_else(|| {
        Failure::new(
            "invalid_path_encoding",
            format!("Unsupported path encoding: {}", path.display()),
        )
    })
}
