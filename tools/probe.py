#!/usr/bin/env python3
"""Nur lesend: wählt per Report 0x04 [04, profil, code, 00] aus und versucht dann alle Feature-Reports."""
import fcntl, os, sys, time

def ioc(nr, n): return (3 << 30) | (n << 16) | (ord('H') << 8) | nr
SIZES = {6: 0x86, 7: 0x0b, 8: 0x414, 0xa: 0xbd, 0xb: 0x35, 0xc: 0x59, 0xf: 0x80, 0x11: 0x179, 0x12: 0x0e, 0x13: 0x7b}
fd = os.open(sys.argv[1], os.O_RDWR)
prof = int(sys.argv[2])
codes = [int(c, 16) for c in sys.argv[3:]]

def get(rid, n):
    b = bytearray([rid]) + bytearray(n - 1)
    try:
        r = fcntl.ioctl(fd, ioc(7, n), b, True)
        return bytes(b[:r])
    except OSError:
        return None

def ready():
    for _ in range(40):
        s = get(4, 4)
        if s and s[1] == 1: return True
        time.sleep(0.025)
    return False

for code in codes:
    ready()
    fcntl.ioctl(fd, ioc(6, 4), bytearray([4, prof, code, 0]))
    ok = ready()
    hits = []
    for rid, n in SIZES.items():
        r = get(rid, n)
        if r and any(r[1:]):
            hits.append(f"{rid:02x}:{r[:8].hex()}")
    print(f"code {code:02x} ready={ok} {' '.join(hits)}")
