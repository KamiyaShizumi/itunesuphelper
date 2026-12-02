# 版本与本地产物

在 [GitHub Releases](https://github.com/KamiyaShizumi/itunesuphelper/releases) 按完整版本号查找源码归档、构建记录和校验清单。页面随私有仓库的访问权限开放。

| 本地产物 | 用途 |
| --- | --- |
| `iTunesUploadHelper-Setup-0.0.0-x64.exe` | Windows x64 安装包，文件名显示前三段，Windows 文件属性显示完整版本 |
| `iTunesUploadHelper-Setup-0.0.0-x64.json` | 安装包版本、对应主程序及安装包的 SHA-256 |
| `iTunesUploadHelper-Unpack-x64/program/iTunesUploadHelper.exe` | 免安装开发版入口 |

构建和打包命令见 [Windows 桌面构建](../docs/DESKTOP-INTEGRATION.md#版本与本地打包)。`.work/builds/` 保存候选包和构建记录。本目录的 Git 内容为发行索引，生成的本地安装包、便携程序和运行数据由 Git 忽略。
