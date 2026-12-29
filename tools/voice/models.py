# SPDX-License-Identifier: Apache-2.0
"""The models: a voice designer, a speaker, a listener, and two judges of voices. All openly licensed, see NOTICE-voices.md."""
import gc
import re

import numpy as np
import torch

from sound import RATE, spoken, to16

GIGABYTES = 12


def limit():
    whole = torch.cuda.get_device_properties(0).total_memory
    torch.cuda.set_per_process_memory_fraction(GIGABYTES * 2**30 / whole)


class Shelf:
    """Holds the two big models that were used last. Loading and compiling one takes minutes."""

    def __init__(self, folder):
        self.folder, self.big, self.small = folder, {}, {}

    def get(self, name):
        if name in ("ecapa", "accent"):
            if name not in self.small:
                self.small[name] = Ecapa(f"{self.folder}/{name}", accents=name == "accent")
            return self.small[name]
        if name not in self.big:
            if len(self.big) == 2:
                del self.big[next(iter(self.big))]
            gc.collect()
            torch.cuda.empty_cache()
            self.big[name] = {"whisper": Whisper, "kokoro": Kokoro}.get(name, Qwen)(f"{self.folder}/{name}")
        self.big[name] = self.big.pop(name)
        return self.big[name]


class Qwen:
    """Qwen3-TTS. `qwen-design` makes a voice from a description, `qwen-base` speaks with a given voice."""

    def __init__(self, folder):
        from qwen_tts import Qwen3TTSModel

        import fast

        self.model = Qwen3TTSModel.from_pretrained(folder, device_map="cuda:0", dtype=torch.bfloat16, attn_implementation="sdpa")
        fast.quicken(self.model.model)

    def batches(self, texts, most, run):
        """Short texts go many at a time, long ones few. Fewer when the memory does not suffice."""
        order = sorted(range(len(texts)), key=lambda i: len(texts[i]))
        out, at = [None] * len(texts), 0
        while at < len(order):
            n = min(most, len(order) - at)
            some = order[at : at + n]
            try:
                for i, x in zip(some, run(some, 60 + int(1.8 * max(len(texts[i]) for i in some)))):
                    out[i] = np.asarray(x, np.float64)
            except torch.OutOfMemoryError:
                if most == 1:
                    raise
                most = max(1, min(most, n) // 2)
                gc.collect()
                torch.cuda.empty_cache()
                continue
            at += n
        torch.cuda.empty_cache()
        return out

    def design(self, texts, descriptions, seed, heat=0.9):
        torch.manual_seed(seed)

        def run(some, longest):
            return self.model.generate_voice_design(
                text=[texts[i] for i in some], instruct=[descriptions[i] for i in some], language=["English"] * len(some),
                temperature=heat, max_new_tokens=longest)[0]

        with torch.inference_mode():
            return self.batches(texts, 24, run)

    def voice(self, x, text, person=None):
        """A voice from a recording. `person` is a second recording that says who speaks, when `x` only says how."""
        make = lambda x, t: self.model.create_voice_clone_prompt(ref_audio=(x.astype(np.float32), RATE), ref_text=t)[0]
        voice = make(x, text)
        if person is not None:
            voice.ref_spk_embedding = make(person, text).ref_spk_embedding
        return voice

    def speak(self, texts, voices, seed, heat=0.8):
        torch.manual_seed(seed)

        def run(some, longest):
            return self.model.generate_voice_clone(
                text=[texts[i] for i in some], language=["English"] * len(some), voice_clone_prompt=[voices[i] for i in some],
                temperature=heat, max_new_tokens=longest)[0]

        with torch.inference_mode():
            return self.batches(texts, 24, run)


class Whisper:
    """Writes down what it hears."""

    def __init__(self, folder):
        from transformers import WhisperForConditionalGeneration, WhisperProcessor

        self.processor = WhisperProcessor.from_pretrained(folder)
        self.model = WhisperForConditionalGeneration.from_pretrained(folder, dtype=torch.float16).cuda().eval()

    def hear(self, clips):
        """Texts of sounds at 24 kHz. Those over 28 seconds are cut in a pause."""
        parts = []
        for i, x in enumerate(clips):
            for n, part in enumerate(split(x)):
                parts.append((i, n, to16(np.concatenate([np.zeros(RATE // 5), part, np.zeros(RATE // 3)]))))
        out = [{} for _ in clips]
        parts.sort(key=lambda p: len(p[2]))
        at, most = 0, 8
        while at < len(parts):
            some = parts[at : at + most]
            inputs = self.processor([x for _, _, x in some], sampling_rate=16000, return_tensors="pt", return_attention_mask=True)
            try:
                with torch.inference_mode():
                    ids = self.model.generate(
                        inputs.input_features.cuda().half(), attention_mask=inputs.attention_mask.cuda(), language="en", task="transcribe",
                        max_new_tokens=300, num_beams=1, do_sample=False)
            except torch.OutOfMemoryError:
                if most == 1:
                    raise
                most //= 2
                gc.collect()
                torch.cuda.empty_cache()
                continue
            for (i, n, _), text in zip(some, self.processor.batch_decode(ids, skip_special_tokens=True)):
                out[i][n] = text.strip()
            at += len(some)
        torch.cuda.empty_cache()
        return [" ".join(t[n] for n in sorted(t)) for t in out]


def split(x, most=28.0):
    if len(x) <= most * RATE:
        return [x]
    quiet = ~spoken(x)
    middle = len(quiet) / 2
    best, at = (-1e9, len(quiet) // 2), 0
    while at < len(quiet):
        end = at
        while end < len(quiet) and quiet[end]:
            end += 1
        if end > at:
            best = max(best, (min(end - at, 60) - abs((at + end) / 2 - middle) / 10, (at + end) // 2))
        at = max(end, at) + 1
    cut = best[1] * RATE // 100
    return split(x[:cut], most) + split(x[cut:], most)


class Ecapa:
    """ECAPA-TDNN: who speaks (`ecapa`), or with `accent` also which accent of English."""

    def __init__(self, folder, accents=False):
        from speechbrain.lobes.features import Fbank
        from speechbrain.lobes.models.ECAPA_TDNN import ECAPA_TDNN, Classifier

        load = lambda name: torch.load(f"{folder}/{name}", map_location="cpu", weights_only=True)
        self.bank = Fbank(n_mels=80).cuda()
        self.net = ECAPA_TDNN(80, channels=[1024] * 4 + [3072], kernel_sizes=[5, 3, 3, 3, 1], dilations=[1, 2, 3, 4, 1],
                              attention_channels=128, lin_neurons=192)
        self.net.load_state_dict(load("embedding_model.ckpt"))
        self.net.cuda().eval()
        if accents:
            self.head = Classifier(192, out_neurons=16)
            self.head.load_state_dict(load("classifier.ckpt"))
            self.head.cuda().eval()
            rows = [line.split("=>") for line in open(f"{folder}/accent_encoder.txt") if "=>" in line and "starting" not in line]
            self.names = {int(b): a.strip().strip("'") for a, b in rows}

    def raw(self, x):
        with torch.inference_mode():
            f = self.bank(torch.tensor(to16(x))[None].cuda())
            return self.net(f - f.mean(1, keepdim=True))

    def person(self, x):
        v = self.raw(x)[0, 0].float().cpu().numpy()
        return v / np.linalg.norm(v)

    def accent(self, x):
        with torch.inference_mode():
            p = (self.head(self.raw(x))[0, 0] * 30).softmax(-1).cpu().numpy()
        return {self.names[i]: float(v) for i, v in enumerate(p)}


class Kokoro:
    """Kokoro-82M. It tells when each word begins and ends, so a word can be cut out of a sentence."""

    def __init__(self, folder):
        import sys
        import types

        # Only its word list is used. The eSpeak fallback for unknown words is not needed and not installed.
        sys.modules.setdefault("misaki.espeak", types.ModuleType("misaki.espeak"))
        from kokoro import KModel, KPipeline

        name = "hexgrad/Kokoro-82M"
        model = KModel(repo_id=name, config=f"{folder}/config.json", model=f"{folder}/kokoro-v1_0.pth").cuda().eval()
        self.folder, self.pipeline = folder, KPipeline(lang_code="b", repo_id=name, model=model)

    def say(self, text, voice, speed):
        pack = torch.load(f"{self.folder}/voices/{voice}.pt", weights_only=True)
        return next(self.pipeline(text, voice=pack, speed=speed)).audio.cpu().numpy().astype(np.float64)

    def cut(self, before, text, after, voice, speed):
        """Says `before text after` and returns the part that says `text`.

        `after` is a full stop, or a mark, a word and a full stop."""
        pack = torch.load(f"{self.folder}/voices/{voice}.pt", weights_only=True)
        said = next(self.pipeline(f"{before} {text}{after}".strip(), voice=pack, speed=speed))
        x = said.audio.cpu().numpy().astype(np.float64)
        count = lambda t: len(re.sub(r"([,;.])", r" \1 ", t).split())
        words = said.tokens
        first, last = 0, len(x)
        if before:
            start = words[count(before)].start_ts
            first = gap(x, start - 0.25, start + 0.05)[1]
        if after != ".":
            stop = words[len(words) - count(after) + 1].start_ts
            last = gap(x, stop - 0.25, stop + 0.05)[0] + RATE // 100
        return x[first:last]


def gap(x, low, high):
    """The longest silence between two times, as its two ends. Without one, the place where a cut is heard least."""
    step = RATE // 200
    at = max(0, int(low * RATE))
    part = x[at : int(high * RATE)]
    power = np.convolve(part**2, np.ones(2 * step), "valid")[::step] / (2 * step)
    quiet = power < 1e-4 * np.mean(x**2) * 10
    best, begin = (0, 0), None
    for i, q in enumerate([*quiet, False]):
        if q and begin is None:
            begin = i
        elif not q and begin is not None:
            best, begin = max(best, (i - begin, -begin)), None
    if best[0] >= 6:
        return at + step * -best[1], at + step * (best[0] - best[1])
    place = at + step * int(np.argmin(power)) + step
    return place, place
