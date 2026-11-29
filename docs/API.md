# 前后端契约草案 1

本文记录第一批 Rust DTO 和后续 Tauri 桥接边界。以 SPEC 第 15 节定义完整产品行为。首批 DTO 的 JSON 序列化已通过审计命令行暴露，桌面端 invoke 和事件接入待建立。

## 第一批接口

| 契约名称 | Rust 入口 | 行为 |
| --- | --- | --- |
| discover_inputs | AudioService::discover_inputs | 接收本地路径列表，返回 inputs、skipped 和逐路径 issues。以实际音频流判定编码，单文件存在多条音频流时返回明确错误。 |
| plan_export | AudioService::plan_export | 根据服务端保留的 Source、已选输出目录、自动选择状态和手动档位，返回不可变 plan。通过 id 和 revision 进行引用。 |
| start_export | AudioService::start_export | 执行一项计划，逐次报告阶段，返回 ExportReport。时长未知时 estimated_bytes 为 null。 |

字段采用 snake_case。外层诊断包装的 ipc_version 为 1。路径为本地绝对路径。数值大小为字节，码率为 bit/s，时长为秒。缺少实测值用 null。React 调用接入后，文件句柄、探测数据、大小判定和编码计划由 Rust 生成并持有。

## DTO 与状态

- Source 包含 id、path、relative_path、bytes、kind、audio、tag_count、cover_count。kind 为 lossless、lossy 或 unknown。audio 包含 codec、profile、sample_format、sample_rate、effective_bits、channels、channel_layout、duration_seconds、bitrate。
- Preset 为 lossless、aac_low 或 aac_high。前端保存是否手动指定，设置变化只重新推荐未开始且未手动指定的项。
- ExportPlan 包含 id、revision、source、output_directory、preset、strategy、target_bitrate、estimated_bytes 和 warnings。strategy 为 copy_audio_stream、encode_alac 或 encode_aac。
- Confirmation 包含 plan_id、revision 和 kind。kind 目前为 size_limit 或 alac_precision。按文件、计划版本和警告单独确认。size_limit 对高压缩率只授权尝试，成品仍须严格小于 200,000,000 字节。
- Progress 包含 sequence、stage、attempt。阶段为 encoding、writing_tags、verifying 和 committing。消息只报告真实阶段，百分比待后续实现。
- ExportReport 包含 plan_id、revision、state、输入输出实测音频和样本数、estimated_bytes、actual_bytes、output_path、lossless、tags、warnings、required_confirmation、accepted_confirmations、error、attempts、commands 和 tools_version。lossless 为 verified、degraded、unverified 或 not_applicable。
- state 为 completed、completed_with_warnings、needs_confirmation、failed 或 cancelled。needs_confirmation 附警告和建议档位，output_path 为 null。对同一计划进行审计重试时必须传入对应授权。本轮命令行会重新核验并从源执行，桌面任务在最终确认期间保留已验证的暂存成品是后续工作。
- Failure 包含稳定的 code 和诊断 message。前端按 code 做本地化并使用文本渲染文件名。高压缩率达不到大小目标时返回 size_target_unreachable。三档中文超限文案由 SPEC 第 6 节定义。
- commands 逐条记录真实 executable、argv、exit_code、stderr 和截断状态。只在本地展示，归档或复制由用户触发。

## 待接入的桌面接口

前端发起调用时只传稳定 ID 与具体用户选择。后端保留计划与任务状态，并通过任务 ID 和单调序列号供页面重连。还需实现设置持久化与输出目录复用、异步队列、取消任务入口、恢复任务快照、最终确认暂停及继续、目录浏览、打开实际输出目录、存储清理和结果详情。FFmpeg 可执行文件与清单路径只由应用启动配置决定。
