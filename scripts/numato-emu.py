#!/usr/bin/env python3
"""Numato Lab USB GPIO emulator with a rotary band switch on its inputs, for
trying OpenVKCL's transverter band switch without the hardware.

Opens a pseudo-terminal that answers the board's text commands (gpio read N,
gpio readall, ver, id get) and prints its path. In OpenVKCL's Radio control,
set Band switch to Numato GPIO and type that path as the port. Then turn the
switch from the keyboard:

  +  or ]      next position
  -  or [      previous position
  <number>     jump to that switch code
  q            quit

Each position is a code on the input pins, bit 0 on pin 0. By default the
positions are 0, 1, 2 ... up to every code the pins can make; --positions
gives the codes in switch order instead, e.g. a one-hot wafer: 1,2,4,8.
--bounce makes the pins read a mix of the old and new code for a moment
after each turn, as a real switch does between detents.

  python3 scripts/numato-emu.py [--pins 4] [--positions 0,1,2,3,4,5,6]
                                [--invert] [--bounce] [--link /tmp/numato]
                                [--verbose]

Linux and macOS only (it needs a pseudo-terminal).
"""

from __future__ import annotations

import argparse
import os
import pty
import random
import select
import sys
import time
import tty

BOUNCE_S = 0.3


class Switch:
    def __init__(self, pins: int, positions: list[int], invert: bool, bounce: bool) -> None:
        self.pins = pins
        self.positions = positions
        self.index = 0
        self.invert = invert
        self.bounce = bounce
        self.previous = positions[0]
        self.settled_at = 0.0

    @property
    def code(self) -> int:
        return self.positions[self.index]

    def turn(self, step: int) -> None:
        self.move_to((self.index + step) % len(self.positions))

    def set_code(self, code: int) -> bool:
        if code in self.positions:
            self.move_to(self.positions.index(code))
            return True
        if 0 <= code < (1 << self.pins):
            self.positions.append(code)
            self.move_to(len(self.positions) - 1)
            return True
        return False

    def move_to(self, index: int) -> None:
        self.previous = self.code
        self.index = index
        self.settled_at = time.monotonic() + (BOUNCE_S if self.bounce else 0.0)

    def level(self, pin: int) -> int:
        """The pin as the board reads it now, bouncing if the switch is still moving."""
        bit = 1 << pin
        if time.monotonic() < self.settled_at and (self.previous ^ self.code) & bit:
            high = random.random() < 0.5
        else:
            high = bool(self.code & bit)
        return int(high != self.invert)

    def all_levels(self) -> int:
        return sum(self.level(p) << p for p in range(self.pins))

    def describe(self) -> str:
        return (
            f"position {self.index + 1}/{len(self.positions)}: "
            f"code {self.code} ({self.code:0{self.pins}b})"
        )


def answer(line: str, switch: Switch) -> str:
    """The board's reply to one command, without the echo or prompt."""
    words = line.strip().lower().split()
    if words[:2] == ["gpio", "read"] and len(words) == 3 and words[2].isdigit():
        pin = int(words[2])
        return str(switch.level(pin)) if pin < 8 else ""
    if words[:2] == ["gpio", "readall"]:
        return f"{switch.all_levels():02x}"
    if words == ["ver"]:
        return "00000008"
    if words[:2] == ["id", "get"]:
        return "00000000"
    return ""


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--pins", type=int, default=4, help="input pins the switch uses (1-8, default 4)")
    ap.add_argument("--positions", help="switch codes in order, comma separated")
    ap.add_argument("--invert", action="store_true", help="inputs read low when selected (switch to ground)")
    ap.add_argument("--bounce", action="store_true", help="pins read a mix of codes briefly after a turn")
    ap.add_argument("--link", help="also make this symlink to the device, e.g. /tmp/numato")
    ap.add_argument("--verbose", action="store_true", help="print each command the board receives")
    args = ap.parse_args()
    sys.stdout.reconfigure(line_buffering=True)

    pins = max(1, min(8, args.pins))
    if args.positions:
        positions = [int(p, 0) for p in args.positions.split(",") if p.strip()]
    else:
        positions = list(range(1 << pins))
    if any(not 0 <= p < (1 << pins) for p in positions):
        sys.exit(f"Every position must fit in {pins} pins (0-{(1 << pins) - 1}).")
    switch = Switch(pins, positions, args.invert, args.bounce)

    master, slave = pty.openpty()
    tty.setraw(slave)
    device = os.ttyname(slave)
    if args.link:
        try:
            os.unlink(args.link)
        except FileNotFoundError:
            pass
        os.symlink(device, args.link)

    print(f"Numato emulator on {device}" + (f" (also {args.link})" if args.link else ""))
    print("Set this as the band switch port in OpenVKCL's Radio control.")
    print("Turn the switch: + or ] next, - or [ previous, a number for that code, q to quit.")
    print(switch.describe())

    buf = b""
    try:
        while True:
            ready, _, _ = select.select([master, sys.stdin], [], [])
            if sys.stdin in ready:
                line = sys.stdin.readline()
                if not line:
                    break
                cmd = line.strip().lower()
                if cmd == "q":
                    break
                if cmd in ("+", "]"):
                    switch.turn(1)
                elif cmd in ("-", "["):
                    switch.turn(-1)
                elif cmd:
                    try:
                        if not switch.set_code(int(cmd, 0)):
                            print(f"Code {cmd} doesn't fit in {pins} pins.")
                            continue
                    except ValueError:
                        print("Type +, -, a code number, or q.")
                        continue
                print(switch.describe())
            if master in ready:
                try:
                    data = os.read(master, 1024)
                except OSError:
                    # Nothing has the device open; wait for the app to open it again.
                    time.sleep(0.2)
                    continue
                buf += data
                while b"\r" in buf:
                    raw, buf = buf.split(b"\r", 1)
                    line = raw.decode("ascii", "replace").strip("\n")
                    reply = answer(line, switch)
                    if args.verbose:
                        print(f"<- {line!r}  -> {reply!r}")
                    out = line + "\n\r" + (reply + "\n\r" if reply else "") + ">"
                    os.write(master, out.encode("ascii"))
    except KeyboardInterrupt:
        pass
    finally:
        if args.link:
            try:
                os.unlink(args.link)
            except OSError:
                pass
        print()


if __name__ == "__main__":
    main()
