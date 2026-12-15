import ctypes as c, struct, random, tempfile, subprocess
from pathlib import Path
with tempfile.TemporaryDirectory() as d:
    so=Path(d)/'packet.so'
    subprocess.run(['cc','-shared','-fPIC','-Wall','-Werror','src/packet.c','-o',so],check=True)
    pack=c.CDLL(str(so)).packet
    pack.argtypes=[c.POINTER(c.c_uint8),c.POINTER(c.c_int32),c.c_uint64,c.c_uint16,c.c_uint32,c.c_uint8]
    pack.restype=None
    rng=random.Random(67)
    for i in range(1000):
        samples=([0]*96 if i==0 else [-8388608,8388607,-1,0,1,123456]+[rng.randrange(-8388608,8388608) for _ in range(90)])
        ms=2**32//48-500+i
        seq=(65050+i)%65536
        buf=(c.c_uint8*300)()
        pack(buf,(c.c_int32*96)(*[v<<8 for v in samples]),ms,seq,0xdeadbeef,96)
        assert bytes(buf)==struct.pack('!BBHII',128,96,seq,ms*48%2**32,0xdeadbeef)+b''.join(v.to_bytes(3,'big',signed=True) for v in samples)
    print('1000 RTP/L24 vectors passed')
