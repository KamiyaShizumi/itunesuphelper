<p align="center">
  <img src="art/icon/final/ui-256.png" width="96" height="96" alt="iTunes Upload Helper 图标">
</p>

<h1 align="center">iTunes Upload Helper</h1>

<p align="center">
  <strong>简体中文</strong> / <a href="README.en.md" lang="en">English</a>
</p>

<p align="center">
  <strong>把整张专辑转成可导入 Apple Music 或 iTunes 的 M4A。</strong><br>
  拖入文件夹，逐曲选择 ALAC 或 AAC。转换在本机完成，保留原文件。
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Windows-x64-0078D4?style=flat-square" alt="Windows x64">
  <img src="https://img.shields.io/badge/M4A-ALAC_%7C_AAC--LC-8058B0?style=flat-square" alt="M4A: ALAC / AAC-LC">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-GPL--3.0--or--later-4B5563?style=flat-square" alt="GPL-3.0-or-later"></a>
</p>

<p align="center">
  <a href="#导出第一张专辑"><strong>快速上手</strong></a> &nbsp;/&nbsp;
  <a href="#选择预设">选择预设</a> &nbsp;/&nbsp;
  <a href="#从源码构建">从源码构建</a> &nbsp;/&nbsp;
  <a href="releases/README.md">版本记录</a>
</p>

<p align="center">
  <a href="docs/images/export-zh.png"><img src="docs/images/export-zh.png" width="100%" alt="导出结果并排列出 WAV 和 ALAC 的采样率、位深、声道与样本数。"></a><br>
  <sub>这段 2 秒的测试音从 WAV 转为 ALAC 后，左右声道仍各有 96,000 个样本。</sub>
</p>

## 导出第一张专辑

1. 将专辑文件夹拖入窗口，或点 **添加文件或文件夹**。同一批里可以混放 WAV、FLAC、MP3 和 M4A。
2. 查看每首曲目的推荐预设。比如，同一目录下的 FLAC 曲目可以用 ALAC，MP3 访谈则用 AAC。
3. 点 **导出**，选择保存位置并确认清单。转换完成后，点 **打开输出路径**，将生成的 `.m4a` 导入 Apple Music 或 iTunes 资料库。

在结果页点 **展开完整参数**，就能对照转换前后的音频信息。

## 选择预设

| 想要的结果 | 预设 | 工作方式 |
| --- | --- | --- |
| 保留无损音源的采样 | ALAC | 导出后解码比对音频样本，在结果页显示核验状态。 |
| 将有损音源整理成 M4A | AAC-LC 低压缩率 | 目标码率 320 kbps。已有符合条件的 AAC-LC 音轨可直接复制。 |
| 为长录音节省空间 | AAC-LC 高压缩率 | 从 96 kbps 起自适应调整，让成品连同标签和封面小于 200 MB（200,000,000 字节）。 |

**自动推荐** 为无损音源选择 ALAC，为有损音源选择低压缩率 AAC。ALAC 和低压缩率 AAC 达到 200 MB 时，可以确认后继续导出。

程序会复制兼容的标签和封面，再读回成品，把差异列在结果页。遇到同名文件时，新成品会自动改名。

## 从源码构建

在 Windows x64 上按[桌面构建说明](docs/DESKTOP-INTEGRATION.md#版本与本地打包)准备 Python、Node.js、Rust MSVC、Visual Studio Build Tools、Windows SDK 和 WebView2。在仓库根目录运行：

```powershell
npm.cmd ci
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/r
python scripts/desktop_build.py
```

运行本地构建时，准备[项目指定的 FFmpeg 和 ffprobe](tooling/media-tools.windows-x64.json)。[打包指南](docs/DESKTOP-INTEGRATION.md#版本与本地打包)说明了如何把工具和应用一同配置到免安装目录。

运行 `npm.cmd run dev` 可在浏览器中用示例数据预览界面。

[项目文档](docs/) / [测试](docs/TESTING.md) / [发布流程](docs/RELEASING.md)

## 许可

Copyright (C) 2026 [KamiyaShizumi](https://github.com/KamiyaShizumi) 与贡献者。iTunes Upload Helper 采用 [GNU GPL 第 3 版或任意后续版本](LICENSE)（`GPL-3.0-or-later`）。

[版权声明](COPYRIGHT) / [第三方许可](NOTICE.md)
