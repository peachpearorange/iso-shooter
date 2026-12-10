# Android build

Controls on a phone: left half of the screen is a floating move stick; right
half is a floating aim stick that fires while your thumb is at its edge.
Buttons: `<` `>` rotate the camera, WPN opens the weapon wheel (touch a weapon,
lift to pick), HIT swings the wrench, DASH dashes.

One-time setup:

1. Install the Android SDK and NDK (Android Studio's SDK Manager, or the
   command-line `sdkmanager`): platform 34, build-tools, and an NDK (r27 works).
2. Point at them:
   `export ANDROID_HOME=~/Android/Sdk` and `export ANDROID_NDK_ROOT=$ANDROID_HOME/ndk/<version>`
3. `rustup target add aarch64-linux-android`
4. `cargo install cargo-apk`

Build and install on a phone connected with USB debugging:

    cargo apk run --lib --release

or just build the APK (`target/release/apk/iso-shooter.apk`):

    cargo apk build --lib --release

Release builds need a signing key. To use the Android debug key:
`export CARGO_APK_RELEASE_KEYSTORE=~/.android/debug.keystore CARGO_APK_RELEASE_KEYSTORE_PASSWORD=android`.

GitHub Actions (`.github/workflows/android.yml`) builds the APK on every push
and attaches it to the run as `iso-shooter-apk`. It signs with a keystore kept
in two repository secrets (Settings → Secrets and variables → Actions):
make one once with

    keytool -genkeypair -keystore release.keystore -alias androiddebugkey -keyalg RSA -validity 10000 -dname "CN=iso-shooter"

then set `ANDROID_KEYSTORE_PASSWORD` to the password you chose and
`ANDROID_KEYSTORE_BASE64` to the output of `base64 -w0 release.keystore`.
Keep the keystore file outside the repo.

Packaging settings (app id, SDK levels, landscape orientation) are under
`[package.metadata.android]` in `Cargo.toml`.
