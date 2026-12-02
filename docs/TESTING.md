# 测试与后端审计

命令从项目根目录运行。先按 [Windows 构建说明](DESKTOP-INTEGRATION.md#版本与本地打包)准备锁定的依赖和媒体工具。

## 前端与 IPC

```powershell
npm.cmd run typecheck
npm.cmd test
npm.cmd run test:ipc
npm.cmd run build
```

浏览器预览使用 `npm.cmd run dev`。界面中的 `MOCK` 标记表示正在使用模拟数据。Rust 序列化对照测试读取下文生成的样本。

## Rust 与真实媒体

```powershell
$mediaBin = $env:FFMPEG_9_1_ESSENTIALS_BIN
$env:CARGO_TARGET_DIR = Join-Path (Get-Location) .work/target-desktop
cargo test --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
cargo build --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc --bin itunes-audit
$auditExe = Join-Path $env:CARGO_TARGET_DIR x86_64-pc-windows-msvc/debug/itunes-audit.exe
python tests/audit_smoke.py $auditExe $mediaBin tooling/media-tools.windows-x64.json .work/testing --ipc-sample .work/ipc-rust-sample.json
$env:ITUNES_IPC_SAMPLE = ".work/ipc-rust-sample.json"
npm.cmd run test:ipc
```

真实媒体回归会生成合成样本。Rust 中默认跳过的桌面集成测试要求 `ITUNES_TEST_MEDIA_BIN` 指向与测试暂存目录同卷、支持创建硬链接的固定媒体工具目录。设置该变量后，可在测试命令末尾追加 `-- --include-ignored`。

## 审计命令

```text
itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN probe INPUT...
itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN plan OUTPUT_DIR PRESET INPUT...
itunes-audit APP_ROOT MEDIA_BIN MEDIA_PIN export OUTPUT_DIR PRESET INPUT...
```

`APP_ROOT` 是已存在的测试应用根目录，`MEDIA_PIN` 使用 [媒体工具清单](../tooling/media-tools.windows-x64.json)。审计会核对 FFmpeg 和 ffprobe 的 SHA-256、版本及编码能力。输出目录由调用方指定。

`PRESET` 支持 `auto`、`lossless`、`aac_low` 和 `aac_high`。`plan` 输出逐文件预检 JSON，包含计划 ID 和确认类型。遇到需要确认的警告时，`export` 在提交前停止。根据实际决定使用对应计划和确认类型重试，例如 `--approve=PLAN_ID:alac_precision`。结果 JSON 写到标准输出，阶段事件写到标准错误。

## 桌面与安装回归

- 在 Windows 正常启动新构建，检查主窗口、文件选择、探测和导出。以变更相关的场景为准记录结果。
- [安装回归脚本](../tests/windows_install_smoke.ps1)在项目内的临时位置检查初装、升级、拒绝降级、占用保护和卸载后保留用户文件。脚本在发现已有应用登记或快捷方式时停止。
- 历次 [Windows 实测](DESKTOP-INTEGRATION.md)与 [开发交接](HANDOFF.md)记录具体平台、版本和实际结果。
