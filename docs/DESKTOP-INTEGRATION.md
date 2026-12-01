# Windows 桌面集成

## 2026-12-01 首次联调

Antigravity 的 React 界面通过 Tauri 2.13.0 接入 IPC v1 的 16 条命令，并接收任务快照。文件选择器使用真实文件系统，Windows 原生拖放把文件路径交给同一套探测流程。Rust 保存设置、批次快照和最终报告。无损及低压缩率成品验证后如需超限确认，继续操作会提交同一份已验证的暂存文件。取消保留已经提交的成品。

在 Windows 10 22H2 x64（19045.6456）使用 WebView2、MSVC 14.44.35207 和 Windows SDK 10.0.26100.0 编译并启动了实际窗口。使用界面选择合成 WAV 和输出目录，程序自动推荐 ALAC，完成后显示「无损已验证」。固定版 ffprobe 独立识别出 48 kHz、16 位、立体声 ALAC，时长 0.5 秒，大小 9,456 字节。源 WAV 与成品解码为相同格式后，PCM 的 SHA-256 均为 `43c1f6e7c5727dffa76853bd3b3723e72042d9ab68423a1748bc0d48bfb1f6d4`。运行数据出现在验证副本的 `data` 和 `runtime/webview2`，真实成品保存在界面所选目录。

## 版本与本地打包

从项目根目录运行。Windows 环境应具备 Python 3.11 或更新版本、x64 MSVC 工具链、Windows SDK、WebView2、Rust 及项目锁定的 Node 依赖。[Tauri Windows 构建前提](https://v2.tauri.app/start/prerequisites/#windows)

```powershell
npm ci
python scripts/desktop_build.py
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/target-desktop
cargo rustc --locked --manifest-path src-tauri/Cargo.toml --release --target x86_64-pc-windows-msvc --bin itunes-maintenance -- -C target-feature=+crt-static
python scripts/package_desktop.py VERSION MEDIA_BIN --makensis MAKENSIS --maintenance .work/target-desktop/x86_64-pc-windows-msvc/release/itunes-maintenance.exe
```

`VERSION` 取构建输出的完整四段版本。构建在共享检出的 `.work/builds/` 中锁定版本分配，保存 UTC 实际编译时间、ISO 周、Git 提交、输入摘要和可执行文件 SHA-256。失败构建占用已分配编号。同一构建可复用到 Unpack 和 Install，无需重新编译或编号。达到第 999 个构建后，PATCH 进位并从 001 开始。

`MEDIA_BIN` 是 [项目媒体工具清单](../tooling/media-tools.windows-x64.json) 所列归档的 `bin` 目录。暂存时核验 FFmpeg 和 ffprobe 的 SHA-256，并写入包清单及许可证。`MAKENSIS` 使用已校验的 NSIS 3.13 便携版，官方归档 SHA-256 为 `ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8`。[NSIS 官方归档](https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13.zip/download)

候选包落在 `.work/builds/VERSION/`。使用实际运行应用的 Windows 帐户制作暂存目录。确认候选可运行后，可在同一打包命令追加 `--retain-local`。这会更新 `releases/iTunesUploadHelper-Unpack-x64/` 下受清单管理的程序文件，保留该目录的设置、任务与用户文件。安装包按前三段保留在 `releases/`。Install 和 Unpack 都以自身根目录保存运行数据，程序入口位于 `program/`。

## 2026-12-02 本地包验收

- 本轮使用调试构建做本地验收。`0.0.0.003 (2026.49)` 的 Unpack 在 Windows 10 22H2 启动了实际主窗口。WebView2、数据及暂存目录位于包根目录，`program/` 保持为受清单管理的程序和依赖。四段版本已在 Windows 版本资源与编译后的应用元数据中交叉核对。
- NSIS 以当前用户身份运行，安装目录使用实际含中文和空格的项目内路径。完整载荷实测通过应用登记、快捷方式、专用卸载入口、占用时阻止卸载、从 `0.0.0.002` 升至 `0.0.0.003`、阻止降级，以及默认卸载。升级和卸载均按 SHA-256 核对设置、用户文件与导出媒体保持原样。卸载移除了临时应用登记和快捷方式。验证步骤见 [Windows 安装回归](../tests/windows_install_smoke.ps1)。
- Rust 6 项测试、React 6 项、IPC 10 项通过。Rust 覆盖主动清除设置时保留用户媒体及 Unpack 更新保留文件。程序与安装维护工具的 Windows 依赖检查确认无需另装 Visual C++ Redistributable。

## 继续验收

2026-12-02，用户将 Apple Music 指定为实际验收目标，并确认该项通过，本轮免客户端实测。项目内两份合成 M4A 已由 ffprobe 核对编码、标题、艺人、专辑与曲序。在 Apple Music 打开过文件选择器，未提交导入。无损与有损样本分别为 `IUH QA ALAC 2026-12-01.m4a` 和 `IUH QA AAC 2026-12-01.m4a`。

原生窗口已走通文件选择、首次输出目录选择、进度、完成页和实际成品验证。实体拖放、Windows 11、干净环境的目录审计与正式分发合规仍待验收。卸载当前只清理可确认归属的孤立音频暂存，WebView2 可重建缓存的安全回收仍待补齐。
