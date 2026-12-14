# Roomcrow Screen (Android kiosk)

Native shell for the Roomcrow door display. It finds your Roomcrow server on the LAN (mDNS `_roomcrow._tcp`) or takes a manual address, then shows `https://<host>:8787/display` fullscreen in a WebView and exposes the `RoomcrowNative` bridge (brightness, volume).

- The server's self-signed certificate is trusted only by SPKI pin (trust-on-first-use: you confirm the fingerprint once).
- Offline page with a 5 s retry; reloads when the network returns.
- No Device Owner needed. If the app is Device Owner it also pins itself with lock task. `reboot` commands are ignored.

## Install

Sideload `out/roomcrow-screen.apk` (`adb install -r out/roomcrow-screen.apk`, or copy to the tablet and open it; allow "install unknown apps"). Min Android 7.0 (API 24).

## Kiosk setup

1. Open **Roomcrow Screen**, tap your server (or type an address like `192.168.1.10`, `host:8787`, or a full URL).
2. Set it as the default Home app (Settings > Apps > Default apps > Home app). Android 10+ blocks background activity starts, so the boot receiver alone is not reliable; being the Home app makes the display come back after reboot.

## Settings / exit

Tap 7 times quickly in the top-left corner of the screen to open Settings: change server, change PIN, **Exit kiosk**. The PIN guards all of Settings and is chosen on first use.

## Build

Needs the Android SDK (build-tools 34.0.0, platform android-34) and a JDK 21; no Gradle.

```
powershell -File build.ps1
```

Output: `out/roomcrow-screen.apk`. Signing uses `ROOMCROW_KEYSTORE` / `ROOMCROW_KS_PASS` (optional `ROOMCROW_KS_ALIAS`) if set, otherwise a local `roomcrow-release.jks` is created (password in `.keystore-pass`, both git-ignored). Keep that keystore: updates must be signed with the same key. Icons are generated once by `tools/make_icons.py` (Pillow).
