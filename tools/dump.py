import fcntl, os, sys
# HIDIOCGFEATURE(len) = _IOC(_IOC_READ|_IOC_WRITE, 'H', 0x07, len)
def IOC(n): return (3 << 30) | (n << 16) | (ord('H') << 8) | 0x07
sizes = {4:3,5:3,6:0x85,7:10,8:0x413,9:8,0xa:0xbc,0xb:0x34,0xc:0x58,0xd:15,0xe:4,0xf:0x7f,0x10:15,0x11:0x178,0x12:13,0x13:0x7a}
fd = os.open(sys.argv[1], os.O_RDWR)
for rid, n in sizes.items():
    buf = bytearray([rid]) + bytearray(n)
    try:
        r = fcntl.ioctl(fd, IOC(len(buf)), buf, True)
        print(f"{rid:02x} len={r} {bytes(buf[:r]).hex()}")
    except OSError as e:
        print(f"{rid:02x} ERR {e}")
