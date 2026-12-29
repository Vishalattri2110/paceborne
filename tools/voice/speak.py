# SPDX-License-Identifier: Apache-2.0
"""Speaks every line that has no good recording yet, and checks each one.

speak.py --models DIR --work DIR [--only PREFIX,...] [--tries N]

A clip is kept only when Whisper hears the written words and pace, pauses, loudness and voice are as they should be.
Results go to WORK/results.jsonl, a readable table to WORK/table.tsv, the clips to WORK/clips.
"""
import argparse
import json
import multiprocessing
import pathlib
import re
import time
import tomllib

import numpy as np
import soundfile

import sound
from models import Shelf, limit
from words import Judge, names_in

HERE = pathlib.Path(__file__).parent
FIELDS = ["clip", "mission", "who", "style", "good", "tries", "seconds", "loudness", "peak", "pace", "pause", "pitch", "same", "faults", "text", "heard"]
# Likeness to the plain reference that a clip of two seconds or more must reach. Whisper and shout change a voice most.
LIKE = {"whisper": 0.2, "shout": 0.25, "urgent": 0.3, "laughing": 0.3, "afraid": 0.3, "sad": 0.35}


def manner(line, book):
    """Which reference recording a line is spoken after."""
    if line["style"] not in ("", "radio"):
        return line["style"]
    if "kokoro" in book["voices"][line["who"]]:
        return "plain"
    ends = re.findall(r"[.!?]+", line["text"])
    return "urgent" if ends and sum("!" in e for e in ends) / len(ends) >= 0.5 else "plain"


def faults(row, how, pitches):
    """What is wrong with a clip besides its words. how: the reference it is spoken after, pitches: those that fit."""
    out = []
    letters = len(row["text"])
    if row["seconds"] < 0.15:
        return ["silent"]
    if letters >= 15 and not 6 <= row["pace"] <= 25:
        out.append("pace")
    if row["seconds"] > 1.6 + letters / 5:
        out.append("too long")
    if row["pause"] > 0.95:
        out.append("pause")
    if abs(row["loudness"] - sound.LOUDNESS.get(row["style"], -18)) > 1.0 or row["peak"] > -0.9:
        out.append("loudness")
    if row["seconds"] >= 2 and row["same"] < LIKE.get(how, 0.4):
        out.append("another voice")
    if row["style"] != "whisper" and row["seconds"] >= 2 and row["pitch"] and min(abs(12 * np.log2(row["pitch"] / p)) for p in pitches) > 6:
        out.append("pitch")
    return out


def polish(job):
    """A finished clip and what can be measured without a model. Runs in a process of its own."""
    raw, line = job
    x = sound.finish(raw, line["style"], line["clip"])
    row = {"seconds": round(len(x) / sound.RATE, 2)}
    if len(x) > sound.RATE // 10:
        row |= {
            "loudness": round(sound.loudness(x), 1), "peak": round(20 * np.log10(np.abs(x).max()), 1),
            "pace": round(len(line["text"]) / row["seconds"], 1), "pause": round(sound.longest_pause(x), 2),
            "pitch": round(sound.pitch(raw)[0])}
    return x, row


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--models", required=True)
    p.add_argument("--work", required=True)
    p.add_argument("--only", default="")
    p.add_argument("--tries", type=int, default=8)
    p.add_argument("--round", type=int, default=240, help="lines between two saves")
    a = p.parse_args()
    # Started before the GPU is used, because the processes must not share it.
    pool = multiprocessing.Pool(4)
    pool.map(abs, range(4))
    limit()
    work = pathlib.Path(a.work)
    (work / "clips").mkdir(parents=True, exist_ok=True)
    lines = [json.loads(line) for line in open(work / "lines.jsonl")]
    results = work / "results.jsonl"
    rows = {}
    if results.exists():
        rows = {r["clip"]: r for r in map(json.loads, open(results))}
    done = lambda l: rows.get(l["clip"], {}).get("good") and (work / "clips" / f"{l['clip']}.wav").exists()
    mine = [l for l in lines if l["mission"].startswith(tuple(a.only.split(","))) and l["mission"] != "cue"]
    todo = [l for l in mine if not done(l)]
    print(f"{len(mine)} lines, {len(todo)} to speak", flush=True)
    speaker = Speaker(a, work, lines, rows, results, pool)
    left = {l["clip"]: a.tries for l in todo}
    while todo:
        # Lines that failed go again together with new ones, so that the batches stay full.
        some, todo = todo[: a.round], todo[a.round :]
        bad = speaker.round(some, 0.6 if all(left[l["clip"]] <= a.tries // 2 for l in some) else 0.8)
        for l in some:
            left[l["clip"]] -= 1
        todo = [l for l in bad if left[l["clip"]] > 0] + todo
        print(f"  {sum(map(bool, map(done, mine)))} of {len(mine)} good", flush=True)
    with open(work / "table.tsv", "w") as f:
        f.write("\t".join(FIELDS) + "\n")
        f.writelines("\t".join(str(rows[l["clip"]].get(k, "")) for k in FIELDS) + "\n" for l in lines if l["clip"] in rows)
    missing = [l["clip"] for l in mine if not done(l)]
    print(f"{len(mine) - len(missing)} good, {len(missing)} missing", *missing[:40])


class Speaker:
    def __init__(self, a, work, lines, rows, results, pool):
        self.book = tomllib.loads((HERE / "voices.toml").read_text())
        self.shelf, self.pool, self.work, self.rows, self.results = Shelf(a.models), pool, work, rows, results
        self.judge = Judge(f"{a.models}/whisper", names_in(l["text"] for l in lines) | {w for l in lines for w in l["who"].split("-")})
        self.persons, self.voices, self.pitches = {}, {}, {}

    def voice(self, line):
        """What a line is spoken after: the recording of its style says how, the plain one says who."""
        key = line["who"], manner(line, self.book)
        if key not in self.voices:
            path = self.work / "refs" / "-".join(key)
            plain = soundfile.read(self.work / "refs" / f"{key[0]}-plain.wav")[0]
            self.persons.setdefault(key[0], self.shelf.get("ecapa").person(plain))
            notes = json.loads(path.with_suffix(".json").read_text())
            self.pitches[key] = [notes["pitch"]]
            if key[1] == "urgent":
                # The script did not ask for it, so a calm voice is right too.
                self.pitches[key].append(json.loads(path.with_name(f"{key[0]}-plain.json").read_text())["pitch"])
            self.voices[key] = self.shelf.get("qwen-base").voice(soundfile.read(path.with_suffix(".wav"))[0], notes["text"], plain)
        return self.voices[key]

    def round(self, todo, heat):
        """Speaks and checks each line once. Returns those that must be spoken again."""
        start = time.time()
        texts = [l["text"] for l in todo]
        for old, new in self.book.get("spelling", {}).items():
            texts = [x.replace(old, new) for x in texts]
        tries = [self.rows.get(l["clip"], {}).get("tries", 0) for l in todo]
        raw = self.shelf.get("qwen-base").speak(texts, [self.voice(l) for l in todo], 1000 * sum(tries) + len(self.rows), heat)
        spoken = time.time()
        polished = self.pool.map(polish, zip(raw, todo), chunksize=4)
        heard = self.shelf.get("whisper").hear([x for x, _ in polished])
        again = []
        with open(self.results, "a") as log:
            for l, n, x, (y, measures), text in zip(todo, tries, raw, polished, heard):
                row = l | measures | {"heard": text, "tries": n + 1}
                if "pitch" in row:
                    row["same"] = round(float(self.shelf.get("ecapa").person(x) @ self.persons[l["who"]]), 2)
                bad = [f"{w or '-'}>{h or '-'}" for w, h in self.judge.differences(l["text"], text)] + faults(row, manner(l, self.book), self.pitches[l["who"], manner(l, self.book)])
                row |= {"good": not bad, "faults": ", ".join(bad)}
                if bad:
                    again.append(l)
                else:
                    soundfile.write(self.work / "clips" / f"{l['clip']}.wav", y, sound.RATE, subtype="PCM_16")
                self.rows[l["clip"]] = row
                log.write(json.dumps(row, ensure_ascii=False) + "\n")
        length = sum(len(y) for y, _ in polished) / sound.RATE
        print(f"{len(todo)} lines, {length:.0f} s of speech made in {spoken - start:.0f} s, checked in {time.time() - spoken:.0f} s, "
              f"{len(again)} again", flush=True)
        return again


if __name__ == "__main__":
    main()
