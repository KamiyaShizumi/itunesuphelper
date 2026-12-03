"""Build and stamp a Windows x64 executable. Keep one local version counter."""

# SPDX-License-Identifier: GPL-3.0-or-later

import argparse
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tomllib


ROOT = Path(__file__).resolve().parents[1]
TARGET = "x86_64-pc-windows-msvc"
DESKTOP = Path("src-tauri/desktop")
VERSION_PATTERN = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.([0-9]{3})")


def version_parts(version):
    match = VERSION_PATTERN.fullmatch(version)
    if match is None:
        raise ValueError(f"Invalid four-part version: {version}")
    parts = tuple(map(int, match.groups()))
    if any(part > 65535 for part in parts[:3]):
        raise ValueError("A version component exceeds the Windows version resource range.")
    return parts


def next_version(base, records):
    builds = [version_parts(record) for record in records if VERSION_PATTERN.fullmatch(record)]
    major, minor, patch, build = max([(*base, 0), *builds])
    if build == 999:
        patch += 1
        build = 0
    value = f"{major}.{minor}.{patch}.{build + 1:03}"
    version_parts(value)
    return value


def timestamp(instant):
    return instant.isoformat(timespec="seconds").replace("+00:00", "Z")


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def git(*args):
    return subprocess.check_output(["git", *args], cwd=ROOT).decode("utf-8")


def source_digest():
    paths = git(
        "ls-files", "-z", "--cached", "--others", "--exclude-standard", "--",
        "src", "src-tauri", "ipc", "art/icon/final", "tooling", "scripts",
        "package.json", "package-lock.json", "index.html", "tsconfig.json", "vite.config.ts",
        "COPYRIGHT", "LICENSE",
    )
    combined = hashlib.sha256()
    for relative in sorted(set(paths.split("\0")) - {""}):
        path = ROOT / relative
        combined.update(relative.encode("utf-8") + b"\0")
        combined.update(bytes.fromhex(digest(path)) if path.is_file() else b"missing")
    return combined.hexdigest()


def write_json(path, value):
    with path.open("x", encoding="utf-8", newline="\n") as file:
        json.dump(value, file, indent=2, ensure_ascii=False)
        file.write("\n")


def local_target():
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / ".work/target-desktop")).resolve()
    if not target.is_relative_to(ROOT / ".work"):
        raise ValueError("Keep the Windows build target inside the project's .work directory.")
    return target


def build(args, work):
    from windows_version_resource import normalize_version_resource

    base = tomllib.loads((ROOT / DESKTOP / "Cargo.toml").read_text(encoding="utf-8"))
    base_version = tuple(map(int, base["package"]["version"].split(".")))
    records = [path.name for path in work.iterdir() if path.is_dir()]
    tags = git("tag", "--list", "v*").splitlines()
    records.extend(tag.removeprefix("v") for tag in tags)
    version = next_version(base_version, records)
    record = work / version
    record.mkdir()

    revision = git("rev-parse", "HEAD").strip()
    inputs = source_digest()
    profile = "debug" if args.dev else "release"
    target_dir = local_target()
    env = os.environ.copy()
    env.setdefault("RUSTUP_AUTO_INSTALL", "0")
    offline_cache = ROOT / ".work/direct-elevated-cargo"
    if args.offline and (offline_cache / "registry").is_dir():
        env.setdefault("CARGO_HOME", str(offline_cache))
    npm = shutil.which("npm.cmd")
    if npm is None:
        raise FileNotFoundError("npm.cmd")
    subprocess.run([npm, "run", "build"], cwd=ROOT, env=env, check=True)

    started = datetime.now(timezone.utc)
    iso = started.isocalendar()
    week = f"{iso.year:04}.{iso.week:02}"
    semver = "+".join(version.rsplit(".", 1))
    env.update(
        ITUNES_BUILD_VERSION=version,
        ITUNES_BUILD_WEEK_UTC=week,
        ITUNES_BUILT_AT_UTC=timestamp(started),
        ITUNES_BUILD_COMMIT=revision,
        TAURI_CONFIG=json.dumps({"version": semver}),
    )
    command = [
        "cargo", "build", "--locked", "--manifest-path", str(DESKTOP / "Cargo.toml"),
        "--target", TARGET, "--target-dir", str(target_dir), "--bin", "itunes-upload-helper",
    ]
    if not args.dev:
        command.append("--release")
    if args.offline:
        command.append("--offline")
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    finished = datetime.now(timezone.utc)
    if source_digest() != inputs or git("rev-parse", "HEAD").strip() != revision:
        raise RuntimeError("Build inputs changed during compilation. Rebuild from the resulting source.")

    executable = record / "iTunesUploadHelper.exe"
    temporary = record / "stamped.exe"
    shutil.copyfile(target_dir / TARGET / profile / "itunes-upload-helper.exe", temporary)
    normalize_version_resource(temporary, semver, version, version_parts(version))
    temporary.rename(executable)
    write_json(record / "build.json", {
        "version": version, "version_base": version.rsplit(".", 1)[0],
        "built_at_utc": timestamp(started), "build_week_utc": week,
        "finished_at_utc": timestamp(finished), "commit": revision,
        "inputs_sha256": inputs, "profile": profile, "target": TARGET,
        "sha256": digest(executable),
    })
    print(executable)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dev", action="store_true", help="Compile the desktop debug profile.")
    parser.add_argument("--offline", action="store_true", help="Use locally cached Cargo inputs.")
    args = parser.parse_args()
    if os.name != "nt":
        parser.error("Run this build from a Windows x64 MSVC environment.")
    import msvcrt

    work = ROOT / ".work/builds"
    work.mkdir(parents=True, exist_ok=True)
    with (work / "build.lock").open("a+b") as lock:
        lock.seek(0)
        try:
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError as error:
            raise RuntimeError("A desktop build is already running in this checkout.") from error
        build(args, work)


if __name__ == "__main__":
    main()
