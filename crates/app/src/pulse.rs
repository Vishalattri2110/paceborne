// SPDX-License-Identifier: Apache-2.0
//! Keeps the page moving on Android. When the system reports a pause or a new window size in the
//! same moment as the page has work to do, the event loop of the window library forgets the work
//! and sleeps on. A wake-up once a second while the app is in front costs next to nothing and
//! bounds that to a second.

use ndk::looper::ForeignLooper;
use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    thread::{park, sleep, Builder, Thread},
    time::Duration,
};

static IN_FRONT: AtomicBool = AtomicBool::new(true);
static PULSE: OnceLock<Option<Thread>> = OnceLock::new();

/// To be called on the thread of the event loop.
pub fn start() {
    PULSE.get_or_init(|| {
        let looper = ForeignLooper::for_thread()?;
        let run = move || loop {
            let mut wait = 100;
            while IN_FRONT.load(Ordering::Acquire) {
                sleep(Duration::from_millis(wait));
                looper.wake();
                wait = (wait * 2).min(1000);
            }
            park();
        };
        Builder::new().name("pulse".into()).spawn(run).ok().map(|t| t.thread().clone())
    });
}

pub fn in_front(yes: bool) {
    IN_FRONT.store(yes, Ordering::Release);
    if let (true, Some(Some(thread))) = (yes, PULSE.get()) {
        thread.unpark();
    }
}
