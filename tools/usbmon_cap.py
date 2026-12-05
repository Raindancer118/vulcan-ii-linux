#!/usr/bin/env python3
"""USB-Mitschnitt ohne dumpcap: liest /dev/usbmonN direkt und schreibt pcap (LINKTYPE 220).

Aufruf: usbmon_cap.py BUS DEVNUM OUT.pcap [SEKUNDEN]   (DEVNUM 0 = alle Geräte)
Stoppt nach SEKUNDEN oder wenn die Datei OUT.pcap.stop angelegt wird.
"""
import ctypes, fcntl, os, select, struct, sys, time

bus, dev, out = int(sys.argv[1]), int(sys.argv[2]), sys.argv[3]
dur = float(sys.argv[4]) if len(sys.argv) > 4 else 3600

HDR = 64
ALLOC = 1 << 16
# _IOW(0x92, 10, struct mon_get_arg{hdr*, data*, size_t}) = 24 Byte
MON_IOCX_GETX = (1 << 30) | (24 << 16) | (0x92 << 8) | 10

hdr = ctypes.create_string_buffer(HDR)
data = ctypes.create_string_buffer(ALLOC)
arg = struct.pack("PPN", ctypes.addressof(hdr), ctypes.addressof(data), ALLOC)

fd = os.open(f"/dev/usbmon{bus}", os.O_RDONLY)
f = open(out, "wb")
f.write(struct.pack("<IHHiIII", 0xA1B2C3D4, 2, 4, 0, 0, ALLOC, 220))
end = time.time() + dur
n = 0
while time.time() < end and not os.path.exists(out + ".stop"):
    r, _, _ = select.select([fd], [], [], 0.5)
    if not r:
        continue
    fcntl.ioctl(fd, MON_IOCX_GETX, arg)
    h = hdr.raw
    # mon_bin_hdr: id(8) type(1) xfer(1) epnum(1) devnum(1) busnum(2) ... len_cap @36
    devnum = h[11]
    len_cap = struct.unpack_from("<I", h, 36)[0]
    if dev and devnum != dev:
        continue
    ts_sec, ts_usec = struct.unpack_from("<qi", h, 16)
    rec = h + data.raw[:len_cap]
    f.write(struct.pack("<IIII", ts_sec & 0xFFFFFFFF, ts_usec, len(rec), len(rec)))
    f.write(rec)
    f.flush()
    n += 1
f.close()
print(f"{n} Pakete -> {out}")
