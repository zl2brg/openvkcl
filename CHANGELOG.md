# Changelog

All notable changes to OpenVKCL are documented in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [0.9.3] - 2026-12-27

### Added

- Microwave transverters on a radio's IF. **Radio…** → **Transverters** takes
  the IF range (144 to 148 MHz unless you change it) and each transverter's
  band and offset. While one is in use and the radio is inside that range,
  the band and frequency shown and logged are the microwave ones, and the
  header shows the IF beside them. Outside the range the radio's own
  frequency is used, so 23 cm straight from the radio still logs as 23 cm.
  The band picked on the entry line chooses the transverter, or a rotary
  switch read through a Numato Lab USB GPIO board does. Turning the switch
  moves the entry line to that band, with or without a radio connected.
  A transverter whose local oscillator is above the band is not supported,
  and neither is a TecTop16 board. The generic contest has no microwave
  bands, so the switch cannot move the entry line onto one there. See
  [Transverters and the band switch](docs/transverters.md).
- `scripts/numato-emu.py`, an emulated Numato board with a rotary switch on
  its inputs, for trying the band switch without the hardware. It runs on
  Linux and macOS.

### Contributors

Thanks to everyone who contributed to this release:

- [@zl2brg](https://github.com/zl2brg) — microwave transverters and the
  Numato band switch

## [0.9.2] - 2026-12-23

### Added

- **Tropo** under the rotator map lays F5LEN's worldwide tropospheric
  forecast over it, in F5LEN's colours, for a forecast time you choose (it
  follows the current time until you do). Moving the mouse over the map adds
  the index at that point. Used with the kind permission of Pascal, F5LEN.
- **Hepburn** under the rotator map opens William Hepburn's tropo chart for
  Australia and New Zealand in the browser.

### Contributors

Thanks to everyone who contributed to this release:

- [@zl2brg](https://github.com/zl2brg) — the tropo forecast overlay and the
  Hepburn link

## [0.9.1] - 2026-12-22

### Added

- Optional PstRotator azimuth control, off by default. **Rotator…** connects
  over UDP, and the controls open in their own window, so the log keeps its
  room. **Map** on the toolbar reopens the window if it is closed, and the
  window remembers its place and size. **Point** turns to the locator on the
  entry line, **Go** takes a typed heading, **Stop** halts the rotor, and a
  click on the map sets the heading from the station. Click a callsign in
  the log to turn to that contact; the map marks it with a dot and shows its
  bearing and distance. The map shows the current heading and the target.
- The rotator map is centred on the station anywhere in the world (an
  azimuthal equidistant map, so headings from the centre are true) and zooms
  from 50 km to the whole world with the mouse wheel, **+** and **−**, or the
  buttons under it. Australia and New Zealand have detailed coastlines and
  Australian state borders are drawn.
- `scripts/pstrotator-emu.py`, a small PstRotator emulator for trying rotator
  control without PstRotator or a rotor.

### Changed

- **By band** in the score panel appears only when it differs from the score
  table (dupes, invalid contacts, or bands scored together), and lists bands
  in band order.

### Contributors

Thanks to everyone who contributed to this release:

- [@zl2brg](https://github.com/zl2brg) — PstRotator control, the rotator
  window and its world map, and the PstRotator emulator

## [0.9.0] - 2026-12-21

### Added

- VKCL entry field selection: Space goes call → RST received → number received → locator,
  skipping RST sent. On by default for WIA contests; optional and off for
  other logs. Tab still reaches RST sent. Change it in setup.

### Changed

- The date and time on the entry line are smaller than the callsign and
  exchange fields.

### Contributors

Thanks to everyone who contributed to this release:

- [@zl2brg](https://github.com/zl2brg) — VKCL entry field selection and the
  smaller entry-line date and time

## [0.8.1] - 2026-12-19

### Fixed

- A contact with an empty field, such as no name or no comment, made its row
  in the log about three times too high.
- In a general log on a wide window, Sent and Rcvd sat in the middle of the
  row, far from the callsign. Country, Name and Comment now have set widths.

### Changed

- A comment too long for its column in a general log ends in `…`. Hover over
  it to read the whole comment.

### Contributors

Thanks to everyone who contributed to this release:

- [@zl2brg](https://github.com/zl2brg) — the log row height and the general
  log column widths

## [0.8.0] - 2026-12-17

### Added

- **WIA Ross Hull Memorial Contest.** One contact per station, band and mode
  counts on each UTC day. Each contact scores one point per 100 km or part
  thereof, times the band factor (6 m ×2, 2 m ×3, 70 cm ×5, 23 cm ×8, 13 cm
  and up ×10). The claimed score is the best seven UTC days, or the best two;
  an all-mode entry adds each mode's own best days. Start the log at 0000 UTC
  on 1 January so those days fall on UTC midnights. The log keeps every contact.
- The contact time on the entry line, taken from the PC clock. Tick **Edit**
  to type a time; with it off, the callsign stays the first field. A time more
  than a minute ahead is marked as in the future. Click the time, or the
  Time (local) / Time (UTC) label, to switch the display. The clock in the
  top bar shows the same time and does not switch it. While the field follows
  the clock it is shown slightly smaller and in the muted colour.
- **Current band** above the log, to list only contacts on the band selected
  on the entry line.
- Click a field in the log to change just that value. Enter or clicking away
  saves it; Esc puts the old value back. In a contest, Sent and Rcvd are
  separate pieces: the report, the number, the exchange and the locator. An
  empty piece shows as a dot. Band and mode offer the contest's choices, and
  the time editor uses `YYYY-MM-DD HH:MM`. The row number, country, again
  timer, distance, points and status stay as they are. Double-click a contact,
  or right-click and choose Edit, for the whole contact.
- The edit dialog can be dragged by its title bar.
- **About** shows the Hamlib version OpenVKCL will run. The Windows installer
  includes Hamlib 4.7.2. Linux and macOS use the Hamlib installed on that
  computer. Microwave transverter frequencies need Hamlib 4.6.1 or later.

### Changed

- NZART VHF contests. A station may be worked once per band in each hour. A
  repeat that crosses the hour is a dupe unless another station was logged on
  that band in between, or at least five minutes have passed. The ⏱ again
  timer runs past the hour for those five minutes, and drops back to the hour
  once another station is logged on the band.
- In a contest the entry row is call, RST sent, the exchange being sent, RST
  received, then the number received. Space and Tab go from the call to RST
  sent, then RST received, then the serial, number and locator.
- Opening a radio through Hamlib holds DTR and RTS low, so a radio that treats
  either line as PTT stays in receive.

### Contributors

Thanks to everyone who contributed to this release:

- [@zl2brg](https://github.com/zl2brg) — Ross Hull, the entry-line time, the NZART
  VHF five-minute gap, editing a field in the log, the current-band filter,
  and the Hamlib version

## [0.7.0] - 2026-11-29

### Added

- Several radios can share one log. The PC that opens the file hosts it. Other
  copies join that log, including a second copy on the same PC with the same
  callsign, and each copy keeps its own radio and band. A band stays with one
  station until that station leaves. Contacts logged while the host is
  unreachable are held and sent when it returns.
- **WIA VK Shires** contest: RS(T) plus shire code (VK) or CQ zone (DX), 4-hour
  repeat slots on each band and mode, and shires and zones as multipliers on
  each band and mode. Shire codes are checked against the WIA's `Shire.db3`,
  which downloads at first startup and can be updated or imported under
  **Lookups…** like the other lookup files. The entry line and setup dialog
  show which shire a code is, warn about unlisted codes, and list matching
  shires as you type part of a code or a place name. Rovers change shire with
  **Moved…** on the entry line, and count multipliers again in each shire.
- Contest definitions can name a `number_list` file of valid codes, which lets
  the number field take letters as well as digits.

### Fixed

- macOS and Windows release builds. The second-copy lock compiles on macOS, and the shared-log listener does not use a Unix-only socket option on Windows.

### Removed

- The voice keyer: the F1–F12 messages, recording and transmitting through the radio.

### Changed

- The WIA VHF-UHF Field Day Cabrillo contest name is `VHF/UHF FIELD DAY`, which is what vklogchecker expects.
- In a contest, Space and Tab stop on RST sent before RST received.
- Phone, CW and RTTY reports can be 59 or 599.
- A generic contest: name, length, bands and one exchange (none, serial, locator
  or text). RST is optional. No dupes and no score; the contact count is kept.
- Faster with long general logs. Editing or deleting a contact sends only the
  rows that changed rather than the whole log (about 6 MB for a 20,000-contact
  logbook), and the log table redraws only those rows. Contacts imported
  before the country file was downloaded get their DXCC numbers stored the
  next time the log opens, so checking a call no longer looks up every
  contact's country again. Contest logs are scored once per keystroke instead
  of twice.

### Contributors

Thanks to everyone who contributed to this release:

- [@hilaryb](https://github.com/hilaryb) — WIA VK Shires contest, the replaceable shire list, and the rover category
- [@ezypezy22](https://github.com/ezypezy22) — signal reports of 59 or 599, and faster editing in long logs
- [@zl2brg](https://github.com/zl2brg) — several radios sharing one log, the generic contest, removing the voice keyer, and the VHF-UHF Field Day Cabrillo name

## [0.6.0] - 2026-11-23

### Fixed

- Black window on older macOS (Big Sur / Monterey): the frontend was built for
  Safari 16.4+ while the system WKWebView is Safari 14–15, so the script never
  parsed. Release builds now target ES2020 / Safari 14 (Chrome 105 on Windows),
  and the macOS minimum is Big Sur (11.0).

### Added

- **General logging (DX)**, a log type for everyday operating and DX
  chasing, offered first in **New log**. There's no contest period, scoring
  or dupes, and it covers every band from 2190m up with ADIF modes (SSB, CW,
  FT8, FT4, RTTY, …). Each contact can have a name, comment and QSL card,
  LoTW and eQSL status.
- DXCC countries in general logs. As a call is typed, the entry line shows
  the station's country, continent and CQ/ITU zones, and whether it's a new
  country, or new on this band or mode. A band-by-mode grid shows where the
  station and its country have been worked and confirmed. The side panel
  counts countries worked and confirmed, by band and by phone/CW/data.
- From/To dates above a general log's table, which narrow the log and the
  country counts, e.g. to contacts since 1 January 2026.
- **Import ADIF…** for any log. Contacts already in the log are skipped, and
  a contest log only takes contacts from the contest period on its bands and
  modes. Imports and **Export ADIF…** can be limited to a date range, and
  ADIF fields the log has no column for are kept and written back out.
- The cty.csv country file, under **Lookups…**. It and MASTER.SCP download
  in the background at startup when missing or more than a week old.
- WIA contests that restart serial numbers at 001 on each band tick
  "Separate serial numbers on each band" when that category is chosen.
  The VHF-UHF Field Day does this for any multi-operator entry, including
  multi-single. John Moyle does it for multi-two and multi-multi, and
  Trans-Tasman for multi-multi. Single-operator and multi-single entries
  keep one series across all bands. Changing back to those categories
  clears the tick. The box can still be changed by hand until the category
  changes again, and opening an existing log leaves its saved choice alone.
- **FlexRadio** under **Radio…**, for 6000, 8000 and Aurora series radios,
  straight over the network with the SmartSDR API: no SmartSDR CAT or DAX,
  so it works on macOS and Linux as well as Windows. The entry line follows
  the transmit slice's band, mode and frequency, logged contacts can be
  marked as spots on the panadapter, and **Find radios** fills in the
  radio's address. On a Mac, allow OpenVKCL under System Settings → Privacy
  & Security → Local Network the first time.
- A voice keyer on F1–F12 for phone, as in N1MM: Run and S&P sets of .wav
  messages, played to a chosen sound output with PTT through the radio
  connection (FlexRadio, TCI, Hamlib, rigctld or FLRig) or the radio's VOX.
  F1 is CQ; Alt+R repeats it after a pause set with Ctrl+R until a call is
  typed or Esc is pressed. Ctrl+Shift+F-key records a message from the
  microphone, Shift+F-key plays the other set's key, and Alt+U switches sets.
  Devices and messages are under **Voice keyer…**.
- A warning when a contact's time is more than a minute ahead of the clock,
  on the entry line when **Enter time** is ticked and when editing a contact.
- A DX cluster tile under **By band** in general logs. It only shows spots
  of DXCC countries not yet in the log, or optionally countries new on the
  spotted band, from a chosen time frame of 10 minutes to 2 hours. Clicking
  a spot fills in the call, band and mode. It connects to the WA9PIE network
  (hrd.wa9pie.net:8000) with your callsign by default; the cluster, port and
  login callsign are under **Lookups…**.

### Changed

- Opening a contest log adds the general logging columns without changing
  its version, so older versions of OpenVKCL can still open it.
- RST sent is shown before RST received. In a contest, Space moves from the
  call to RST received, then the serial, number and locator. In a general
  log it moves through call, RST sent, RST received, name and comment.
- The header clock, contest timer and re-work countdowns keep their own
  timers, so the rest of the window is not redrawn every second.

### Contributors

Thanks to everyone who contributed to this release:

- [@ezypezy22](https://github.com/ezypezy22) — general (DX) logging and ADIF import,
  FlexRadio, DX cluster, log search/sort/countdowns, right-click edit/delete,
  long-log performance, and log schema compatibility
- [@hilaryb](https://github.com/hilaryb) — light/dark header toggle, and local
  time zone only when a contest scores by local time
- [@zl2brg](https://github.com/zl2brg) — releases, contest definitions, and
  macOS Big Sur / build fixes

