// SPDX-License-Identifier: Apache-2.0
//! Bluetooth sensors on computers and iPhones. The bytes go on as they come; `paceborne-device`
//! knows what they mean.

use std::{
    future::Future,
    sync::{Arc, OnceLock},
    time::Duration,
};
use tokio::{runtime::Runtime, sync::mpsc::Receiver, task::JoinHandle};

/// A sensor nearby.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// What the system calls it. Apple's systems do not tell the real address.
    pub address: String,
    pub name: String,
    pub signal: i32,
    /// The short numbers of its services.
    pub services: Vec<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum News {
    Searching,
    Connected,
    /// The connection broke. The search goes on.
    Lost,
    /// A characteristic and its bytes.
    Value(u16, Vec<u8>),
}

/// Characteristics and their bytes. It ends with the connection.
pub type Values = Receiver<(u16, Vec<u8>)>;

/// The Bluetooth of a system, or a pretended one in tests.
pub trait Radio: Send + Sync + 'static {
    /// Looks for sensors until `search(false)` was called as often.
    fn search(&self, on: bool) -> impl Future<Output = Result<(), String>> + Send;
    fn around(&self) -> impl Future<Output = Vec<Found>> + Send;
    fn connect(&self, address: &str) -> impl Future<Output = Result<Values, String>> + Send;
    fn write(&self, address: &str, number: u16, bytes: &[u8]) -> impl Future<Output = Result<(), String>> + Send;
}

fn runtime() -> Option<&'static Runtime> {
    static RUNTIME: OnceLock<Option<Runtime>> = OnceLock::new();
    let make = || {
        tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name("sensors").enable_all().build().ok()
    };
    RUNTIME.get_or_init(make).as_ref()
}

/// Work that ends when this is dropped.
pub struct Work(Vec<JoinHandle<()>>);

impl Drop for Work {
    fn drop(&mut self) {
        self.0.iter().for_each(JoinHandle::abort);
    }
}

/// Tells about every sensor nearby, again when something about it changes. `Err` when the system cannot search.
pub fn scan(tell: impl Fn(Result<Found, String>) + Send + Sync + 'static) -> Work {
    Work(runtime().map(|r| r.spawn(async move { find(system::get().await, tell).await })).into_iter().collect())
}

/// Writes to a sensor that is connected. A sensor that has just gone is told again when it is back.
pub fn write(address: String, number: u16, bytes: Vec<u8>) {
    if let Some(runtime) = runtime() {
        runtime.spawn(async move {
            if let Ok(radio) = system::get().await {
                let _ = radio.write(&address, number, &bytes).await;
            }
        });
    }
}

/// Stays connected to the sensors of a run. The address comes with all news.
pub fn connect(addresses: Vec<String>, tell: impl Fn(&str, News) + Send + Sync + 'static) -> Work {
    let tell = Arc::new(tell);
    let start = |address: String| {
        let tell = tell.clone();
        runtime().map(|r| {
            r.spawn(async move {
                loop {
                    if let Ok(radio) = system::get().await {
                        follow(&*radio, &address, &*tell, Duration::from_secs(2)).await;
                    }
                    tokio::time::sleep(Duration::from_secs(5)).await;
                }
            })
        })
    };
    Work(addresses.into_iter().filter_map(start).collect())
}

async fn find<R: Radio>(radio: Result<Arc<R>, String>, tell: impl Fn(Result<Found, String>)) {
    let radio = match radio {
        Ok(radio) => radio,
        Err(e) => return tell(Err(e)),
    };
    if let Err(e) = radio.search(true).await {
        return tell(Err(e));
    }
    let _end = Searching::of(&radio);
    let mut told: Vec<Found> = Vec::new();
    loop {
        for found in radio.around().await {
            let new = told.iter().position(|t| t.address == found.address);
            match new {
                Some(i) if told[i].name == found.name && told[i].services == found.services => continue,
                Some(i) => told[i] = found.clone(),
                None => told.push(found.clone()),
            }
            tell(Ok(found));
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

/// Ends the search even when the work is stopped in the middle.
struct Searching<R: Radio>(Arc<R>);

impl<R: Radio> Searching<R> {
    fn of(radio: &Arc<R>) -> Self {
        Searching(radio.clone())
    }
}

impl<R: Radio> Drop for Searching<R> {
    fn drop(&mut self) {
        let radio = self.0.clone();
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move { radio.search(false).await });
        }
    }
}

/// Connects, passes everything on, and connects again when the sensor was away. It never ends by itself.
async fn follow<R: Radio>(radio: &R, address: &str, tell: &(impl Fn(&str, News) + ?Sized), pause: Duration) {
    tell(address, News::Searching);
    loop {
        if let Ok(mut values) = radio.connect(address).await {
            tell(address, News::Connected);
            while let Some((number, bytes)) = values.recv().await {
                tell(address, News::Value(number, bytes));
            }
            tell(address, News::Lost);
        }
        tokio::time::sleep(pause).await;
    }
}

#[cfg(target_os = "android")]
mod system {
    use super::{Found, Radio, Values};
    use std::sync::Arc;

    /// The recording service does this on Android.
    pub struct None;

    impl Radio for None {
        async fn search(&self, _: bool) -> Result<(), String> {
            Ok(())
        }
        async fn around(&self) -> Vec<Found> {
            Vec::new()
        }
        async fn connect(&self, _: &str) -> Result<Values, String> {
            Err(String::new())
        }
        async fn write(&self, _: &str, _: u16, _: &[u8]) -> Result<(), String> {
            Err(String::new())
        }
    }

    pub async fn get() -> Result<Arc<None>, String> {
        Err(String::new())
    }
}

#[cfg(not(target_os = "android"))]
mod system {
    use super::{Found, Radio, Values};
    use btleplug::{
        api::{Central as _, CentralState, CharPropFlags, Manager as _, Peripheral as _, ScanFilter, WriteType},
        platform::{Adapter, Manager, Peripheral},
    };
    use futures_util::StreamExt as _;
    use std::{collections::BTreeSet, sync::Arc, time::Duration};
    use tokio::sync::{mpsc::Sender, Mutex, OnceCell};
    use uuid::Uuid;

    const TAIL: u128 = 0x0000_0000_0000_1000_8000_0080_5f9b_34fb;

    pub fn long(short: u16) -> Uuid {
        Uuid::from_u128(u128::from(short) << 96 | TAIL)
    }

    pub fn short(long: &Uuid) -> Option<u16> {
        let value = long.as_u128();
        let number = (value >> 96) as u16;
        let ours = value == u128::from(number) << 96 | paceborne_device::wrist::TAIL;
        (ours || self::long(number) == *long).then_some(number)
    }

    pub struct Real {
        adapter: Adapter,
        searches: Mutex<usize>,
        /// The connected ones. The next page or recording waits until the one before has let go.
        held: Arc<std::sync::Mutex<BTreeSet<String>>>,
    }

    type Held = Arc<std::sync::Mutex<BTreeSet<String>>>;

    fn lock(held: &Held) -> std::sync::MutexGuard<'_, BTreeSet<String>> {
        held.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub async fn get() -> Result<Arc<Real>, String> {
        static RADIO: OnceCell<Arc<Real>> = OnceCell::const_new();
        let make = || async {
            let manager = Manager::new().await.map_err(|e| e.to_string())?;
            let adapters = manager.adapters().await.map_err(|e| e.to_string())?;
            let adapter = adapters.into_iter().next().ok_or("no Bluetooth")?;
            Ok::<_, String>(Arc::new(Real { adapter, searches: Mutex::new(0), held: Held::default() }))
        };
        RADIO.get_or_try_init(make).await.cloned()
    }

    impl Real {
        async fn peripheral(&self, address: &str) -> Option<Peripheral> {
            self.adapter.peripherals().await.ok()?.into_iter().find(|p| p.id().to_string() == address)
        }

        /// The sensor, when it shows up within a while.
        async fn wait_for(&self, address: &str) -> Result<Peripheral, String> {
            self.search(true).await?;
            let mut found = None;
            for _ in 0..40 {
                found = self.peripheral(address).await;
                if found.is_some() {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(500)).await;
            }
            self.search(false).await?;
            found.ok_or_else(|| "not nearby".into())
        }
    }

    impl Radio for Real {
        async fn search(&self, on: bool) -> Result<(), String> {
            let mut searches = self.searches.lock().await;
            if on {
                if *searches == 0 {
                    // The system may still ask the user, or start its Bluetooth.
                    for _ in 0..20 {
                        if !matches!(self.adapter.adapter_state().await, Ok(CentralState::Unknown)) {
                            break;
                        }
                        tokio::time::sleep(Duration::from_millis(250)).await;
                    }
                    if matches!(self.adapter.adapter_state().await, Ok(CentralState::PoweredOff)) {
                        return Err("Bluetooth is switched off".into());
                    }
                    let services = {
                        let all = paceborne_device::SERVICES.iter().chain(&paceborne_device::METERS);
                        all.map(|s| long(s.0)).collect()
                    };
                    self.adapter.start_scan(ScanFilter { services }).await.map_err(|e| e.to_string())?;
                }
                *searches += 1;
            } else {
                *searches = searches.saturating_sub(1);
                if *searches == 0 {
                    let _ = self.adapter.stop_scan().await;
                }
            }
            Ok(())
        }

        async fn around(&self) -> Vec<Found> {
            let mut all = Vec::new();
            for p in self.adapter.peripherals().await.unwrap_or_default() {
                let Ok(Some(about)) = p.properties().await else { continue };
                let services: Vec<u16> = about.services.iter().filter_map(short).collect();
                // Some systems also list what they knew before the search.
                if !services.iter().any(|s| paceborne_device::service_name(*s).is_some()) || about.rssi.is_none() {
                    continue;
                }
                all.push(Found {
                    address: p.id().to_string(),
                    name: about.local_name.or(about.advertisement_name).unwrap_or_default(),
                    signal: about.rssi.map_or(0, i32::from),
                    services,
                });
            }
            all
        }

        async fn connect(&self, address: &str) -> Result<Values, String> {
            let sensor = self.wait_for(address).await?;
            for _ in 0..50 {
                if !lock(&self.held).contains(address) {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
            sensor.connect_with_timeout(Duration::from_secs(15)).await.map_err(|e| e.to_string())?;
            let (sender, values) = tokio::sync::mpsc::channel(64);
            match listen(&sensor, &sender, &self.held, address).await {
                Ok(()) => Ok(values),
                Err(e) => {
                    let _ = sensor.disconnect().await;
                    Err(e)
                }
            }
        }

        async fn write(&self, address: &str, number: u16, bytes: &[u8]) -> Result<(), String> {
            let sensor = self.peripheral(address).await.ok_or("not nearby")?;
            let all = sensor.characteristics();
            let c = all.iter().find(|c| short(&c.uuid) == Some(number)).ok_or("it takes nothing")?;
            sensor.write(c, bytes, WriteType::WithResponse).await.map_err(|e| e.to_string())
        }
    }

    async fn listen(
        sensor: &Peripheral,
        to: &Sender<(u16, Vec<u8>)>,
        held: &Held,
        address: &str,
    ) -> Result<(), String> {
        sensor.discover_services_with_timeout(Duration::from_secs(15)).await.map_err(|e| e.to_string())?;
        let mut stream = sensor.notifications().await.map_err(|e| e.to_string())?;
        let mut heard = 0;
        for c in sensor.characteristics() {
            let Some(number) = short(&c.uuid).filter(|n| paceborne_device::is_known(*n)) else { continue };
            if c.properties.contains(CharPropFlags::READ) {
                if let Ok(bytes) = sensor.read(&c).await {
                    let _ = to.send((number, bytes)).await;
                }
            }
            if c.properties.intersects(CharPropFlags::NOTIFY | CharPropFlags::INDICATE) {
                // A sensor that wants to be paired says no here until the user has agreed.
                heard += usize::from(sensor.subscribe(&c).await.is_ok());
            }
        }
        if heard == 0 {
            return Err("it sends nothing".into());
        }
        for c in sensor.characteristics() {
            let opening = paceborne_device::OPENINGS.iter().find(|o| short(&c.uuid) == Some(o.0));
            if let Some((_, bytes)) = opening {
                // A sensor that refuses still sends its other values.
                let _ = sensor.write(&c, bytes, WriteType::WithResponse).await;
            }
        }
        let (sensor, to, held, address) = (sensor.clone(), to.clone(), held.clone(), address.to_string());
        lock(&held).insert(address.clone());
        tokio::spawn(async move {
            // Not every system ends the stream when the sensor is gone.
            let mut check = tokio::time::interval(Duration::from_secs(3));
            loop {
                tokio::select! {
                    value = stream.next() => {
                        let Some(value) = value else { break };
                        let Some(number) = short(&value.uuid) else { continue };
                        if to.send((number, value.value)).await.is_err() {
                            break;
                        }
                    }
                    _ = to.closed() => break,
                    _ = check.tick() => {
                        if !sensor.is_connected().await.unwrap_or(false) {
                            break;
                        }
                    }
                }
            }
            let _ = sensor.disconnect().await;
            lock(&held).remove(&address);
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        atomic::{AtomicI32, AtomicUsize, Ordering::SeqCst},
        Mutex,
    };

    /// A heart-rate strap that is out of reach at first and loses the connection after three values.
    #[derive(Default)]
    struct Strap {
        tries: AtomicUsize,
        searches: AtomicI32,
        looks: AtomicUsize,
    }

    impl Radio for Strap {
        async fn search(&self, on: bool) -> Result<(), String> {
            self.searches.fetch_add(if on { 1 } else { -1 }, SeqCst);
            Ok(())
        }

        async fn around(&self) -> Vec<Found> {
            let strap = Found { address: "strap".into(), name: "Strap".into(), signal: -60, services: vec![0x180D] };
            match self.looks.fetch_add(1, SeqCst) {
                0 => Vec::new(),
                1 => vec![Found { name: String::new(), ..strap }],
                n => vec![Found { signal: -60 - n as i32, ..strap }],
            }
        }

        async fn connect(&self, address: &str) -> Result<Values, String> {
            assert_eq!(address, "strap");
            if self.tries.fetch_add(1, SeqCst) % 2 == 0 {
                return Err("not nearby".into());
            }
            let (sender, values) = tokio::sync::mpsc::channel(8);
            for bpm in [120, 121, 122] {
                sender.send((0x2A37, vec![0x16, bpm])).await.unwrap();
            }
            Ok(values)
        }

        async fn write(&self, _: &str, _: u16, _: &[u8]) -> Result<(), String> {
            Ok(())
        }
    }

    fn test<T>(work: impl Future<Output = T>) -> T {
        tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap().block_on(work)
    }

    #[test]
    fn a_lost_sensor_is_connected_again() {
        let heard = Mutex::new(Vec::new());
        let strap = Strap::default();
        let tell = |_: &str, news| heard.lock().unwrap().push(news);
        let work = follow(&strap, "strap", &tell, Duration::from_secs(2));
        test(async { tokio::time::timeout(Duration::from_secs(7), work).await }).unwrap_err();
        let value = |bpm| News::Value(0x2A37, vec![0x16, bpm]);
        let round = [News::Connected, value(120), value(121), value(122), News::Lost];
        let heard = heard.into_inner().unwrap();
        assert_eq!(heard[0], News::Searching);
        assert_eq!(heard[1..6], round);
        assert_eq!(heard[6..11], round);
    }

    #[test]
    fn a_search_tells_each_sensor_once_and_ends_when_it_is_dropped() {
        let heard = Mutex::new(Vec::new());
        let strap = Arc::new(Strap::default());
        test(async {
            let tell = |found: Result<Found, String>| heard.lock().unwrap().push(found.unwrap().name);
            tokio::time::timeout(Duration::from_secs(9), find(Ok(strap.clone()), tell)).await.unwrap_err();
            tokio::time::sleep(Duration::from_secs(1)).await;
        });
        assert_eq!(heard.into_inner().unwrap(), ["", "Strap"]);
        assert_eq!(strap.searches.load(SeqCst), 0);
    }

    #[cfg(not(target_os = "android"))]
    #[test]
    fn short_numbers_of_the_standard() {
        assert_eq!(system::long(0x180D).to_string(), "0000180d-0000-1000-8000-00805f9b34fb");
        assert_eq!(system::short(&system::long(0x2A37)), Some(0x2A37));
        assert_eq!(system::short(&uuid::Uuid::from_u128(7)), None);
    }
}
