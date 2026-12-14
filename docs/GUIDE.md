# Roomcrow guide: install and administration

[Türkçe](GUIDE.tr.md) · [README](../README.md) · [API](API.md)

This guide takes you from an empty machine to a working door-display system, then walks through
every page of the admin panel. Screenshots show example data.

## Contents

1. [How it fits together](#1-how-it-fits-together)
2. [Install the server](#2-install-the-server)
3. [First sign-in and forgotten passwords](#3-first-sign-in-and-forgotten-passwords)
4. [Add screens](#4-add-screens)
5. [Lock a screen into kiosk mode](#5-lock-a-screen-into-kiosk-mode)
6. [Admin panel tour](#6-admin-panel-tour)
7. [Users and roles](#7-users-and-roles)
8. [Integrations](#8-integrations)
9. [Settings](#9-settings)
10. [Backup, update, remove](#10-backup-update-remove)
11. [Troubleshooting](#11-troubleshooting)

## 1. How it fits together

- **Server**: one small program (Windows, Linux, Raspberry Pi). It holds the rooms, meetings and
  users, serves the admin panel and talks to every screen. No cloud, no licence keys.
- **Screens**: any tablet, phone, mini PC or TV that can open a web page. The Android app
  (`roomcrow-screen.apk`) is the easiest; everything else opens `https://<server>:8787/display`.
- **Admin panel**: a web page on the same server, used from any browser on your network.

![Overview](screenshots/en/panel-dashboard.jpg)

## 2. Install the server

You need one always-on computer on the same network as the screens: a Windows PC or server, a
Linux machine, a Raspberry Pi 4/5 or a small VM. Download the right file from
[Releases](https://github.com/Badnite-Tech-Games/roomcrow/releases/latest).

### Windows 10/11, Server 2016 and later

**Easiest:** double-click `roomcrow-windows-x64.exe`. It asks for administrator permission once,
installs the Windows service and opens the panel in your browser with the one-time setup code already
filled in. Choose a user name and a password and you are done.

**From a console:**

```powershell
# PowerShell as Administrator, in the download folder
.\roomcrow-windows-x64.exe --install
Get-Content C:\ProgramData\Roomcrow\setup-code.txt   # one-time setup code
```

The installer copies the program to `C:\Program Files\Roomcrow`, creates the *Roomcrow* service
(automatic start, restart on failure, low-privilege account), locks down `C:\ProgramData\Roomcrow`
and opens the port in the firewall for private networks only. If SmartScreen warns about the unsigned
file, choose *More info* then *Run anyway*.

### Linux (x64 or arm64, systemd) and Raspberry Pi

```sh
tar xzf roomcrow-linux-x64.tar.gz        # or roomcrow-linux-arm64.tar.gz
sudo ./roomcrow --install
sudo cat /var/lib/roomcrow/setup-code.txt
```

This installs `/usr/local/bin/roomcrow` and a hardened systemd unit. Logs: `journalctl -u roomcrow -f`.
With a firewall allow TCP 8787 and UDP 5353 from your LAN.

### Ports and networks

| Port | Needed for |
|---|---|
| TCP 8787 (`--port`) | panel, API and the screens' WebSocket (HTTPS/WSS) |
| UDP 5353 | optional mDNS announcement, same VLAN only |
| TCP 443 outbound to `api.open-meteo.com` | optional weather |

By default every private range may connect (10/8, 172.16/12, 192.168/16, link-local, IPv6 ULA).
Change this under **Settings > Network** or with `--allow <CIDR>`.

## 3. First sign-in and forgotten passwords

1. Open `https://<server>:8787`. The certificate is self-signed, so the browser warns once: continue,
   or install your own certificate with `--tls-cert` / `--tls-key`.
2. On the first visit the panel asks for the setup code (pre-filled by the Windows installer), a
   user name (default `admin`) and a password of at least 8 characters. This first account is the
   **owner**.
3. The eye icon in a password field shows what you typed. The **TR / EN** switch is on every page.

![Sign-in](screenshots/en/panel-login.jpg)

**Forgot the password?** Whoever can reach the server machine can reset it. Run on that machine:

```sh
roomcrow --reset-password            # the first owner
roomcrow --reset-password alice      # a specific user
```

On Windows use PowerShell as Administrator in `C:\Program Files\Roomcrow` (add `--data-dir C:\ProgramData\Roomcrow`).
On Linux use `sudo roomcrow --reset-password --data-dir /var/lib/roomcrow`.
It prints a new random password, signs that user out everywhere and records the reset in the log.
Change the password right after signing in (key icon, bottom left).

## 4. Add screens

1. **Android:** install `roomcrow-screen.apk`, open it and tap your server (found automatically on the
   network, or type its address). Confirm the certificate fingerprint once. Any other device: open
   `https://<server>:8787/display`.
2. The screen shows a 6-digit code and appears in the panel under **Screens** as *waiting*.
3. **Pairing always needs your approval.** Choose a room and press **Add**. A screen that has not been
   approved never receives any data.

![Screens](screenshots/en/panel-screens.jpg)

Click a screen to see its system (Android/Linux/Windows version, app version, model, IP address, battery,
latency, uptime) and to control it remotely: rename it, move it to another room, reload, clear cache, sleep, wake,
send an announcement, or delete it. A deleted screen is signed out at once.

**Linux or Raspberry Pi screens** (Chromium under the Cage compositor):

```sh
cage -- chromium --kiosk --noerrdialogs --disable-session-crashed-bubble \
  --ignore-certificate-errors-spki-list=<FINGERPRINT> https://<server>:8787/display
```

The fingerprint is shown under **Settings > About**. **Windows screens:** use Microsoft Edge in kiosk mode
(`msedge --kiosk https://<server>:8787/display --edge-kiosk-type=fullscreen`) or Windows *Assigned access*.

## 5. Lock a screen into kiosk mode

- **Android app:** after the first pairing the app locks itself (lock task). Without further setup Android
  shows an *App is pinned* prompt once; people could still leave with back + recents. For a full lock make the
  app *device owner* on a freshly reset device without accounts:
  `adb shell dpm set-device-owner tech.badnite.roomcrow/.AdminReceiver`. Then there are no system bars, no
  lock screen and no way out except the hidden exit.
- **Hidden exit:** tap **7 times within 5 seconds in the top-left corner**, enter the PIN (chosen on first
  use), then *Settings > Exit*. Settings also has *Remove device-owner lock*. By hand:
  `adb shell dpm remove-active-admin tech.badnite.roomcrow/.AdminReceiver`.
- **Changes on the screen** (booking, ending a meeting early) can require an administrator password:
  **Settings > Security > Ask for the administrator password on the screen**.

![Android app](screenshots/apk-setup.png)
![Offline page](screenshots/apk-offline.png)

## 6. Admin panel tour

### Overview

Rooms right now (free or busy, time left, next meeting, utilisation of the working day), meetings by hour,
upcoming meetings, and the screen fleet by operating system and app version. Problems (offline, low battery,
old version) are flagged.

### Schedule

![Week](screenshots/en/panel-schedule-week.jpg)

Day, Week, Month, Year and Agenda views, previous / next / today, a date picker and arrow keys. Filter by room,
search by title, and read the utilisation strip (meetings, booked hours, busiest room and hour). In the day view
drag on an empty lane to book; in the other views click a day. The year view is a heat map.

### Rooms

![Rooms](screenshots/en/panel-rooms.jpg)

Name, capacity, floor or building. **Wayfinding** adds airport-style signs with an arrow to the door screen
(exit, elevator, restroom, reception, ...). **Default notices** apply to every meeting in the room. **Look** lets a
room override the general door-screen design.

### Meetings: speakers, notices, classification

Open a meeting to set:

- **Speakers**: names shown on the door screen, optional timed slots.
- **Notices, one click each**: Wi-Fi details, catering time, break, no phones, no recording, no photos, silence,
  do not disturb, door closed, video call in progress, interpreting, ID check, clean desk, cleaning, and more.
  Timed ones (catering, break, cleaning, setup) ask for a time.
- **Classification**: a coloured marking bar at the top and bottom of the door screen. The Turkish interface
  offers Turkish government markings (TASNİF DIŞI, HİZMETE ÖZEL, ÖZEL, GİZLİ, ÇOK GİZLİ), the English interface
  offers worldwide ones (UNCLASSIFIED, OFFICIAL, RESTRICTED, CONFIDENTIAL, SECRET, TOP SECRET); NATO and
  company markings are in both. A classified or *private* meeting hides its title and organiser on the door.
- **Programme**: an optional timeline shown beside the status.

### Door-screen look

Under **Settings > Door screens** (general) or a room's **Look** (per room): colours, layout (classic,
centred, minimal, split), font and size, 12/24-hour clock, which elements show, status words, and a background
colour, **image or video** (MP4/WebM up to 25 MB, muted and looped).

![Door screen: meeting in progress](screenshots/en/door-busy.jpg)
![Classified meeting](screenshots/en/door-classified.jpg)
![Free room](screenshots/en/door-free.jpg)

### Activity log

![Log](screenshots/en/panel-activity-log.jpg)

Who did what, when and from which address. Filter by period, level, category, person, action or address, search
free text, open a row for details and download the result as CSV. Entries are kept 90 days by default
(**Settings > Data**).

## 7. Users and roles

![Users](screenshots/en/panel-users.jpg)

Everyone signs in with their own account. The five roles:

| Role | Can do |
|---|---|
| Owner | Everything, including managing administrators and owners |
| Administrator | Everything except managing owners and administrators |
| Front desk | Add, edit, delete meetings; read everything |
| Technician | Pair and manage screens, read the log |
| Viewer | Read-only |

The last active owner cannot be deleted or demoted, nobody can change their own role, and changing a password
or role signs that user out. Only owners and administrators can unlock changes on the door screen.

## 8. Integrations

![Integrations](screenshots/en/panel-integrations.jpg)

| Integration | What it does |
|---|---|
| **Calendar link (ICS)** | Tie an Outlook, Google or any `.ics` calendar to a room; meetings appear on the door screen |
| **Booking by e-mail** | Give a room an e-mail address; an invitation sent to it becomes a booking, and replies confirm or decline. Only senders that pass SPF/DKIM checks (or an allowed-domain list) are honoured |
| **Outgoing e-mail** | SMTP server for confirmations and notifications |
| **Webhooks** | Signed (HMAC) events to Slack, Teams or your own system: booking created or cancelled, meeting started or ended, room busy or free |
| **API keys** | Let another system read rooms and create bookings (`/api/v1`, see [API.md](API.md)) |
| **CSV** | Import meetings from Excel, export them back |

Outgoing connections never reach loopback or link-local addresses; private LAN addresses are allowed.

## 9. Settings

![Settings](screenshots/en/panel-settings-network.jpg)

- **General**: language, company name and logo, time zone, date and time format, week start, weather city.
- **Network**: the **listen address** (which IP/interface the server accepts connections on), allowed client
  networks, HTTPS status and the screen address. A change applies after the service restarts; if the chosen
  address cannot be bound the server falls back to the default so you can never lock yourself out.
- **Security**: ask for the administrator password on door screens, session length (sign-in attempts are rate-limited per address).
- **Guest Wi-Fi**: network name and password, optionally shown on door screens.
- **Door screens**: defaults (language, notices, quick-book length, working hours).
- **Notifications / e-mail**: pointer to Integrations.
- **Data**: backup download, retention of the log and old meetings.
- **About**: version, data folder, uptime, database size, TLS fingerprint.

## 10. Backup, update, remove

- **Backup:** *Settings > Data > Download backup* gives a consistent SQLite snapshot (it contains password
  hashes, so keep it private). Or copy the data folder while the service is stopped.
- **Update:** run the new installer or `roomcrow --install` again; data and settings are kept and the database
  migrates itself.
- **Remove:** `roomcrow --uninstall` (data is kept).

## 11. Troubleshooting

| Problem | What to check |
|---|---|
| Browser warns about the certificate | Expected with the self-signed certificate; pin its fingerprint on kiosks or use `--tls-cert` |
| Screen shows *Cannot reach the server* | Server running? Port 8787 open between screen and server? The app retries every 5 seconds |
| Screen is not in the list | It must be on a network the server allows (Settings > Network); try the address by hand |
| Android app shows *App is pinned* | Normal without device owner; see [kiosk lock](#5-lock-a-screen-into-kiosk-mode) |
| Notch or camera hole covers text | Update the app (0.3.1 or later) and reload the screen |
| Locked out of the panel | `roomcrow --reset-password` on the server |
| Server will not start on the chosen address | It falls back to the default; check the log entry *server.bind_fallback* |
