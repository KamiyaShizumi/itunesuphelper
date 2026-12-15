# 合成音频示例 / Synthetic audio example

使用锁定版本的 FFmpeg 生成一个 48 kHz、16 位、立体声 WAV。命令可以在仓库根目录运行。源文件、导出结果和临时数据均放在 Git 忽略的 `.work/`。

Generate a 48 kHz, 16-bit stereo WAV with the pinned FFmpeg. Run these commands at the repository root. Keep the source, exports, and temporary data in the ignored `.work/` directory.

```powershell
$demo = Join-Path (Get-Location) .work/audio-example
New-Item -ItemType Directory -Force (Join-Path $demo input),(Join-Path $demo output) | Out-Null
$ffmpeg = Join-Path $env:FFMPEG_9_1_ESSENTIALS_BIN ffmpeg.exe
& $ffmpeg -hide_banner -loglevel error -n -f lavfi -i 'sine=frequency=440:sample_rate=48000:duration=2' -ac 2 -c:a pcm_s16le (Join-Path $demo 'input/Synthetic Tone.wav')
```

在桌面程序中添加 `Synthetic Tone.wav`，使用「无损 ALAC」导出到 `.work/audio-example/output`。完成界面应显示无损验证结果。

Add `Synthetic Tone.wav` in the desktop app, select **Lossless ALAC**, and export to `.work/audio-example/output`. Check the lossless verification result on the completed export.
