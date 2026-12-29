// SPDX-License-Identifier: Apache-2.0
//! The position while a recording is on, also with the screen off.

use objc2::{
    define_class, msg_send, rc::Retained, runtime::ProtocolObject, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_core_location::{
    kCLLocationAccuracyBest, CLActivityType, CLAuthorizationStatus, CLLocation, CLLocationManager,
    CLLocationManagerDelegate,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol};
use paceborne_core::{filter::Fix, geo::Pos};
use std::cell::RefCell;

type Give = Box<dyn Fn(i64, Fix)>;
type Answer = Box<dyn Fn(Option<bool>)>;

struct Ears {
    give: Give,
    answer: Answer,
}

define_class!(
    // SAFETY: NSObject may be subclassed, and there is no Drop.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ears]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    unsafe impl CLLocationManagerDelegate for Listener {
        #[unsafe(method(locationManager:didUpdateLocations:))]
        fn updated(&self, _: &CLLocationManager, places: &NSArray<CLLocation>) {
            for place in places {
                if let Some((ms, fix)) = fix(&place) {
                    (self.ivars().give)(ms, fix);
                }
            }
        }

        #[unsafe(method(locationManagerDidChangeAuthorization:))]
        fn decided(&self, _: &CLLocationManager) {
            (self.ivars().answer)(allowed());
        }
    }
);

impl Listener {
    fn new(mtm: MainThreadMarker, ears: Ears) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ears);
        // SAFETY: the plain init of NSObject.
        unsafe { msg_send![super(this), init] }
    }
}

/// Values below zero mean that the phone does not know.
fn fix(place: &CLLocation) -> Option<(i64, Fix)> {
    // SAFETY: plain values of an object that lives through the call.
    unsafe {
        let accuracy = place.horizontalAccuracy();
        let at = place.coordinate();
        (accuracy >= 0.0).then(|| {
            let fix = Fix {
                pos: Pos::new(at.latitude, at.longitude),
                alt: (place.verticalAccuracy() > 0.0).then(|| place.altitude() as f32),
                accuracy: accuracy as f32,
                speed: Some(place.speed() as f32).filter(|s| *s >= 0.0),
            };
            (crate::ms(&place.timestamp()), fix)
        })
    }
}

/// The manager keeps no hold on its listener.
struct Work {
    manager: Retained<CLLocationManager>,
    _listener: Retained<Listener>,
}

thread_local! {
    /// Lives on the main thread, where the system calls back.
    static WORK: RefCell<Option<Work>> = const { RefCell::new(None) };
    static ASKING: RefCell<Option<Work>> = const { RefCell::new(None) };
}

/// Nothing while nobody has been asked.
pub fn allowed() -> Option<bool> {
    // SAFETY: asks an object that was just made.
    let status = unsafe { CLLocationManager::new().authorizationStatus() };
    match status {
        CLAuthorizationStatus::NotDetermined => None,
        CLAuthorizationStatus::AuthorizedAlways | CLAuthorizationStatus::AuthorizedWhenInUse => Some(true),
        _ => Some(false),
    }
}

/// Whether the phone as a whole has its position switched on. The system wants this asked away
/// from the main thread, so an answer may be a little old.
pub fn is_on() -> bool {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
    std::thread::spawn(|| {
        // SAFETY: a question to the class.
        let on = unsafe { CLLocationManager::locationServicesEnabled_class() };
        ON.store(on, std::sync::atomic::Ordering::Relaxed);
    });
    ON.load(std::sync::atomic::Ordering::Relaxed)
}

fn work(mtm: MainThreadMarker, ears: Ears) -> Work {
    let listener = Listener::new(mtm, ears);
    // SAFETY: the listener is kept as long as the manager.
    let manager = unsafe {
        let manager = CLLocationManager::new();
        manager.setDelegate(Some(ProtocolObject::from_ref(&*listener)));
        manager
    };
    Work { manager, _listener: listener }
}

/// Shows the question of the system. The answer comes when somebody has touched a button.
pub fn ask(answer: impl Fn(bool) + 'static) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    if let Some(known) = allowed() {
        return answer(known);
    }
    let answer = move |known: Option<bool>| {
        if let Some(known) = known {
            answer(known);
        }
    };
    let work = work(mtm, Ears { give: Box::new(|_, _| {}), answer: Box::new(answer) });
    // SAFETY: the reason for the question is in Info.plist.
    unsafe { work.manager.requestWhenInUseAuthorization() };
    ASKING.set(Some(work));
}

/// Gives every position until `stop`. Has to be called on the main thread.
pub fn start(give: impl Fn(i64, Fix) + 'static) {
    let Some(mtm) = MainThreadMarker::new() else { return };
    let work = work(mtm, Ears { give: Box::new(give), answer: Box::new(|_| {}) });
    // SAFETY: Info.plist names the position among the background modes, which the second call needs.
    unsafe {
        work.manager.setDesiredAccuracy(kCLLocationAccuracyBest);
        work.manager.setAllowsBackgroundLocationUpdates(true);
        work.manager.setPausesLocationUpdatesAutomatically(false);
        work.manager.setShowsBackgroundLocationIndicator(true);
        work.manager.setActivityType(CLActivityType::Fitness);
        work.manager.startUpdatingLocation();
    }
    WORK.set(Some(work));
}

/// From any thread.
pub fn stop() {
    dispatch2::DispatchQueue::main().exec_async(|| {
        if let Some(work) = WORK.take() {
            // SAFETY: the listener is still there.
            unsafe { work.manager.stopUpdatingLocation() };
        }
    });
}
