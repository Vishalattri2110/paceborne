# SPDX-License-Identifier: Apache-2.0
"""Makes the reference recordings of every voice in voices.toml: one plain, and one for each style.

design.py --models DIR --work DIR [--only PREFIX,...] [VOICE...]

Makes what the lines in WORK/lines.jsonl need, or only the missions that begin with a PREFIX.

Many candidates are made from the description. The plain one is chosen by accent, pitch and distance to the other
voices; the styles by likeness to the plain one and by how clearly the style can be measured.
"""
import argparse
import json
import pathlib
import tomllib
import zlib

import numpy as np
import soundfile

import sound
from models import Shelf, limit
from speak import manner
from words import Judge

HERE = pathlib.Path(__file__).parent


def measure(x, text):
    hertz, spread, voiced = sound.pitch(x)
    return {"pitch": hertz, "spread": spread, "voiced": voiced, "tilt": sound.tilt(x), "pace": len(text) / (len(x) / sound.RATE)}


def clearness(style, m, plain):
    """How much a recording differs from the plain one in the direction of the style, about 0 to 1."""
    up = 12 * np.log2(max(m["pitch"], 40) / max(plain["pitch"], 40))
    tilt, pace = m["tilt"] - plain["tilt"], m["pace"] / plain["pace"] - 1
    value = {
        "whisper": 1 - m["voiced"] / max(plain["voiced"], 0.1),
        "shout": up / 8 + tilt / 12,
        "urgent": up / 8 + pace / 2 + tilt / 20,
        "sad": -up / 8 - pace - tilt / 20,
        "warm": -tilt / 12 - pace / 2 + (m["spread"] - plain["spread"]) / 6,
        "afraid": up / 8 + abs(pace) / 2,
        "laughing": up / 10 + (m["spread"] - plain["spread"]) / 4,
    }[style]
    return float(np.clip(value, -1, 1))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("voices", nargs="*")
    p.add_argument("--models", required=True)
    p.add_argument("--work", required=True)
    p.add_argument("--count", type=int, default=24)
    p.add_argument("--only", default="")
    p.add_argument("--plain", action="store_true", help="only the plain recordings")
    a = p.parse_args()
    limit()
    book = tomllib.loads((HERE / "voices.toml").read_text())
    refs = pathlib.Path(a.work) / "refs"
    refs.mkdir(parents=True, exist_ok=True)
    shelf = Shelf(a.models)
    people, accents = shelf.get("ecapa"), shelf.get("accent")
    judge = Judge(f"{a.models}/whisper")

    def candidates(wishes):
        """For each (text, description, seed) the finished recordings that say the text, each with its measures."""
        raw = []
        for text, description, seed in wishes:
            raw.append(shelf.get("qwen-design").design([text] * a.count, [description] * a.count, seed))
            print(".", end="", flush=True)
        clips = [[sound.level(sound.trim(x), -20) for x in xs] for xs in raw]
        heard = shelf.get("whisper").hear([x for xs in clips for x in xs])
        out = []
        for i, ((text, _, seed), xs) in enumerate(zip(wishes, clips)):
            some = []
            for n, x in enumerate(xs):
                if not judge.differences(text, heard[i * a.count + n]):
                    m = measure(x, text) | {"seed": seed, "number": n, "accent": accents.accent(x)}
                    some.append((x, people.person(x), m))
            out.append(some)
        return out

    def save(name, style, x, m, text):
        soundfile.write(refs / f"{name}-{style}.wav", x, sound.RATE, subtype="PCM_16")
        best = sorted(m["accent"].items(), key=lambda kv: -kv[1])[:3]
        m = m | {"accent": {k: round(v, 2) for k, v in best}, "text": text}
        m = {k: round(v, 3) if isinstance(v, float) else v for k, v in m.items()}
        (refs / f"{name}-{style}.json").write_text(json.dumps(m, indent=1))
        print(name, style, {k: v for k, v in m.items() if k != "text"}, flush=True)

    lines = [l for l in map(json.loads, open(pathlib.Path(a.work) / "lines.jsonl")) if l["mission"].startswith(tuple(a.only.split(",")))]
    needed = {(l["who"], manner(l, book)) for l in lines}
    names = [n for n in a.voices or book["voices"] if "voice" in book["voices"][n] and any(n == who for who, _ in needed)]
    seeds = {n: book["voices"][n].get("seed", zlib.crc32(n.encode()) % 100000) for n in names}
    todo = [n for n in names if not (refs / f"{n}-plain.wav").exists()]
    for name in [n for n in todo if "kokoro" in book["voices"][n]]:
        v = book["voices"][name]
        x = sound.level(sound.trim(shelf.get("kokoro").say(book["text"], v["kokoro"], v["speed"])), -20)
        save(name, "plain", x, measure(x, book["text"]) | {"kokoro": v["kokoro"], "accent": accents.accent(x)}, book["text"])
        todo.remove(name)

    def plain():
        for at in range(0, len(todo), 6):
            yield from zip(todo[at : at + 6], candidates([(book["text"], book["voices"][n]["voice"], seeds[n]) for n in todo[at : at + 6]]))

    for name, some in plain():
        v = book["voices"][name]
        others = [people.person(soundfile.read(f)[0]) for f in refs.glob("*-plain.wav")]
        near = lambda c: max([float(c[1] @ o) for o in others], default=0)

        def score(c):
            low, high = v["pitch"]
            hertz = max(c[2]["pitch"], 40)
            off = max(0, 12 * np.log2(low / hertz), 12 * np.log2(hertz / high))
            return sum(c[2]["accent"].get(k, 0) for k in v["accent"]) - off / 4 - 2 * max(0, near(c) - 0.3)

        if not some:
            print(name, "NONE", flush=True)
            continue
        c = max(some, key=score)
        save(name, "plain", c[0], c[2] | {"score": float(score(c)), "nearest": near(c), "usable": len(some)}, book["text"])

    if a.plain:
        return
    names = [n for n in names if (refs / f"{n}-plain.wav").exists()]
    todo = [(n, s) for n in names for s in book["styles"] if (n, s) in needed and not (refs / f"{n}-{s}.wav").exists()]
    for at in range(0, len(todo), 12):
        part = todo[at : at + 12]
        wishes = [(book["styles"][s]["text"], f"{book['voices'][n]['voice']} {book['styles'][s]['how']}", seeds[n] + 1) for n, s in part]
        for (name, style), some in zip(part, candidates(wishes)):
            plain = refs / f"{name}-plain.wav"
            who, m0 = people.person(soundfile.read(plain)[0]), json.loads(plain.with_suffix(".json").read_text())
            if not some:
                print(name, style, "NONE", flush=True)
                continue
            x, w, m = max(some, key=lambda c: float(who @ c[1]) + 0.6 * clearness(style, c[2], m0))
            more = {"same": float(who @ w), "clear": clearness(style, m, m0), "usable": len(some)}
            save(name, style, x, m | more, book["styles"][style]["text"])


if __name__ == "__main__":
    main()
