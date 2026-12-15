# 第三方许可 / Third-party notices

项目源码采用 GPL-3.0-or-later。各第三方组件适用自己的许可和版权声明。The project source uses GPL-3.0-or-later. Third-party components retain their own licenses and copyright notices. [COPYRIGHT](COPYRIGHT) / [LICENSE](LICENSE)

| 组件 / Component | 版本、许可与出处 / Version, license and provenance |
| --- | --- |
| React and React DOM | 19.3.1, MIT. [React license](https://github.com/facebook/react/blob/main/LICENSE) |
| Tauri | 2.13.0 for the core crate, MIT OR Apache-2.0. [Tauri repository](https://github.com/tauri-apps/tauri) |
| IBM Plex Sans and IBM Plex Mono | Fontsource 5.3.0, OFL-1.1. IBM Corp. Original package license files record the font copyright notices and years. [IBM Plex](https://github.com/IBM/plex) |
| Noto Sans SC | Fontsource 5.3.1, OFL-1.1. The packaged font license credits Google Inc. [Noto CJK](https://github.com/notofonts/noto-cjk) |
| FFmpeg and ffprobe | Gyan 9.1 Essentials Windows binaries. This build enables GPL and GPL v3 options. The local package carries the upstream license from that ZIP. [Pinned build and checksums](tooling/media-tools.windows-x64.json) / [FFmpeg license information](https://www.ffmpeg.org/legal.html) |
| NSIS | 3.13, installer framework. The installer includes the official archive’s `COPYING`, which describes the applicable terms and exceptions. [NSIS license](https://nsis.sourceforge.io/License) |
| WebView2 | Microsoft runtime supplied by the host system. [Microsoft WebView2 documentation](https://learn.microsoft.com/en-us/microsoft-edge/webview2/) |

核对直接及传递依赖时，以 [npm 锁文件](package-lock.json)、[核心 Cargo 锁文件](src-tauri/Cargo.lock)与[桌面 Cargo 锁文件](src-tauri/desktop/Cargo.lock)为准。打包时保留字体、媒体工具和安装器随附的许可原文。

Use the lockfiles for exact direct and transitive dependency versions. Packaging preserves the original font, media-tool, and installer notices. The complete corresponding source and build materials for the pinned external media build are still being verified. See the [release scope](docs/RELEASING.md#安装包与依赖来源).
