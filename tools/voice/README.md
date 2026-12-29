# Voices

These tools speak the missions in `story/` and the coach's cues in `story/cues.txt`. They run on a computer with an NVIDIA GPU. The app does not contain them: it only plays the finished packs.

## How a voice is made

1. `voices.toml` describes each person in words: sex, age, accent, manner.
2. `design.py` lets Qwen3-TTS VoiceDesign make 24 recordings from the description and keeps one. It must say the right words, and it is chosen by accent, pitch and distance to the other voices. The same is done for each style, such as `whisper`: the winner is close to the plain recording and shows the style clearly. The designer speaks mostly American English, whatever accent it is asked for. A person with a `kokoro` voice in `voices.toml` therefore gets the plain recording from Kokoro-82M, which speaks clear British English. It has only eight British voices. A name such as `bf_lily+ff_siwis` mixes one of them with another voice in equal parts: the result still sounds English, but like somebody else. No recording of a real person is used.
3. `speak.py` lets Qwen3-TTS Base speak every line after these recordings. The one of the style says how, the plain one says who. Lines without a style that are mostly exclamations use the recording `urgent`.
4. `cues.py` makes the coach with Kokoro-82M. A cue that something follows is spoken with an open end, one that closes a sentence with a falling end, so that joined cues sound like one sentence. Those that were not understood that way have their own entry under `[voices.coach.say]` in `voices.toml`.

The voices come from two families of models, Qwen3-TTS (VoiceDesign and Base, by the Alibaba Qwen team) and Kokoro-82M (by hexgrad). Both are under the Apache License 2.0.

The Scottish, Irish, Welsh, Indian and Nigerian accents of `story/cast.md` are not reached. Neither family can speak them on request.

## How a clip is checked

Silence at the ends is cut, long pauses are shortened, and loudness is brought to -18 LUFS (whisper -19.5, shout -17) with peaks below -1.5 dBFS. The style `radio` gets a narrow band, slight overdrive, hiss and a little crackle.

Then Whisper large-v3 writes down what it hears. Numbers are compared as numbers, names by their consonants, everything else word by word. Pace, pauses, loudness, pitch and likeness to the person are measured too. A clip that fails is spoken again with another seed, up to eight times. A clip that says something else is never kept. `WORK/table.tsv` lists every clip.

## Run it

The models are listed with their sources in [NOTICE-voices.md](../../NOTICE-voices.md). Put each in a folder below `MODELS`: `qwen-design`, `qwen-base`, `whisper`, `kokoro`, `ecapa`, `accent`.

```
cargo run -q -p paceborne-story --example lines > WORK/lines.jsonl
docker build -t paceborne-voice - < tools/voice/Dockerfile
docker run --rm --gpus all -v $PWD:/src -v MODELS:/models -v WORK:/work -w /src/tools/voice paceborne-voice \
  python speak.py --models /models --work /work
```

`design.py`, `cues.py` and `pack.py` are started in the same way. The recordings in `WORK/refs` are published in the pack `voices-references.pack`, so that later missions get the same voices. `pack.py --unpack` writes a pack back into files.

## Packs

A pack holds many clips in one file.

| Bytes | Content |
|---|---|
| 8 | `PBPACK1` and a newline |
| 4 | Length of the index, unsigned, little-endian |
| that many | The index, JSON in UTF-8: `{"clip id": [offset, length], ...}` |
| the rest | The clips one after the other. Offsets count from the end of the index. |

A clip is an Ogg file with Opus, mono, about 24 kbit/s, with a band of 8 kHz, which the app decodes quickly. Its name is the clip id, which the story crate makes from the mission, the speaker, the style and the words. When the words change the name changes, so an old clip is never played for a new text. Cues are named `cue-` and the id in `story/cues.txt`.

`assets.toml` at the root of the repository lists the published packs with release, size, SHA-256 and the missions they are for. The app shows them on its page Voices and fetches one only when somebody asks. A published pack is never replaced: changed or new clips go into a new pack in a new release.

## Joining cues

Play the clips with 60 ms between them. Cues below `# level` in `story/cues.txt` have an open end and need something after them, those below `# end` close a sentence. For units inside a sentence there are open ones such as `minutes-mid`.

| Said | Clips |
|---|---|
| Distance, five point two kilometres | `distance n-5 point n-2 kilometres` |
| Time, twenty-five minutes, three seconds | `time n-25 minutes-mid n-3 seconds` |
| Average pace, five oh seven per kilometre | `average-pace n-5 oh n-7 per-kilometre` |
| Heart rate, one fifty-two beats per minute | `heart-rate n-1 n-52 beats-per-minute` |
| In fifty metres, turn left | `in n-50 metres-mid turn-left` |
