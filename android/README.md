# Roomcrow Screen (Android kiosk)

Native shell for the Roomcrow door display. It finds your Roomcrow server on the LAN (mDNS `_roomcrow._tcp`) or takes a manual address, then shows `https://<host>:8787/display` fullscreen in a WebView and exposes the `RoomcrowNative` bridge (brightness, volume, `info()` -> JSON with os/model/app/ip).

- The server's self-signed certificate is trusted only by SPKI pin (trust-on-first-use: you confirm the fingerprint once).
- Modern offline page (logo, address, 5 s retry countdown); reloads when the network returns.
- No Device Owner needed. If the app is Device Owner it also pins itself with lock task. `reboot` commands are ignored.

## Install

Sideload `out/roomcrow-screen.apk` (`adb install -r out/roomcrow-screen.apk`, or copy to the tablet and open it; allow "install unknown apps"). Min Android 7.0 (API 24).

Setup/Settings use a small dark palette in `Ui.java`; Settings shows app/Android/device/IP info. Screen stays awake in every activity.

## Kiosk setup

1. Open **Roomcrow Screen**, tap your server (or type an address like `192.168.1.10`, `host:8787`, or a full URL).
2. Set it as the default Home app (Settings > Apps > Default apps > Home app). Android 10+ blocks background activity starts, so the boot receiver alone is not reliable; being the Home app makes the display come back after reboot.

## Settings / exit

Tap 7 times quickly in the top-left corner of the screen to open Settings: change server, **Exit kiosk**. The kiosk PIN guards all of Settings. It is set in the panel (Settings > Security > Kiosk PIN, default `1234`), sent to the app as a salted hash and checked offline.

Remote commands from the panel: screenshot, restart app, exit kiosk, volume, mute, brightness; reboot only as Device Owner.

## Build

Needs the Android SDK (build-tools 34.0.0, platform android-34) and a JDK 21; no Gradle.

```
powershell -File build.ps1
```

Output: `out/roomcrow-screen.apk`. Signing uses `ROOMCROW_KEYSTORE` / `ROOMCROW_KS_PASS` (optional `ROOMCROW_KS_ALIAS`) if set, otherwise a local `roomcrow-release.jks` is created (password in `.keystore-pass`, both git-ignored). Keep that keystore: updates must be signed with the same key. Launcher icons (adaptive + legacy) come from the brand mark `assets/roomcrow.svg`; see `tools/make_icons.py`.

## Kiosk lock / Kiosk kilidi

EN: After the first pairing the app locks itself with lock task (`startLockTask`). Without Device Owner, Android shows an "App is pinned" prompt once and the user can leave with back+recents. With Device Owner the lock is full: no system bars, no keyguard, this app is the persistent Home. Make it owner on a freshly reset device with no accounts: `adb shell dpm set-device-owner tech.badnite.roomcrow/.AdminReceiver` (Android Enterprise QR provisioning also works). Only way out: 7 taps top-left, kiosk PIN, Settings > Exit kiosk (or *Exit kiosk* in the panel). Settings has a Kiosk lock card (toggle, status, **Remove device-owner lock**). To release by hand: `adb shell dpm remove-active-admin tech.badnite.roomcrow/.AdminReceiver`.

TR: Ilk eslestirmeden sonra uygulama kendini kilitler. Device Owner yoksa Android bir kez "uygulama sabitlendi" uyarisi verir, geri+son uygulamalar ile cikilabilir. Device Owner ile kilit tamdir (sistem cubuklari, kilit ekrani yok, ana ekran bu uygulama). Hesapsiz, yeni sifirlanmis cihazda: `adb shell dpm set-device-owner tech.badnite.roomcrow/.AdminReceiver`. Cikis: sol ustte 7 dokunus, kiosk PIN (panelden ayarlanir, varsayilan 1234), Ayarlar > Exit kiosk (ya da panelde Kiosktan cik). Ayarlar'da "Remove device-owner lock" ile kilit kaldirilir; elle: `adb shell dpm remove-active-admin tech.badnite.roomcrow/.AdminReceiver`.
