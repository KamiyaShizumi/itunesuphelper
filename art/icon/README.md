# 应用图标

2026-11-29，用户选定 B03 作为正式图标。采用获选原图制作 PNG 母版与 Windows ICO。

- [透明 PNG 母版](final/icon.png) 为 1254 × 1254，与 [B03 原图](candidates/B03.png) 字节一致。
- [Windows ICO](final/icon.ico) 含 16、24、32、48、64、128、256 px 共七层。通过 Windows 原生加载检查实际尺寸与 32 位色深。
- [界面 PNG](final/ui-256.png) 直接取定稿 ICO 的 256 px 图层，用于应用内徽标与网页预览。打包脚本核对该图层的字节一致性。
- [定稿清单与 SHA-256](final/manifest.json) 记录获选来源及规格。使用 `python scripts/package-icon.py` 核对；缺少产物时追加 `--write` 从原图打包。

程序窗口、任务栏、快捷方式及安装器的图标引用待桌面构建验收。

## 首轮候选

用内置 OpenAI ImageGen 独立生成九张透明 PNG。按 SPEC 第 9.3 节保留用户指定的千禧 Aqua 材质，并参考 Apple HIG 检查居中的主体、清晰轮廓与小尺寸辨识。[Apple HIG App icons](https://developer.apple.com/design/human-interface-guidelines/app-icons)

- [九款候选对照](previews/overview.png)
- Aqua Glass [浅色尺寸预览](previews/sizes-a-light.png) / [深色尺寸预览](previews/sizes-a-dark.png)
- Millennium Mascot [浅色尺寸预览](previews/sizes-b-light.png) / [深色尺寸预览](previews/sizes-b-dark.png)
- Retro Multimedia [浅色尺寸预览](previews/sizes-c-light.png) / [深色尺寸预览](previews/sizes-c-dark.png)
- [生成提示、各图原始尺寸、工具及 SHA-256](candidates.json)

| 候选 | 特征与缩小观察 |
| --- | --- |
| A01 | 蓝色玻璃握环，竖直刀刃。两轮廓部分在 16 px 仍清楚。 |
| A02 | 绿色透明握环，合拢刀刃和对角姿态。缩小后更依赖握环辨识。 |
| A03 | 淡紫色凝胶握环，宽剪刃。剪刀轮廓在 16 px 较清楚。 |
| B01 | 蓝色握环、金属质感和明显的眉眼，剪刀姿态直观。 |
| B02 | 眉眼最突出，眼睛占据握环。16 px 时容易先看成一张脸。 |
| B03 | 象牙色握环和圆钝剪刃。浅底小尺寸的握环对比较弱。 |
| C01 | 红色握环、横向剪刃，加一枚音符。对角轮廓在两类背景都清楚。 |
| C02 | 蓝橙握环，附短声波。小尺寸仍能区分两种握环颜色。 |
| C03 | 烟紫握环和青色音符。小尺寸主要依赖剪刀轮廓。 |

预览以 16、24、32、48、64、128 和 256 px 的原生像素尺寸排版，缩略使用等比 Lanczos。原始候选保存在 `candidates/`，日期字段取生成文件提供的 UTC 时间。
