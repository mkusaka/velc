#!/usr/bin/env python3
"""Sample ideal nearest values separately from the pinned bit-for-bit gate."""
import math
import struct
import sys
import mpmath as mp

mp.mp.dps=112
fmt=struct.Struct("<QQIHHHHI")
all_count=[0,0]; exact=[0,0]; worst=[0,0]
for i, row in enumerate(iter(lambda: sys.stdin.buffer.read(fmt.size), b"")):
    x,y,mx,_,cw,_,api,zero=fmt.unpack(row)
    assert zero==0 and api in (0,1)
    if i%47 or mx&0xe040 or cw&0xc00:
        continue
    out_f,in_i = ("<f","<I") if api else ("<d","<Q")
    value=struct.unpack(out_f,struct.pack(in_i,x))[0]
    # Stay clear of overflow/underflow and poles in this independent
    # accuracy diagnostic; strict matching includes all those cases.
    limit=30 if api else 100
    if not math.isfinite(value) or not 1e-50<abs(value)<limit or (value<0 and value==math.trunc(value)):
        continue
    truth=mp.gamma(mp.mpf(value))
    assert mp.isfinite(truth)
    cap=mp.mpf("1e36" if api else "1e300")
    if not 1/cap<abs(truth)<cap:
        continue
    estimate=struct.unpack(in_i,struct.pack(out_f,float(truth)))[0]
    # Recheck the neighbors against the high-precision value to avoid
    # double rounding in the initial host conversion for binary32.
    def nearest_key(bits):
        f=struct.unpack(out_f,struct.pack(in_i,bits))[0]
        return abs(mp.mpf(f)-truth), bits&1
    encoded=min(range(estimate-1,estimate+2),key=nearest_key)
    assert (encoded>>(31 if api else 63)) == (y>>(31 if api else 63))
    all_count[api]+=1
    exact[api]+=encoded==y
    worst[api]=max(worst[api],abs(y-encoded))
assert all(n>25 for n in all_count)
print('PASS independent moderate finite gamma oracle (sampled, not an accuracy bound)')
for api in (0,1):
    print('binary'+str(32 if api else 64),all_count[api],exact[api],worst[api])
