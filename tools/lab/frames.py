#!/usr/bin/env python3
"""frames.py OBJECT...: the functions with the largest stack frames."""
import re,subprocess,sys
from collections import Counter
for f in sys.argv[1:]:
    t=subprocess.run(["objdump","-d","--no-show-raw-insn",f],capture_output=True,text=True).stdout
    s=Counter();cur=None
    for l in t.splitlines():
        m=re.match(r"[0-9a-f]+ <(.*)>:",l)
        if m: cur=m[1];continue
        m=re.search(r"\bsub\s+sp, sp, #(0x[0-9a-f]+|\d+)(, lsl #12)?",l)
        if m: s[cur]+=int(m[1],0)*(4096 if m[2] else 1);continue
        m=re.search(r"\bsub\s+\$(0x[0-9a-f]+),%rsp",l)
        if m: s[cur]+=int(m[1],0)
    print("==",f);[print(v,k[-90:]) for k,v in s.most_common(7) if v>500]
