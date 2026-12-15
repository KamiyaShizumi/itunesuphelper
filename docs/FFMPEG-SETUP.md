# 添加媒体工具 / Add the media tools

这份 Windows 免安装包由用户自行添加媒体工具。请下载发布者的 [Gyan 9.1 Essentials ZIP](https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip)，用随包的 `media-tools.windows-x64.json` 对照归档和两个程序的 SHA-256。其他版本及 full、shared 构建不适用。

This Windows portable package uses media tools supplied by the user. Get the publisher's [Gyan 9.1 Essentials ZIP](https://github.com/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.zip) and compare the archive and both executable SHA-256 hashes with the accompanying `media-tools.windows-x64.json`. The full and shared builds and other versions use different hashes.

1. 把免安装包解压到可写目录。 / Extract the portable package to a writable folder.
2. 在 PowerShell 中用 `Get-FileHash -Algorithm SHA256 -LiteralPath 文件路径` 校验 ZIP。解压 ZIP 后用同一命令校验其中 `bin` 内的两个程序。 / In PowerShell, run `Get-FileHash -Algorithm SHA256 -LiteralPath FILE` for the ZIP, then for both binaries in its extracted `bin` folder.
3. 在 `iTunesUploadHelper.exe` 旁创建 `bin`，将核对过的 `ffmpeg.exe` 和 `ffprobe.exe` 放入该目录。请在原始媒体工具归档中保留发布者的许可证。 / Create a `bin` folder next to `iTunesUploadHelper.exe` and place the two verified executables there. Keep the publisher's license with the original media-tools archive.
4. 启动 `iTunesUploadHelper.exe`。如果程序已经打开，请完全退出后重新启动，以便重新校验媒体工具。 / Launch `iTunesUploadHelper.exe`. If it is already open, exit and relaunch it to rerun the media-tool verification.

## Windows 安装版 / Windows installer

安装后，在所选安装目录下新建 bin，与 program 目录并列。把已核对的 ffmpeg.exe 和 ffprobe.exe 放入 bin，再启动应用。旧版内置的工具会随旧版程序替换，请按上述位置准备工具。安装器保留用户管理的 bin 目录。

After installing, create a bin folder inside the selected installation folder, alongside program. Place the verified ffmpeg.exe and ffprobe.exe in bin, then launch the app. Upgrade from a bundled release replaces its bundled tools, so prepare the tools in this new location. The installer leaves the user-managed bin folder intact.
