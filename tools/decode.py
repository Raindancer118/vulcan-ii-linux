#!/usr/bin/env python3
"""Zeigt HID-Verkehr eines Geräts aus einer usbmon-pcap (LINKTYPE 220) als lesbare Liste.

Aufruf: decode.py DATEI.pcap DEVNUM [MARKER.txt] [--all]
Ohne --all nur SET_REPORT/GET_REPORT und Interrupt-OUT, also das, was Swarm sendet und liest.
"""
import struct, sys

path, dev = sys.argv[1], int(sys.argv[2])
marks = []
if len(sys.argv) > 3 and not sys.argv[3].startswith("--"):
    # Markerdatei: je Zeile "<epoch> <text>"
    for line in open(sys.argv[3]):
        ts, _, txt = line.strip().partition(" ")
        marks.append((float(ts), txt))
show_all = "--all" in sys.argv
REPORT_TYPE = {1: "IN", 2: "OUT", 3: "FEAT"}


def records(path):
    with open(path, "rb") as f:
        f.read(24)
        while True:
            h = f.read(16)
            if len(h) < 16:
                return
            ts, us, incl, _ = struct.unpack("<IIII", h)
            yield ts + us / 1e6, f.read(incl)


pending = {}
t0 = None
for t, r in records(path):
    urb_id, typ, xfer, ep, devnum = struct.unpack_from("<QcBBB", r, 0)
    if devnum != dev:
        continue
    t0 = t0 or t
    while marks and marks[0][0] <= t:
        print(f"######## {marks.pop(0)[1]}")
    flag_setup = r[14]
    length, len_cap = struct.unpack_from("<iI", r, 32)
    setup = r[40:48]
    data = r[64:64 + len_cap]
    typ = typ.decode()
    epn = ep & 0x7F
    if xfer == 2 and typ == "S" and flag_setup == 0:
        rt, req, val, idx, wlen = struct.unpack("<BBHHH", setup)
        pending[urb_id] = (rt, req, val, idx, wlen, data)
        continue
    if xfer == 2 and typ == "C" and urb_id in pending:
        rt, req, val, idx, wlen, out = pending.pop(urb_id)
        status = struct.unpack_from("<i", r, 28)[0]
        hid = rt & 0x60 == 0x20
        if hid and req in (1, 9):
            kind = "GET" if req == 1 else "SET"
            rid, rtyp = val & 0xFF, REPORT_TYPE.get(val >> 8, val >> 8)
            payload = data if req == 1 else out
            st = "" if status == 0 else f" status={status}"
            print(f"{t - t0:8.3f} {kind} if{idx} {rtyp} id=0x{rid:02x} n={len(payload):4d}{st} {payload.hex()}")
        elif show_all:
            print(f"{t - t0:8.3f} CTL rt=0x{rt:02x} req={req} val=0x{val:04x} idx={idx} len={wlen} -> {data.hex()[:80]}")
        continue
    if xfer == 1 and typ == "S" and not (ep & 0x80) and data:
        print(f"{t - t0:8.3f} INT-OUT ep{epn} n={len(data)} {data.hex()}")
    elif xfer == 1 and typ == "C" and (ep & 0x80) and data and (show_all or epn in (2, 5)):
        print(f"{t - t0:8.3f} INT-IN  ep{epn} n={len(data)} {data.hex()}")
