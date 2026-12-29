# SPDX-License-Identifier: Apache-2.0
"""Speaks the coach's clips and checks them alone and joined. A bad one is cut out of another sentence at another pace.

cues.py --models DIR --work DIR

Each clip is cut out of a spoken sentence: from the middle when something follows it (`level`), from the end when it
closes a sentence (`end`). So joined clips sound like one sentence and not like a list.
"""
import argparse
import json
import pathlib
import pickle
import random
import tomllib

import numpy as np
import soundfile

import sound
from models import Shelf, limit
from words import Judge

GAP = 0.06
# What is said around a clip that something follows, and around one that closes a sentence.
# The words before end in a vowel and those after begin with an H: a T beside the clip would be heard in it.
# The last resort for an open clip is a closed one.
OPEN = [("", ", here."), ("Now,", ", here."), ("", "; here."), ("So now,", "; here."), ("", ".")]
CLOSED = [("", "."), ("Now,", "."), ("Now;", "."), ("So now,", "."), ("So,", ".")]
SPEEDS = (1.0, 0.95, 1.05, 0.9, 1.1)


def sentences(ids):
    """Joined clips as the app says them. Every number is used at least once."""
    r = random.Random(5)
    n = lambda low, high: f"n-{r.randint(low, high)}"
    for i in range(100):
        yield ["distance", f"n-{i}", "point", n(1, 9), "kilometres"]
        yield ["average-pace", n(3, 9), f"n-{i}" if i > 9 else "oh", *([] if i > 9 else [f"n-{max(i, 1)}"]), "per-kilometre"]
    for i in range(60):
        yield ["time", f"n-{i + 1}" if i else n(2, 59), "minutes-mid", f"n-{r.randint(2, 59)}", "seconds"]
        yield ["heart-rate", "n-1", f"n-{i + 10}", "beats-per-minute"]
    yield from (["lap", n(1, 20), "time", n(2, 9), "minutes-mid", n(10, 59), "seconds"] for _ in range(10))
    yield from (["in", n(20, 90), "metres-mid", turn] for turn in ("turn-left", "turn-right", "keep-left", "straight-on"))
    first = [i for i, style in ids.items() if style == "level" and not i.startswith("n-")]
    last = [i for i, style in ids.items() if style == "end"]
    yield from ([i, n(2, 40), r.choice(["minutes", "seconds", "kilometres"])] for i in first for _ in range(2))
    for i in last:
        for _ in range(2):
            if i in ("hour", "minute", "second", "kilometre", "mile", "metre", "foot"):
                yield ["distance", "n-1", i]
            elif i in ("watts", "beats", "percent"):
                yield ["power", n(20, 90), i]
            elif i in ("hours", "miles", "feet", "yards", "metres", "kilocalories", "per-mile", "per-hour"):
                yield ["distance", n(20, 90), i]
            else:
                yield ["distance", n(20, 90), "kilometres", i]


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--models", required=True)
    p.add_argument("--work", required=True)
    p.add_argument("--rounds", type=int, default=10)
    a = p.parse_args()
    limit()
    voice = tomllib.loads((pathlib.Path(__file__).parent / "voices.toml").read_text())["voices"]["coach"]
    clips = pathlib.Path(a.work) / "clips"
    clips.mkdir(parents=True, exist_ok=True)
    lines = [l for l in map(json.loads, open(pathlib.Path(a.work) / "lines.jsonl")) if l["mission"] == "cue"]
    shelf, judge = Shelf(a.models), Judge(f"{a.models}/whisper")
    texts = {l["clip"][4:]: l["text"] for l in lines}
    styles = {l["clip"][4:]: l["style"] for l in lines}
    joined = list(sentences(styles))
    gap = np.zeros(int(GAP * sound.RATE))
    made, tries, alone, heard, bad = {}, dict.fromkeys(texts, 0), {}, {}, list(texts)
    # Everything known so far is kept after each step, so that a run that was stopped goes on.
    state = pathlib.Path(a.work) / "cues.state"
    if state.exists():
        made, tries, alone, heard, bad = pickle.loads(state.read_bytes())
    for _ in range(a.rounds):
        # First alone, which is quick: another sentence and pace until the clip is understood, or all were tried.
        again = bad
        for _ in OPEN:
            for i in again:
                frames = OPEN if styles[i] == "level" else CLOSED
                before, after = frames[tries[i] % len(frames)]
                if texts[i][0].isupper():
                    # What is written with a capital opens a sentence.
                    before = before.replace(",", ".").replace(";", ".")
                speed = SPEEDS[(tries[i] // len(frames) + tries[i]) % len(SPEEDS)]
                x = shelf.get("kokoro").cut(before, texts[i], after, voice["kokoro"], voice["speed"] * speed)
                made[i] = sound.finish(x, "", f"cue-{i}", cue=True)
                if len(made[i]) < sound.RATE // 8:
                    # The cut went wrong. Silence is not understood, so the clip is made again.
                    made[i] = np.zeros(sound.RATE // 4)
                tries[i] += 1
            alone |= dict(zip(again, shelf.get("whisper").hear([made[i] for i in again])))
            state.write_bytes(pickle.dumps((made, tries, alone, heard, bad)))
            again = [i for i in again if judge.differences(texts[i], alone[i])]
            print(f"  {len(again)} not understood alone:", *(f"{i}={alone[i]!r}" for i in again[:40]), flush=True)
            if not again:
                break
        changed = [n for n, s in enumerate(joined) if set(s) & set(bad)]
        text = shelf.get("whisper").hear([np.concatenate([part for i in joined[n] for part in (made[i], gap)]) for n in changed])
        heard |= dict(zip(changed, text))
        right, wrong = {}, {}
        for n, h in heard.items():
            good = not judge.differences(" ".join(texts[i] for i in joined[n]), h)
            for i in set(joined[n]):
                (right if good else wrong).setdefault(i, []).append(h)
        bad = []
        with open(pathlib.Path(a.work) / "cues.tsv", "w") as f:
            f.write("clip\ttext\tgood\ttries\tseconds\tloudness\tpitch\theard alone\tright joined\twrong joined\texample\n")
            for i, x in made.items():
                r, w = len(right.get(i, [])), len(wrong.get(i, []))
                good = (not judge.differences(texts[i], alone[i]) and w <= r) or (r >= 2 and r >= 3 * w)
                if good:
                    soundfile.write(clips / f"cue-{i}.wav", x, sound.RATE, subtype="PCM_16")
                else:
                    bad.append(i)
                row = [i, texts[i], good, tries[i], round(len(x) / sound.RATE, 2), round(sound.loudness(x), 1), round(sound.pitch(x)[0]), alone[i], r, w]
                f.write("\t".join(map(str, [*row, (wrong.get(i) or [""])[0]])) + "\n")
        state.write_bytes(pickle.dumps((made, tries, alone, heard, bad)))
        print(f"{len(made)} cues, {len(joined)} joined sentences, {sum(map(len, right.values()))} right; not good:", *bad, flush=True)
        if not bad:
            break


if __name__ == "__main__":
    main()
