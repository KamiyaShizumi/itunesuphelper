# iTunes Upload Helper

面向 Apple Music 的本地桌面音频转换工具，兼顾 iTunes 导入。添加音频文件或文件夹，选择转换预设，再导出 `.m4a`。

- 根据源音频推荐无损 ALAC 或有损 AAC-LC，支持逐文件手动选择。
- ALAC 通过完整解码比较验证音频。标签与封面尽力保留并独立回读。结果详情提供实际 FFmpeg 命令。
- 高压缩率成品包含标签和封面在内必须小于 **200,000,000 字节**。导出时避让已有文件，保留源文件。

Windows 10 22H2 x64 已通过桌面启动和真实 ALAC 转换验证。Windows 11 x64 为目标平台，macOS arm64 纳入后续规划。[Windows 实测记录](docs/DESKTOP-INTEGRATION.md)

## 获取版本

[GitHub Releases](https://github.com/KamiyaShizumi/itunesuphelper/releases) 按完整四段版本号提供源码归档、构建记录和校验清单。[本地产物说明](releases/README.md)列出 Windows 安装包和免安装版入口。

## 开发与验证

技术栈为 Tauri、Rust、React 和固定版本的 FFmpeg/ffprobe。首次浏览器预览在项目根目录运行 `npm.cmd ci` 和 `npm.cmd run dev`，界面会标记模拟模式。

- [Windows 桌面构建和打包](docs/DESKTOP-INTEGRATION.md#版本与本地打包)
- [前端、IPC、真实转码及安装回归](docs/TESTING.md)
- [发布流程和第三方来源](docs/RELEASING.md)
- [开发入口](AGENTS.md)、[任务与分工](INST.md)、[产品与验收规范](SPEC.md)、[开发交接](docs/HANDOFF.md)

Codex 主责后端与构建，Antigravity 主责 React 界面。双方在共享 `main` 上使用版本化 IPC 协作。

## 目录

| 位置 | 内容 |
| --- | --- |
| [src/](src/) | React 界面、样式、本地化和前端集成测试 |
| [src-tauri/](src-tauri/) | Rust 音频核心、Tauri 桌面入口、审计与安装维护工具 |
| [ipc/](ipc/) | [IPC v1 契约](docs/API.md)、桌面适配器与浏览器模拟后端 |
| [installer/](installer/) 与 [scripts/](scripts/) | NSIS 安装器和构建、打包、版本校验脚本 |
| [tests/](tests/) 与 [tooling/](tooling/) | 真实媒体与安装回归、固定媒体工具清单 |
| [art/icon/](art/icon/README.md) | 候选原图、定稿、尺寸预览和素材来源 |
| [docs/](docs/) 与 [releases/](releases/README.md) | 开发与发行文档、版本入口 |
| `.work/`、`dist/`、`node_modules/` | 本机工作文件、构建输出和 npm 依赖 |

主项目采用 GPL 第 3 版或任何后续版本（`GPL-3.0-or-later`）。[项目版权声明](COPYRIGHT) [许可证全文](LICENSE)
