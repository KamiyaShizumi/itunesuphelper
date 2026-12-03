# 开发交接

## 2026-12-03 设置与关于面板审计

- 按用户要求在本轮直接维护设置与关于面板。设置面板在同一窗口尺寸下保持固定大小。内容超高时仅正文纵向滚动，输出目录和应用目录在各自的整行内完整换行，可选中路径文字。[Apple HIG 布局](https://developer.apple.com/design/human-interface-guidelines/layout) [Apple HIG 滚动视图](https://developer.apple.com/design/human-interface-guidelines/scroll-views)
- 关于面板采用用户指定的标签和许可文案，移除构建类型与目标架构的展示行。版本值保留规范要求的编译周，构建时间值仍使用 UTC。复制诊断信息保留现有字段。
- 项目版权声明显示于关于面板，并随安装版和解压版提供。年份以首次提交为准，署名沿用现有安装器的作者与贡献者。仓库的 GPL 全文保持原文。
- Windows x64 优化构建 `0.0.0.010` 对应 `f82a3fa`。通过 8 项 React 测试和 11 项 IPC 测试。浏览器在 1000×800、580×420 和 410×420 下验证长路径完整换行和无横向滚动。Windows 实测启动无可见控制台，验证了从 `0.0.0.009` 升级、拒绝降级和默认卸载。安装版中的许可文件与解压版校验一致。记录在 `.work/settings-audit-2026-12-03/`。

## 2026-12-03 私有仓库与首个版本发布

- 用户授权建立 [KamiyaShizumi/itunesuphelper](https://github.com/KamiyaShizumi/itunesuphelper) 私有仓库。以原有历史推送共享 `main`，并创建版本标签 `v0.0.0.009`。源码整理与本次 Windows x64 优化构建对应 `4fc4443`。
- 根目录 README 提供目录导航，构建、测试和发布文档分开。七张图标预览移入 `art/icon/previews/`，逐个核对 SHA-256。十二份历史构建与安装日志归入 `.work/logs/windows-history/`。本地候选包、依赖和运行数据保存在项目的忽略目录。
- [0.0.0.009](https://github.com/KamiyaShizumi/itunesuphelper/releases/tag/v0.0.0.009) 是源码预发布。已校验远端三份附件的摘要。固定媒体工具的完整对应源码和构建材料仍待补齐，完整安装包供本机使用。详见 [发布与依赖说明](RELEASING.md)。
- 共通过 7 项 React 测试、11 项 IPC 测试和 7 组真实转码回归。优化构建首次遇到 MSVC 长路径限制，`0.0.0.008` 保留为空号。将构建目录缩短到 `.work/r` 后生成 `0.0.0.009`，并在 Windows 10 22H2 x64 实测主窗口正常打开且没有可见控制台。
- 临时安装回归验证了从 `0.0.0.007` 升至 `0.0.0.009`、拒绝降级、占用时阻止卸载，以及卸载后保留设置和用户文件。远端发布回执、构建与测试日志在 `.work/repository-preparation/`。

## 2026-12-03 Windows 启动控制台修复

- 桌面主程序在 Windows 调试和发布构建中均使用图形子系统。核对旧调试构建 `0.0.0.006` 的 PE 子系统为控制台（3），新调试构建 `0.0.0.007` 为图形（2）。源码提交为 `3d7871b`。[Rust 运行时参考](https://doc.rust-lang.org/reference/runtime.html#the-windows_subsystem-attribute)
- 在 Windows 10 22H2 x64 通过无控制台父进程启动 `0.0.0.007`。主窗口正常显示。启动期间观察到 3 次 FFmpeg 和 1 次 ffprobe 调用，新增可见控制台窗口数为 0。Rust 核心 8 项测试通过，含固定媒体工具的真实转码。
- 本地 `releases/` 的免安装版和安装包均为 `0.0.0.007`，已核对版本资源和 SHA-256。启动及打包校验记录位于 `.work/console-2026-12-03/`。

## 2026-12-02 性能与界面迭代（Codex）

- 用户要求继续自行迭代，以 UI 效果、后端效率、内存与磁盘为重点。本轮据此调整 Antigravity 已提交的导入区、队列及底部操作区。该授权适用于本轮优化，后续前端职责继续按 INST 第 2 节执行。
- 保留 B03、现有字体和配色。导入区显示拖放及识别进度，识别完成后恢复导出。窄窗口重排文件信息，预设菜单按内容区可用高度放置。实现可选的 [拖放反馈事件](API.md#传输)。
- Rust 延后固定媒体工具校验、缩小 FFprobe 返回数据和所需的 PCM 验证数据，并降低标签写入的重复分配。安装及受清单管理的 Unpack 在支持的卷上压缩两份固定媒体工具，继续核验原始 SHA-256。
- 本轮源码为 `80336d2` 和 `db84223`。本地已保留 `0.0.0.004` Unpack 和 Install。窗口出现明显提前，NTFS 中的媒体工具实际少占 85.9 MB。大封面峰值内存接近原版，窗口出现后第 5 秒的进程树私有提交量略升。详见 [实测与验收](DESKTOP-INTEGRATION.md#2026-12-02-资源与界面复测)。

## 2026-12-02 Codex 继续 M4

- 用户决定由 Codex 继续收尾，本轮无需回交 Antigravity。已检查的前端及锁文件以独立基线 `a54f822` 纳入本地 `main`。
- Apple Music 为客户端验收目标，用户确认通过并免本轮客户端实测。两份本地合成样本的编码与标签已独立核对。在 Apple Music 未提交导入。
- Windows 10 22H2 实测 `0.0.0.003` Unpack 启动及 Install 安装、`0.0.0.002` 升级、拒绝降级、占用保护和默认卸载。版本校验、同一二进制复用、保留文件的核对和复验方式见 [Windows 桌面集成](DESKTOP-INTEGRATION.md)。

## 2026-12-01 首次桌面联调（Codex）

- IPC v1 已接入真实 Windows 桌面。Windows 10 22H2 实测 WAV 导出 ALAC，独立解码比对采样值一致。构建方式、运行数据和剩余验收项见 [Windows 桌面集成](DESKTOP-INTEGRATION.md)。

## 2026-11-29 M3 正式前端完成（Antigravity）

- **前端工程与职责边界**：在项目根目录建立 Vite + React 19 + TypeScript 工程（`package.json`、`vite.config.ts`、`tsconfig.json`、`index.html`、`src/`）。严格通过 `ipc/v1/types.ts` 和注入的 `Backend` 接口通信，未在前端复制音频探测、编码规划、大小判定或标签处理逻辑；未修改 `src-tauri/`、`ipc/v1/*`、`art/icon/*`、`INST.md`、`SPEC.md`、`LICENSE`。
- **视觉、字体与自有控件**：采用轻量桌面工具视觉方案（支持系统浅色/深色主题、`prefers-reduced-motion`、高 DPI 及 200% 缩放）；内置离线开源字体 `@fontsource/ibm-plex-sans`、`@fontsource/ibm-plex-mono` 与 `@fontsource-variable/noto-sans-sc`（SIL OFL 1.1），无在线字体依赖。全部交互控件（`AppButton`、`AppSegmentedControl`、`AppSwitch`、`AppCheckbox`、`AppDropdown`、`AppDialog`、`AppProgressBar`、`AppPathBrowser`）均为应用自有实现，零原生 `<select>` 或 `<input type="file">`。
- **功能覆盖**：
  - 拖放与自绘路径选择器（`AppPathBrowser`）支持多文件/目录导入与可写输出目录选择。
  - 队列展示源编码分类、采样率、有效位深（未知显式标注）、声道、时长、十进制字节大小及标签/封面数；支持单曲/批量预设覆盖与恢复自动推荐，选择有损时才显示两档压缩率。
  - 导出前预检面板逐项展示 SPEC 第 6 节三档 200 MB 原文提示（中文原文保留，英文对应本地化）、`alac_precision` 预计参数变化、建议模式切换重算及逐项允许/跳过。
  - 转换中界面支持不定进度条、逐项阶段与重试次数展示、任务取消以及任务中 `final` 超限确认与重连恢复。
  - 完成面板实现三层渐进展开（批次摘要与“打开输出路径” → 逐文件完整输入/输出与音频/标签/200 MB 核验详情 → 真实执行命令与复制）；模拟后端明确标示 `MOCK` / 演示数据提示。
  - 设置与关于界面实现自动推荐开关、默认输出目录、中英切换、存储与缓存分类清理（带清理前确认与受保护项说明），以及 B03 正式图标、开发者链接 `https://github.com/KamiyaShizumi` 和离线 `GPL-3.0-or-later` 许可证全文。
- **已运行验证**（均在 2026-12-01 文案去防御化迭代后通过）：
  - `npm.cmd run typecheck`（`tsc --noEmit && tsc --project ipc/tsconfig.json`）：通过。
  - `npm.cmd run test`（Vitest + React Testing Library 6 项端到端集成测试，覆盖无原生控件断言、路径面包屑导航、混合导入、自动开关刷新、32→24 位确认与参数对比矩阵、三档 200 MB 原文及高压缩失败隔离、任务中最终确认与取消保留已提交项、缺失标签警告、三层完成面板与全部展开、缓存清理、中英切换及关于页）：6/6 通过。
  - `npm.cmd run test:ipc`（`tests/ipc-mock.test.mjs`）：8 通过，1 跳过（`ITUNES_IPC_SAMPLE` 未设置）。
  - `npm.cmd run build`（`vite build` 输出至 `dist/`）：通过。
  - 浏览器实测 `http://localhost:5173/`（1280×800）：零控制台错误；完成队列对齐表、下拉菜单视口自适应翻转、路径面包屑、预检状态边框与中文提示、完成面板输入/输出对比矩阵、命令卡片标题栏复制按钮及设置存储分类表等界面验收。
  - 文案去防御化：重写 `src/i18n/zh-CN.ts` 与 `src/i18n/en.ts` 的冗长声明、重复提示与生硬错误文案为自然平实语气，同时严格保留 SPEC 第 6 节三段 200 MB 中文原文、GPL-3.0-or-later 授权声明与真实失败/降级披露。
- **M4 桌面集成待办（Codex）**：
  - 在 Tauri 2 桌面入口注入 `TauriTransport`（`window.__ITUNES_TAURI_TRANSPORT__` 或 `connectDesktopBackend({ invoke, listen })`），将 `dist/` 作为 `frontendDist`，并在 `src-tauri/` 注册全部 `IPC v1` 命令、`job-event` 事件与 B03 `icon.ico` / `icon.png` 资源。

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
