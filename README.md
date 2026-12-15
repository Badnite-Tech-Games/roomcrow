<p align="center"><img src="assets/roomcrow.svg" width="96" alt="Roomcrow logo"></p>
<h1 align="center">Roomcrow</h1>
<p align="center"><a href="https://github.com/Badnite-Tech-Games/roomcrow/releases/latest"><img src="https://img.shields.io/github/v/release/Badnite-Tech-Games/roomcrow?label=release" alt=""></a> <a href="https://github.com/Badnite-Tech-Games/roomcrow/actions/workflows/ci.yml"><img src="https://github.com/Badnite-Tech-Games/roomcrow/actions/workflows/ci.yml/badge.svg" alt=""></a> <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt=""></a> <a href="https://github.com/Badnite-Tech-Games/roomcrow/releases"><img src="https://img.shields.io/github/downloads/Badnite-Tech-Games/roomcrow/total?label=downloads&color=2ea44f" alt="Downloads"></a> <img src="https://img.shields.io/badge/server-Windows%20%7C%20Linux-555" alt=""> <img src="https://img.shields.io/badge/Rust-axum-b7410e" alt=""></p>
<p align="center">Meeting-room door displays for your own network. One small server, any old tablet as a screen,<br>no cloud, no licence keys, no per-screen fees. Free and open source, by <a href="https://badnite.tech/software/">badnite.tech</a>.</p>
<p align="center"><a href="https://github.com/Badnite-Tech-Games/roomcrow/releases/latest"><b>Download</b></a> · <a href="https://badnite.tech/software/#roomcrow">Website</a> · <a href="README.tr.md">Türkçe</a></p>

![Door screen: room busy, time left, next meeting](docs/screenshots/en/door-busy.jpg)

## What it does

New in 1.1: meeting flow with speakers, breaks and catering on the clock (a countdown band on the door), several guest Wi-Fi networks picked per meeting, new notices and signs made right from the pickers. 1.0: remote management for Android, Linux and Windows screens (screenshot, reboot, restart, volume, brightness, kiosk exit), `roomcrow --screen` turns any PC into a managed door screen, a kiosk PIN set from the panel, your own notices and signs with an icon library, a tidier Wi-Fi card. Since 0.3: users and roles, schedule views (day to year), filterable activity log, integrations (calendar feed, booking by email, webhooks, API keys, CSV), one-tap door notices, speakers and agenda, wayfinding, classification markings, video backgrounds, Android kiosk lock, password reset.

A tablet next to each meeting-room door shows, from across the corridor, whether the room is
**free** (green), **about to be taken** (amber, within 15 minutes) or **busy** (red), how long is
left and what comes next. People can book the room for 15 to 60 minutes or end a meeting early
right at the door. Everything is managed from one web panel.

**Door screen**
- Status colour, meeting title, time range, organiser, countdown ring, day timeline
- Company logo, room name and capacity, local weather, date and clock in the top bar
- Optional per meeting: the logo of the company holding it, and a **flow** of talks, breaks and
  catering with their times; a band on the door shows what runs now, how long it has left and
  what comes next
- Notices with one tap (no phones, catering 12:30, interpreting…), your own notices and signs with
  an icon library, wayfinding arrows, classification markings
- Guest Wi-Fi as a QR card; several networks, picked per meeting
- **Your look**: status colours, glow or flat background, a background photo, and every widget
  (clock, date, weather, capacity, timeline, next meetings, a footer line) switched on or off;
  set once for all rooms, or per room
- Quick booking and *end early* at the door
- Keeps showing the last known schedule when the network drops
- Portrait and landscape, from 7" tablets to TVs

**Admin panel**
- Live miniature of every screen, drawn from the same state as the door itself
- Rooms and a built-in calendar
- Pairing with a 6-digit code, or a QR code scanned by a phone
- **Remote management**: reload, clear cache, sleep, wake and announcements on any screen;
  screenshot, restart, reboot, volume, brightness and kiosk exit on Android, Linux and Windows screens
- **Status board**: online or offline, latency, uptime, battery, memory, resolution, version and
  the last script error of every screen, with problems flagged
- **Audit log**: who did what, when and from which address, with filters; kept for 90 days
- **Your brand**: your company name and logo on the door screens, the sign-in page and the panel
- **English and Turkish**: the panel follows the browser, the door screens the language you pick

**Security**
- HTTPS and WSS everywhere by default, with certificate pinning for the screens
- Only private networks may connect (configurable), rate limits on every unauthenticated endpoint
- Argon2 admin password, one-time setup code, hashed session and device tokens
- Strict security headers, a hardened Windows service and systemd unit

**Light**
- One executable of about 6 MB with the web interface inside; SQLite, no database server
- The door screen is about 30 KB of compressed JavaScript and runs on Android 7 tablets

## Screenshots

| Door screen: busy | Classified meeting |
|---|---|
| ![Door screen: busy](docs/screenshots/en/door-busy.jpg) | ![Classified meeting](docs/screenshots/en/door-classified.jpg) |

| Door screen: free | Overview |
|---|---|
| ![Door screen: free](docs/screenshots/en/door-free.jpg) | ![Overview](docs/screenshots/en/panel-dashboard.jpg) |

| Schedule: week | Schedule: month |
|---|---|
| ![Schedule: week](docs/screenshots/en/panel-schedule-week.jpg) | ![Schedule: month](docs/screenshots/en/panel-schedule-month.jpg) |

| Meeting: speakers, notices | Screens |
|---|---|
| ![Meeting: speakers, notices](docs/screenshots/en/panel-event-editor.jpg) | ![Screens](docs/screenshots/en/panel-screens.jpg) |

| Rooms, wayfinding | Activity log |
|---|---|
| ![Rooms, wayfinding](docs/screenshots/en/panel-rooms.jpg) | ![Activity log](docs/screenshots/en/panel-activity-log.jpg) |

| Integrations | Users and roles |
|---|---|
| ![Integrations](docs/screenshots/en/panel-integrations.jpg) | ![Users and roles](docs/screenshots/en/panel-users.jpg) |

| Settings: network | Sign-in |
|---|---|
| ![Settings: network](docs/screenshots/en/panel-settings-network.jpg) | ![Sign-in](docs/screenshots/en/panel-login.jpg) |

<p align="center"><img src="docs/screenshots/apk-setup.png" width="220" alt="Android"> <img src="docs/screenshots/apk-offline.png" width="220" alt="Android"></p>

Example data. Detailed guides: [Install and admin guide](docs/GUIDE.md) · [Türkçe rehber](docs/GUIDE.tr.md) · [API](docs/API.md). The [Turkish README](README.tr.md) shows the Turkish interface.

## Install

You need one always-on computer on the same network as the screens: a Windows PC or server,
a Linux machine, a Raspberry Pi 4 or 5, or a small VM. Get the file for it from
[Releases](https://github.com/Badnite-Tech-Games/roomcrow/releases/latest).

### Windows 10 / 11 / Server 2016 and later

**Easiest:** download `roomcrow-windows-x64.exe` and double-click it. It asks for administrator
permission once, installs the service and opens the panel in your browser. The browser opens with the setup
code already filled in: choose an admin password and you are done.

**From a console** (same result, with options):

1. Download `roomcrow-windows-x64.exe`.
2. Open **PowerShell as Administrator** in the download folder and run:
   ```powershell
   .\roomcrow-windows-x64.exe --install
   ```
   This copies the program to `C:\Program Files\Roomcrow`, creates the **Roomcrow** service
   (automatic start, restart on failure, runs as the low-privilege *LocalService* account),
   restricts `C:\ProgramData\Roomcrow` to SYSTEM, Administrators and the service, and opens the
   port in Windows Firewall for private networks only (or your `--allow` list); see [Network and ports](#network-and-ports).
3. Read the one-time setup code:
   ```powershell
   Get-Content C:\ProgramData\Roomcrow\setup-code.txt
   ```

The file is not code-signed, so SmartScreen may ask: choose *More info*, then *Run anyway*.

### Linux (x64 or arm64, systemd)

```sh
tar xzf roomcrow-linux-x64.tar.gz        # or roomcrow-linux-arm64.tar.gz
sudo ./roomcrow --install
sudo cat /var/lib/roomcrow/setup-code.txt
```

The installer copies the program to `/usr/local/bin/roomcrow` and writes a hardened systemd unit
(dynamic user, read-only system, no capabilities, system-call filter). Logs:
`journalctl -u roomcrow -f`. With a firewall, allow TCP 8787 and UDP 5353 from your LAN.

### First start

1. Open `https://<server>:8787` in a browser. The certificate is self-signed, so the browser
   warns once; continue, or use your own certificate (see [Security](#security)).
2. Choose an admin password of at least 8 characters. Enter the setup code from the server console or
   `setup-code.txt`; it is always required.
3. **Settings**: language, company name, logo, city for the weather. Name and logo replace
   Roomcrow's on the screens, the sign-in page and the panel; **About** always shows the version
   and the project.
4. **Rooms**: add rooms and meetings.

### Add a screen

1. **Android tablet:** install `roomcrow-screen.apk` from the [latest release](https://github.com/Badnite-Tech-Games/roomcrow/releases/latest)
   (see [android/README.md](android/README.md)). It finds the server on the network by itself,
   pins its certificate and runs full screen. **Any other device:** open `https://<server>:8787/display`.
2. The screen shows a 6-digit code and appears in the panel under **Screens** at once.
   Pick a room and press **Add**. No typing. (Scanning the QR code with a phone or typing the code still works.)

**Linux or Windows PC as a screen:** copy the Roomcrow program to it and run the line shown in
**Settings > Network > Linux and Windows screens**, for example:
```sh
roomcrow --screen 192.168.1.10 --pin <FINGERPRINT> --autostart
```
It opens the door page in Chromium, Chrome or Edge in kiosk mode (under the Cage compositor on a Linux box
without a desktop), trusts only your server's certificate, reopens the browser if it closes and carries out
the panel's commands. Details: [guide](docs/GUIDE.md#4-add-screens).

### Schedule, floors, repeats

**Schedule** shows every room on one day. Click an empty gap to book it (title, length, optional
daily or weekly repeat); click a meeting to edit it. Give rooms a floor or building and they are grouped.

### Network and ports

Screens and admins may sit on other VLANs than the server; nothing needs a broadcast domain.

| Port | Direction | Needed for |
|---|---|---|
| TCP 8787 (`--port`) | inbound, from the screen and admin VLANs | panel, API and the screens' WebSocket (HTTPS and WSS) |
| UDP 5353 | inbound, same VLAN only | optional mDNS announcement; routers do not forward it, so screens on other VLANs simply open the address |
| TCP 443 | outbound to `api.open-meteo.com` and `geocoding-api.open-meteo.com` | optional weather |

- By default the server accepts every private range: 10.0.0.0/8, 172.16.0.0/12,
  192.168.0.0/16 and their IPv6 counterparts, so routed VLANs work out of the box. The Windows
  installer opens the firewall for the same ranges.
- Other ranges (for example a VPN on 100.64.0.0/10) need `--allow`, repeated for each network.
  The list then replaces the defaults, so name every range that should connect.
- On another VLAN, open `https://<server-ip>:8787/display` on the tablet, or give the server a
  DNS name. Inter-VLAN firewalls only need TCP 8787 towards the server.

### Remove

Run `roomcrow --uninstall` as Administrator or with `sudo`. Data is kept.

### Options

| Flag | Environment | Default | |
|---|---|---|---|
| `--port` | `ROOMCROW_PORT` | `8787` | HTTPS port for the panel, API and WebSocket |
| `--data-dir` | `ROOMCROW_DATA` | `.` | Database, TLS key, setup code, log |
| `--allow <CIDR>` | | private ranges | Networks allowed to connect; repeat for more |
| `--tls-cert`, `--tls-key` | | self-signed | PEM certificate and key from your own CA |
| `--no-tls` | | off | Plain HTTP on 127.0.0.1 only, for a TLS proxy on the same machine |
| `--bind <ADDR>` | `ROOMCROW_BIND` | setting | Listen address; overrides the one chosen in Settings |
| `--reset-password [USER]` | | | Set a new random password for the owner (or USER) and end all sessions |
| `--no-mdns` | | off | Do not announce the server on the network |
| `--log` | `ROOMCROW_LOG` | `info` | `error`, `warn`, `info` or `debug` |
| `--install`, `--uninstall` | | | Windows service or systemd unit |
| `--screen <SERVER>` | | | Run as a door screen instead of a server (with `--pin`, `--autostart`) |

Options given together with `--install` are stored in the service.

## Security

**Encryption.** Every connection, panel and screens alike, uses TLS 1.3 (TLS 1.2 at least). On
first start the server creates an ECDSA P-256 key in its data folder, and at every start it
issues itself a certificate for its host names and current IP addresses. The key, and so the
certificate fingerprint (SPKI pin), never changes. The pin is shown in the panel and published in
the mDNS record. Kiosks are started with the pin, so they trust exactly this server and nothing
else on the network. To remove the browser warning for people, pass a certificate from your
company CA with `--tls-cert` and `--tls-key`; HSTS is then switched on.

**Who may connect.** Requests from outside private address ranges (10/8, 172.16/12,
192.168/16, link-local, IPv6 ULA) are refused before anything else runs, and written to the
audit log. Narrow it further with `--allow 10.20.0.0/16`. The Windows installer limits the
firewall rule to the same networks.

**Guessing and flooding.** Login and setup: 10 attempts per 5 minutes per address, each wrong
password delayed. Screen registration: 10 per 10 minutes. WebSocket connections: 30 per minute.
A screen must authenticate within 10 seconds, and its messages are capped at 4 KB. Requests time
out after 30 seconds; bodies are limited to 1 MB.

**Secrets.** The admin password is stored as an Argon2 hash. Sessions and device tokens are
random 256-bit values, stored only as SHA-256 hashes. Session cookies are `HttpOnly`,
`SameSite=Strict` and `Secure`. Device tokens travel in the first WebSocket frame, never in a URL.
The setup code is written to an owner-only file that is deleted after setup.

**Browser hardening.** Content-Security-Policy without inline script, `frame-ancestors 'none'`,
`X-Frame-Options: DENY`, `nosniff`, `Referrer-Policy: no-referrer`, a restrictive
Permissions-Policy and COOP. An uploaded SVG logo is served with its own sandboxing policy.
The admin WebSocket checks the Origin and closes when the session ends.

**Service hardening.** Windows: runs as *LocalService*, program in Program Files, data folder
restricted to SYSTEM, Administrators and the service. Linux: dynamic unprivileged user, read-only
system, private `/tmp` and devices, no capabilities, `@system-service` system-call filter,
`MemoryDenyWriteExecute`. Files are created owner-only.

**Report a vulnerability** to info@badnite.tech rather than in a public issue.

## Status board and audit log

Every screen sends a heartbeat every 20 seconds with its version, uptime, memory use, battery,
charging state, screen resolution and the last script error. The server pings each screen every
30 seconds and measures the round trip. A connection that stays silent for 60 seconds is closed.

The **Status** page flags a screen that is offline, slower than 300 ms, below 20 %
battery and not charging, disconnected more than 10 times in 24 hours, reporting errors, or on
an older version than the server.

The **Log** page lists, with time, actor and address:

| Group | Events |
|---|---|
| Security | blocked address, rate limit reached, invalid device token |
| Sign-in | setup, login, failed login, logout |
| Screens | registered, paired, wrong pairing code, renamed or moved, unpaired, connected, disconnected (with reason and duration), script error |
| Commands | every command and announcement, with how many screens received it |
| Calendar | meeting created, edited, deleted, booked at the door, ended early |
| Settings | settings, logo, door screen look, uploaded images, server start and stop |

Entries are kept for 90 days. Server logs go to the console, to the journal on Linux, or to
`roomcrow.log` in the data folder for the Windows service.

## Old and low-end hardware

The door screen is built for tablets that are retired from everything else:

- Targets Android 7 WebView (Chrome 80) and Safari 13.
- The door code loads separately from the panel: about 30 KB of JavaScript after compression,
  both languages included.
  The interface runs on Preact, a 4 KB React-compatible core.
- Layout falls back to viewport units where container queries are missing.
- No blur effects or continuous animations; the clock redraws once a minute.

## How it works

```
 tablets / TVs                       one server (Windows or Linux)
┌──────────────┐   HTTPS + WSS    ┌───────────────────────────────────┐
│  /display    │◄────────────────►│  roomcrow                          │
│  door screen │   pinned cert    │   ├─ panel and door UI (embedded)  │
└──────────────┘                  │   ├─ REST API                      │
┌──────────────┐                  │   ├─ WebSocket hub: live state,    │
│  /  panel    │◄────────────────►│   │   commands, health             │
│  (browser)   │                  │   ├─ SQLite: rooms, events,        │
└──────────────┘                  │   │   screens, audit log           │
       mDNS _roomcrow._tcp ◄──────│   └─ mDNS announcement             │
                                  └──────────────┬────────────────────┘
                                                 │ optional, every 15 min
                                                 ▼
                                      Open-Meteo weather API
```

A change in the panel is pushed to the affected screens over the WebSocket; screens also check
once a minute as a fallback.

## Built with

| Part | Technology |
|---|---|
| Server | Rust, Tokio, axum, axum-server, rustls, rcgen |
| Storage | SQLite through SQLx (bundled, WAL), embedded migrations |
| Discovery | mdns-sd |
| Security | Argon2, SHA-256, tower-http (timeouts, body limits) |
| Service | windows-service (Windows), systemd unit (Linux) |
| Interface | TypeScript, React API on Preact, Vite, Lucide icons, qrcode |
| Design | Hand-written CSS after Apple's Human Interface Guidelines; system fonts |
| Weather | Open-Meteo (free, no API key, called only by the server) |

## Build from source

Needs Rust (stable) and Node.js 20 or later.

```sh
cd web-ui && npm ci && npm run build && cd ..
cargo build --release            # target/release/roomcrow(.exe)
cargo test
```

For development, run `cargo run -- --data-dir ./data` and `npm run dev` in `web-ui`;
Vite forwards the API to the local server.

| Folder | Contents |
|---|---|
| `server/src` | `main.rs` start-up and serving, `api.rs` REST, `ws.rs` WebSocket hub and health, `security.rs` allowlist, limiter and headers, `tls.rs`, `audit.rs`, `branding.rs`, `look.rs`, `discovery.rs`, `service.rs` |
| `server/migrations` | SQLite schema |
| `web-ui/src/display` | Door screen |
| `web-ui/src/admin` | Panel: status, screens, rooms, log, settings |
| `docs/screenshots` | Images used here |

## Privacy

Roomcrow sends nothing about you anywhere. The only outgoing request is the weather lookup to
Open-Meteo, made by the server, and only when you enter a city.

## Roadmap

Android kiosk app, Linux kiosk installer, media playlists, Exchange, CalDAV and ICS calendars,
check-in with automatic release, signed automatic updates, more languages.
See [ROADMAP.md](ROADMAP.md).

## Licence

[MIT](LICENSE) © Badnite Tech

<p align="center"><a href="https://badnite.tech"><picture><source media="(prefers-color-scheme: dark)" srcset="assets/badnite-tech-white.svg"><img src="assets/badnite-tech-black.svg" width="180" alt="Badnite Tech"></picture></a></p>
