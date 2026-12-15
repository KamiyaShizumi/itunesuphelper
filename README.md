<p align="center"><img src="art/icon/final/ui-256.png" width="96" height="96" alt="iTunes Upload Helper 图标"></p>
<h1 align="center">iTunes Upload Helper</h1>
<p align="center"><strong>简体中文</strong> / <a href="README.en.md" lang="en">English</a></p>
<p align="center"><strong>在 Windows 上将音频转换成适合 Apple Music 导入的 M4A</strong><br>批量添加文件，按需选择无损 ALAC 或有损 AAC-LC，在本机完成转换。</p>
<p align="center"><a href="docs/releases/0.0.1.001.md">0.0.1.001 候选说明</a> / <a href="#快速开始">快速开始</a> / <a href="#从源码构建">从源码构建</a></p>

![Windows 桌面版的完成页面，显示合成音频已导出为通过无损验证的 ALAC](docs/images/export-zh.png)

## 支持范围

| 项目 | 支持情况 |
| --- | --- |
| Windows 10 22H2 x64 | 已实测桌面启动和真实转码。运行界面需要 WebView2。 |
| Windows 11 x64 | 目标平台，待实机验证。 |
| macOS | 后续计划。 |
| 输入 | 文件或文件夹，可混合使用 WAV、FLAC、MP3、M4A 等。程序以实际音频流为准。损坏文件和包含多个音轨的文件会报告错误。 |
| 输出 | `.m4a`，可选 ALAC、AAC-LC 低压缩率或高压缩率，支持逐文件选择。 |

ALAC 导出后会完整解码并尽可能核验音频样本。标签和封面会尝试保留，回读时发现的差异可在结果详情中查看。程序保留源文件并避让已有成品。

## 快速开始

1. 在 Windows x64 上启动本地构建的[免安装版](releases/README.md)。公开候选目前提供源码和说明，完整 Windows 包用于本地验证。
2. 点击「添加文件或文件夹」或将音频拖进窗口。自动选择会给无损源推荐 ALAC、给有损源推荐 AAC 低压缩率，也可逐项修改。
3. 点击「导出」，首次使用时选择输出目录。完成后从输出目录将 `.m4a` 手动导入 Apple Music 或 iTunes。可用[合成音频示例](examples/README.md)先试一次。

## 从源码构建

在 Git 检出的仓库根目录，使用 Windows x64 MSVC 环境。准备 Node.js、Rust MSVC、Python、Visual Studio Build Tools、Windows SDK、WebView2 和项目锁定的 FFmpeg/ffprobe。

```powershell
npm.cmd ci
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/r
python scripts/desktop_build.py
```

[桌面打包步骤](docs/DESKTOP-INTEGRATION.md#版本与本地打包)说明如何用固定媒体工具生成免安装版。运行 `npm.cmd run dev` 可浏览界面，页面标出的模拟模式使用合成数据。

## 使用限制

- 全部转换在本地运行。Apple Music 和 iTunes 的导入由用户在客户端完成。
- AAC 高压缩率要求整个输出文件严格小于 200,000,000 字节。标签、封面或音频过大时，程序可能无法达标。ALAC 和 AAC 低压缩率的超限导出需要确认。
- 标签和封面保留取决于输入格式及 M4A 的支持范围。请查看导出结果中的差异。应用无法保证客户端的导入或云端同步结果。

## 文档与许可

[项目目录与文档索引](docs/README.md) / [测试](docs/TESTING.md) / [发行说明](docs/RELEASING.md)

本程序依据 GNU General Public License 第 3 版或任何后续版本（GPL-3.0-or-later）发布。[版权声明](COPYRIGHT) / [许可证全文](LICENSE) / [第三方许可](NOTICE.md)
