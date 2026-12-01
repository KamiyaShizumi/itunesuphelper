# iTunes Upload Helper

本地桌面音频转换工具，处于开发阶段。目标是将拖入的音频文件或文件夹转换为供 Apple Music 导入的 `.m4a`，尽力保留音质、标签和封面，并兼顾 iTunes 可导入的格式。首版流程在本地完成，以导出文件为终点。

## 项目文件

| 文件 | 用途 |
| --- | --- |
| [INST.md](INST.md) | v1.1 启动指令。记录开发分工、技术基线、协作规则和启动顺序。 |
| [SPEC.md](SPEC.md) | v1.1 产品与工程规范。记录转换流程、边界条件、分发要求和验收标准。 |
| [README.md](README.md) | 项目入口。汇总文件、当前状态和后续开发顺序。 |

开始开发前完整阅读 `INST.md` 和 `SPEC.md`，并查阅已有交接记录。具体产品行为和验收以 `SPEC.md` 为依据。

## 当前状态

项目使用独立 Git 仓库和共享 `main`。Antigravity 的 React 界面已接入 Rust 桌面后端。Windows 10 22H2 已实测从窗口导入 WAV 并导出经无损验证的 ALAC。B03 已定稿并嵌入 Windows 可执行文件。

- [Antigravity 前端交接](docs/ANTIGRAVITY.md)
- [IPC v1 契约](docs/API.md)
- [开发交接与验证记录](docs/HANDOFF.md)
- [桌面集成与 Windows 验证](docs/DESKTOP-INTEGRATION.md)
- [B03 正式图标和尺寸说明](art/icon/README.md)

技术基线为 Tauri 2、Rust、React 及固定版本的 FFmpeg/ffprobe。首发目标为 Windows 10 和 Windows 11 x64，以 Windows 10 22H2 为首要验收环境，后续适配 macOS arm64。项目采用 `GPL-3.0-or-later`，即 GPL 第 3 版或由使用者选择任何后续版本。正式公开二进制为带专用卸载程序的 Install 安装包，Unpack/Portable 用于开发验证。

## 构建和运行后端审计

Cargo 声明的最低 Rust 版本为 1.85。项目内链接与运行使用 Rust 1.100.1 的 Windows UCRT/LLVM 工具链。桌面 Tauri 构建另需官方支持的 Windows MSVC 环境。以下命令从项目根目录运行。

~~~powershell
cargo test --locked --manifest-path src-tauri/Cargo.toml
cargo build --locked --manifest-path src-tauri/Cargo.toml --bin itunes-audit
~~~

审计命令需要已经存在的应用数据根目录、媒体工具目录和版本清单。程序对 FFmpeg 和 ffprobe 做 SHA-256、实际版本与编码能力检查。输出目录由调用方显式指定，媒体工具目录内放置清单匹配的两个可执行文件。Windows 开发验证使用 [固定媒体工具清单](tooling/media-tools.windows-x64.json)。

~~~text
itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN probe INPUT...
itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN plan OUTPUT_DIR PRESET INPUT...
itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN export OUTPUT_DIR PRESET INPUT...
~~~

`PRESET` 支持 `auto`、`lossless`、`aac_low` 和 `aac_high`。`plan` 输出 JSON，附逐文件预检、计划 ID 及确认类型。需要用户确认时，`export` 在提交前停止。用返回的计划 ID 和确认类型重新执行 `export`，例如 `--approve=PLAN_ID:alac_precision`。工具输出结果 JSON 到标准输出，实际阶段事件到标准错误。

~~~powershell
python tests/audit_smoke.py AUDIT_EXE MEDIA_BIN tooling/media-tools.windows-x64.json .work/testing
~~~

## 转换与验收要点

| 项目 | 规范要求 |
| --- | --- |
| 自动选择 | 默认启用。按实际音频编码判定，无损来源推荐 ALAC，有损来源推荐低压缩率 AAC，保留手动选择。 |
| ALAC 无损 | 优先保留真实采样参数与样本值，通过全量解码比较验证，分别报告已验证、降级或未验证。 |
| AAC-LC 有损 | 双声道低压缩率目标为 320 kbps，高压缩率从 96 kbps 起自适应。高压缩率成品写完元数据后必须小于 200,000,000 字节，达不到就报告该项失败。无损和低压缩率可经逐文件授权超限导出。 |
| 标签与封面 | 尽力保留并逐项回读验证，记录缺失及原因。原始信息无法完整嵌入时，可经授权另存伴随文件。 |
| 路径和文件安全 | 保留源文件，重名输出自动避让，验证通过后提交。取消保留已提交的成品。可控的应用数据、缓存、日志和暂存文件集中存放在安装或解包根目录。 |

详细编码、超限处理、文件提交和验证要求见 `SPEC.md` 第 4 至 8 节、第 10 至 11 节。安装、卸载、构建留存和运行目录要求见第 14 节。

## 开发分工与顺序

- **Codex** 负责 Rust/Tauri 后端、音频与元数据验证、文件和任务管理、测试、依赖及构建分发，同时承担 `SPEC.md` 第 9.3 节约定的 ImageGen 图标专项。正式图标由用户选定。
- **Antigravity** 负责正式前端设计、React 实现、本地化、无障碍，以及已批准图标的界面整合。
- **双方** 共同维护版本化 IPC 契约、集成测试和交接记录。按 `INST.md` 第 5 节和 `SPEC.md` 第 14.2 节约定，在共享 `main` 上按职责协调文件写入，另建分支或 worktree 由维护者明确授权。

按 `SPEC.md` 第 16 节推进。M0 建立仓库、评估平台及依赖、定义 IPC 契约并建立交接记录。M1 验证探测、编码、标签回写和输出。M2 完成逐文件大小控制、授权、安全提交、取消和日志。M3 由 Antigravity 依契约开发正式前端，可与 M1、M2 并行。M4 完成集成、平台及 Apple 客户端实测、安装与卸载验收、图标确认和分发合规检查。
