# 开发交接

## 2026-11-29 前端交接就绪

- M3 可以开始。[Antigravity 交接入口](ANTIGRAVITY.md) 包含工程入口、职责、图标和联调场景。IPC v1 的类型、模拟后端和 Tauri 调用适配器位于 `ipc/v1/`。核心 Source、Audio、ExportPlan、ExportReport 字段已与实际 Rust 审计输出对照。
- B03 经用户选定。PNG 母版与候选原图完全一致，ICO 的七个尺寸均通过文件结构和 Windows `LoadImageW` 原生加载检查。[正式图标及校验记录](../art/icon/README.md)
- 现有 VS Code 自带的 TypeScript 6.0.3 严格检查通过。Node 24.12.0 的联调验证覆盖 8 项模拟后端与桌面适配器场景，以及 1 项实际 Rust DTO 对照。固定 FFmpeg 的 7 组审计回归再次通过。
- Tauri 命令注册、持久任务和实际桌面事件仍待 Codex 接入。M3 在浏览器中使用模拟后端开发正式界面，桌面程序与 Install/Unpack 在集成阶段验证。

在项目根目录执行以下命令。`AUDIT_EXE` 和 `MEDIA_BIN` 使用现有审计可执行文件与经过清单校验的媒体工具目录。

~~~powershell
python tests/audit_smoke.py AUDIT_EXE MEDIA_BIN tooling/media-tools.windows-x64.json .work/testing --ipc-sample .work/ipc-rust-sample.json
$env:ITUNES_IPC_SAMPLE = ".work/ipc-rust-sample.json"
node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON --test tests/ipc-mock.test.mjs
~~~

## 2026-11-29 后端首轮

- 工程范围为 tool.program/itunes.upload.helper。基线提交 62b1484 收录原有两份 v1.1 规范及整理后的项目入口。Git 继续使用项目约定的共享 main。工作区通用开发指南 1.0.0 和 Git 细则 1.0.1 已核对。项目采用 INST 第 5 节及 SPEC 第 14.2 节的 main 协作规则。
- M0 已建立独立本地 Git、GPL 全文、媒体工具验证清单、Rust crate、IPC 契约草案及本交接。项目中央登记仍由上级工作区覆盖，独立条目及正式产品资源包待另行接入。
- 第一批后端实现包括递归发现、实际音频流分类、逐文件预检、ALAC 和 AAC-LC 转换、兼容音频流复制、结构化进度和命令记录、标签映射与回读、全量 PCM 样本校验、分档大小控制及安全提交。实际运行从 Rust 审计命令进入。[IPC v1](API.md)
- 首轮美术共九张独立 ImageGen 原图。采用中央共同美术与界面规范 4.2.0 的图标检查方式，记录原图、提示、SHA-256、编号总览及浅深背景的 16 至 256 px 尺寸预览。[图标候选](../art/icon/README.md)

## 环境与依赖

- 本机 Windows 内核 10.0.19045。Rust 1.91.1 的 x86_64-pc-windows-gnu 通过类型检查，链接时缺少汇编器。实际构建与测试改用项目内官方 Rust 1.100.1 的 x86_64-pc-windows-gnullvm，包含 rust-mingw，链接器为随附 rust-lld。Rust 锁文件保留 crates.io 来源及校验值。本机沙箱的 Schannel 连接失败，初次拉取 Rust crates 使用项目内的临时本地代理转取 crates.io，后续使用缓存离线构建。[Rust Windows gnullvm](https://doc.rust-lang.org/rustc/platform-support/windows-gnullvm.html)
- FFmpeg 9.1 Windows essentials 与对应 ffprobe 已实际执行版本和编码器帮助命令。发布归档地址与摘要、两个可执行文件的摘要均在 [媒体工具清单](../tooling/media-tools.windows-x64.json)。Gyan 的实测构建配置包括 --enable-gpl、--enable-version3，第三方库、对应源码和构建材料的完整分发审查在正式打包前完成。[FFmpeg Windows 构建入口](https://ffmpeg.org/download.html) [9.1 发行归档](https://github.com/GyanD/codexffmpeg/releases/tag/9.1)
- Windows 桌面 Tauri、WebView2、安装器及卸载器仍待接入与运行审计。按发布验收补齐 Windows MSVC 工具链，接入获批的 B03 图标与正式 React 产物。[Tauri Windows 环境要求](https://v2.tauri.app/start/prerequisites/#windows)

## 已运行的验证

- cargo fmt 检查及两项 Rust 单测通过。检查 199,999,999、200,000,000、200,000,001 字节的严格阈值，以及高压缩率重试的下调和停止条件。
- 使用锁文件实际构建优化版 itunes-audit。用 tests/audit_smoke.py 和固定的 FFmpeg 运行七组集成检查并通过。包括 44.1 kHz 16 位与 96 kHz 24 位 ALAC 逐样本一致、已有 ALAC/AAC 的音频流复制、32 位 ALAC 降级的导出前确认、AAC-LC 两档、内嵌原始 PNG 及标签回读、标准曲号与总曲数、中文文件名、同名输出避让、递归发现、错误扩展名、多音轨拒绝、源文件摘要与暂存清理。
- 已以真实短音频完成高压缩率导出。200 MB 临界字节和重试策略使用单测验证，真实长音频触发 200 MB 超限及多轮重试仍待验证。
- 按原始规范的 SHA-256 校验 INST.md 与 SPEC.md，确认字节一致。核对新增文档链接、图标原件透明度和尺寸、原图及媒体程序的摘要。

## 待完成

- 后端扩充格式专用元数据覆盖、章节、伴随文件、异常或超大 Tag 回退策略和更多实际模式样本。当前标签写入仅支持审计构建自行生成的尾部 moov 布局，限制标签载荷 24 MiB、原始 moov 64 MiB。输出重新读取后逐项报告可观察到的缺失。
- M2 继续完善持久化设置和任务日志、任务 ID 与队列、运行中取消入口、最终确认后继续已暂存成品、进程树终止、跨卷事务日志和崩溃恢复、运行目录和空间审计。
- 保留正式前端给 Antigravity。双方接入真实 Tauri 调用与事件后进行 M4，验证真实 Apple 客户端本地导入、Windows 10/11、安装升级卸载、版本号及构建留存。软件的高压缩率采用严格十进制门槛。Apple 公布的 200 MB 条件适用于同步资料库的云端内容。[Apple Music Windows 使用手册](https://support.apple.com/guide/music-windows/access-your-music-library-on-all-your-devices-musa3dd5209/windows)
