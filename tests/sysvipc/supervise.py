#!/usr/bin/env python3
"""Local test supervisor: remove only exact unreleased IPC_PRIVATE handles reported by this child."""
import ctypes as C
import errno
from pathlib import Path
import subprocess
import sys

exe=Path(sys.argv[1]).resolve()
work=Path(sys.argv[2]).resolve()
log=work/"ipc-journal"
rc=0
try:
    p=subprocess.run([exe],cwd=work,timeout=8)
    rc=p.returncode
finally:
    live=set()
    removed=set()
    if log.is_file():
        for rec in log.read_text().splitlines():
            act,typ,i=rec.split();i=int(i)
            if i<0 or typ not in "qsh":raise SystemExit(202)
            key=typ,i
            if act=="+":live.add(key)
            elif act=="-":live.remove(key);removed.add(key)
            else:raise SystemExit(203)
    if live:
        lib=C.CDLL(None,use_errno=True)
        for typ,i in live:
            if typ=="q": n=lib.msgctl(i,0,None)
            elif typ=="s": n=lib.semctl(i,0,0)
            else:n=lib.shmctl(i,0,None)
            if n and C.get_errno() not in (errno.EINVAL,errno.EIDRM):
                raise OSError(C.get_errno(),f"failed to clean own {typ} handle {i}")
        raise SystemExit(204)
    if rc==58 and (len(removed)!=3 or {x[0] for x in removed}!={"q","s","h"}):
        raise SystemExit(205)
raise SystemExit(rc)
