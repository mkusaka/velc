#!/usr/bin/env python3
"""Bounded synthetic stdin for two independently linked BusyBox executables."""
import argparse
import json
from pathlib import Path
import subprocess as s
import tempfile
P='名前|東京|12.5\n葵||-2.25\n雪|札幌|+4.75e0\n'
U='café ÉCOLE 東京 العربية 😀\náb\n'
cases=[
('unicode-split', r'BEGIN{FS="[|]"; OFS=":"}{print NF,$1,$2,$3+1;sum+=$3}END{printf "%.2f\n",sum}',P),
('unicode-strings', 'NR==1 {print NF,length($1),length($3),length($5); print index($0,"東京"), substr($0,1,5); print tolower($2),toupper($1)}',U),
('unicode-literal', 'NR==1 {print match($0,/東京/),RSTART,RLENGTH; gsub(/東京/,"京"); print $0}',U),
('unicode-dot', 'NR==2 {n=split($0,a,/./); print n; print match($0,/^..$/),RLENGTH; print match($0,/^...$/),RLENGTH; gsub(/./,"."); print $0}',U),
('unicode-class', 'NR==2 {print match($0,/^[[:alpha:]]+$/),RLENGTH; print match($0,/[^[:ascii:]]/),RLENGTH}',U),
('unicode-bracket', 'NR==2 {print match($0,/^[à-ö]/),RLENGTH}',U),
('unicode-empty-sep','NR==2 {n=split($0,a,""); print n,length(a[1]),length(a[2]),length(a[3])}',U),
('numeric-boundary',r'{printf "%s:%.17g:%a\n",$0,$0+0,$0+0}', '9007199254740993\n1e309\n1e-324\n5e-324\n0x1.8p+2\n-0\n2.2250738585072014e-308\n'),
('ascii-regex',r'{if(match($0,/^[[:alpha:]]+([_0-9]+)?$/)) print RSTART,RLENGTH,$0; gsub(/^([A-Z]+)|[[:digit:]]+/,"<&>"); print $0}',"ABC_0123\nabc123\n ABC456\n"),
('dynamic-fs',r'BEGIN{FP=" *, *"; FS=FP; OFS="|"}{ n=split($0,a,FP); print NF,n,a[1],a[2],a[3]; $2=$2+100; print $0; FS=":"}',"x, 7 ,y\nleft:2:end\n"),
('paragraph',r'BEGIN{RS=""; FS=":"}{print NR,NF,$1,$2,$3}',"\nx:1\ny:2\n\nz:3\n"),
('rs-regex',r'BEGIN{RS="[-=]+"; FS=","}{printf "%d:%d:%s:%s\n",NR,NF,$1,$2}',"a,1---b,2==c,3"),
('nul-input',r'{print NR,NF,length($0),$0}',"x\0y\nz\n"),
('replacement',r'{p=sub(/(ab|cd)+/,"[&]"); q=gsub(/[[:digit:]]+/,"{&}"); print p,q,$0}',"abab123cd\nabc456\n"),
]

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("musl", type=Path)
    ap.add_argument("velc", type=Path)
    args = ap.parse_args()
    arms = [args.musl.resolve(strict=True), args.velc.resolve(strict=True)]
    fails = []
    with tempfile.TemporaryDirectory(prefix="velc-awk-") as cwd:
        for locale in ("C", "C.UTF-8"):
            for tag, program, data in cases:
                out = [s.run(["busybox", "awk", program], executable=p, input=data.encode(),
                             env={"LC_ALL": locale}, cwd=cwd, capture_output=True,
                             timeout=3, check=False) for p in arms]
                result = [(r.returncode, r.stdout, r.stderr) for r in out]
                if tag == "unicode-split":
                    expected = (0, "3:名前:東京:13.5\n3:葵::-1.25\n3:雪:札幌:5.75\n15.00\n".encode(), b"")
                elif tag == "unicode-dot":
                    expected = (0, b"4\n0 -1\n1 3\n...\n", b"")
                elif tag == "unicode-bracket":
                    expected = (0, b"1 1\n", b"")
                elif tag == "unicode-class":
                    expected = (1, b"", b"awk: bad regex '[^[:ascii:]]': Unknown character class name\n")
                else:
                    expected = result[0]
                good = result[0] == result[1] == expected
                if not good:
                    fails.append((locale, tag))
                print(json.dumps({"locale": locale, "case": tag, "match": good,
                                  "results": [[r, o.hex(), e.hex()] for r, o, e in result]}))
    if fails:
        raise SystemExit(f"AWK differential failures: {fails}")

if __name__ == "__main__":
    main()
