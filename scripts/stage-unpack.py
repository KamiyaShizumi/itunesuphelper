"""Stage a Windows x64 development Unpack directory from checked local inputs."""

# SPDX-License-Identifier: GPL-3.0-or-later

import argparse
import hashlib
import json
import os
import shutil
import struct
from tempfile import TemporaryDirectory
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def verify_x64_image(path):
    with path.open("rb") as source:
        if source.read(2) != b"MZ":
            raise ValueError(f"Expected a Windows executable: {path}")
        source.seek(0x3C)
        offset, = struct.unpack("<I", source.read(4))
        source.seek(offset)
        if source.read(6) != b"PE\0\0\x64\x86":
            raise ValueError(f"Expected a Windows x64 executable: {path}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("app_exe", type=Path)
    parser.add_argument("media_bin", type=Path, nargs="?")
    parser.add_argument("destination", type=Path)
    parser.add_argument("--build-record", type=Path)
    parser.add_argument("--without-media-tools", action="store_true",
                        help="Stage the app and instructions for adding the pinned tools separately.")
    args = parser.parse_args()
    media_bin = args.media_bin
    if args.without_media_tools:
        if media_bin is not None:
            parser.error("Omit media_bin when using --without-media-tools.")
    elif media_bin is None:
        shared = os.environ.get("FFMPEG_9_1_ESSENTIALS_BIN")
        if not shared:
            parser.error("Set FFMPEG_9_1_ESSENTIALS_BIN or pass the pinned media bin directory.")
        media_bin = Path(shared)
    target = args.destination.resolve()
    if not target.is_relative_to(ROOT) or target == ROOT:
        raise ValueError("The development Unpack directory must be within the project.")
    media_pin = ROOT / "tooling/media-tools.windows-x64.json"
    files = {"iTunesUploadHelper.exe": args.app_exe}
    if media_bin is None:
        files.update({
            "FFMPEG-SETUP.md": ROOT / "docs/FFMPEG-SETUP.md",
            media_pin.name: media_pin,
            "licenses/React.txt": ROOT / "node_modules/react/LICENSE",
            "licenses/React-DOM.txt": ROOT / "node_modules/react-dom/LICENSE",
        })
    else:
        files.update({
            "bin/ffmpeg.exe": media_bin / "ffmpeg.exe",
            "bin/ffprobe.exe": media_bin / "ffprobe.exe",
            "licenses/FFmpeg.txt": media_bin.parent / "LICENSE",
        })
    files.update({
        "licenses/IBM-Plex-Sans.txt": ROOT / "node_modules/@fontsource/ibm-plex-sans/LICENSE",
        "licenses/IBM-Plex-Mono.txt": ROOT / "node_modules/@fontsource/ibm-plex-mono/LICENSE",
        "licenses/Noto-Sans-SC.txt": ROOT / "node_modules/@fontsource-variable/noto-sans-sc/LICENSE",
    })
    hashes = {name: digest(path) for name, path in files.items()}
    project_license_name = "licenses/iTunesUploadHelper.txt"
    copyright_notice = (ROOT / "COPYRIGHT").read_bytes().rstrip()
    project_license = copyright_notice + b"\n\n" + (ROOT / "LICENSE").read_bytes()
    hashes[project_license_name] = hashlib.sha256(project_license).hexdigest()
    verify_x64_image(args.app_exe)
    if media_bin is not None:
        media = json.loads(media_pin.read_text(encoding="utf-8"))
        for tool in ("ffmpeg", "ffprobe"):
            if hashes[f"bin/{tool}.exe"] != media[f"{tool}_sha256"]:
                raise ValueError(f"{tool} differs from the project pin.")
    scope = "external-media-unpack" if args.without_media_tools else "development-unpack"
    document = {"scope": scope, "files": hashes}
    if args.build_record:
        build = json.loads(args.build_record.read_text(encoding="utf-8"))
        if build["sha256"] != hashes["iTunesUploadHelper.exe"]:
            raise ValueError("The executable disagrees with its build record.")
        document["build"] = build
    manifest = json.dumps(document, indent=2) + "\n"
    if target.exists():
        record = target / "manifest.json"
        if (record.is_file() and record.read_text(encoding="utf-8") == manifest
                and all((target / name).is_file() and digest(target / name) == value
                        for name, value in hashes.items())):
            print(target)
            return
        raise FileExistsError(f"Choose a new destination or keep the existing development package: {target}")

    target.parent.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(prefix=".unpack-", dir=target.parent) as temporary:
        stage = Path(temporary) / "app"
        stage.mkdir()
        for name, source in files.items():
            output = stage / name
            output.parent.mkdir(parents=True, exist_ok=True)
            with source.open("rb") as original, output.open("xb") as copy:
                shutil.copyfileobj(original, copy)
            if digest(output) != hashes[name]:
                raise ValueError(f"Staged file changed while copying: {name}")
        with (stage / project_license_name).open("xb") as output:
            output.write(project_license)
        with (stage / "manifest.json").open("x", encoding="utf-8", newline="\n") as record:
            record.write(manifest)
        stage.rename(target)
    print(target)


if __name__ == "__main__":
    main()
