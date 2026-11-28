# 应用图标首轮候选

用内置 OpenAI ImageGen 独立生成九张透明 PNG。适用方向来自 SPEC 第 9.3 节。造型和缩小后轮廓参考 Apple HIG 的主体居中、结构清晰及减少细碎元素的原则，保留用户指定的千禧 Aqua 材质。候选等候选择，正式资源待定。[Apple HIG App icons](https://developer.apple.com/design/human-interface-guidelines/app-icons)

- [九款候选对照](overview.png)
- Aqua Glass [浅色尺寸预览](sizes-a-light.png) / [深色尺寸预览](sizes-a-dark.png)
- Millennium Mascot [浅色尺寸预览](sizes-b-light.png) / [深色尺寸预览](sizes-b-dark.png)
- Retro Multimedia [浅色尺寸预览](sizes-c-light.png) / [深色尺寸预览](sizes-c-dark.png)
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
