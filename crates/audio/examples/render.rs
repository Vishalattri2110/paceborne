// SPDX-License-Identifier: Apache-2.0
//! Writes every effect and piece of music as a WAV file, to listen to them:
//! `cargo run -p paceborne-audio --example render -- FOLDER`

use paceborne_audio::{effects, music, RATE};
use std::{fs, io::Write as _, path::Path};

fn main() -> std::io::Result<()> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "target/sounds".into());
    fs::create_dir_all(&dir)?;
    for name in paceborne_story::library::SFX {
        if let Some(e) = effects::make(name) {
            wav(&Path::new(&dir).join(format!("{name}.wav")), &e.sound)?;
        }
    }
    for name in paceborne_story::library::MUSIC {
        if let Some(sound) = music::make(name) {
            wav(&Path::new(&dir).join(format!("music-{name}.wav")), &sound)?;
        }
    }
    wav(&Path::new(&dir).join("pursuit.wav"), &effects::pursuit())
}

fn wav(path: &Path, sound: &[f32]) -> std::io::Result<()> {
    let size = sound.len() as u32 * 2;
    let mut out = Vec::with_capacity(size as usize + 44);
    out.write_all(b"RIFF")?;
    out.write_all(&(size + 36).to_le_bytes())?;
    out.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0")?;
    out.write_all(&RATE.to_le_bytes())?;
    out.write_all(&(RATE * 4).to_le_bytes())?;
    out.write_all(b"\x04\0\x10\0data")?;
    out.write_all(&size.to_le_bytes())?;
    for x in sound {
        out.write_all(&((x * 32_000.0) as i16).to_le_bytes())?;
    }
    fs::write(path, out)
}
