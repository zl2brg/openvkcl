# Transverters and the band switch

Microwave stations often run one radio as the IF for several transverters: a TS-2000X on 2 m feeding 2.4, 3.4, 5.7, 10, 24 and 47 GHz, with 23 cm straight from the radio. The radio only knows its IF frequency, but the log needs the band and frequency on the air. OpenVKCL adds each transverter's offset to the radio's frequency, so a radio on 144.100 MHz through a 10 GHz transverter logs 10368.100 MHz on 10G.

The transverter in use is picked either on the entry line or by a rotary switch read through a Numato Lab USB GPIO board. The switch replaces the TecTop16 and Numato DLLs VKCL used. Turning it one click moves every transverter, preamp and amplifier, and OpenVKCL, to the next band.

The implementation is in [`src-tauri/src/rig/mod.rs`](../src-tauri/src/rig/mod.rs) (the offset and the band in use) and [`src-tauri/src/rig/numato.rs`](../src-tauri/src/rig/numato.rs) (the switch).

- [How it works](#how-it-works)
- [Setting up transverters](#setting-up-transverters)
- [How-to: one transverter, chosen by hand](#how-to-one-transverter-chosen-by-hand)
- [How-to: a microwave position with a rotary switch](#how-to-a-microwave-position-with-a-rotary-switch)
- [How-to: a 70 cm IF](#how-to-a-70-cm-if)
- [How-to: wiring a rotary switch to a Numato board](#how-to-wiring-a-rotary-switch-to-a-numato-board)
- [How-to: finding the switch codes](#how-to-finding-the-switch-codes)
- [How-to: trying it without the hardware](#how-to-trying-it-without-the-hardware)
- [Shared logs](#shared-logs)
- [Coming from VKCL](#coming-from-vkcl)
- [Troubleshooting](#troubleshooting)
- [Details](#details)

## How it works

Three settings in **Radio…** → **Transverters** do the work:

- **IF range**, 144 to 148 MHz unless you change it. A transverter is applied only while the radio is inside this range.
- **Transverters**: each row is a band, an offset in MHz, and (for the band switch) a code.
- **Band switch**: *Manual* or *Rotary switch on a Numato USB GPIO board*.

When a transverter is in use and the radio is inside the IF range:

```text
frequency on the air = radio frequency + offset
```

The band shown and logged is the transverter's band. The header shows the microwave frequency in kHz, with the IF beside it (`IF 144,100.00`). Cabrillo and ADIF get the microwave band and frequency.

When the radio is outside the IF range, its own frequency is used, whatever transverter is selected. That is what lets 23 cm come straight from the radio on the same position.

Which transverter is in use:

| Band switch | Transverter in use |
| --- | --- |
| Manual | The band picked on the entry line, if it has a transverter row. Any other band means none. |
| Numato | The row whose code the switch reads. A code with no row means none. |

With a Numato switch, turning it also moves the entry line to that band at once, whether or not a radio is connected.

## Setting up transverters

1. Open **Radio…**. Connect the radio as usual (Hamlib, rigctld, FLRig, TCI or FlexRadio). For the band switch on its own, "No radio" also works.
2. Open **Transverters**.
3. Set the **IF from** and **to** to the range the radio tunes as the IF. For a 2 m IF, 144 to 148. For a 70 cm IF, 430 to 440 or similar.
4. Click **Add transverter** for each band. OpenVKCL suggests the next microwave band and an offset that puts the bottom of the IF range on that band's narrowband segment. Check and correct it against your transverter's local oscillator (LO).
5. The column **IF … becomes** shows what the bottom of the IF range turns into. Use it to check each row.
6. Click **Connect** (or **Save** with no radio). The settings are kept and used every time OpenVKCL starts.

### Working out the offset

For the usual transverter, whose LO is below the band (low-side injection), the offset is the LO frequency:

```text
offset = frequency on the air − radio frequency
```

Examples with a 2 m IF:

| Band | On the air | Radio | Offset (MHz) |
| --- | --- | --- | --- |
| 2.3G (13 cm) | 2403.100 | 145.100 | 2258 |
| 2.3G (13 cm) | 2403.100 | 144.100 | 2259 |
| 3.4G (9 cm) | 3398.100 | 144.100 | 3254 |
| 5.7G (6 cm) | 5760.100 | 144.100 | 5616 |
| 10G (3 cm) | 10368.100 | 144.100 | 10224 |
| 24G (1.2 cm) | 24048.100 | 144.100 | 23904 |
| 47G (6 mm) | 47088.100 | 144.100 | 46944 |
| 75G (4 mm) | 76032.100 | 144.100 | 75888 |

The offset takes decimals, so an LO that is a few kHz off can be corrected: an LO measured at 10223.997 MHz is an offset of 10223.997.

A negative offset is allowed, for a transverter whose output is below its IF.

A transverter whose LO is above the band (high-side injection, where tuning the radio up tunes the band down) can't be described by an offset, and isn't supported.

## How-to: one transverter, chosen by hand

A portable 10 GHz station: an IC-705 on 2 m as the IF for a 10 GHz transverter.

1. **Radio…**: connect the IC-705 through Hamlib.
2. **Transverters**: IF 144 to 148. **Add transverter**, band **10G**, offset **10224**.
3. **Band switch**: Manual. **Connect**.
4. On the entry line, pick **10G**. With the radio on 144.100, the header shows `10,368,100.00 kHz` and `IF 144,100.00`, and contacts are logged on 10G at 10368.100 MHz.
5. To work 2 m with the same radio, pick **2m** on the entry line. The transverter is no longer in use and the radio's own frequency is logged.

With **Follow radio** ticked, the entry line stays on 10G while the radio is in the IF range, because the radio is reported as being on 10G.

## How-to: a microwave position with a rotary switch

The VK3ER/p microwave position: a TS-2000X with 23 cm straight from the radio, and transverters for 2.4, 3.4, 5.7, 10, 24 and 47 GHz on a 145 MHz IF (so the IF never lands on the 2 m station's 144.150). A rotary switch selects the transverter, preamp and amplifier for each band, and is wired to a Numato USB GPIO board as well.

1. Wire the switch to the board. See [wiring](#how-to-wiring-a-rotary-switch-to-a-numato-board).
2. **Radio…**: connect the TS-2000X through Hamlib (search for *2000* in the model list).
3. **Transverters**: IF 144 to 148, which takes in the 145 MHz IF.
4. **Band switch**: *Rotary switch on a Numato USB GPIO board*. Choose the board under **GPIO board port**. Set **Input pins** to the number of pins the switch uses (3 pins give 8 positions, 4 give 16). Tick **Inputs read low when selected** if the switch pulls the inputs to ground.
5. Add a row for every position, including 23 cm:

   | Band | Offset (MHz) | Code |
   | --- | --- | --- |
   | 1.2G | 0 | 1 |
   | 2.3G | 2258 | 2 |
   | 3.4G | 3253 | 3 |
   | 5.7G | 5615 | 4 |
   | 10G | 10223 | 5 |
   | 24G | 23903 | 6 |
   | 47G | 46943 | 7 |

   The offsets here put 145.100 on each band's .100 frequency. The 23 cm row has offset 0: the radio works 23 cm itself, so the row is there only to tell OpenVKCL which band that switch position is. Because 1296 MHz is outside the IF range, the offset would not be used anyway.
6. Find each position's code (see [finding the codes](#how-to-finding-the-switch-codes)) and enter it in the **Code** column. **Connect**.
7. Turn the switch. The entry line moves to each band as you go, and the header shows the microwave frequency from the TS-2000X's IF.

As with VKCL, log the contact (press Enter) before turning the switch. A contact is logged on the band shown when it is logged.

## How-to: a 70 cm IF

The VK3KQ/p approach, with a 432 MHz IF:

1. **Transverters**: IF **430** to **440**.
2. Offsets are worked out from 432: 10368.100 on 432.100 is an offset of **9936**. 2403.100 on 432.100 is **1971**.
3. The rest is the same as with a 2 m IF, by hand or with a switch.

A 70 cm contact worked straight on the radio would also be inside the IF range. Pick **70cm** on the entry line (Manual), or give the switch a position with no transverter row (Numato), so that no transverter is in use.

## How-to: wiring a rotary switch to a Numato board

OpenVKCL reads the switch from Numato Lab's USB GPIO boards, such as the 8-channel USB GPIO module. The board is a USB serial device on every platform:

| System | Port |
| --- | --- |
| Windows | A COM port, e.g. `COM4`. Windows 10 and 11 install the driver themselves. Older Windows needs Numato's driver. |
| Linux | `/dev/ttyACM0` or similar. OpenVKCL offers the stable `/dev/serial/by-id/…` name. Your user must be in the `dialout` group. |
| macOS | `/dev/cu.usbmodem…` |

The switch must put a binary code on the input pins, with pin 0 (IO0) as the lowest bit:

| Code | IO2 | IO1 | IO0 |
| --- | --- | --- | --- |
| 0 | 0 | 0 | 0 |
| 1 | 0 | 0 | 1 |
| 2 | 0 | 1 | 0 |
| 3 | 0 | 1 | 1 |
| 4 | 1 | 0 | 0 |
| 5 | 1 | 0 | 1 |
| 6 | 1 | 1 | 0 |
| 7 | 1 | 1 | 1 |

There are two common ways to make the code:

- **A binary-coded rotary switch** (a BCD or hexadecimal thumbwheel or encoder switch) gives the code directly on its outputs.
- **An ordinary single-pole switch with a diode matrix.** Put the wiper to ground. From each position's contact, run one diode to each input pin whose bit is 1 in that position's code, with the cathode at the switch contact and the anode at the pin. Pull each input pin up to the board's logic supply with a resistor of about 10 kΩ. In the selected position, the diodes pull those pins low, and the pins with no diode stay high. Tick **Inputs read low when selected**, so a low pin counts as a 1.

  If the band switch already has a spare wafer, use it for this. The switch that selects the transverters then also tells OpenVKCL.

Every pin in use needs a firm high or low in every position. A pin left floating reads randomly. If the board has no pull-up or pull-down resistors on its inputs, fit them. Check the board's manual for its logic voltage and the most each pin can take.

A switch moving between positions can briefly connect the old and new contacts. OpenVKCL only acts on a code once it has read it twice in a row, 200 ms apart, so a passing code between clicks is ignored.

## How-to: finding the switch codes

1. Set up the band switch in **Radio…** → **Transverters**, and **Connect** or **Save**.
2. Open **Radio…** again. Under the band switch settings, the hint shows **The switch reads code N**.
3. Turn the switch through each position and write down the code for each band.
4. Enter the codes in the **Code** column and **Connect** or **Save** again.

With the dialog closed, the header also shows the switch. With no radio connected it reads e.g. `switch: 10G`, or `switch: no transverter` for a code with no row.

If the codes come out as the opposite of what you wired (7 where you expect 0), toggle **Inputs read low when selected**.

## How-to: trying it without the hardware

[`scripts/numato-emu.py`](../scripts/numato-emu.py) emulates a Numato board with a rotary switch on its inputs. It runs on Linux and macOS (it uses a pseudo-terminal, which Windows doesn't have).

1. Start the emulator from the repository folder:

   ```bash
   python3 scripts/numato-emu.py --link /tmp/numato --verbose
   ```

   It prints its device path. `--link` also makes `/tmp/numato` point to it, which stays the same each time.
2. In OpenVKCL's **Radio…** → **Transverters**, set **Band switch** to the Numato board and type `/tmp/numato` as the **GPIO board port**. Add a few transverters with codes 1, 2, 3 and so on. **Save** (with no radio) or **Connect**.
3. Turn the switch in the emulator's terminal:

   | Type | To |
   | --- | --- |
   | `+` or `]` | Turn to the next position |
   | `-` or `[` | Turn to the previous position |
   | a number | Jump to that code |
   | `q` | Quit |

   The entry line moves to each band as the switch turns.

Emulator options:

| Option | What it does |
| --- | --- |
| `--pins N` | Input pins the switch uses, 1 to 8 (default 4). |
| `--positions 1,2,4,8` | The codes in switch order. By default every code the pins can make, from 0. |
| `--invert` | Inputs read low when selected, like a switch to ground with pull-ups. Tick **Inputs read low when selected** to match. |
| `--bounce` | For a moment after each turn, pins read a mix of the old and new codes, as a real switch does between clicks. |
| `--link PATH` | Also make a symlink to the device at PATH. |
| `--verbose` | Print each command the board receives and its reply. |

To see the frequency conversion as well, run Hamlib's dummy radio as the IF:

```bash
rigctld -m 1                    # the dummy radio, left running
rigctl -m 2 F 144100000         # tune it, from another terminal
```

In **Radio…**, choose **Hamlib rigctld already running** (127.0.0.1, port 4532) and **Connect**. With the switch on a transverter, the header shows e.g. `10,368,100.00 kHz` and `IF 144,100.00`. Tune the dummy radio to `1296200000` to see 23 cm pass straight through.

To check that OpenVKCL can read a board or the emulator, run this from `src-tauri`:

```bash
NUMATO_PORT=/tmp/numato cargo test --lib numato -- --ignored --nocapture
```

It prints the code read, or the error.

## Shared logs

The microwave position can be the host or a client. The radio, the transverters and the band switch are all handled on that computer; the host just receives contacts on the microwave band at the microwave frequency, as from any other station.

On a shared log, each station holds one band. The microwave position holds whichever band its switch (or entry line) is on, and moves its claim as the band changes. The usual shared-log rules apply:

- The switch can't move the entry line onto a band another station holds. The entry line stays where it was and shows that the band is in use.
- If the 2 m station holds 2m, the microwave position's 145 MHz IF is never logged as 2m, because a transverter is in use.
- A client can edit or delete only contacts on the band it holds now. To correct a 10 GHz contact after moving on to 24 GHz, turn the switch back to 10 GHz first.
- If the host can't be reached, a client keeps its contacts and band changes and sends them in order when the host is back.

## Coming from VKCL

VKCL read the band switch through a TecTop16 IO or Numato board, with a DLL for each in the VKCL folder. OpenVKCL needs no DLL. It talks to the Numato board directly, on Windows, Linux and macOS.

- **Numato board:** wire it as before, set up the codes as above, and it works.
- **TecTop16 board:** not supported yet. Its protocol isn't public, and it is Windows-only. A Numato board with the same switch wiring is the way across.
- **Microprocessor interfaces** (the VK3KQ/p approach): not supported yet. If yours appears as a serial port, it may be possible to add it as another kind of band switch. Get in touch with details of its protocol.

## Troubleshooting

| Symptom | Likely cause |
| --- | --- |
| The header shows the IF (`144,100.00 kHz`) and the band is 2m | No transverter is in use. With Manual, pick the microwave band on the entry line. With Numato, check the switch's code has a row. |
| The band changes but the frequency stays on the IF | The radio is outside the IF range. Check **IF from** and **to**. |
| The frequency is wrong by a fixed amount | The offset. Recalculate it from the transverter's LO, or measure it against a beacon. |
| Turning the switch doesn't change the entry line | The contest doesn't have that band (the *generic* contest stops at 70 cm), another station on a shared log holds it, or the code has no row. |
| The header shows **band switch** in red | The board can't be read. Hover over it for the reason: the port is wrong, the board is unplugged, or (on Linux) your user isn't in the `dialout` group. OpenVKCL keeps trying every 2 seconds. |
| Codes come out inverted (7 for 0) | Toggle **Inputs read low when selected**. |
| Codes jump around in one position | A floating input. Fit pull-up or pull-down resistors. |
| Every position reads the same code | Wrong pins, or **Input pins** is too low. |

## Details

- The switch is read every 200 ms by sending `gpio read 0`, `gpio read 1`, … for each input pin and reading `0` or `1` back. These commands work on every Numato GPIO board, whatever its firmware.
- A code counts once it has been read twice running.
- When the switch turns or the band picked on the entry line changes, the radio's status is sent again at once, without waiting for the next poll.
- On TCI and FlexRadio, logged contacts are marked on the SDR's band display at the radio's IF frequency, not the microwave frequency, so they line up with the panadapter.
- The radio status carries `if_hz` (the radio's own frequency) and `transverter` while a transverter is in use, and `switch_code`, `switch_band` and `switch_error` for the band switch.
- Settings are kept with the rest of the radio settings: `transverters`, `if_low_mhz`, `if_high_mhz` and `band_switch`.
