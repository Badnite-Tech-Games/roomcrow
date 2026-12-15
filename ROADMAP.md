# Roadmap and design decisions

## Changes to the original plan

### Things that do not work as written

1. **Phone camera scanning inside the panel.** `getUserMedia` needs a trusted secure context. With
   the default self-signed certificate a phone browser shows a warning first, so the panel cannot
   rely on its own camera page.
   **Decision:** the door QR encodes `https://<server>/pair?code=123456`. The phone's own camera
   app opens it, the admin logs in, the sheet opens with the code filled in. No camera API needed.

2. **PWA offline cache.** Service Workers refuse certificates the browser does not trust.
   **Decision:** the door screen keeps its last state in `localStorage` and keeps rendering it
   offline. Media caching (Phase 3) moves into the native shells (Android
   `WebViewClient.shouldInterceptRequest`, Chromium disk cache on the Linux kiosk).

3. **Live view via canvas capture.** A web page cannot screenshot itself cheaply, and periodic
   capture of every screen costs CPU and bandwidth.
   **Decision (built):** the panel renders the *same component* the door renders, from the same
   server state, at miniature size (CSS container units). Zero bandwidth, pixel-identical.
   A real on-demand screenshot (Android `PixelCopy`) is added in Phase 2 for troubleshooting.

4. **mDNS from a browser.** Browsers cannot browse mDNS. Discovery is done by the native shells
   (Android `NsdManager`, Linux `avahi-browse`) before they open `/display`. Many corporate Wi-Fi
   networks block multicast, so a manual server address stays as fallback.

5. **Silent APK update, reboot, brightness.** Android allows silent `PackageInstaller` installs and
   `DevicePolicyManager.reboot()` only for a **Device Owner** app. Device Owner needs a factory-reset
   tablet and `adb shell dpm set-device-owner …` (or QR provisioning). Without it, updates show a
   system prompt and reboot is impossible. The install guide must say this up front.

6. **`ical` crate for EWS.** `ical` only parses iCalendar. EWS is SOAP/XML and needs its own client.
   Microsoft retired EWS in Exchange *Online*; it remains on Exchange Server (SE) on-premise,
   which matches this project. For Microsoft 365, Graph would be needed, which contradicts
   "no cloud", so it stays out of scope.

### Additions

- **Encryption everywhere (built).** HTTPS and WSS by default. The server keeps one ECDSA P-256
  key in its data folder and issues itself a certificate for its current addresses at each start,
  so the key, and the SPKI pin derived from it, never change. The pin is published in the mDNS
  record; the Linux kiosk passes it to Chromium (`--ignore-certificate-errors-spki-list`) and the
  Android shell pins it. A company CA certificate can replace it (`--tls-cert`, `--tls-key`).
- **Attack surface (built).** Source-IP allowlist (private ranges by default), per-IP rate limits
  on login, setup and device registration, strict security headers and CSP, request timeout and
  body limit, a WebSocket frame limit, Secure cookies.
- **Audit log and health (built).** Every admin action, door action, device connect/disconnect,
  error report and security event is written to an audit table (90-day retention) and shown in
  the panel. Screens report version, uptime, memory, battery, resolution and script errors every
  20 seconds; the server measures round-trip time. The status board flags offline, slow,
  low-battery, flapping and outdated screens.
- **Old hardware.** The door screen targets Android 7 WebView / Chrome 80: Preact instead of
  React at runtime, a separate door bundle (~20 KB gzip), viewport-unit fallbacks for container
  units, no backdrop blur, a 5-second clock tick.
- **Admin authentication** was missing. Built: Argon2 password, HttpOnly SameSite=Strict session
  cookie, slow-down on wrong passwords, Origin check on the admin WebSocket.
- **First-run takeover protection.** Anyone on the LAN could otherwise claim a fresh server.
  Built: a one-time setup code printed to the server console is required to set the password.
- **Signed updates.** Downloading a binary from GitHub and running it is a supply-chain risk.
  Phase 4: releases are signed with minisign (ed25519); the server verifies before replacing itself.
- **Device tokens are hashed** (SHA-256) in the DB and sent in the first WebSocket frame, not the URL.
- **Announcements are state, not commands**, so they survive reboots and show in previews.
- **One UI codebase.** Admin and door screen share one React app (`/` and `/display`).
- **Top bar: logo, company, weather, clock** (built). The logo is stored in the DB (PNG/JPEG/WebP/SVG,
  max 512 KB) and served with a strict CSP so an uploaded SVG cannot run script. An optional
  "white logo" mode keeps any logo legible on green/amber/red. Weather comes from Open-Meteo
  (free, no key). Only the **server** calls it, every 15 minutes; screens stay LAN-only. Without
  internet the widget hides itself, and a reading older than 2 hours is never shown.

### Choices

- **React** (not Vue) for the UI. One framework, one build.
- **No component kit.** Konsta UI (MIT) was considered; it targets iOS mobile and fights a desktop
  panel. The look is hand-built from Apple HIG tokens: grouped inset lists, sidebar with
  vibrancy, sheets that drop from the toolbar, pill buttons, OTP-style code fields.
- **Fonts and icons:** SF Pro / SF Symbols licences forbid redistribution. System font stack plus
  Lucide icons (ISC).

## Phases

### Phase 1 — core (done)
Rust server, SQLite, mDNS advert, setup/login, rooms, internal calendar, OTP + QR pairing,
WebSocket hub, live previews, commands, announcements, door quick-book and end-early,
HTTPS/WSS with pinning, IP allowlist and rate limits, audit log, health dashboard,
Windows service and systemd installer.

### Phase 2 — clients
- Android shell (Kotlin): WebView, Lock Task / Device Owner, NsdManager discovery,
  PIN-guarded exit (7 taps top-left in 5 s, or 3-finger hold 4 s), `RoomcrowNative` bridge for
  brightness/volume/reboot, `PixelCopy` screenshot.
- Linux kiosk: `install-kiosk.sh` for Debian/Ubuntu/Raspberry Pi OS: cage + Chromium, avahi
  discovery, sudoers rule for reboot only, optional overlayroot.
- Device PIN stored hashed on the server, set from the panel.

### Phase 3 — media and calendars
Media library (MP4/WebM, MP3/OGG, JPG/PNG/WebP, GIF, Lottie) with SHA-256 verified prefetch;
zone template editor; CalDAV/ICS import; EWS (on-prem); CSV/Excel import with buffer time;
check-in with auto-release; "catering / tech support" call buttons; lobby wayfinding screen.

### Phase 4 — updates and release
GitHub Releases check, minisign verification, self-replace and restart, release-notes sheet,
LAN OTA for APK and web bundle, `.github/workflows/release.yml` (Windows .exe, Linux x86_64 +
aarch64, Android .apk), v1.0.0.

## 0.2.0 (built)

- **One-click screens:** waiting screens show up in the panel; pick a room and press Add.
- **Double-click Windows install**, no setup code for a browser on the server machine (only when the
  server terminates TLS itself, never behind a proxy).
- **Schedule view:** all rooms on one day, click-to-book, daily/weekly repeats, floors.
- **Android app** (`android/`): discovery, certificate pinning, full screen, PIN-guarded exit.

## Built in 1.0

Remote management for Android, Linux and Windows screens: screenshots (memory only, screens permission),
restart app, reboot, volume, mute, brightness, exit kiosk. `roomcrow --screen <server> --pin <spki>` turns a PC
into a managed screen: kiosk browser with its own profile, SPKI-pinned connection (pin required, no trust on first
use), long-poll command channel (`/api/agent/poll`). Kiosk PIN set in the panel (default 1234, salted SHA-256 sent
to screens). Custom notices and wayfinding signs with a curated Lucide icon library. Wi-Fi card moved to the side
column. New adaptive launcher icon.

## Next (from what room-booking users complain about most)

- **Calendar import by ICS URL** (Outlook, Google, any): fixes slow or missing syncs without a cloud service.
- **No-show release:** free the room if nobody checks in; extend a running meeting from the door.
- **Private meetings:** show "Busy" instead of the title.
- **Usage report:** utilisation per room, CSV export.

## Built in 0.3

Users and roles, schedule views (day to year), filterable activity log with CSV export,
integrations (calendar feed, booking by email, webhooks, API keys, CSV), one-tap door notices,
speakers and agenda, wayfinding, classification markings (TR / NATO), video backgrounds,
listen-address setting, password reset (`--reset-password`), Android kiosk lock, TR/EN glossary.
Not verified on real hardware: live IMAP/SMTP, Android device-owner mode, video playback.
