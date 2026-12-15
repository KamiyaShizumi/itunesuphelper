<p align="center">
  <img src="art/icon/final/ui-256.png" width="96" height="96" alt="iTunes Upload Helper icon">
</p>

<h1 align="center">iTunes Upload Helper</h1>

<p align="center">
  <a href="README.md" lang="zh-Hans">简体中文</a> / <strong>English</strong>
</p>

<p align="center">
  <strong>Convert an album to M4A for Apple Music or iTunes.</strong><br>
  Drop in a folder and choose ALAC or AAC for each track. Conversion runs locally and keeps the original files intact.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square" alt="Windows x64">
  <img src="https://img.shields.io/badge/M4A-ALAC_%7C_AAC--LC-8058B0?style=flat-square" alt="M4A: ALAC / AAC-LC">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-4B5563?style=flat-square" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#export-your-first-album"><strong>Quick start</strong></a> &nbsp;/&nbsp;
  <a href="#choose-a-preset">Presets</a> &nbsp;/&nbsp;
  <a href="#build-from-source">Build from source</a> &nbsp;/&nbsp;
  <a href="releases/README.md">Release notes</a>
</p>

<p align="center">
  <a href="docs/images/export-en.png"><img src="docs/images/export-en.png" width="100%" alt="The results compare sample rate, bit depth, channels, and sample counts for the source WAV and the exported ALAC file."></a><br>
  <sub>This two-second test tone has 96,000 samples per channel, both in the original WAV and in the ALAC export.</sub>
</p>

## Export your first album

1. Drop an album folder into the window or select **Add Files or Folders**. A batch can contain WAV, FLAC, MP3, and M4A files together.
2. Review the suggested preset for each track. For example, you can use ALAC for the FLAC tracks and AAC for an MP3 interview in the same folder.
3. Select **Export**, choose an output folder, and confirm the list. When conversion finishes, select **Open Output Folder** and import the `.m4a` files into your Apple Music or iTunes library.

In the results, select **Show Full Parameters** to compare the source and export side by side.

## Choose a preset

| Goal | Preset | How it works |
| --- | --- | --- |
| Preserve samples from a lossless source | ALAC | The app decodes the output, compares audio samples, and reports the result. |
| Convert lossy sources to M4A | AAC-LC, low compression | Targets 320 kbps. The app can copy a compatible AAC-LC stream directly. |
| Save space on long recordings | AAC-LC, high compression | Starts at 96 kbps and adapts to keep the file under 200 MB (200,000,000 bytes), including tags and artwork. |

**Automatic selection** recommends ALAC for lossless sources and low-compression AAC for lossy ones. If an ALAC or low-compression AAC file reaches the size threshold, you can confirm the export to proceed.

The app copies compatible tags and artwork, reads them back, and lists any differences in the results. If a filename is taken, the app picks a new one.

## Build from source

Follow the [Windows x64 setup guide](docs/DESKTOP-INTEGRATION.md#版本与本地打包) to prepare Python, Node.js, Rust MSVC, Visual Studio Build Tools, the Windows SDK, and WebView2. At the repository root, run:

```powershell
npm.cmd ci
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/r
python scripts/desktop_build.py
```

The local build uses the [pinned FFmpeg and ffprobe tools](tooling/media-tools.windows-x64.json). Follow the [packaging guide](docs/DESKTOP-INTEGRATION.md#版本与本地打包) to set up both tools alongside the portable app.

Run `npm.cmd run dev` for a browser preview with sample data.

[Project docs](docs/) / [Tests](docs/TESTING.md) / [Release process](docs/RELEASING.md)

## License

Copyright (C) 2026 [KamiyaShizumi](https://github.com/KamiyaShizumi) and contributors iTunes Upload Helper is licensed under the [GNU General Public License, version 3 or (at your option) any later version](LICENSE) (`GPL-3.0-or-later`).

[Copyright](COPYRIGHT) / [Third-party notices](NOTICE.md)
