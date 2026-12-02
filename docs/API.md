# 前后端 IPC v1

浏览器开发使用 [模拟后端](../ipc/v1/mock.ts)，Windows 桌面使用 [Rust 后端](../src-tauri/src/desktop/mod.rs) 和 [Tauri 入口](../src-tauri/desktop/src/main.rs)。[TypeScript 契约](../ipc/v1/types.ts) 复用 Rust 的 Source、Audio、ExportPlan 和 ExportReport 字段。

## 传输

- React 入口注入同一个 `Backend` 实例。浏览器开发使用 `createMockBackend()`，桌面入口通过 `connectDesktopBackend({ invoke, listen })` 接入 Tauri 2。启动握手 `get_backend_info` 返回版本及模式，版本不匹配时显示错误。
- Tauri 命令形如 `invoke("get_job", { request: { ipc_version: 1, payload: { job_id } } })`。Rust 命令的业务参数为 `request`，内层 DTO 字段采用 snake_case。失败采用 `{ code, message }`，前端以 `code` 匹配本地化文字，诊断详情按纯文本呈现。[Tauri 调用 Rust](https://v2.tauri.app/develop/calling-rust/)
- `subscribe` 订阅 `job-event`，返回解除订阅函数。事件携带 `{ ipc_version, snapshot }`。重连先订阅再读取 `list_jobs` 或 `get_job`，事件和读取结果按任务 ID 合并，采用每个任务收到的最高 `sequence`。离开页面时解除订阅。[Tauri 事件订阅](https://v2.tauri.app/develop/calling-frontend/)
- 桌面端可通过 `subscribeInputDrop` 订阅窗口的 `input-drop` 事件。事件携带 `{ paths }`，为 Windows 本机拖放提供实际路径，接收后沿用 `discover_inputs` 的验证与探测。
- 可选的 `subscribeInputDrag` 订阅 `input-drag`，接收 `{ active: boolean }`。文件进入窗口时为 `true`，离开或释放时为 `false`。用于显示拖放反馈。路径仍通过 `input-drop` 交付，原 IPC v1 调用方可继续使用。

## 命令

| 命令 | 输入与返回 |
| --- | --- |
| `get_backend_info` | 返回协议版本和运行模式。 |
| `get_settings` / `update_settings` | 读写语言、自动预设及输出目录。更新提交 `expected_revision` 和变动字段，冲突后重新读取。 |
| `discover_inputs` | 接收本地绝对路径，返回 `{ source, recommended_preset }` 项、跳过数量及逐路径问题。 |
| `browse_directory` | 接收 `path` 与 `input` 或 `output` 用途。`null` 从根入口开始，输出目录依据 `writable` 选择。 |
| `plan_export` | 提交 `source_id`、可选手选档位和本批输出目录。逐项返回计划、估算依据、预计参数变化及所需确认。 |
| `start_export` | 接收 `request_id`、选中的 `{ plan_id, revision }` 和所需预检确认。相同请求 ID 与参数返回同一任务，新一轮导出重新预检。 |
| `list_jobs` / `get_job` | 读取任务快照，包含批次输出目录、逐项状态、尝试次数、待确认或产出路径。 |
| `resolve_confirmation` | 以 `job_id`、`confirmation_id`、`plan_id`、`revision` 提交 `allow` 继续或 `skip` 跳过。 |
| `cancel_job` | 幂等取消任务，保留已提交的项目。 |
| `get_result_details` | 按任务与计划 ID 获取终态详情。`report` 保留 Rust 字段，`display_commands` 供展示和复制。 |
| `open_output_directory` | 按 `job_id` 打开并返回该批次实际输出目录。模拟后端返回样例路径。 |
| `get_storage_usage` / `clean_storage` | 展示后端划分的清理类别，按所选类别清理并返回释放空间、最新统计与失败项。 |
| `get_about` | 读取版本、UTC ISO 编译周、构建信息、开发者及许可。缺少的信息返回 `null`。 |

## 状态与确认

- 字节为十进制，码率为 bit/s，时长为秒。未知值为 `null`。快照提供处理阶段，当前没有百分比字段，进行中可显示不定进度。
- `preset: null` 表示采用后端推荐。前端保留每项选择来源，设置变化时只刷新尚未手选且尚未开始的项目。调整档位或目标路径后重新预检，按新计划收集确认。
- 预检确认的 `phase` 为 `preflight`。仅把用户选择继续的文件和相应 `allow` 决定提交给 `start_export`。跳过时将该文件从导出请求移除。最终确认由任务快照提供 `phase: "final"` 及 `actual_bytes`，使用 `resolve_confirmation` 提交决定。
- 高压缩率要求写入 Tag 后的成品小于 `200000000` 字节。确认继续只授权尝试。无法满足大小限制则该项为 `failed`，错误码 `size_target_unreachable`，输出路径为空。仅无损和低压缩率可经逐项授权超限导出。三段中文提示采用第 6 节原文。[SPEC.md](../SPEC.md)
- `finished` 表示批次处理结束，逐项结果可能是完成、带警告完成、失败或取消。完成界面依次提供批次摘要、逐项转换详情、命令审计。`simulated: true` 的详情为演示数据。

React 只呈现探测、计划和验证结果。桌面后端负责媒体程序配置、文件授权、体积判断、确认有效性、持久化和报告。`ipc/v1/fixtures.ts` 仅供开发演示。
