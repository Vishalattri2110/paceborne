// SPDX-License-Identifier: Apache-2.0
//! Spoken words, a bell and short tones for exercises on this device.

use crate::system::{self, IS_ANDROID};
use dioxus::prelude::*;
use serde_json::json;

const AUDIO: &str = "const K=window.AudioContext||window.webkitAudioContext;if(!K)return;const c=window.toneContext||=new K();c.resume();\
const tone=(f,g,d,t=0)=>{const o=c.createOscillator(),v=c.createGain(),s=c.currentTime+t;o.frequency.value=f;\
v.gain.setValueAtTime(0,s);v.gain.linearRampToValueAtTime(g,s+.01);v.gain.exponentialRampToValueAtTime(.0001,s+d);\
o.connect(v).connect(c.destination);o.start(s);o.stop(s+d)};";

/// Says a sentence with the voice of the system, where it has one.
pub fn say(text: &str) {
    if IS_ANDROID {
        system::ask(json!({ "do": "say", "text": text }));
    } else {
        let text = json!(text);
        document::eval(&format!(
            "const s=window.speechSynthesis;if(s){{const u=new SpeechSynthesisUtterance({text});u.lang='en-GB';u.rate=.95;s.speak(u)}}"
        ));
    }
}

/// Stops in the middle of a sentence.
pub fn hush() {
    if IS_ANDROID {
        system::ask(json!({ "do": "say", "text": "" }));
    } else {
        document::eval("window.speechSynthesis?.cancel()");
    }
}

/// A small bell: a few partials that fade at their own speed.
pub fn bell() {
    document::eval(&format!("{AUDIO}tone(528,.2,4);tone(1057,.09,2.6);tone(1580,.05,1.6);tone(2430,.02,.8)"));
}

/// A short tone, higher for the start of something.
pub fn beep(high: bool) {
    let f = if high { 988 } else { 659 };
    document::eval(&format!("{AUDIO}tone({f},.16,{})", if high { ".5" } else { ".16" }));
}

/// A long or a short vibration, where the device can.
pub fn buzz(long: bool) {
    document::eval(&format!("navigator.vibrate?.({})", if long { 220 } else { 70 }));
}

/// Keeps the screen on while something runs.
pub fn awake(on: bool) {
    system::ask(json!({ "do": "awake", "on": on }));
}
