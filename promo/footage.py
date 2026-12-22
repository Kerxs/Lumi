"""Brings a screen recording made elsewhere into shots/rec for edit.py platforms.

  python footage.py <name> <video> [--scene S] [--trim A B] [--crop W H X Y] [--radius R]

name: ios (footage-ios/ios.mov of .github/workflows/promo.yml), harmony-phone, harmony-pc. Writes
shots/rec/<name>.mp4 (30 fps, silent, at most 1350 px high for a window, 2400 px for a phone) and the .json that
record.py would have written: no cursor, and the mark `scene` (seconds into the trimmed video) where the
scene starts. --radius: the round corners of a window, in pixels of the given video. linux and macos come with their own .json: copy both files.
"""
from __future__ import annotations

import argparse
import json
import subprocess

from edit import FPS, REC, ffmpeg


def main() -> None:
    a = argparse.ArgumentParser()
    a.add_argument("name")
    a.add_argument("video")
    a.add_argument("--scene", type=float, default=0.0)
    a.add_argument("--trim", type=float, nargs=2)
    a.add_argument("--crop", type=int, nargs=4)
    a.add_argument("--radius", type=int)
    o = a.parse_args()
    out = REC / f"{o.name}.mp4"
    high = 1350 if o.name.endswith("pc") else 2400
    # a recorder writes a frame only when the screen changes: even frames first, then the cut
    filters = [f"fps={FPS}"]
    if o.trim:
        filters += [f"trim={o.trim[0]}:{o.trim[1]}", "setpts=PTS-STARTPTS"]
    if o.crop:
        filters.append(f"crop={':'.join(map(str, o.crop))}")
    filters.append(f"scale=-2:'min({high},trunc(ih/2)*2)'")
    subprocess.run([ffmpeg(), "-y", "-v", "error", "-i", o.video, "-an", "-vf", ",".join(filters),
                    "-c:v", "libx264", "-preset", "medium", "-crf", "14", "-pix_fmt", "yuv420p", str(out)], check=True)
    # frames and size as edit.py will read them
    grey = subprocess.run([ffmpeg(), "-v", "error", "-i", str(out), "-vf", "scale=2:2", "-f", "rawvideo", "-pix_fmt", "gray",
                           "-"], capture_output=True, check=True).stdout
    frames = len(grey) // 4
    one = subprocess.run([ffmpeg(), "-v", "error", "-i", str(out), "-frames:v", "1", "-f", "image2pipe", "-c:v", "ppm", "-"],
                         capture_output=True, check=True).stdout
    w, h = map(int, one.split(maxsplit=3)[1:3])
    meta = {"size": [w, h], "fps": FPS, "frames": [[-1, -1, 0]] * frames,
            "events": [{"kind": "mark", "f": round(o.scene * FPS), "name": "scene"}]}
    if o.radius:
        meta["radius"] = round(o.radius * h / (o.crop[1] if o.crop else h))
    (REC / f"{o.name}.json").write_text(json.dumps(meta), encoding="utf-8")
    print(out.name, (w, h), f"{frames / FPS:.1f} s")


if __name__ == "__main__":
    main()
