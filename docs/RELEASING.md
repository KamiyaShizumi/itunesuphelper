# 版本发布

GitHub 私有仓库为 [KamiyaShizumi/itunesuphelper](https://github.com/KamiyaShizumi/itunesuphelper)。在共享 `main` 上保留原始提交历史。每个 [Release](https://github.com/KamiyaShizumi/itunesuphelper/releases) 以完整四段版本为标题，标签形如 `v0.0.0.008`。

公开候选从已验收的审阅提交单独准备。发布前核对可达 Git 历史、许可证与第三方来源，验证候选源码和合成媒体实测记录。此阶段的构建、截图和报告供本地审阅。各组件的许可及来源见[第三方许可](../NOTICE.md)。

## 源码预发布

1. 核对项目工作树、[测试结果](TESTING.md)和远端可见性。用 [Windows 构建流程](DESKTOP-INTEGRATION.md#版本与本地打包)生成四段版本及 `build.json`。
2. 用构建记录的 `commit` 创建带注释的版本标签。将 `main` 与标签推送到私有仓库。核对远端标签解析到同一个提交。
3. 从该标签生成带版本号的源码 ZIP。为源码 ZIP 与构建记录生成 SHA-256 清单。发布说明写明实际测过的平台、产物范围与已知缺项。
4. 在 GitHub 创建同版本的预发布。核对标题、标签、私有仓库状态、附件名称和下载校验值。

需要本地重建时，用 Git 克隆并检出相应标签，再按构建说明运行。源码 ZIP 便于查看与校验；构建脚本使用 Git 提供提交身份和版本记录。同一变更范围的新编译递增 BUILD，重新封装同一已编译产物沿用原编号。

## 版本口径修正

| 历史记录 | 当前归类 |
| --- | --- |
| `0.0.0.009` | 已发布的私有源码预发布，保留原标签、附件及 SHA-256。 |
| `0.0.0.010` | Windows 本地历史构建，包含设置面板的布局和说明完善，以及版权随包与安装维护修正。原构建仍使用其原编号。 |
| `0.0.1.001` | 首个使用该 PATCH 范围编号的 Windows 候选。修正版本分级，延续 `0.0.0.010` 的功能范围；没有新音频工作流或 IPC 版本变更。 |

对照表用于版本追溯，不把历史构建重新用于新的发布号。

## 安装包与依赖来源

本地完整安装包由已验证的主程序、固定媒体工具、NSIS 安装框架和相应许可证组成。向 Release 添加完整安装包前，核对与该二进制对应的源码、第三方构建材料和 [SPEC 第 14.3.2 节及第 16 节](../SPEC.md)的发行要求。

| 内容 | 版本、来源与许可证 |
| --- | --- |
| iTunes Upload Helper | 本仓库对应标签。主项目使用 [GPL-3.0-or-later](../LICENSE)，依赖版本由两份 Cargo 锁文件和 [npm 锁文件](../package-lock.json)记录。 |
| FFmpeg 与 ffprobe | Gyan 9.1 Essentials，带 GPL v3 选项的静态构建。[项目锁定清单](../tooling/media-tools.windows-x64.json)记录归档和两个可执行文件的校验值。[来源核对](FFMPEG-PROVENANCE.md)记录源码提交、实测编译参数和待补材料。 |
| NSIS | 使用 [NSIS 3.13 官方归档](https://sourceforge.net/projects/nsis/files/NSIS%203/3.13/nsis-3.13.zip/download)，安装包附带该版本的 `COPYING`。[归档校验值](DESKTOP-INTEGRATION.md#版本与本地打包) |
| IBM Plex Sans、IBM Plex Mono、Noto Sans SC | 通过 [npm 锁文件](../package-lock.json)固定的 Fontsource 字体，安装包附 SIL OFL 许可证。 |
| WebView2 | 来自目标系统的 Microsoft WebView2 运行时。[Tauri Windows 构建前提](https://v2.tauri.app/start/prerequisites/#windows) |

固定媒体工具的完整对应源码待核对。当前 GitHub Release 提供源码和版本校验材料，完整安装包用于本地验证。[媒体工具来源与缺项](FFMPEG-PROVENANCE.md)

## 由用户提供媒体工具的免安装包

使用现有四段版本的可执行文件和对应的构建记录独立暂存。命令的第二个位置参数为新包目录。

```powershell
$build = '.work/builds/0.0.1.001'
python scripts/stage-unpack.py "$build/iTunesUploadHelper.exe" "$build/unpack-external-media" --without-media-tools --build-record "$build/build.json"
```

将暂存目录的内容归档。该目录包含应用、项目与字体许可证、React 和 React DOM 的原始许可、媒体工具校验值和[用户准备步骤](FFMPEG-SETUP.md)。归档应在首次运行及加入任何工具之前生成。用独立解压副本验证缺少工具时的反馈、加入正确的固定工具后的转换，以及运行数据的存放位置。该流程用于免安装包，安装器走单独的打包流程。
