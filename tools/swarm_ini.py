#!/usr/bin/env python3
"""Liest Swarms RP_<GERÄT>.ini (QSettings, QList<QByteArray>) und zeigt die Reports je Schlüssel.

Aufruf: swarm_ini.py RP_VULCAN_II_ISO.ini [SCHLÜSSEL] [--hex]
"""
import re, struct, sys

ESC = {"0": 0, "a": 7, "b": 8, "t": 9, "n": 10, "v": 11, "f": 12, "r": 13, '"': 34, "\\": 92}


def unescape(s):
    out, i = bytearray(), 0
    while i < len(s):
        c = s[i]
        if c != "\\":
            out += c.encode("latin-1")
            i += 1
            continue
        n = s[i + 1]
        if n == "x":
            m = re.match(r"[0-9a-fA-F]{1,2}", s[i + 2:])
            out.append(int(m.group(), 16))
            i += 2 + len(m.group())
        else:
            out.append(ESC[n])
            i += 2
    return bytes(out)


def parse(path):
    vals = {}
    for line in open(path, encoding="latin-1"):
        k, sep, v = line.rstrip("\n").partition("=")
        if not sep or "@ByteArray(" not in v:
            continue
        v = v.strip('"')
        raw = unescape(v[v.index("(") + 1:v.rindex(")")])
        vals[k] = raw
    return vals


def qlist(raw):
    """QList<QByteArray>: Anzahl, dann je Länge + Daten (big-endian)."""
    try:
        n = struct.unpack_from(">I", raw)[0]
        pos, items = 4, []
        for _ in range(n):
            ln = struct.unpack_from(">I", raw, pos)[0]
            items.append(raw[pos + 4:pos + 4 + ln])
            pos += 4 + ln
        return items if pos == len(raw) else None
    except struct.error:
        return None


if __name__ == "__main__":
    vals = parse(sys.argv[1])
    want = [a for a in sys.argv[2:] if not a.startswith("--")]
    for k, raw in vals.items():
        if want and k not in want:
            continue
        items = qlist(raw)
        if items is None:
            print(f"{k}: {len(raw)} B roh {raw[:24].hex()}")
            continue
        print(f"{k}: {len(items)} × " + ", ".join((f"id={it[0]:02x} n={len(it)}" if it else "leer") for it in items[:5]))
        if "--hex" in sys.argv:
            for it in items:
                print("   ", it.hex())
