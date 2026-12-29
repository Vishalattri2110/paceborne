# SPDX-License-Identifier: Apache-2.0
"""Encodes clips and collects them in one file. See README.md for the format.

pack.py --work DIR --name first --missions cue,s01m01,s01m02 [--release assets-1 --assets assets.toml --what TEXT [--inside]]
pack.py --work DIR --name references --references
pack.py --unpack voices-NAME.pack DIR

Stops when a line of these missions has no good clip.
"""
import argparse
import concurrent.futures
import hashlib
import json
import pathlib
import subprocess

MAGIC = b"PBPACK1\n"


def encode(path):
    """Opus, mono, 24 kbit/s, tuned for speech. The serial is fixed so that the same clip gives the same bytes.

    The band ends at 8 kHz (control 4004, value 1103). Then only the speech part of Opus is used, which the app decodes
    a hundred times faster than the part for music."""
    command = ["opusenc", "--quiet", "--speech", "--bitrate", "24", "--framesize", "20", "--serial", "1", "--set-ctl-int", "4004=1103",
               "--discard-comments", "--discard-pictures", str(path), "-"]
    return subprocess.run(command, check=True, capture_output=True).stdout


def pack(blobs):
    index, at = {}, 0
    for name, blob in blobs.items():
        index[name] = [at, len(blob)]
        at += len(blob)
    head = json.dumps(index, separators=(",", ":")).encode()
    return MAGIC + len(head).to_bytes(4, "little") + head + b"".join(blobs.values())


def unpack(data):
    assert data[:8] == MAGIC, "not a voice pack"
    start = 12 + int.from_bytes(data[8:12], "little")
    index = json.loads(data[12:start])
    return {name: data[start + at : start + at + size] for name, (at, size) in index.items()}


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--work")
    p.add_argument("--name")
    p.add_argument("--missions", default="")
    p.add_argument("--begins", default="", help="how the numbers of the missions begin, when that is shorter to say in the list")
    p.add_argument("--references", action="store_true", help="pack the recordings the voices are made from, without loss")
    p.add_argument("--unpack", nargs=2, metavar=("PACK", "DIR"))
    p.add_argument("--release")
    p.add_argument("--assets")
    p.add_argument("--what", default="", help="what people read about the pack")
    p.add_argument("--inside", action="store_true", help="the pack goes into the app itself")
    a = p.parse_args()
    if a.unpack:
        for name, blob in unpack(pathlib.Path(a.unpack[0]).read_bytes()).items():
            (pathlib.Path(a.unpack[1]) / name).write_bytes(blob)
        return
    work = pathlib.Path(a.work)
    if a.references:
        blobs = {f.name: f.read_bytes() for f in sorted((work / "refs").iterdir())}
    else:
        missions = a.missions.split(",")
        names = [l["clip"] for l in map(json.loads, open(work / "lines.jsonl")) if l["mission"] in missions]
        paths = [work / "clips" / f"{n}.wav" for n in names]
        missing = [p.stem for p in paths if not p.exists()]
        if missing or not names:
            raise SystemExit(f"{len(missing)} of {len(names)} clips are missing: {' '.join(missing[:20])}")
        with concurrent.futures.ThreadPoolExecutor(8) as pool:
            blobs = dict(zip(names, pool.map(encode, paths)))
    data = pack(blobs)
    assert unpack(data) == blobs
    out = work / f"voices-{a.name}.pack"
    out.write_bytes(data)
    digest = hashlib.sha256(data).hexdigest()
    print(f"{out.name}: {len(blobs)} clips, {len(data)} bytes, sha256 {digest}")
    if a.assets:
        with open(a.assets, "a") as f:
            f.write(f'\n[[asset]]\nname = "{out.name}"\nwhat = "{a.what}"\nrelease = "{a.release}"\nsha256 = "{digest}"\nsize = {len(data)}\n' + f"missions = {json.dumps(a.begins.split(',') if a.begins else missions)}\n" + "inside = true\n" * a.inside)


if __name__ == "__main__":
    main()
