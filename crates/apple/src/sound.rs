// SPDX-License-Identifier: Apache-2.0
//! How the voices go together with music, and that they are heard with the screen off.

use objc2_avf_audio::{
    AVAudioSession, AVAudioSessionCategoryOptions, AVAudioSessionCategoryPlayback, AVAudioSessionSetActiveOptions,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Others {
    Lower,
    Pause,
    Mix,
}

/// Before the first sound of a piece.
pub fn begin(others: Others) -> bool {
    let options = match others {
        Others::Lower => AVAudioSessionCategoryOptions::DuckOthers,
        Others::Pause => AVAudioSessionCategoryOptions::empty(),
        Others::Mix => AVAudioSessionCategoryOptions::MixWithOthers,
    };
    // SAFETY: a constant and the one session of this app, which may be used from every thread.
    unsafe {
        let session = AVAudioSession::sharedInstance();
        AVAudioSessionCategoryPlayback
            .is_some_and(|playback| session.setCategory_withOptions_error(playback, options).is_ok())
            && session.setActive_error(true).is_ok()
    }
}

/// Afterwards, so that the music comes back.
pub fn end() {
    // SAFETY: as above.
    let _ = unsafe {
        AVAudioSession::sharedInstance()
            .setActive_withOptions_error(false, AVAudioSessionSetActiveOptions::NotifyOthersOnDeactivation)
    };
}
