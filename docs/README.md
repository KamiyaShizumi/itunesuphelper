# 项目文档 / Documentation

| 指南 | 内容 |
| --- | --- |
| [桌面构建](DESKTOP-INTEGRATION.md#版本与本地打包) | Windows 桌面前提、四段版本、免安装版和安装版 |
| [测试](TESTING.md) | React、Rust、IPC、真实转码及安装回归 |
| [接口](API.md) | IPC v1 命令、事件和数据模型 |
| [发行](RELEASING.md) | 版本标签、源码归档和第三方分发材料 |
| [媒体工具来源](FFMPEG-PROVENANCE.md) | 固定构建的归档、源码提交与分发缺项 |
| [版本记录](releases/0.0.1.001.md) | 0.0.1.001 候选的范围与已知限制 |
| [开发入口](../AGENTS.md)、[分工](../INST.md)、[产品规范](../SPEC.md) | 项目约定、详细需求和验收标准 |
| [前端交接](ANTIGRAVITY.md)、[开发记录](HANDOFF.md) | Antigravity 对接说明与历史验证 |

| 目录 | 内容 |
| --- | --- |
| [src/](../src/) | React 界面、本地化和前端测试 |
| [src-tauri/](../src-tauri/) | Rust 音频核心、桌面入口和维护工具 |
| [ipc/](../ipc/) | IPC 契约、Tauri 适配器和浏览器模拟后端 |
| [scripts/](../scripts/)、[installer/](../installer/) | Windows 构建、打包和 NSIS 安装器 |
| [tests/](../tests/)、[tooling/](../tooling/) | 回归测试和固定媒体工具清单 |
| [examples/](../examples/README.md) | 可重建的合成音频示例 |
| [art/icon/](../art/icon/README.md) | 已确认图标及来源记录 |
| [releases/](../releases/README.md) | 本地生成包与校验清单的入口 |

README 的两张桌面截图来自使用合成 WAV 的真实转换。截图只展示应用内容。构建缓存与运行数据保存在 Git 忽略的目录。
