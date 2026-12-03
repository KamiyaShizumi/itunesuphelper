# Windows 桌面集成

## 版本与本地打包

在 Git 检出的项目根目录使用 x64 MSVC 开发环境。准备 Python 3.11 或更新版本、Visual Studio Build Tools、Windows SDK、WebView2、Rust 1.92 或更新版本及 Node.js。新设备先核对 `cargo -V` 和 `rustc -vV`。[Tauri Windows 构建前提](https://v2.tauri.app/start/prerequisites/#windows)

```powershell
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/r
npm.cmd ci
python scripts/desktop_build.py
cargo rustc --locked --manifest-path src-tauri/Cargo.toml --release --target x86_64-pc-windows-msvc --bin itunes-maintenance -- -C target-feature=+crt-static
$maintenance = Join-Path $env:CARGO_TARGET_DIR x86_64-pc-windows-msvc/release/itunes-maintenance.exe
python scripts/package_desktop.py VERSION $env:FFMPEG_9_1_ESSENTIALS_BIN --makensis MAKENSIS --maintenance $maintenance
```

`VERSION` 取构建输出的完整四段版本。`.work/builds/` 的构建记录及 Git 版本标签共同决定下一个编号。构建脚本锁定本地版本分配，记录 UTC 编译时间、ISO 周、Git 提交、输入摘要和可执行文件 SHA-256。失败构建占用已分配编号。同一构建可复用到 Unpack 和 Install。达到第 999 个构建后，PATCH 进位并从 001 开始。

本机已验证 Rustup 管理的共享 Rust 1.100.1 x64 MSVC。使用 `--dev` 生成调试版。Cargo 依赖已经缓存时可追加 `--offline`。编译输出和 Node 依赖留在本项目。检出路径较深时，使用 `.work/r` 这样的短构建目录，降低 MSVC 链接时遇到路径长度限制的风险。

设置 `FFMPEG_9_1_ESSENTIALS_BIN` 指向 [项目媒体工具清单](../tooling/media-tools.windows-x64.json)所列官方 ZIP 解压后的 `bin`。打包时校验 FFmpeg 和 ffprobe 的 SHA-256，并随包写入许可证。`MAKENSIS` 指向 NSIS 3.13 的 `makensis.exe`，官方归档 SHA-256 为 `ba63dffc4410ee89193e1cb5a41989991bd77c61068da17e3156d136b7b0b3d8`。[NSIS 官方归档](https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13.zip/download)

候选包落在 `.work/builds/VERSION/`。使用实际运行应用的 Windows 帐户制作暂存目录。确认候选可运行后，可在同一打包命令追加 `--retain-local` 更新 [本地版本目录](../releases/README.md)。升级保护设置、持久任务和用户文件。Install 与 Unpack 都以自身根目录保存运行数据，受清单管理的发布包从 `program/` 启动。

[测试与后端审计](TESTING.md)记录回归命令。[发布流程](RELEASING.md)记录 Git 标签、源码归档和安装包发行要求。

## 2026-12-01 首次联调

Antigravity 的 React 界面通过 Tauri 2.13.0 接入 IPC v1 的 16 条命令，并接收任务快照。文件选择器使用真实文件系统，Windows 原生拖放把文件路径交给同一套探测流程。Rust 保存设置、批次快照和最终报告。无损及低压缩率成品验证后如需超限确认，继续操作会提交同一份已验证的暂存文件。取消保留已经提交的成品。

在 Windows 10 22H2 x64（19045.6456）使用 WebView2、MSVC 14.44.35207 和 Windows SDK 10.0.26100.0 编译并启动了实际窗口。使用界面选择合成 WAV 和输出目录，程序自动推荐 ALAC，完成后显示「无损已验证」。固定版 ffprobe 独立识别出 48 kHz、16 位、立体声 ALAC，时长 0.5 秒，大小 9,456 字节。源 WAV 与成品解码为相同格式后，PCM 的 SHA-256 均为 `43c1f6e7c5727dffa76853bd3b3723e72042d9ab68423a1748bc0d48bfb1f6d4`。运行数据出现在验证副本的 `data` 和 `runtime/webview2`，真实成品保存在界面所选目录。

## 2026-12-02 本地包验收

- 本轮使用调试构建做本地验收。`0.0.0.003 (2026.49)` 的 Unpack 在 Windows 10 22H2 启动了实际主窗口。WebView2、数据及暂存目录位于包根目录，`program/` 保持为受清单管理的程序和依赖。四段版本已在 Windows 版本资源与编译后的应用元数据中交叉核对。
- NSIS 以当前用户身份运行，安装目录使用实际含中文和空格的项目内路径。完整载荷实测通过应用登记、快捷方式、专用卸载入口、占用时阻止卸载、从 `0.0.0.002` 升至 `0.0.0.003`、阻止降级，以及默认卸载。升级和卸载均按 SHA-256 核对设置、用户文件与导出媒体保持原样。卸载移除了临时应用登记和快捷方式。验证步骤见 [Windows 安装回归](../tests/windows_install_smoke.ps1)。
- Rust 6 项测试、React 6 项、IPC 10 项通过。Rust 覆盖主动清除设置时保留用户媒体及 Unpack 更新保留文件。程序与安装维护工具的 Windows 依赖检查确认无需另装 Visual C++ Redistributable。

## 2026-12-02 资源与界面复测

比较同一台 Windows 10 22H2 x64 上的 MSVC 调试构建。每版用两个独立 WebView2 配置启动。进程启动后每 250 毫秒检查主窗口和 WebView2 数据目录，确认窗口出现后第 5 秒统计主程序及子进程的私有提交量。媒体工具校验移到窗口创建之后，首次探测仍等待校验完成。

| 指标 | 0.0.0.003 | 0.0.0.004 |
| --- | ---: | ---: |
| 主窗口出现 | 20.49 至 40.36 秒 | 2.45 至 2.81 秒 |
| 窗口出现后第 5 秒的进程树私有提交量 | 194.74 至 198.63 MB | 199.98 至 200.55 MB |
| 主程序大小 | 23,212,032 字节 | 21,837,824 字节 |
| Install 安装包大小 | 93,339,700 字节 | 91,931,793 字节 |
| Vite 静态资源 | 6,914,063 字节 | 5,416,730 字节 |
| 大封面 ALAC 导出峰值工作集 | 43.56 MB | 43.50 MB |

大封面样本为嵌入 12,588,863 字节 PNG 的合成 FLAC。用相同 MSVC 调试配置构建审计工具的 `4a5bbe4` 和 `db84223` 两个版本，按旧、新、新、旧的顺序运行，记录审计进程自身峰值工作集。表内为每版两次的中位数。逐次独立提取的封面均与输入 SHA-256 一致，报告均为 ALAC 无损已验证。标签处理减少了重复复制，本样本峰值工作集仅减少约 0.06 MB。

无损输出与有损来源的变化检测继续使用完整解码及 PCM 摘要。转为 AAC 且无需比较样本值时，同样完整解码，样本计数所用的管道数据从 8 字节降到 2 字节每样本。FFprobe 仅返回当前操作所需字段，输出标签继续独立回读核验。[FFprobe 参考](https://ffmpeg.org/ffprobe.html)

受清单管理的 Unpack 在本机 NTFS 的实际交付目录中，两份媒体工具从未压缩的 220,965,888 字节降至 135,032,832 字节，节省 85,933,056 字节，占两份工具的 38.9%。使用 Windows 的 `GetCompressedFileSizeW` 测量，两份文件的逻辑大小和 SHA-256 均与锁定媒体工具一致。安装工具也在暂存阶段使用同一压缩逻辑，卷无法压缩时继续使用原始文件。[Windows 文件压缩](https://learn.microsoft.com/en-us/windows/win32/api/winioctl/ni-winioctl-fsctl_set_compression)

在 1060、580 和 410 CSS px 的浏览器预览检查浅色、深色、队列与底部操作区。窄窗口检验键盘打开和关闭预设菜单，确认菜单可见范围。真实窗口启动、Rust 8 项、React 7 项、IPC 11 项和固定媒体工具的 7 组真实转码检查均通过。本轮桌面拖放反馈已通过事件契约测试，实体拖放仍待验收。[Apple HIG 布局](https://developer.apple.com/design/human-interface-guidelines/layout) [Apple HIG 拖放](https://developer.apple.com/design/human-interface-guidelines/drag-and-drop) [Apple HIG 无障碍](https://developer.apple.com/design/human-interface-guidelines/accessibility)

本地 `releases/` 已保留 `0.0.0.004 (2026.49)` 的受清单管理 Unpack 和 Install，版本资源和 SHA-256 均与构建记录一致。临时安装验证通过从 `0.0.0.003` 升级、拒绝降级、占用时保护卸载，以及默认卸载后保留设置、用户文件和音频成品。临时应用登记及快捷方式已移除。测量数据、截图与回归日志保存在 `.work/perf-2026-12-02/`。

## 继续验收

2026-12-02，用户将 Apple Music 指定为实际验收目标，并确认该项通过，本轮免客户端实测。项目内两份合成 M4A 已由 ffprobe 核对编码、标题、艺人、专辑与曲序。在 Apple Music 打开过文件选择器，未提交导入。无损与有损样本分别为 `IUH QA ALAC 2026-12-01.m4a` 和 `IUH QA AAC 2026-12-01.m4a`。

原生窗口已走通文件选择、首次输出目录选择、进度、完成页和实际成品验证。实体拖放、Windows 11、干净环境的目录审计与正式分发合规仍待验收。卸载当前只清理可确认归属的孤立音频暂存，WebView2 可重建缓存的安全回收仍待补齐。
