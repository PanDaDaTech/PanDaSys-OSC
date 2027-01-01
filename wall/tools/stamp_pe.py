#!/usr/bin/env python3
"""Stamp PE OS / subsystem version fields after linking.

Equivalent to `editbin /SUBSYSTEM:WINDOWS,5.01` (x86) or `5.02` (x64), plus the GUI
subsystem bit. Rust already emits the GUI subsystem from
`#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]`; this only rewrites
the four UInt16 version fields so the loader accepts Windows XP and newer.

Usage:
    python wall/tools/stamp_pe.py path/to/Wall.exe --subsystem 5.1 --machine x86
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--subsystem", choices=["5.1", "5.2"], required=True)
    parser.add_argument("--machine", choices=["x86", "x64"], required=True)
    args = parser.parse_args()

    data = bytearray(args.exe.read_bytes())
    if data[:2] != b"MZ":
        print(f"FAIL: {args.exe} is not MZ", file=sys.stderr)
        return 1
    pe = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe : pe + 4] != b"PE\x00\x00":
        print(f"FAIL: {args.exe} missing PE signature", file=sys.stderr)
        return 1
    machine = struct.unpack_from("<H", data, pe + 4)[0]
    expected = 0x14C if args.machine == "x86" else 0x8664
    if machine != expected:
        print(
            f"FAIL: machine 0x{machine:x} != expected 0x{expected:x}", file=sys.stderr
        )
        return 1
    opt = pe + 24
    major, minor = (int(part) for part in args.subsystem.split("."))
    struct.pack_into("<HH", data, opt + 40, major, minor)  # Major/MinorOperatingSystemVersion
    struct.pack_into("<HH", data, opt + 48, major, minor)  # Major/MinorSubsystemVersion
    struct.pack_into("<H", data, opt + 68, 2)  # IMAGE_SUBSYSTEM_WINDOWS_GUI
    args.exe.write_bytes(data)
    print(
        f"stamped {args.exe.name}: subsystem {major}.{minor}, OS {major}.{minor}, "
        f"machine=0x{machine:x}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
