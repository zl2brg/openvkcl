# OpenVKCL

<img width="1652" height="1035" alt="image" src="https://github.com/user-attachments/assets/30756d47-8fe2-4600-b51c-2300a0f5a53e" />

A cross-platform (Windows, Linux, macOS) contest logger for Australian and New
Zealand contests, in the spirit of VKCL by Mike VK3AVV (SK).

Built with [Tauri 2](https://tauri.app) (Rust backend) and Svelte.
Changes are listed in [CHANGELOG](CHANGELOG.md).

## Features

- WIA contests: Remembrance Day, Trans-Tasman Low-Band, Harry Angel Sprint,
  John Moyle Memorial Field Day, the VHF-UHF Field Days and the Ross Hull
  Memorial Contest. Where the rules
  restart serial numbers at 001 on each band, choosing that category ticks
  "Separate serial numbers on each band": any multi-operator entry in the
  VHF-UHF Field Day, multi-two and multi-multi in John Moyle, and multi-multi
  in Trans-Tasman. Single-operator entries keep one series, as do multi-single
  entries in John Moyle and Trans-Tasman. Ross Hull runs through January. One
  contact per station, band and mode counts on each UTC day. Each contact scores
  one point per 100 km or part thereof, times the band factor (6 m ×2, 2 m ×3,
  70 cm ×5, 23 cm ×8, 13 cm and up ×10). The claimed score is the best seven UTC
  days, or the best two; an all-mode entry adds each mode's own best days. Start
  the log at 0000 UTC on 1 January so those days fall on UTC midnights. The log
  keeps every contact.
- WIA VK Shires: shire codes checked against the WIA's own shire list, which
  you can replace whenever the WIA publishes a new one (see
  [VK Shires](#vk-shires)), CQ zones from stations outside VK, and shires and
  zones counted as multipliers on each band and mode.
- NZART HF contests: Jock White Memorial Field Day, Memorial Contest and
  Sangster Shield, with their one-hour (or half-hour) periods, separate serial
  numbers per band, and branch-number multipliers.
- NZART VHF-UHF-SHF-EHF contests: DX Weekend, Low Band, Microwave and Field Day,
  with hourly periods, the Table 1 distance scores, points per km above 70 cm,
  and the machine-mode, QRP and field-station multipliers. A station may be
  worked once per band in each hour. A repeat that crosses the hour is a dupe
  unless another station was logged on that band in between, or at least five
  minutes have passed. The ⏱ again timer runs past the hour for those five
  minutes, and drops back to the hour once another station is logged on the
  band. Microwave bands are labelled in GHz in the UI (`1.2G`, `2.3G`, …);
  Cabrillo still uses the same band designators.
- Live dupe checking with each contest's re-work rules (time intervals, time
  blocks, new grid square), points, multipliers and running score. When a
  station is a dupe, the wait is shown as “in 60 mins” (and counts down), and
  each contact in the log shows a ⏱ countdown beside the call until that
  station can be worked again on that band and mode. Click a column header to
  sort the log; use **Search log** (Ctrl+F / ⌘F) to find a callsign. Tick
  **Current band** to list only contacts on the band selected on the entry line.
- **VKCL entry field selection**: Space goes call, RST received, number
  received, then locator, skipping RST sent. On by default for WIA contests;
  optional and off for other logs. Tab still reaches RST sent.
- Distance scoring from 6, 8 or 10-character Maidenhead locators.
- A generic contest for events that are not in the list, such as QRP Hours or a
  sprint whose exchange is the air temperature. You name it, set the length and
  bands, and choose the exchange: nothing, a serial, a grid locator, or a text
  field. RST is optional. Nothing is a dupe and nothing is scored; the side
  panel counts contacts, and Cabrillo lists that count as the claimed score.
- Several radios on one log. The PC that opens the file hosts it. Other copies
  join on the LAN, including a second copy on the same PC with the same
  callsign. Each copy keeps its own radio and one band. See
  [Several radios, one log](#several-radios-one-log).
- General logging for everyday operating and DX chasing: no contest rules, ADIF
  modes (SSB, CW, FT8, FT4, …) on every band from 2190m up, name, QTH, comment
  and QSL card / LoTW / eQSL status for each contact. As you type a call it
  shows the station's DXCC country and zones and whether it's a new country, or
  new on this band or mode, for you; the side panel counts countries worked and
  confirmed overall, by band and by phone/CW/data. Filter the log, the counts
  and ADIF exports by date (e.g. from 1 January 2026). Countries come from the
  cty.csv country file: download it from **Lookups…**.
- A DX cluster in general logs, showing only spots of countries you've never
  worked (or, if you choose, also countries new on the spotted band), from
  the last 10 minutes to 2 hours. Clicking one puts the call, band and mode
  on the entry line. It logs in to the WA9PIE network (hrd.wa9pie.net:8000)
  with your callsign by default; change the cluster or login under **Lookups…**.
- ADIF import into any log: contacts already in the log are skipped, and a
  contest log only takes contacts from the contest period on its bands and modes.
  An optional date range imports part of a large file. Other ADIF fields (power,
  LoTW dates, …) are kept and written back out on export.
- Cabrillo 3.0 export with the contest names vklogchecker.com expects, plus ADIF
  and a per-band CSV score sheet (distance, claimed points and running total
  for each contact).
- Radio control for any radio Hamlib supports (just pick the model and serial
  port), FLRig, TCI (cudaSDR, ExpertSDR, Thetis) or a FlexRadio over the
  network: band, mode and frequency follow the radio. The Windows installer
  includes Hamlib 4.7.2. Linux and macOS use the Hamlib installed on that
  computer. Microwave transverter frequencies need Hamlib 4.6.1 or later.
- Optional PstRotator azimuth control, off by default: Point at the locator
  on the entry line, type a heading, or click a zoomable map centred on your
  station, in a window of its own. See [Rotator control](#rotator-control).
- Super Check Partial: matching calls from MASTER.SCP and your log, plus N+1
  (one character different) suggestions, as you type. Download the latest
  MASTER.SCP from **Lookups…** or import your own file. MASTER.SCP and the
  cty.csv country file also download in the background at startup when missing
  or more than a week old, and the VK Shires list when missing.
- QRZ.com lookups: name, location and grid for each callsign (needs a QRZ.com
  XML subscription for more than name and country).
- Opening a log in a newer OpenVKCL adds any new columns without bumping the
  file version, so older app versions can still open it.
- Dark appearance by default, with a light theme one click away (the sun/moon
  icon at the top right).
- Each log is a single SQLite file (`.ovkcl`); every contact is written to disk
  as soon as it's logged.

## Using it

1. **New log** - pick the contest, start time, your callsign and exchange details,
   or **General logging (DX)** for an everyday logbook.
   WIA contests that use an overlay offer Youth, Rookie and YL as well as none.
   Contests with local-time scoring (Remembrance Day's 01:00-06:00 triple points)
   also ask for your time zone during the contest; it defaults to this computer's
   offset on the contest date, so change it if your PC clock is set to UTC or
   you're operating away from home.
   Choosing one of those categories ticks "Separate serial numbers on each
   band". Changing back to a category that uses one series clears the tick.
   The box can still be changed by hand until the category changes again, and
   opening an existing log leaves its saved choice alone.
2. Type a callsign. The status line shows DUPE, points and new multipliers as you type.
   Super Check Partial matches appear underneath (calls already in the log are
   highlighted; click one to use it), with the QRZ.com details when enabled.
3. **Space** moves to the next exchange field, **Enter** logs, **Esc** clears.
   WIA contests default to VKCL entry field selection: call, RST received, number received,
   then locator. RST sent is skipped; Tab still reaches it. Tick or clear
   **VKCL entry field selection** in setup to change that. Other logs leave it off, so Space
   also stops on RST sent.
   The time is shown to the left of the callsign, from the PC clock, and it is
   not a field until **Edit** is ticked. With Edit off, the callsign is still
   the first field. Tick **Edit** to log a contact at a chosen time; a time
   more than a minute ahead is marked as in the future. Click that time, or
   the Time (local) / Time (UTC) label, to switch the display between local
   time and UTC. The clock in the top bar shows the same time and does not
   switch it. The log and exports always use UTC.
   In a contest the row is call, RST sent, the exchange you are sending, RST
   received, then the number received. With VKCL entry field selection off, Space and Tab go
   from the call to RST sent, then RST received, then the serial, number and
   locator. With it on, Space goes from the call to RST received, then the
   serial, number and locator. In a general log Space goes call, RST sent, RST
   received, name, then comment. **Tab** always visits every field, including
   RST sent (and also works in name and comment, where Space types a space),
   but stops on the **Log** button after the last field; **Shift+Tab** goes
   back. Both wrap round to the call.
   Without a radio connected, **Alt+Up/Down** changes band and **Alt+Left/Right** changes mode.
4. Click a field in the log to change just that value. Enter or clicking away
   saves it; Esc puts the old value back. In a contest, Sent and Rcvd are
   separate pieces: the report, the number, the exchange and the locator. An
   empty piece shows as a dot, so it can still be clicked. Band and mode offer
   the contest's choices. The time editor uses the full date and time,
   `YYYY-MM-DD HH:MM`. The row number, country, again timer, distance, points
   and status stay as they are, because they are worked out from the contact.
   Double-click a contact, or right-click and choose Edit, for the whole
   contact, including the QSL fields the list does not show. Right-click Delete
   asks for a second click to confirm. Drag the edit dialog by its title bar.
   The same future-time warning appears when editing. The sun/moon icon at the
   top right switches between dark and light appearance.
5. **Cabrillo…** previews the log and saves it for upload to
   [vklogchecker.com](https://www.vklogchecker.com).
6. **Score sheet** writes per-band log sheets (CSV) with the period, points,
   running total and new multipliers for each contact, plus a band and mode
   summary - what the Jock White Field Day summary sheet and the NZART VHF
   contests ask for. For the VHF contests, email it with your station details
   and signed declaration to vhfcontest@nzart.org.nz within two weeks. To claim
   the multipliers, tick the bands you ran QRP on and set *Station* to PORTABLE
   (field station) in the setup.
7. **About** shows the version, licence, author, and the Hamlib OpenVKCL will run.

### Several radios, one log

One copy opens the `.ovkcl` and is the only one that writes it. The others join
that log. Each copy has its own radio and one band. A green **Host** badge or a
blue **Client** badge, with the band, shows which window is which. Two copies
may use the same callsign; the band tells them apart.

**Host.** Use **New log** or **Open an existing log** as usual. The share bar
shows **Host**, the band, and the address other copies use. The port is 7374
unless that port is already taken. The host's band is taken. Closing the host
window stops sharing.

**Another PC.** Start OpenVKCL and choose **Join a shared log**. Do not open
the file. **Find** lists logs heard on the LAN. Click one, or type the host
address (`192.168.1.20`, or `192.168.1.20:7374` when the port is not 7374) and
**Check address**. Pick a band that is not marked "in use", then **Join**. The
window shows **Client** and that band. Log as usual. The host assigns the
serial numbers and applies the dupe rules.

**A second radio on the same PC.** Leave the first copy running and start
OpenVKCL again from the menu, or run the program a second time. A click on the
window that is already open only brings it forward. The new copy keeps its own
radio settings, starts with the same callsign, and does not offer to continue
the first copy's log. Open or continue the log in the first copy, then **Join a
shared log** from the second and pick the other band.

While a log is shared:

- A band already in use cannot be selected, including when the host changes
  band or a radio set to follow moves onto it. A station that drops its link
  keeps its band until it leaves. Two copies with the same callsign are
  separate stations. The host gives each joining copy a number, and that copy
  takes the same band back when it joins again.
- If the host cannot be reached, the client holds new, edited and deleted
  contacts and sends them in order when that same host is back. A held contact
  the host marks as a duplicate is still logged. **Leave** drops the connection
  and frees the band. Held contacts for a different host are kept until you
  discard them.
- A client can edit and delete contacts on its own band. **Setup**, **New log**,
  **Open log** and **Import ADIF…** stay on the host. **Cabrillo…**, **Export
  ADIF…** and **Score sheet** can be saved from a client; the host prepares the
  file.
- **Scoreboard only** joins without a band. It shows the log and cannot log or
  edit.

Do not put the `.ovkcl` on a shared folder and open it from two PCs. The host
is the only writer.

In contests that exchange an NZART branch number, the branch box fills in from
your last contact with that station, so you only type it once.

### VK Shires

VK stations send RS(T) and their shire code (e.g. `59 BU4`); stations outside
VK send RS(T) and their CQ zone (e.g. `59 32`). The codes come from the WIA's
official list (**Shire.db3**, the same file VKCL uses), which changes from time
to time, so OpenVKCL reads the WIA's own file rather than keeping a copy. It
downloads in the background the first time OpenVKCL starts, and is kept with
MASTER.SCP and the country file. When the WIA publishes a new list, update it
under **Lookups…**: **Download latest** fetches it from the
[VK Shires page](https://www.wia.org.au/members/contests/wavks/), and
**Import file…** takes a copy you've been sent. A file that isn't a shire list
leaves the old one in place, and a new list is used straight away.

With the list in place, the Shire/Zone box shows the shire's name (or "CQ zone
32") as you type, and warns about a code that isn't on the list: the WIA
deducts points for those, and they don't count as multipliers. Type part of a
code or a place name (`bu`, `bunda`) to get a list of matching shires: arrows
choose, Enter, Space or Tab takes one. The setup dialog checks your own shire
code the same way. Without the file, any code is accepted and counted, and the
entry line says the list is missing.

Rovers choose **ROVER** as the station category. When you move, click
**Moved…** next to Sent on the entry line and choose the new shire; contacts from
then on send it. Each shire you operate from counts its multipliers again, and
stations can work you again once you're in a new shire (likewise, a rover you
work from a new shire isn't a dupe). A contact less than 5 minutes after the last
one from a different shire is flagged, as the rules require that gap. The rules
also require at least two shires.

### Radio control

OpenVKCL talks to the radio through one of:

- **A radio on a USB or serial port** - pick the radio model (any radio
  [Hamlib](https://hamlib.github.io) supports), the serial port and baud rate.
  OpenVKCL runs Hamlib's `rigctld` for you while connected and restarts it if
  the radio is switched off and on. It holds DTR and RTS low when it opens the
  port, so a radio that treats either line as PTT stays in receive. The Windows
  installer includes Hamlib 4.7.2. Linux and macOS use the Hamlib installed on
  that computer. Microwave transverter frequencies need Hamlib 4.6.1 or later,
  the first release that reads the 6-byte CI-V frequency those radios send
  above 1.4 GHz. Ubuntu 24.04's package is 4.5.5. On macOS,
  `brew install hamlib`. On Linux your user needs to be in the `dialout` group
  to open serial ports.
- **A rigctld you run yourself** (default port 4532), e.g. on another computer:
  `rigctld -m 3073 -r /dev/ttyUSB0 -s 19200`.
- **FLRig** (default port 12345).
- **TCI**, the WebSocket interface built into SDR software: cudaSDR (default
  port 50001), ExpertSDR (40001) or Thetis. Enable the TCI server in the SDR
  program. The SDR pushes frequency and mode changes as they happen, and each
  logged contact is marked on its band display (turn this off in **Radio…**).
- **FlexRadio** 6000, 8000 and Aurora series, directly over the network with
  the SmartSDR API (port 4992); no SmartSDR CAT or DAX needed, so it works on
  macOS and Linux too. **Find radios** fills in the radio's address. OpenVKCL
  follows the transmit slice (SmartSDR or another client must have a slice
  open) and can mark logged contacts as spots on the panadapter. With no slice
  open it stays connected and shows that in the header. On a Mac, allow
  OpenVKCL under System Settings → Privacy & Security → Local Network the
  first time.

Choose **Radio…** and connect. The connection is remembered and re-established
when the app starts.

**Transverters.** For microwave transverters driven from the radio's IF, open
**Transverters** in **Radio…**, set the IF range (144 to 148 MHz by default,
430 to 440 for a 70 cm IF) and add each transverter with its band and offset:
the offset is added to the radio's frequency, so 10224 MHz turns 144.100 into
10368.100. While a transverter is in use and the radio is within the IF range,
the band and frequency shown and logged are the microwave ones, and the header
shows the IF beside them. Outside the IF range the radio's own frequency is
used, so 23 cm straight from the radio still logs as 23 cm. The transverter in
use is chosen by:

- **Manual** - picking its band on the entry line.
- **A rotary switch on a Numato Lab USB GPIO board** - each switch position
  sets a code on the board's inputs (pin 0 the lowest bit), and each
  transverter has the code that selects it. Turning the switch moves the entry
  line to that band at once, with or without a radio connected. A code with no
  transverter uses the radio's own frequency. For a band the radio works
  directly, such as 23 cm, add it with offset 0 and give it a code. Tick
  *Inputs read low when selected* when the switch pulls the inputs to ground.
  `scripts/numato-emu.py` emulates the board and switch on Linux and macOS for
  trying this without the hardware.

[Transverters and the band switch](docs/transverters.md) has step-by-step
set-ups (one transverter by hand, a microwave position on a rotary switch, a
70 cm IF), working out offsets, wiring the switch, and troubleshooting.

On Linux, the packaged app appears under the **Hamradio** menu where that
submenu exists (KDE with `extra-xdg-menus`), otherwise under Internet.

### Rotator control

Azimuth-only control of [PstRotator](https://www.qsl.net/yo3dmu/) is off until
you turn it on. In PstRotator, enable **UDP Control** (Setup) and leave the
UDP port at 12000 unless you change it in OpenVKCL. OpenVKCL sends commands
to that port and reads the antenna position from the next port (12001 by
default).

Choose **Rotator…**, tick **Control PstRotator**, and connect. A separate
rotator window then opens with the current heading, **Point**, a typed
azimuth with **Go**, **Stop**, and a map. It stays above the log, remembers
where you put it and how big, and closes when rotator control is turned off.
If you close it, **Map** on the toolbar brings it back. **Point** turns to the
locator on the entry line, or to the last locator from that station or
QRZ.com if the locator field is empty. Click a callsign in the log to turn
to that contact, mark it with a dot on the map, and show its bearing and
distance. Click the map to turn to that bearing.

The map is centred on your station locator, anywhere in the world, with
north up. It is an azimuthal equidistant map, so a straight line from the
centre is the great-circle path and the bearing is true at every zoom.
Scroll the mouse wheel over the map, press **+** or **−** with the map
selected, or use the buttons under it to zoom from 50 km to the whole world;
the distance shown is from your station to the edge of the map. Moving the
mouse over the map shows the bearing and distance to that point. The solid
needle is the current heading; the dashed needle is the target. If your
locator is missing, the numeric controls and a compass needle still work.

Coastlines are from [Natural Earth](https://www.naturalearthdata.com/)
(public domain), with the most detail for Australia and New Zealand.

Tick **Tropo** under the map to lay
[F5LEN's tropospheric forecast](https://tropo.f5len.org/WW/) over it: the
average refractive index, in F5LEN's colours, for the forecast time chosen
beside it (UTC; it follows the current time until you choose one). F5LEN
updates the forecast four times a day. Moving the mouse over the map adds the
index at that point. **Hepburn** opens William Hepburn's tropo chart for
Australia and New Zealand in the browser.

The forecast is used with the kind permission of Pascal, F5LEN. OpenVKCL
fetches it only while **Tropo** is ticked, checks for a new forecast every 30
minutes, and keeps each file for an hour, to spare his server.

Each extra copy of OpenVKCL keeps its own rotator settings, the same way it
keeps its own radio.

To try rotator control without PstRotator, run the emulator in the source
tree, `python3 scripts/pstrotator-emu.py`, and connect **Rotator…** to
`127.0.0.1` port 12000. It turns at 30° a second (`--speed` changes that)
and prints each command it receives.

## Contest definitions

How the distance-scored contests turn a locator pair into points is
described in [Radial distance scoring](docs/radial-distance-scoring.md).
The other contests award fixed points. How several radios share one log is
described in [Several radios, one log](docs/multi-station-logging.md).
Transverter offsets and the rotary band switch are described in
[Transverters and the band switch](docs/transverters.md).

Contest rules live in TOML files in [`src-tauri/contests`](src-tauri/contests)
and are built into the app. To change a rule without rebuilding, or to add a
contest, put a `.toml` file in the app's `contests` folder; a file with the same
`id` as a built-in contest replaces it:

| Platform | Folder |
| --- | --- |
| Linux | `~/.config/nz.zl.openvkcl/contests/` |
| Windows | `%APPDATA%\nz.zl.openvkcl\contests\` |
| macOS | `~/Library/Application Support/nz.zl.openvkcl/contests/` |

Check the current WIA and NZART rules before each contest; they change from
year to year.

The NZART contests assume the usual NZ daylight-saving dates: periods start at
04:00 UTC on the Saturday (17:00 NZDT), and the Low Band contest's Sunday period
is widened to cover the end of daylight saving overnight. NZART also accepts
latitude and longitude; OpenVKCL only uses locators, so use 8 characters above
2.4 GHz, where the rules ask for about 1 km precision.

## Development

Prerequisites: Rust (stable), Node.js 20+, and on Linux the WebKitGTK 4.1
development packages (see the [Tauri prerequisites](https://tauri.app/start/prerequisites/)).

```sh
npm install
npm run tauri dev        # run the app with hot reload
npm run check            # type-check the frontend
cd src-tauri && cargo test
npm run tauri build      # build an installer for this platform
```

Windows builds bundle Hamlib from `src-tauri/hamlib/`: copy `rigctld.exe`, the
`.dll` files and the licence files from the
[Hamlib Windows release](https://github.com/Hamlib/Hamlib/releases) there first
(the release workflow does this automatically).

Pushing a `v*` tag to GitHub builds installers for all three platforms
(`.github/workflows/release.yml`) and attaches them to a draft release.
macOS builds need an Apple Developer ID to be signed and notarised; unsigned
builds will show a security warning when opened.

### Platform notes

- **macOS:** Big Sur (11.0) or later. The app uses the system WKWebView; older
  releases that advertised 10.13 could install on Big Sur/Monterey but showed a
  black window because the frontend was built for Safari 16.4+. Release builds
  now target ES2020 (and Safari 14 for CSS) so Big Sur's WebKit can run them.
  Windows installers still target Chrome 105 (WebView2).
- **Linux:** Same ES2020 frontend target as macOS (webkit2gtk). Needs WebKitGTK
  4.1 to build and run.
- **Windows:** WebView2 / Chrome 105 build target; unchanged by the macOS fix.

## Licence

Copyright © 2026 Simon, ZL2BRG (simon.eatough@gmail.com).

OpenVKCL is free software: you can redistribute it and/or modify it under the
terms of the GNU General Public License as published by the Free Software
Foundation, either version 3 of the License, or (at your option) any later
version. It is distributed in the hope that it will be useful, but WITHOUT ANY
WARRANTY; see [LICENSE](LICENSE) for details.

The Windows installer includes Hamlib's `rigctld`, which is licensed under the
GNU LGPL and GPL; its licence files are installed alongside it.
