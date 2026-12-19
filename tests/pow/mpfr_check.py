#!/usr/bin/env python3
"""Independent MPFR secondary reference; only used by tests, not shipped in pow."""
import ctypes as C
import math
from pathlib import Path
import struct
import sys

class MP(C.Structure):
    _fields_=[("precision",C.c_long),("sign",C.c_int),("exponent",C.c_long),("limbs",C.c_void_p)]

lib=C.CDLL("libmpfr.so.6")
lib.mpfr_get_version.restype=C.c_char_p
P=C.POINTER(MP)
lib.mpfr_init2.argtypes=[P,C.c_long]
lib.mpfr_clear.argtypes=[P]
lib.mpfr_set_d.argtypes=[P,C.c_double,C.c_int]
lib.mpfr_pow.argtypes=[P,P,P,C.c_int]
lib.mpfr_get_d.argtypes=[P,C.c_int]
lib.mpfr_get_d.restype=C.c_double
def f(b):return struct.unpack("<d",struct.pack("<Q",b))[0]
def u(x):return struct.unpack("<Q",struct.pack("<d",x))[0]
def ord(b):return (~b)&((1<<64)-1) if b>>63 else b|(1<<63)
vals=[MP() for _ in range(3)]
for x in vals:lib.mpfr_init2(C.byref(x),256)
p,q,t=(C.byref(x) for x in vals)
rows=list(struct.iter_unpack("<5Q",Path(sys.argv[1]).read_bytes()))
assert len(rows)%4==0
stride=len(rows)//4
modes=(0,3,2,1)
print("MPFR",lib.mpfr_get_version().decode(),"precision=256 rounded-mode outputs")
for k,mode in enumerate(modes):
    n=exact=worst=0
    for i,(a,b,result,_flags,_errno) in enumerate(rows[k*stride:(k+1)*stride]):
        if i%7:continue
        x,y=f(a),f(b)
        if not math.isfinite(x) or not math.isfinite(y) or x==0 or (x<0 and not y.is_integer()):continue
        lib.mpfr_set_d(p,x,0);lib.mpfr_set_d(q,y,0)
        lib.mpfr_pow(t,p,q,mode)
        correct=lib.mpfr_get_d(t,mode)
        if not math.isfinite(correct) or not math.isfinite(f(result)) or correct==0:continue
        delta=abs(ord(u(correct))-ord(result))
        n+=1;exact+=delta==0;worst=max(worst,delta)
        if delta>1:raise SystemExit(f"more than one representable step: {k=} {a:x} {b:x} {result:x} {u(correct):x}")
    print(f"mode={mode} finite-nonzero-samples={n} exact={exact} max-distance={worst}")
    assert n>1500
for x in vals:lib.mpfr_clear(C.byref(x))
