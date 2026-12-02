"""Package or verify the user-approved B03 Windows icon."""

# SPDX-License-Identifier: GPL-3.0-or-later

import argparse
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from struct import unpack_from

from PIL import Image, __version__ as pillow_version


ROOT = Path(__file__).resolve().parents[1] / "art" / "icon"
APPROVED = "B03"
APPROVAL_DATE = "2026-11-29"
SIZES = (16, 24, 32, 48, 64, 128, 256)


def digest(data):
    return sha256(data).hexdigest()


def verify_ico(data):
    reserved, kind, count = unpack_from("<3H", data)
    if (reserved, kind, count) != (0, 1, len(SIZES)):
        raise ValueError("Invalid Windows ICO directory")
    sizes = set()
    preview = None
    end = 6 + count * 16
    ranges = []
    for index in range(count):
        width, height, _, _, planes, bits, length, offset = unpack_from("<4B2H2I", data, 6 + index * 16)
        width, height = width or 256, height or 256
        if width != height or planes not in (0, 1) or bits != 32 or width in sizes:
            raise ValueError(f"Unexpected icon layer: {width} x {height}, {bits} bits")
        if offset < end or length == 0 or offset + length > len(data):
            raise ValueError("ICO layer extends outside the payload")
        ranges.append((offset, offset + length))
        payload = data[offset:offset + length]
        with Image.open(BytesIO(payload)) as layer:
            if layer.format != "PNG" or layer.size != (width, height) or layer.mode != "RGBA":
                raise ValueError("Unexpected layer encoding or dimensions")
            alpha_min, alpha_max = layer.getchannel("A").getextrema()
            if alpha_min != 0 or alpha_max != 255:
                raise ValueError(f"Missing transparent or opaque pixels in {width}px layer")
        if width == 256:
            preview = payload
        sizes.add(width)
    for start, stop in sorted(ranges):
        if start != end:
            raise ValueError("ICO entries overlap or leave unreferenced bytes")
        end = stop
    if sizes != set(SIZES) or end != len(data):
        raise ValueError(f"Unexpected ICO size set: {sorted(sizes)}")
    return preview


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--write", action="store_true", help="Create missing files without replacing existing assets.")
    args = parser.parse_args()

    candidates = json.loads((ROOT / "candidates.json").read_text(encoding="utf-8"))["candidates"]
    source = next(candidate for candidate in candidates if candidate["id"] == APPROVED)
    master = (ROOT / source["file"]).read_bytes()
    if digest(master) != source["sha256"]:
        raise ValueError("The approved source differs from its recorded SHA-256")
    final = ROOT / "final"
    ico_path = final / "icon.ico"
    manifest_path = final / "manifest.json"
    if manifest_path.exists():
        recorded = json.loads(manifest_path.read_text(encoding="utf-8"))
        packer = recorded["packer"]
    else:
        packer = f"Pillow {pillow_version}"
    with Image.open(BytesIO(master)) as image:
        if image.format != "PNG" or list(image.size) != source["source_size_px"] or image.mode != "RGBA":
            raise ValueError("The approved PNG master is invalid")
        if args.write and not ico_path.exists():
            if packer != f"Pillow {pillow_version}":
                raise ValueError(f"Rebuilding the recorded ICO requires {packer}")
            output = BytesIO()
            image.save(output, format="ICO", sizes=[(size, size) for size in SIZES])
            ico = output.getvalue()
        else:
            ico = ico_path.read_bytes()
    preview = verify_ico(ico)

    manifest = {
        "candidate": APPROVED,
        "approved_on": APPROVAL_DATE,
        "source": "../" + source["file"],
        "packer": packer,
        "png": {"file": "icon.png", "size_px": source["source_size_px"], "sha256": digest(master)},
        "ico": {"file": "icon.ico", "sizes_px": list(SIZES), "sha256": digest(ico)},
    }
    if args.write:
        final.mkdir(parents=True, exist_ok=True)
        for path, data in [
            (final / "icon.png", master),
            (final / "ui-256.png", preview),
            (ico_path, ico),
            (manifest_path, (json.dumps(manifest, indent=2) + "\n").encode("utf-8")),
        ]:
            if not path.exists():
                with path.open("xb") as output:
                    output.write(data)
    if (final / "icon.png").read_bytes() != master:
        raise ValueError("The final PNG is not byte-identical to the approved candidate")
    if (final / "ui-256.png").read_bytes() != preview:
        raise ValueError("The UI image differs from the approved 256px ICO layer")
    if json.loads(manifest_path.read_text(encoding="utf-8")) != manifest:
        raise ValueError("The approved icon manifest does not match")
    print(f"{APPROVED} verified: byte-identical PNG, ICO sizes {', '.join(map(str, SIZES))}")


if __name__ == "__main__":
    main()
