// SPDX-License-Identifier: Apache-2.0
//! What Kotlin answers on Android, for computers and iPhones.

use crate::system;
use paceborne_desk::ble::{self, News, Work};
use paceborne_store::profile::Sensor;
use paceborne_tracker::{link::now_ms, Device, DeviceState, Host};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, PoisonError};

pub fn ask(what: &Value) -> Value {
    match what["do"].as_str() {
        // Whether Bluetooth is there shows in the search, where the system asks the user too.
        Some("phone") => json!({ "bluetooth": true, "bluetooth_on": true }),
        Some("scan") => {
            scan(what["on"].as_bool().unwrap_or(false));
            Value::Null
        }
        _ => Value::Null,
    }
}

fn scan(on: bool) {
    static SCAN: Mutex<Option<Work>> = Mutex::new(None);
    let work = on.then(|| {
        ble::scan(|found| {
            let event = match found {
                Ok(f) => {
                    json!({ "device": { "address": f.address, "name": f.name, "signal": f.signal, "services": f.services } })
                }
                Err(_) => json!({ "scan_failed": 0 }),
            };
            system::event(&event.to_string());
        })
    });
    *SCAN.lock().unwrap_or_else(PoisonError::into_inner) = work;
}

/// Brings the values of the user's sensors into a run for as long as the result lives.
pub fn sensors(host: &Arc<Host>, sensors: &[Sensor]) -> Work {
    let host = host.clone();
    let names: Vec<(String, String)> = sensors.iter().map(|s| (s.address.clone(), s.name.clone())).collect();
    ble::connect(sensors.iter().map(|s| s.address.clone()).collect(), move |address, news| {
        let state = match news {
            News::Value(characteristic, bytes) => return host.bytes(now_ms(), address, characteristic, &bytes),
            News::Searching => DeviceState::Searching,
            News::Connected => DeviceState::Connected,
            News::Lost => DeviceState::Lost,
        };
        let name = names.iter().find(|n| n.0 == address).map(|n| n.1.clone()).unwrap_or_default();
        host.device(Device { address: address.into(), name, state, battery: None });
    })
}
