# Antigravity 前端交接

M3 可以开始。项目在本地共享 `main`，以 [INST.md](../INST.md) 和 [SPEC.md](../SPEC.md) 为准。Antigravity 负责 React 工程与正式界面，包括交互、布局、组件、字体、简体中文与英文和无障碍。Codex 维护 Rust、[共享 IPC v1](API.md) 和桌面接入。共享文件有变更时先沟通影响。

## 开发入口

在 React 的应用入口创建一个 `Backend` 实例并传给功能模块。正式界面可按同一接口在浏览器中逐个做完流程。

~~~ts
import { createMockBackend, MOCK_PATHS } from "./ipc/v1/mock.ts";

const backend = createMockBackend();
const settings = await backend.invoke("get_settings", {});
const discovered = await backend.invoke("discover_inputs", { paths: [MOCK_PATHS.mixed] });
~~~

按入口文件位置调整导入路径。`MOCK_PATHS` 是样例路径。模拟后端在当前实例内保存设置、计划和任务快照，演示界面依据 `backend.mode` 和 `ResultDetails.simulated` 标识模拟数据。接好真实 Tauri 命令后，应用入口切换为 `connectDesktopBackend({ invoke, listen })`，组件继续使用同一接口。

## 首轮联调场景

| 场景 | 如何触发 |
| --- | --- |
| 首次选目录、保存设置、混合导入 | 从 `browse_directory` 的空路径进入，选择 `MOCK_PATHS.output` 并保存。导入 `MOCK_PATHS.mixed`，展示 ALAC 与 AAC 推荐、不可读文件以及手选结果。 |
| 无损精度提示 | 导入 `MOCK_PATHS.precision`，保留无损档并预检。确认后展示 32 到 24 位的模拟结果。 |
| 三档 200 MB 预检、逐项失败隔离 | 对 `MOCK_PATHS.long` 逐个切换档位并预检。高压缩率继续尝试后，该项报告大小目标不可达，其余文件可继续。 |
| 最终确认、重连和取消 | 以无损档导出 `MOCK_PATHS.final`，等到 `awaiting_confirmation` 后读取快照，再继续或跳过。批次中先处理 `MOCK_PATHS.studio`，可验证取消时已完成项保留。 |
| 重试、未知估算、Tag 回读警告 | `MOCK_PATHS.final` 选高压缩率会重试后完成。`MOCK_PATHS.interlude` 选高压缩率返回未知估算，选低压缩率返回一条模拟 Tag 回读缺失。 |
| 结果详情、设置清理与关于 | `get_result_details` 返回逐项报告和模拟命令。用 `get_storage_usage` 与 `clean_storage` 验证清理范围、释放空间和保护项。`get_about` 可演练版本信息暂不可用时的状态。 |

键盘可完成拖放对应的操作，使用应用自有文件浏览器作为替代入口。状态文字与语义要能独立传达结果，并验证可见焦点、读屏、浅色与深色和高 DPI。三段中文超限提示保留用户指定文字，英文按实际状态本地化。[Apple 拖放指南](https://developer.apple.com/design/human-interface-guidelines/drag-and-drop) [Apple 无障碍指南](https://developer.apple.com/design/human-interface-guidelines/accessibility) [Apple 文案指南](https://developer.apple.com/design/human-interface-guidelines/writing)

## 正式品牌资源

- [B03 透明 PNG 母版](../art/icon/final/icon.png) 用于界面与文档。
- [B03 Windows ICO](../art/icon/final/icon.ico) 供 Codex 接入 Windows 程序、快捷方式、安装器与卸载器。Windows 原生加载验证覆盖 16、24、32、48、64、128 和 256 px。

## 本地检查

~~~powershell
node --disable-warning=MODULE_TYPELESS_PACKAGE_JSON --test tests/ipc-mock.test.mjs
tsc --project ipc/tsconfig.json
python scripts/package-icon.py
~~~

Node 检查使用版本 24，支持直接运行 TypeScript。`tsc` 可用前端工具链提供的版本。Rust DTO 对照测试读取 `ITUNES_IPC_SAMPLE` 指向的合成样例，生成方式见 [开发交接记录](HANDOFF.md)。Tauri 命令注册、桌面事件，以及实际音频和安装器联调属于后续验收。
