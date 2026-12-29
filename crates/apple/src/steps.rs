// SPDX-License-Identifier: Apache-2.0
//! The step counter of the phone.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2_core_motion::{CMAuthorizationStatus, CMPedometer, CMPedometerData};
use objc2_foundation::{NSDate, NSError};
use std::sync::atomic::{AtomicU32, Ordering};

pub fn is_there() -> bool {
    // SAFETY: a question to the class.
    unsafe { CMPedometer::isStepCountingAvailable() }
}

/// Nothing while nobody has been asked.
pub fn allowed() -> Option<bool> {
    // SAFETY: a question to the class.
    match unsafe { CMPedometer::authorizationStatus() } {
        CMAuthorizationStatus::NotDetermined => None,
        CMAuthorizationStatus::Authorized => Some(true),
        _ => Some(false),
    }
}

/// Asking for the steps of the last minute shows the question of the system.
pub fn ask(answer: impl Fn(bool) + 'static) {
    if let Some(known) = allowed() {
        return answer(known);
    }
    // SAFETY: the block owns everything that it uses.
    unsafe {
        let pedometer = CMPedometer::new();
        let hold = pedometer.clone();
        let done = RcBlock::new(move |_: *mut CMPedometerData, _: *mut NSError| {
            let _ = &hold;
            answer(allowed().unwrap_or(false));
        });
        let now = NSDate::now();
        let before = NSDate::dateWithTimeIntervalSinceNow(-60.0);
        pedometer.queryPedometerDataFromDate_toDate_withHandler(&before, &now, RcBlock::as_ptr(&done));
    }
}

/// Counts until it is dropped.
pub struct Steps(Retained<CMPedometer>);

// SAFETY: the pedometer may be used from every thread.
unsafe impl Send for Steps {}

impl Steps {
    /// The phone tells how many steps there were since the start; `give` gets only the new ones.
    pub fn start(give: impl Fn(u32) + 'static) -> Steps {
        let before = AtomicU32::new(0);
        let new = RcBlock::new(move |data: *mut CMPedometerData, _: *mut NSError| {
            // SAFETY: the system passes an object or nothing.
            let Some(data) = (unsafe { data.as_ref() }) else { return };
            let all = unsafe { data.numberOfSteps() }.unsignedIntValue();
            let more = all.saturating_sub(before.swap(all, Ordering::Relaxed));
            if more > 0 {
                give(more);
            }
        });
        // SAFETY: the block owns everything that it uses, and the system keeps a copy of it.
        unsafe {
            let pedometer = CMPedometer::new();
            pedometer.startPedometerUpdatesFromDate_withHandler(&NSDate::now(), RcBlock::as_ptr(&new));
            Steps(pedometer)
        }
    }
}

impl Drop for Steps {
    fn drop(&mut self) {
        // SAFETY: stopping twice does no harm.
        unsafe { self.0.stopPedometerUpdates() };
    }
}
