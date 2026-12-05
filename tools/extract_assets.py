#!/usr/bin/env python3
"""Zieht Grafiken, Schriften und Stylesheets mit Originalnamen aus Swarm-II-Binaries (eingebettete Qt-Ressourcen).

Die Dateien gehören Turtle Beach und bleiben lokal (Standard: ~/.local/share/vulcan2/assets).
Aufruf: extract_assets.py BINARY... [-o ZIEL]

Qt-rcc hat drei Tabellen: Baum (22 Byte je Knoten), Namen ([u16 len][u32 hash][utf16be]) und
Daten ([u32 len][bytes], zlib-komprimiert mit [u32 ungepackt] davor). Wo sie liegen, steht nicht
in der Datei: Die Wurzel des Baums hat ein festes Muster, die Namensbasis ist die Stelle, an der
alle Namensoffsets gültige Namen ergeben, die Datenbasis wird über Dateianfänge abgestimmt.
"""
import collections, os, re, struct, sys, zlib

args = sys.argv[1:]
dst = os.path.expanduser("~/.local/share/vulcan2/assets")
if "-o" in args:
    i = args.index("-o")
    dst = args[i + 1]
    del args[i:i + 2]

ROOT = re.compile(rb"\x00\x00\x00\x00\x00\x02\x00\x00\x00[\x01-\x40]\x00\x00\x00\x01", re.S)
NODE = 22


def name_at(d, off):
    try:
        ln = struct.unpack_from(">H", d, off)[0]
        if not 0 < ln < 256:
            return None
        s = d[off + 6:off + 6 + 2 * ln].decode("utf-16-be")
        return s if s.isprintable() and "/" not in s else None
    except (struct.error, UnicodeDecodeError):
        return None


def tree(d, root):
    """Knoten per Breitensuche: (index, name_off, flags, data_off). Bricht bei Unsinn ab."""
    nodes, queue, seen = [], [0], set()
    while queue:
        i = queue.pop(0)
        if i in seen or len(seen) > 40000:
            continue
        seen.add(i)
        o = root + NODE * i
        if o + NODE > len(d):
            return None
        name_off, flags = struct.unpack_from(">IH", d, o)
        if flags & 2:
            cnt, first = struct.unpack_from(">II", d, o + 6)
            if cnt > 10000 or first > 100000:
                return None
            queue.extend(range(first, first + cnt))
            nodes.append((i, name_off, flags, None))
        else:
            nodes.append((i, name_off, flags, struct.unpack_from(">I", d, o + 10)[0]))
    return nodes


def names_base(d, root, offs):
    """Erste Stelle vor dem Baum, an der alle Offsets gültige Namen ergeben."""
    lo = max(0, root - 4_000_000)
    first = offs[0]
    for b in range(root - 2, lo, -2):
        if name_at(d, b + first) and all(name_at(d, b + o) for o in offs):
            return b
    return None


def build_paths(nodes, d, root, nb):
    by_index = {n[0]: n for n in nodes}
    parent = {}
    for i, _, flags, _ in nodes:
        if flags & 2:
            cnt, first = struct.unpack_from(">II", d, root + NODE * i + 6)
            for c in range(first, first + cnt):
                parent[c] = i
    paths = {}
    for i, _, flags, rel in nodes:
        if flags & 2:
            continue
        parts, j = [], i
        while j != 0:
            parts.append(name_at(d, nb + by_index[j][1]))
            j = parent.get(j, 0)
        paths[i] = ("/".join(reversed(parts)), flags, rel)
    return paths


def payload(d, flags, off):
    ln = struct.unpack_from(">I", d, off)[0]
    if ln > 50_000_000 or off + 4 + ln > len(d):
        raise ValueError
    blob = d[off + 4:off + 4 + ln]
    if flags & 1:
        return zlib.decompress(blob[4:])
    if flags & 4:
        raise ValueError("zstd")
    return blob


def data_base(d, files):
    votes = collections.Counter()
    starts = [m.start() for m in re.finditer(rb"\x89PNG|<svg|<\?xml|\xff\xd8\xff", d)]
    zl = [m.start() for m in re.finditer(rb"\x78\x9c|\x78\xda", d)]
    sample = list(files.values())[:40]
    for _, flags, rel in sample:
        cand = [z - 8 - rel for z in zl] if flags & 1 else [s - 4 - rel for s in starts]
        votes.update(c for c in cand if c >= 0)
    for base, _ in votes.most_common(5):
        ok = 0
        for _, flags, rel in sample:
            try:
                payload(d, flags, base + rel)
                ok += 1
            except Exception:
                pass
        if ok >= max(1, len(sample) * 3 // 4):
            return base
    return None


def extract(path):
    d = open(path, "rb").read()
    tag = os.path.basename(path).replace(" ", "_")
    total = 0
    for m in ROOT.finditer(d):
        root = m.start()
        nodes = tree(d, root)
        if not nodes or len(nodes) < 3:
            continue
        offs = sorted({n[1] for n in nodes if n[0] != 0})
        nb = names_base(d, root, offs[:30] + offs[-5:])
        if nb is None or not all(name_at(d, nb + o) for o in offs):
            continue
        files = build_paths(nodes, d, root, nb)
        db = data_base(d, files)
        if db is None:
            continue
        for p, flags, rel in files.values():
            try:
                blob = payload(d, flags, db + rel)
            except Exception:
                continue
            t = os.path.join(dst, tag, p)
            os.makedirs(os.path.dirname(t), exist_ok=True)
            with open(t, "wb") as f:
                f.write(blob)
            total += 1
    print(f"{tag}: {total} Dateien")


for a in args:
    extract(a)
