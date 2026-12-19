#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in first ctor;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k"
 python3 - "$k" "$d/$k" <<'PY'
from pathlib import Path as P
import sys
k,d=sys.argv[1:];file,old,new=('binding.rs','if existing==0 {next}else{existing}','if next!=0 {next}else{existing}') if k=='first' else ('plugins.rs','Some(count-completed-1)','Some(completed)')
p=P(d)/file;s=p.read_text();assert s.count(old)==1;p.write_text(s.replace(old,new))
PY
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" >"$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Fq 'postcondition not satisfied' "$d/$k.log"
done
echo 'PASS startup chain proof controls: wrong first provider and reversed constructor sequence rejected before object'
