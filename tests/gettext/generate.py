#!/usr/bin/env python3
"""Independent tiny synthetic GNU MO encoder for these fixtures, public-domain input text."""
import sys,struct
from pathlib import Path
root=Path(sys.argv[1])
def mo(name,endian,header,tag):
    table={b"":header,b"one\0many":tag+b" singular\0"+tag+b" few\0"+tag+b" many",
           b"hello":tag+b" translation", b"item\0items":tag+b" item\0"+tag+b" several\0"+tag+b" all"}
    pairs=sorted(table.items())
    n=len(pairs)
    pos=28+16*n
    entries=[];data=[]
    for i in (0,1):
        for x in pairs:
            s=x[i]+b"\0"
            entries.extend([len(s)-1,pos])
            pos+=len(s)
            data.append(s)
    path=root/name/"C"/"LC_CTYPE"
    path.mkdir(parents=True,exist_ok=True)
    out=struct.pack(endian+"I"*(7+len(entries)),0x950412de,0,n,28,28+8*n,0,0,*entries)
    (path/"fruit.mo").write_bytes(out+b"".join(data))
mo("one","<",b"Content-Type: text/plain; charset=UTF-8\nPlural-Forms: nplurals=3; plural=n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<12 || n%100>14) ? 1 : 2;\n",b"red")
mo("two",">",b"Plural-Forms: nplurals=3; plural=(n==1 ? 0 : n%2 ? 1 : 2);\n",b"blue")
mo("three","<",b"Plural-Forms: nplurals=3; plural=n==1 || (n==0 && 7/(n+1)==7) ? 0 : n%2 ? (n/2-1)%3 : 2;\n",b"green")
