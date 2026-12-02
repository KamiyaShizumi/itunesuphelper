"""Exercise the built Rust core and pinned FFmpeg with synthetic local audio."""

# SPDX-License-Identifier: GPL-3.0-or-later

import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import wave
import zlib


def digest(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def create_wav(path, bits, rate=48_000, channels=2):
    with wave.open(str(path), "wb") as audio:
        audio.setparams((channels, bits // 8, rate, 0, "NONE", "not compressed"))
        audio.writeframes(b"".join(
            (((n * 97_531 + channel * 104_729) % (1 << bits)) - (1 << (bits - 1)))
            .to_bytes(bits // 8, "little", signed=True)
            for n in range(rate // 5)
            for channel in range(channels)
        ))


def create_cover(path):
    def chunk(kind, payload):
        return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", zlib.crc32(kind + payload))

    header = struct.pack(">2I5B", 2, 2, 8, 2, 0, 0, 0)
    scanlines = b"\x00\x20\xa0\xf0\x40\xc0\xe0" * 2
    path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
                     + chunk(b"IDAT", zlib.compress(scanlines)) + chunk(b"IEND", b""))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("audit", type=Path)
    parser.add_argument("media_bin", type=Path)
    parser.add_argument("media_pin", type=Path)
    parser.add_argument("work", type=Path)
    parser.add_argument("--ipc-sample", type=Path, help="Save synthetic Rust DTOs for the frontend contract test.")
    args = parser.parse_args()
    args.work.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="audio-smoke-", dir=args.work) as scratch:
        root = Path(scratch).resolve()
        app = root / "app"
        app.mkdir()
        media = root / "input"
        media.mkdir()
        output = root / "output"
        output.mkdir()
        ffmpeg = args.media_bin.resolve() / ("ffmpeg.exe" if os.name == "nt" else "ffmpeg")
        ffprobe = args.media_bin.resolve() / ("ffprobe.exe" if os.name == "nt" else "ffprobe")
        env = {**os.environ, "TEMP": str(root), "TMP": str(root), "TMPDIR": str(root)}

        def command(argv, expected=0):
            result = subprocess.run(argv, text=True, encoding="utf-8", capture_output=True, env=env, cwd=root)
            assert result.returncode == expected, (argv, result.returncode, result.stderr, result.stdout)
            return result.stdout

        def audit(*argv, expected=0):
            command_line = (args.audit.resolve(), app, args.media_bin.resolve(), args.media_pin.resolve(), *argv)
            result = json.loads(command(command_line, expected))
            assert result["ipc_version"] == 1
            return result

        def export(preset, source, *approvals, expected=0):
            return audit("export", output, preset, *approvals, source, expected=expected)["entries"][0]

        def ff(*argv):
            command((ffmpeg, "-hide_banner", "-v", "error", "-nostdin", "-n", *argv))

        def verify_report(report):
            assert report["state"] in ("completed", "completed_with_warnings"), report
            path = Path(report["output_path"])
            assert output in path.parents and path.stat().st_size == report["actual_bytes"], report
            assert report["commands"] and all(command["exit_code"] == 0 for command in report["commands"]), report
            return path

        wav16 = media / "源 音频.wav"
        wav24 = media / "pcm-24.wav"
        wav32 = media / "pcm-32.wav"
        create_wav(wav16, 16, rate=44_100)
        create_wav(wav24, 24, rate=96_000)
        create_wav(wav32, 32)
        start_hashes = {path: digest(path) for path in (wav16, wav24, wav32)}

        primary = export("auto", wav16)
        first = verify_report(primary)
        assert primary["lossless"] == "verified" and primary["output_audio"]["effective_bits"] == 16, primary
        assert primary["input_samples_per_channel"] == primary["output_samples_per_channel"] == 8820, primary
        assert primary["output_audio"]["sample_rate"] == 44_100, primary
        first_hash = digest(first)
        second = verify_report(export("lossless", wav16))
        assert first != second and second.stem.endswith(" (2)") and digest(first) == first_hash
        copied = export("lossless", first)
        verify_report(copied)
        assert copied["lossless"] == "verified" and copied["attempts"][0]["strategy"] == "copy_audio_stream"
        print("PASS ALAC 16-bit sample equality, Unicode path and no overwrite")

        exact24 = export("lossless", wav24)
        verify_report(exact24)
        assert exact24["lossless"] == "verified" and exact24["output_audio"]["effective_bits"] == 24, exact24
        assert exact24["output_audio"]["sample_rate"] == 96_000, exact24
        print("PASS ALAC 24-bit at 96 kHz")

        withheld = export("lossless", wav32, expected=3)
        assert withheld["state"] == "needs_confirmation" and withheld["output_path"] is None, withheld
        assert withheld["required_confirmation"]["kind"] == "alac_precision", withheld
        allowed = export("lossless", wav32, "--approve=" + withheld["plan_id"] + ":alac_precision")
        verify_report(allowed)
        assert allowed["lossless"] == "degraded", allowed
        assert allowed["output_audio"]["effective_bits"] == 24, allowed
        print("PASS 32-bit precision is disclosed before export and verified as degraded")

        cover = root / "cover.png"
        create_cover(cover)
        tagged = media / "tagged.flac"
        ff("-i", wav24, "-i", cover, "-map", "0:a:0", "-map", "1:v:0",
           "-c:a", "flac", "-c:v", "copy", "-disposition:v", "attached_pic",
           "-metadata", "title=Unicode \u4fdd\u771f", "-metadata", "artist=Example performer",
           "-metadata", "track=3/11", "-metadata", "musicbrainz_trackid=synthetic-mb-id",
           "-metadata", "CUSTOM_FIELD=custom synthetic value", tagged)
        original_tagged = digest(tagged)
        tag_report = export("lossless", tagged)
        saved = verify_report(tag_report)
        assert tag_report["lossless"] == "verified", tag_report
        assert tag_report["tags"]["preserved_covers"] == 1, tag_report
        assert tag_report["tags"]["preserved_text_values"] >= 4, tag_report
        assert not tag_report["tags"]["missing"], tag_report
        standard = json.loads(command((ffprobe, "-v", "error", "-show_entries",
                                       "format_tags=title,artist,track", "-of", "json", saved)))["format"]["tags"]
        assert standard["title"] == "Unicode \u4fdd\u771f" and standard["artist"] == "Example performer", standard
        assert standard.get("track") == "3/11", standard
        extracted = root / "extracted.png"
        ff("-i", saved, "-map", "0:v:0", "-c:v", "copy", extracted)
        assert digest(extracted) == digest(cover) and digest(tagged) == original_tagged
        print("PASS standard and custom tags, original PNG cover and independent read-back")

        mp3 = media / "lossy.mp3"
        ff("-i", wav16, "-c:a", "libmp3lame", "-b:a", "192k", mp3)
        default = audit("plan", output, "auto", wav16, mp3)["entries"]
        assert [plan["preset"] for plan in default] == ["lossless", "aac_low"], default
        forced = audit("plan", output, "auto", "--no-auto", mp3)["entries"][0]
        assert forced["preset"] == "lossless", forced
        low = export("aac_low", mp3)
        verify_report(low)
        assert low["output_audio"]["codec"] == "aac" and low["output_audio"]["profile"] == "LC", low
        assert low["attempts"][0]["target_bitrate"] == 320_000 and low["lossless"] == "not_applicable", low
        assert any("pcm_f64le" in step["argv"] for step in low["commands"]), low
        high = export("aac_high", wav16)
        aac = verify_report(high)
        assert high["attempts"][0]["target_bitrate"] == 96_000 and high["actual_bytes"] < 200_000_000, high
        assert sum("pcm_s16le" in step["argv"] for step in high["commands"]) == 2, high
        direct = export("aac_low", aac)
        verify_report(direct)
        assert direct["attempts"][0]["strategy"] == "copy_audio_stream", direct
        print("PASS actual-codec recommendation, manual override, AAC-LC at both targets and AAC stream copy")

        nested = media / "nested"
        nested.mkdir()
        misnamed = nested / "extension.dat"
        misnamed.write_bytes(wav16.read_bytes())
        (nested / "unrelated.txt").write_text("synthetic non-media", encoding="utf-8")
        discovered = audit("probe", media, misnamed)["discovery"]
        assert discovered["skipped"] == 2 and len(discovered["inputs"]) == 6, discovered
        assert any(entry["relative_path"].replace("\\", "/") == "input/nested/extension.dat"
                   and entry["audio"]["codec"] == "pcm_s16le" for entry in discovered["inputs"]), discovered
        nested_result = audit("export", output, "lossless", nested)["entries"][0]
        assert verify_report(nested_result).parent == output / "nested"
        print("PASS recursive scan, duplicate path, real codec despite extension and relative export")

        ambiguous = root / "ambiguous.m4a"
        ff("-i", wav16, "-i", wav16, "-map", "0:a:0", "-map", "1:a:0", "-c:a", "alac", ambiguous)
        rejected = audit("probe", ambiguous, expected=2)["discovery"]
        assert rejected["issues"][0]["error"]["code"] == "multiple_audio_streams", rejected
        assert all(digest(path) == value for path, value in start_hashes.items())
        assert not list((app / "temp").iterdir())
        print("PASS ambiguous audio rejected, original hashes match and staging files cleaned")
        if args.ipc_sample:
            sample = {
                "ipc_version": 1, "source": default[0]["source"],
                "plan": default[0], "report": primary,
            }
            args.ipc_sample.write_text(json.dumps(sample, ensure_ascii=False) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
