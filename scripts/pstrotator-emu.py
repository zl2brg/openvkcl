#!/usr/bin/env python3
"""Minimal PstRotator UDP emulator, for trying OpenVKCL's rotator control
without PstRotator or a rotor.

Listens for commands on UDP 12000 (change with --port) and answers AZ? with
AZ:xxx.x on the next port, like PstRotator's UDP Control. The heading turns
towards each new azimuth at --speed degrees per second; STOP holds it.

  python3 scripts/pstrotator-emu.py [--port 12000] [--speed 30] [--verbose]
"""

from __future__ import annotations

import argparse
import re
import socket
import threading
import time

AZ_RE = re.compile(r"<AZIMUTH>\s*([+-]?\d+(?:\.\d+)?)\s*</AZIMUTH>", re.I)
STOP_RE = re.compile(r"<STOP>\s*1\s*</STOP>", re.I)
QUERY_RE = re.compile(r"AZ\?", re.I)


def wrap(az: float) -> float:
    return az % 360.0


def shortest_delta(now: float, target: float) -> float:
    return (target - now + 540.0) % 360.0 - 180.0


class Rotor:
    def __init__(self, speed: float) -> None:
        self.az = 0.0
        self.target: float | None = None
        self.speed = speed
        self.lock = threading.Lock()

    def set_target(self, az: float) -> None:
        with self.lock:
            self.target = wrap(az)

    def stop(self) -> None:
        with self.lock:
            self.target = None

    def snapshot(self) -> float:
        with self.lock:
            return self.az

    def tick(self, dt: float) -> None:
        with self.lock:
            if self.target is None:
                return
            delta = shortest_delta(self.az, self.target)
            step = self.speed * dt
            if abs(delta) <= step:
                self.az = self.target
                self.target = None
            else:
                self.az = wrap(self.az + (step if delta > 0 else -step))


def serve(port: int, speed: float, verbose: bool) -> None:
    rotor = Rotor(speed)
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    sock.bind(("0.0.0.0", port))
    reply_port = port + 1
    print(f"PstRotator emulator listening on UDP {port}, replying to port {reply_port}.", flush=True)
    print(f"In OpenVKCL, choose Rotator..., use 127.0.0.1 port {port}, and connect.", flush=True)

    def mover() -> None:
        last = time.monotonic()
        while True:
            time.sleep(0.1)
            now = time.monotonic()
            rotor.tick(now - last)
            last = now

    threading.Thread(target=mover, daemon=True).start()

    while True:
        data, addr = sock.recvfrom(2048)
        text = data.decode("utf-8", "replace")
        query = QUERY_RE.search(text)
        if verbose or not query:
            print(f"from {addr[0]}:{addr[1]}  {text.strip()}", flush=True)
        if STOP_RE.search(text):
            rotor.stop()
            print(f"  stop at {rotor.snapshot():.1f}°", flush=True)
        m = AZ_RE.search(text)
        if m:
            az = wrap(float(m.group(1)))
            rotor.set_target(az)
            print(f"  turn to {az:.1f}°", flush=True)
        if query:
            reply = f"AZ:{rotor.snapshot():.1f}\r"
            sock.sendto(reply.encode("ascii"), (addr[0], reply_port))
            if verbose:
                print(f"  -> {addr[0]}:{reply_port}  {reply.strip()}", flush=True)


def main() -> None:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument("--port", type=int, default=12000, help="command port (default 12000)")
    p.add_argument("--speed", type=float, default=30.0, help="degrees per second (default 30)")
    p.add_argument("--verbose", action="store_true", help="also print every AZ? poll and reply")
    args = p.parse_args()
    try:
        serve(args.port, args.speed, args.verbose)
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
