"""Stage versioned Windows packages from an existing, recorded executable."""

# SPDX-License-Identifier: GPL-3.0-or-later

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from desktop_build import ROOT, TARGET, digest, version_parts, write_json


def read_json(path):
    return json.loads(path.read_text(encoding="utf-8"))

def retain_local(build, unpack, setup, maintenance):
    releases = ROOT / "releases"
    if releases.resolve() != releases:
        raise ValueError("The local releases directory must remain inside the project.")
    releases.mkdir(exist_ok=True)
    bundle = read_json(unpack / "manifest.json")
    with TemporaryDirectory(prefix=".package-", dir=unpack.parent) as temp:
        staging = Path(temp)
        files = {**bundle["files"], "manifest.json": digest(unpack / "manifest.json")}
        for name, expected in files.items():
            target = staging / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(unpack / name, target)
            if digest(target) != expected:
                raise ValueError(f"Unpack payload changed: {name}")
        write_json(staging / "install-files.json", {"version": build["version"], "files": files})
        portable = releases / "iTunesUploadHelper-Unpack-x64"
        subprocess.run([maintenance.resolve(strict=True), "portable", portable, staging],
                       cwd=ROOT, check=True)
        print(portable / "program/iTunesUploadHelper.exe")
    if setup:
        retain_installer(setup, releases)


def retain_installer(setup, releases):
    target = releases / setup.name
    info = read_json(setup.parent / "setup.json")
    filename = target.with_suffix(".json")
    if target.exists() or filename.exists():
        if target.is_symlink() or filename.is_symlink() or not (target.is_file() and filename.is_file()):
            raise ValueError("The existing installer and its build record require inspection.")
        current = read_json(filename)
        if digest(target) != current["sha256"]:
            raise ValueError("The existing installer has changed.")
        previous = version_parts(current["version"])
        candidate = version_parts(info["version"])
        if candidate < previous or (candidate == previous and current != info):
            raise ValueError("The existing installer belongs to a newer or different build.")
        if current == info:
            print(target)
            return
    with TemporaryDirectory(prefix=".setup-", dir=releases) as temp:
        stage = Path(temp)
        previous_copy = stage / "previous.exe"
        if target.is_file():
            shutil.copyfile(target, previous_copy)
        shutil.copyfile(setup, stage / target.name)
        if digest(stage / target.name) != info["sha256"]:
            raise ValueError("The installer has changed.")
        write_json(stage / filename.name, info)
        os.replace(stage / target.name, target)
        try:
            os.replace(stage / filename.name, filename)
        except OSError:
            if previous_copy.is_file():
                os.replace(previous_copy, target)
            else:
                target.unlink()
            raise
    print(target)


def build_installer(build_dir, build, unpack, compiler, maintenance):
    bundle = read_json(unpack / "manifest.json")
    external = bundle.get("scope") == "external-media-unpack"
    installer = ROOT / "installer" / "setup.nsi"
    compiler = compiler.resolve(strict=True)
    maintenance = maintenance.resolve(strict=True)
    license_file = compiler.parent / "COPYING"
    icon = ROOT / "art/icon/final/icon.ico"
    project_license = unpack / "licenses/iTunesUploadHelper.txt"
    with project_license.open(encoding="utf-8") as source:
        copyright_notice = source.readline().strip()
    compiler_hash, maintenance_hash, script_hash, notice_hash, icon_hash, license_hash = (
        digest(path) for path in (compiler, maintenance, installer, license_file, icon, project_license)
    )
    configuration_hash = hashlib.sha256("".join([
        compiler_hash, maintenance_hash, script_hash, notice_hash, icon_hash, license_hash,
        *(["external-media", digest(unpack / "manifest.json")] if external else []),
    ]).encode("ascii")).hexdigest()
    build_dir = build_dir / "install" / configuration_hash[:16]
    build_dir.mkdir(parents=True, exist_ok=True)
    filename = f"iTunesUploadHelper-Setup-{build['version_base']}-x64.exe"
    if external:
        filename = f"iTunesUploadHelper-Setup-{build['version']}-x64-BYO-FFmpeg.exe"
    setup = build_dir / filename
    info_file = build_dir / "setup.json"
    bundle = read_json(unpack / "manifest.json")
    if setup.exists() or info_file.exists():
        if setup.is_file() and info_file.is_file():
            info = read_json(info_file)
            if (info["app_sha256"] == build["sha256"]
                    and info["configuration_sha256"] == configuration_hash
                    and info["sha256"] == digest(setup)):
                return setup
        raise FileExistsError(f"The build already has a different installer: {setup}")

    with TemporaryDirectory(prefix=".installer-", dir=build_dir) as temp:
        staging = Path(temp)
        payload = staging / "payload"
        payload.mkdir()
        files = {name: unpack / name for name in bundle["files"]}
        files["manifest.json"] = unpack / "manifest.json"
        files["licenses/NSIS.txt"] = license_file
        hashes = {}
        total = maintenance.stat().st_size
        for name, source in files.items():
            target = payload / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, target)
            hashes[name] = digest(target)
            if name in bundle["files"] and bundle["files"][name] != hashes[name]:
                raise ValueError(f"A packaging input does not match the Unpack manifest: {name}")
            total += target.stat().st_size
        write_json(payload / "install-files.json", {"version": build["version"], "files": hashes})
        output = staging / filename
        configuration = {
            "SETUP": output, "VERSION": build["version"], "PAYLOAD": payload,
            "ICON_FILE": icon, "LICENSE_FILE": project_license, "MAINTENANCE": maintenance,
            "PROJECT_COPYRIGHT": copyright_notice,
            "PAYLOAD_KIB": (total + 1023) // 1024,
        }
        defines = [f"/D{key}={value}" for key, value in configuration.items()]
        subprocess.run([compiler, "/NOCD", "/INPUTCHARSET", "UTF8", "/V3", *defines, installer],
                       cwd=ROOT, check=True)
        report = {
            "version": build["version"], "app_sha256": build["sha256"],
            "maintenance_sha256": maintenance_hash, "script_sha256": script_hash,
            "compiler_sha256": compiler_hash, "configuration_sha256": configuration_hash,
            "sha256": digest(output),
            "filename": filename,
        }
        temporary_report = staging / "setup.json"
        write_json(temporary_report, report)
        output.rename(setup)
        temporary_report.rename(info_file)
    return setup


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("version", help="An existing four-part desktop build.")
    parser.add_argument("media_bin", type=Path, nargs="?")
    parser.add_argument("--without-media-tools", action="store_true")
    parser.add_argument("--makensis", type=Path)
    parser.add_argument("--maintenance", type=Path)
    parser.add_argument("--retain-local", action="store_true", help="Retain a verified build in releases/.")
    args = parser.parse_args()
    version_parts(args.version)
    if args.without_media_tools:
        if args.media_bin or not args.makensis or args.retain_local:
            parser.error("Use --without-media-tools with --makensis and without media_bin or --retain-local.")
    elif args.media_bin is None:
        parser.error("Supply media_bin for a bundled package.")
    if (args.makensis or args.retain_local) and not args.maintenance:
        parser.error("Install and managed Unpack require --maintenance.")
    directory = ROOT / ".work/builds" / args.version
    record = directory / "build.json"
    build = read_json(record)
    executable = directory / "iTunesUploadHelper.exe"
    if (build["version"] != args.version or build["target"] != TARGET
            or digest(executable) != build["sha256"]):
        raise ValueError("The build record does not match the requested Windows executable.")
    unpack = directory / ("unpack-external-media" if args.without_media_tools else "unpack")
    inputs = ["--without-media-tools"] if args.without_media_tools else [args.media_bin.resolve()]
    subprocess.run([sys.executable, ROOT / "scripts/stage-unpack.py", executable,
                    *inputs, unpack, "--build-record", record], cwd=ROOT, check=True)
    setup = None
    if args.makensis:
        setup = build_installer(directory, build, unpack, args.makensis, args.maintenance)
        print(setup)
    if args.retain_local:
        retain_local(build, unpack, setup, args.maintenance)


if __name__ == "__main__":
    main()
