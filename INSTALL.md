# Install

All packages are on the [releases page](https://github.com/ericcurtin/paceborne/releases). Each one comes with `SHA256SUMS`, so that you can check the download.

## Android 9 or newer

1. On the phone open the newest release and touch the file that ends in `android-aarch64.apk`.
2. Open the downloaded file. Android asks once whether your browser may install apps. Allow it, go back, and touch **Install**.
3. Play Protect may say that it does not know the app. Touch **More details** and **Install anyway**.

The package is signed with the project's own key. It does not come from the Play Store, so updates do not arrive by themselves: install the newer file over the old one. Your data stays.

### Before the first long run

Some phones, above all from Xiaomi, Redmi, POCO, Huawei, Honor, Oppo, Vivo and Samsung, stop apps when the screen is off. In Paceborne open **Settings**, then **Keep recording**. It names the settings of your phone and opens them.

### A tracker, watch or scale

In Paceborne open **Settings**, then **Trackers and Health Connect**. The page shows the steps and opens the app of the maker. The app of the maker stays installed, because only it can fetch the data from the tracker. [docs/DEVICES.md](docs/DEVICES.md) says what each device can send.

## Other systems

Packages for iPhone, macOS, Windows and Linux are being prepared.

## Build it yourself

You need Rust, a JDK 17 or newer, and the Android SDK with its NDK.

```
export ANDROID_HOME=/path/to/android-sdk
cargo xtask package android
```

The package is written to `dist/`. Without the project's key it gets a throwaway key, so it cannot replace an installed release.
On Linux, `cargo run -p paceborne-app -- --sample` starts the app with made-up data.
