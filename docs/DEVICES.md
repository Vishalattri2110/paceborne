# Devices

This page says which devices can bring data into Paceborne, by which route, and how well that has been checked.

Paceborne is not affiliated with, or endorsed by, the makers named here. The names only say what can be connected or imported.

## What the states mean

Each cell has exactly one of these states:

- **tested with the real device**: somebody used the device with a released version. Only this counts as tested.
- **tested with a simulator**: a program that behaves like the device was used
- **should work by the standard**: the code follows the open standard, but it was not tried with this device or a simulator of it
- **planned**: not built yet

A dash means that the route does not exist for this device, or that we know of none.

Nothing has been tested yet, so every state is `planned`.

## Routes

| Route | What it brings | Where it works |
|---|---|---|
| Bluetooth | Live values from an open Bluetooth service, during a workout or a measurement | Android, iPhone, macOS, Windows, Linux |
| Health Connect | All-day values that other apps put into the health store of the phone | Android |
| Apple Health | All-day values that other apps put into the health store of the phone | iPhone |
| File | Activities and account exports: FIT, TCX, GPX and the archives of some makers | all |
| Watch app | Our own small app: live heart rate, start, stop and chase alerts | Wear OS, Apple Watch |

There is also an optional online connection, for a maker who offers one. It is described below.

## Trackers, watches and rings

| Device family | Bluetooth | Health Connect | Apple Health | File | Watch app | Note |
|---|---|---|---|---|---|---|
| Wrist tracker with heart-rate broadcast, started on the tracker | planned | planned | planned | planned | - | Reference device, see below |
| Wrist tracker with heart-rate broadcast, started in the maker's app or during a workout | planned | planned | planned | planned | - | |
| Wrist tracker without broadcast, whose app shares with Health Connect | - | planned | planned | planned | - | It does not send live heart rate |
| Trackers for children | - | - | - | - | - | No open route known |
| Wear OS watch with heart-rate broadcast | planned | planned | - | planned | planned | Live heart rate is started on the watch |
| Wear OS watch without broadcast | - | planned | - | planned | planned | |
| Samsung Galaxy Watch with Wear OS | - | planned | - | planned | planned | All-day values come through the maker's app |
| Other Wear OS 3 watches | - | planned | - | planned | planned | |
| Apple Watch | - | - | planned | planned | planned | Our watch app cannot be installed without own signing |
| Garmin watches | planned | planned | planned | planned | - | Live only on models that can broadcast heart rate over Bluetooth |
| Polar watches | planned | planned | planned | planned | - | Live only on models with a heart-rate sensor mode |
| COROS watches | planned | planned | planned | planned | - | Live only when the model offers heart-rate broadcast |
| Suunto watches | - | planned | planned | planned | - | |
| Amazfit watches and bands | planned | planned | planned | planned | - | Live only when the model offers heart-rate sharing |
| Xiaomi and Redmi watches and bands | planned | planned | planned | planned | - | Live only when the model offers heart-rate broadcast |
| Huawei and Honor watches and bands | planned | - | planned | planned | - | Live only when the model offers heart-rate broadcast |
| Withings watches and sleep mats | - | planned | planned | planned | - | |
| WHOOP bands | planned | planned | planned | planned | - | Live only with heart-rate broadcast switched on |
| Oura and other rings | - | planned | planned | planned | - | |

What a maker's app passes on to Health Connect or Apple Health is decided by that app. It can be less than the app shows itself.

## Sensors for training

| Device family | Bluetooth | Health Connect | Apple Health | File | Watch app | Open service |
|---|---|---|---|---|---|---|
| Heart-rate chest straps and armbands | planned | - | - | - | - | Heart Rate, 0x180D |
| Running speed and cadence sensors | planned | - | - | - | - | Running Speed and Cadence, 0x1814 |
| Cycling speed and cadence sensors | planned | - | - | - | - | Cycling Speed and Cadence, 0x1816 |
| Cycling power meters | planned | - | - | - | - | Cycling Power, 0x1818 |
| Smart trainers | planned | - | - | - | - | Fitness Machine, 0x1826 |
| Treadmills, rowers, bikes and cross trainers | planned | - | - | planned | - | Fitness Machine, 0x1826 |
| Bike computers | - | - | - | planned | - | Activities as FIT, courses as FIT, TCX or GPX |
| Earphones with a heart-rate sensor | planned | - | planned | - | - | Heart Rate, 0x180D, if the model offers it |

Sensors that only use ANT+ do not work. Phones and computers rarely have the needed radio.

## Health devices

| Device family | Bluetooth | Health Connect | Apple Health | File | Watch app | Open service |
|---|---|---|---|---|---|---|
| Weight scales | planned | planned | planned | planned | - | Weight Scale, 0x181D |
| Body composition scales | planned | planned | planned | planned | - | Body Composition, 0x181B |
| Scales that only talk to the maker's app | - | planned | planned | planned | - | No open service, values come through the maker's app |
| Blood-pressure cuffs | planned | planned | planned | - | - | Blood Pressure, 0x1810 |
| Blood-glucose meters | planned | planned | planned | - | - | Glucose, 0x1808 |
| Continuous glucose sensors | - | planned | planned | - | - | Values come through the maker's app |
| Pulse oximeters | planned | planned | planned | - | - | Pulse Oximeter, 0x1822 |
| Thermometers | planned | planned | planned | - | - | Health Thermometer, 0x1809 |

Many cheap scales, cuffs and oximeters use their own closed way of talking. They work only when their app writes to Health Connect or Apple Health.
The battery level is read from every sensor that has the Battery service, 0x180F.

## Phones and computers as sensors

| Source | State | Note |
|---|---|---|
| Position | planned | |
| Step counter | planned | |
| Barometer | planned | Many phones have none |
| Movement for sleep estimate and repeat counting | planned | Labelled as an estimate |
| Camera for pulse and breathing rate | planned | Labelled as an estimate |
| Microphone for snoring | planned | Off by default, sound is not stored |

## A wrist tracker, step by step

The app of the maker must stay installed. Only that app can set up the tracker, update it and fetch its data.
The Bluetooth link between a tracker and its app is mostly closed and encrypted, and Paceborne does not use it.

### Live heart rate

1. On the tracker start the heart-rate broadcast. It is often in the quick settings, which open with a swipe down from the clock, or in the controls during an exercise. Some trackers also accept a connection in the first minutes of an exercise.
2. In Paceborne open the sensor list and choose the tracker.
3. If the tracker asks whether to share, allow it and start.

Good to know:

- Many trackers connect to only one app or machine at a time.
- Sharing uses more battery.
- When the signal is lost the recording goes on without heart rate and Paceborne tries to connect again. The tracker may ask for the tap once more.

### All-day values

The app of the maker shares these with Health Connect when you allow it. Which of them come through is decided by that app; the table shows what is usual. In the app of the maker, look in the settings or the profile for Health Connect, connections or partner apps, allow all, and also allow the access in the background.

| Value | Through Health Connect | Note |
|---|---|---|
| Steps, distance, speed, step cadence | planned | |
| Floors, height gained | planned | Not every tracker counts floors itself |
| Exercises with route | planned | The route needs its own permission, and only opens while Paceborne is on the screen |
| Total energy used | planned | |
| VO2 max | planned | |
| Heart rate, resting heart rate, heart-rate variability | planned | |
| Breathing rate | planned | |
| Skin and body temperature | planned | |
| Sleep and sleep stages | planned | |
| Weight, body fat, food, water, glucose, periods | planned | Only what was entered in or imported to that app |
| Blood oxygen | - | Usually not shared by the app. Shown as missing, or read over an online connection |
| Zone minutes | - | Usually not shared by the app. Paceborne works out its own intensity minutes from heart rate |
| Heart traces and rhythm notices | - | Usually not shared by the app. Can be read over an online connection |
| Stress values | - | Usually not shared by the app |
| Readings of skin sweat | - | They usually stay on the tracker |

New values can take a while: first the tracker has to sync with the app of the maker, then that app passes them on, often every 15 minutes. Open that app and let it sync to do it at once.

### Optional online connection

| Value | State | Note |
|---|---|---|
| All of the above, and blood oxygen, zone minutes, heart traces and rhythm notices | planned | Optional and off by default. Also works on computers |

Some makers let you read your own data from their servers with OAuth 2.0. You enter the address of the service, the scopes, and a client that you have registered there yourself. Paceborne brings none of these with it. What is offered, what it costs and how long a sign-in lasts is decided by the service: with a client in test mode it can be as short as a week.
