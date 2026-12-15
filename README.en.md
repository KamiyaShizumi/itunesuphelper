<p align="center"><img src="art/icon/final/ui-256.png" width="96" height="96" alt="iTunes Upload Helper icon"></p>
<h1 align="center">iTunes Upload Helper</h1>
<p align="center"><a href="README.md" lang="zh-Hans">简体中文</a> / <strong>English</strong></p>
<p align="center"><strong>Convert audio to M4A for Apple Music on Windows</strong><br>Add files in batches, choose lossless ALAC or lossy AAC-LC, and convert locally.</p>
<p align="center"><a href="docs/releases/0.0.1.001.md">0.0.1.001 candidate notes</a> / <a href="#quick-start">Quick start</a> / <a href="#build-from-source">Build from source</a></p>

![Windows desktop results showing a synthetic audio file exported as verified lossless ALAC](docs/images/export-en.png)

## Support

| Area | Status |
| --- | --- |
| Windows 10 22H2 x64 | Desktop startup and actual conversion tested. The interface requires WebView2. |
| Windows 11 x64 | Target platform. Hardware verification pending. |
| macOS | Planned. |
| Input | Files or folders with mixed formats such as WAV, FLAC, MP3, and M4A. The app inspects the audio stream. Damaged or multi-track files are reported as errors. |
| Output | `.m4a` with ALAC or one of two AAC-LC presets. Each file can use its own preset. |

ALAC exports are fully decoded so the app can verify audio samples where possible. The app attempts to preserve tags and artwork and reports discrepancies in the export details. It preserves the originals and picks new names when outputs already exist.

## Quick start

1. On Windows x64, launch the locally built [portable app](releases/README.md). This candidate is prepared for source release. Full Windows packages are for local testing.
2. Select **Add Files or Folders**, or drop audio into the window. Automatic selection recommends ALAC for lossless sources and AAC with lower compression for lossy sources. You can change each preset.
3. Select **Export** and choose an output folder on first use. After conversion, manually import the `.m4a` files into Apple Music or iTunes. Try the [synthetic audio example](examples/README.md) first.

## Build from source

Use a Windows x64 MSVC environment and run from a Git checkout. The build uses Node.js, MSVC Rust, Python, Visual Studio Build Tools, the Windows SDK, WebView2, and the pinned FFmpeg/ffprobe pair.

```powershell
npm.cmd ci
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/r
python scripts/desktop_build.py
```

Follow the [Windows packaging guide (Chinese)](docs/DESKTOP-INTEGRATION.md#版本与本地打包) to stage the portable app with the pinned media tools. Run `npm.cmd run dev` for a browser preview with synthetic data, identified by its mock mode label.

## Limitations

- Conversion runs locally. Import is handled manually in Apple Music or iTunes.
- High-compression AAC requires the entire output to be under 200,000,000 bytes. Some inputs cannot fit after encoding. Oversize ALAC and lower-compression AAC exports require confirmation.
- Tag and artwork preservation depends on the input and what M4A can represent. Check the export details for differences. Client import and cloud sync results can vary.

## Documentation and license

[Project and documentation index](docs/README.md) / [Testing (Chinese)](docs/TESTING.md) / [Release process (Chinese)](docs/RELEASING.md)

This program is released under the GNU General Public License, version 3 or any later version (GPL-3.0-or-later). [Copyright](COPYRIGHT) / [Full license](LICENSE) / [Third-party notices](NOTICE.md)
