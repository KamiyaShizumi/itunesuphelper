# Windows 媒体工具来源

本项目固定使用 Gyan 9.1 Essentials Windows x64 ZIP 中的 `ffmpeg.exe` 与 `ffprobe.exe`。[锁定清单](../tooling/media-tools.windows-x64.json)保存两份程序和归档的 SHA-256。

## 已核对

- GitHub Release 在 2026-11-20 发布。附件 `770807296` 的大小和 SHA-256 与本机 ZIP 一致，ZIP 内两份程序与实际随 Windows 包使用的副本逐字节一致。归档 README 将 FFmpeg 主项目对应到提交 `74e4393595cf2b5857f0da925c4e0dd74ea306e5`，用户可据此取得该提交的上游源码。[发布记录](https://github.com/GyanD/codexffmpeg/releases/tag/9.1) / [FFmpeg 上游提交](https://github.com/FFmpeg/FFmpeg/commit/74e4393595cf2b5857f0da925c4e0dd74ea306e5)
- 两份程序的 `-version` 和 `-buildconf` 一致报告 Gyan 9.1 Essentials、MSYS2 GCC 16.2.0 Rev6，以及 GPL、GPL v3 和静态构建选项。两份程序的 `-L` 均声明 GPL 第 3 版或后续版本。归档内 `LICENSE` 保持原样随本地完整包提供。[实测配置参数](../tooling/ffmpeg-9.1-buildconf.txt)

## 分发状态

发布记录和归档 README 提供 FFmpeg 主项目的源码提交与库名单。发布附件、发布者该标签的文件树及 ZIP 中均未找到这一静态构建所用外部库的确切版本与源码、实际应用的补丁，以及构建和安装脚本。程序报告的配置参数可以用于对照，完整对应源码仍待齐备。本地完整包与安装器用于测试。[GNU GPL v3 对应源码条款](https://www.gnu.org/licenses/gpl-3.0.en.html#section1) / [FFmpeg 许可说明](https://ffmpeg.org/legal.html)

独立免安装方案仅归档应用及随应用分发的材料。用户从发布者取得并校验这两份程序后，自行放入应用的 `bin/`。该方案也需要核对应用自身构建和所有随附依赖的许可材料。[准备媒体工具](FFMPEG-SETUP.md) / [打包说明](RELEASING.md#由用户提供媒体工具的免安装包)
