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
    """Kokoro-82M. It tells when each word begins and ends."""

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
        """Two voices joined with `+` are mixed in equal parts. A British one keeps its accent in the mixture."""
        pack = torch.stack([torch.load(f"{self.folder}/voices/{v}.pt", weights_only=True) for v in voice.split("+")]).mean(0)
        return next(self.pipeline(text, voice=pack, speed=speed)).audio.cpu().numpy().astype(np.float64)

    def word(self, text, voice, speed, start=-0.03, like=None):
        """Like `say`, but cut close to the first and the last word. Kokoro breathes out loud after many a short text.

        The clip begins `start` seconds from the first word. The voice has a manner for each length of text; `like`
        takes the one for a text of so many sounds."""
        pack = torch.load(f"{self.folder}/voices/{voice}.pt", weights_only=True)
        if like:
            pack = pack[like : like + 1].expand(len(pack), -1, -1)
        said = next(self.pipeline(text, voice=pack, speed=speed))
        words = [t for t in said.tokens if re.search(r"\w", t.text)]
        x = said.audio.cpu().numpy().astype(np.float64)
        x = x[max(0, int((words[0].start_ts + start) * RATE)) : int((words[-1].end_ts + 0.04) * RATE)].copy()
        x[: RATE // 100] *= np.linspace(0, 1, RATE // 100)
        x[-RATE // 50 :] *= np.linspace(1, 0, RATE // 50)
        return x
