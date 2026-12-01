# Windows 桌面集成

## 2026-12-01 首次联调

Antigravity 的 React 界面通过 Tauri 2.13.0 接入 IPC v1 的 16 条命令，并接收任务快照。文件选择器使用真实文件系统，Windows 原生拖放把文件路径交给同一套探测流程。Rust 保存设置、批次快照和最终报告。无损及低压缩率成品验证后如需超限确认，继续操作会提交同一份已验证的暂存文件。取消保留已经提交的成品。

在 Windows 10 22H2 x64（19045.6456）使用 WebView2、MSVC 14.44.35207 和 Windows SDK 10.0.26100.0 编译并启动了实际窗口。使用界面选择合成 WAV 和输出目录，程序自动推荐 ALAC，完成后显示「无损已验证」。固定版 ffprobe 独立识别出 48 kHz、16 位、立体声 ALAC，时长 0.5 秒，大小 9,456 字节。源 WAV 与成品解码为相同格式后，PCM 的 SHA-256 均为 `43c1f6e7c5727dffa76853bd3b3723e72042d9ab68423a1748bc0d48bfb1f6d4`。运行数据出现在验证副本的 `data` 和 `runtime/webview2`，真实成品保存在界面所选目录。

允许从项目根目录运行以下命令复现开发构建。Windows 环境应具备 x64 MSVC 工具链、Windows SDK、WebView2、Rust 及项目锁定的 Node 依赖。[Tauri Windows 构建前提](https://v2.tauri.app/start/prerequisites/#windows)

```powershell
npm ci
npm run build
cargo build --locked --manifest-path src-tauri/desktop/Cargo.toml --target x86_64-pc-windows-msvc
python scripts/stage-unpack.py src-tauri/desktop/target/x86_64-pc-windows-msvc/debug/itunes-upload-helper.exe MEDIA_BIN .work/local-desktop
```

`MEDIA_BIN` 是 [项目媒体工具清单](../tooling/media-tools.windows-x64.json) 所列发行归档中的 `bin` 目录。暂存时核验两个媒体可执行文件的 SHA-256，并写入包清单及许可证。建议使用最终运行应用的 Windows 帐户生成暂存目录。脚本支持校验并复用内容相同的现有目录。

## 继续验收

原生窗口本轮走通文件选择、首次输出目录选择、进度、完成页和实际成品验证。实体拖放、Windows 11、Apple Music/iTunes 实际导入、Install 安装升级卸载、四段版本自动分配与正式分发合规仍属 M4 验收项。关于页当前允许显示缺少的开发构建信息。
