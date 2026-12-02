# iTunes Upload Helper

- 开始前完整阅读同目录的 INST.md、SPEC.md 和 docs/HANDOFF.md。INST 说明开发分工，SPEC 是产品和验收依据。
- 仓库根目录是 tool.program/itunes.upload.helper。共享 main 按职责协调写入，新增分支或 worktree 须获维护者明确授权。此项目约定优先于工作区默认的任务分支做法。
- Codex 负责 src-tauri 的 Rust 后端、工程、测试、构建及 SPEC 第 9.3 节的原创图标专项。Antigravity 负责正式 React 界面、交互、视觉、无障碍和本地化。
- IPC 变更同步更新 docs/API.md，记录行为、数据类型、确认范围和兼容性。更新交接记录，并区分实际验证、失败和待验证事项。
- 开发工具按 [Windows 桌面集成](docs/DESKTOP-INTEGRATION.md)优先复用共享安装。项目专用缓存和实验产物留在 .work/。保护源媒体和已有输出，禁止提交媒体、私人标签、凭据、日志或二进制构建。
