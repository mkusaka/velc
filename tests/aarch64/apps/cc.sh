#!/usr/bin/env bash
# Compiler driver for run.py. It compiles against the reference headers. In
# static mode every link is done twice from the same inputs: against musl, and
# against velc with the suffix ".velc". In dynamic mode the single program
# uses a private interpreter path that run.py switches.
set -euo pipefail
lib=$APP_MUSL/lib
flags=(-nostdinc -isystem "$APP_MUSL/include" -idirafter "$APP_KERNEL")
link=yes shared=no out=a.out sources=no
args=("$@")
for ((i = 0; i < ${#args[@]}; i++)); do
    case ${args[i]} in
        -c | -E | -S | -M | -MM | -print-* | -dump* | --version | -v) link=no ;;
        -r | -nostdlib) exec gcc "${flags[@]}" "$@" ;;
        -shared) shared=yes ;;
        -o) out=${args[i + 1]} ;;
        *.[chSoa]) sources=yes ;;
        -) sources=yes ;;
    esac
done
if [[ $link == no || $sources == no ]]; then exec gcc "${flags[@]}" "$@"; fi
rest=()
for a in "$@"; do
    case $a in
        -lc | -lm | -ldl | -lpthread | -lrt | -lcrypt | -lresolv | -lutil | -static | -pie | -no-pie) ;;
        *) rest+=("$a") ;;
    esac
done
if [[ $APP_MODE == static && $shared == no ]]; then
    gcc "${flags[@]}" -static -no-pie -nostdlib "$lib/crt1.o" "$lib/crti.o" "${rest[@]}" \
        -Wl,--start-group "$lib/libc.a" -lgcc -lgcc_eh -Wl,--end-group "$lib/crtn.o"
    n=()
    for a in "${rest[@]}"; do if [[ $a == "$out" ]]; then n+=("$out.velc"); else n+=("$a"); fi; done
    [[ $out == a.out ]] && n+=(-o a.out.velc)
    exec gcc "${flags[@]}" -static -no-pie -nostdlib "$APP_VELC/crt1.o" "${n[@]}" \
        -Wl,--start-group "$APP_VELC/libc.a" -lgcc -lgcc_eh -Wl,--end-group
fi
if [[ $shared == yes ]]; then
    exec gcc "${flags[@]}" -nostdlib "${rest[@]}" "$lib/libc.so" -lgcc
fi
exec gcc "${flags[@]}" -pie -nostdlib -Wl,--dynamic-linker,"$APP_INTERPRETER" "$lib/Scrt1.o" "$lib/crti.o" \
    "${rest[@]}" "$lib/libc.so" -lgcc -lgcc_eh "$lib/crtn.o"
