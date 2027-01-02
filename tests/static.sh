#!/usr/bin/env bash
# Exactly one C object per input. Link and run it twice with different runtimes.
set -euo pipefail
source "$(dirname "$0")/../tools/env.sh"
cd "$ROOT"
core=${1:-target/velc}
musl="$MUSL_PREFIX/bin/musl-gcc"
# One part, or each of them by itself: a failure does not hide the others.
modules="alloc stdio intparse streams posix linux sync getopt dirfd ctype sort integer net timing paths sigmask env dirlife unlocked buffer seek lines fsmeta vector civil jump math round timezone fnmatch temp decomp msg readbuf scan mb sigwait float process fpos fenv wide locale execpath pattr thread_meta identity spawn rng procfd strftime accounts sqrt trig32 float32 trig exp fmod event popen regex regex_cross tmpfile wmem float_sticky wctype atan pow log scale termios netdb fsstat search avl random legacyip iconv"
if (( $# < 3 )); then
    failed=()
    for part in map-reuse $modules rest; do
        bash tests/static.sh "$core" "${2:-auto}" "$part" || failed+=("$part")
    done
    if (( ${#failed[@]} )); then echo "failed parts: ${failed[*]}" >&2; exit 1; fi
    exit 0
fi
# Not in /tmp: in a container that is an overlay, which appends in spite of
# RWF_NOAPPEND.
mkdir -p target
scratch=$(mktemp -d "$ROOT/target/static-XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
case $3 in
    map-reuse) bash tests/allocator-map-reuse/check.sh "$core" "$2"; exit ;;
    rest) modules= ;;
    *) [[ " $modules " == *" $3 "* ]]; modules=$3 ;;
esac
for module in $modules; do
    out="target/tests/${core##*/}-$module"
    # The all-record civil time case writes 149 MB per executable; keep
    # the compared payloads in this run's disposable scratch tree.
    if [[ $module == civil || $module == timezone || $module == mb || $module == strftime ]]; then out="$scratch/$module"; fi
    mkdir -p "$out"
    "$musl" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -fstack-protector-all \
        -c "tests/$module/smoke.c" -o "$out/smoke.o"
    if [[ $module == posix ]]; then
        "$musl" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie \
            -c tests/posix/legacy.c -o "$out/legacy.o"
        "$musl" -static -no-pie "$out/legacy.o" -o "$out/legacy-musl"
        ld -static -z noexecstack "$core/crt1.o" "$out/legacy.o" "$core/libvelc.a" -o "$out/legacy-velc"
        for impl in musl velc; do
            timeout -k 2 8 "$out/legacy-$impl" >"$out/legacy-$impl.out"
        done
        cmp "$out/legacy-musl.out" "$out/legacy-velc.out"
    fi
    inputs=("$out/smoke.o")
    if [[ $module == jump ]]; then
        cc -c tests/jump/registers.S -o "$out/registers.o"
        inputs+=("$out/registers.o")
    fi
    wraps=(); loads=()
    case "$module" in
        netdb) wraps=(--wrap=malloc --wrap=calloc) ;;
        search) wraps=(--wrap=calloc) ;;
        avl) wraps=(--wrap=malloc) ;;
        accounts) wraps=(--wrap=fopen --wrap=__nscd_query --wrap=realloc) ;;
        env) wraps=(--wrap=malloc --wrap=realloc) ;;
        temp) wraps=(--wrap=open --wrap=mkdir) ;;
        lines) wraps=(--wrap=realloc) ;;
        paths) wraps=(--wrap=malloc) ;;
        locale) loads=(--defsym=__velc_malloc=locale_allocate --defsym=__velc_free=locale_release) ;;
        dirlife) wraps=(--wrap=close --wrap=lseek --wrap=free) ;;
    esac
    wrappers=()
    for wrap in "${wraps[@]}"; do wrappers+=("-Wl,$wrap"); done
    "$musl" -static -no-pie "${wrappers[@]}" -o "$out/musl" "${inputs[@]}"
    ld -static -z noexecstack "${wraps[@]}" "${loads[@]}" -Map="$out/velc.map" -o "$out/velc" "$core/crt1.o" "${inputs[@]}" "$core/libvelc.a"
    test -z "$(nm -u "$out/velc")"
    if readelf -lW "$out/velc" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
    readelf -h "$out/velc" | grep -Eq 'Type:.*EXEC'
    obj=$module
    if [[ $module == float_sticky ]]; then obj=stdio; fi
    if [[ $module == ctype || $module == sort || $module == integer ]]; then obj=velc; fi
    case "$module" in
        streams|unlocked|buffer|seek|lines|readbuf|float|fpos|popen) obj=stdio ;;
        regex_cross) obj=regex ;;
        legacyip) obj=net ;;
        locale) obj=mb ;;
        math|round|fnmatch|decomp|wide) obj=velc ;;
        dirlife) obj=dirfd ;;
        timing) obj=posix ;;
        jump|rng|sigmask|sigwait|sync) obj=velc_c ;;
        atan|exp|fenv|float32|fmod|log|paths|pattr|pow|scale|sqrt|trig|trig32|wmem) obj=velc_c ;;
    esac
    if [[ $module == alloc ]]; then obj=velc_alloc; fi
    declare -A member=([rng]=rand.o [sync]=pthread_rwlock_destroy.o [atan]=atan.o [trig]=sin.o [trig32]=sinf.o)
    grep -Fq "$core/libvelc.a($obj-${member[$module]-}" "$out/velc.map"
    if [[ $module == mb || $module == strftime || $module == civil || $module == timezone ]]; then
        receipt="target/tests/${core##*/}-scratch-receipts"
        mkdir -p "$receipt"
        if [[ $module == mb ]]; then python3 -B tests/mb/compare-negative.py; fi
        stdout_bytes=$(python3 tests/mb/compare.py "$module" "$(realpath "$out/musl")" \
            "$(realpath "$out/velc")" "$receipt/$module.txt")
    else
    for impl in velc musl; do
        extra=()
        if [[ $module == streams ]]; then extra+=("$scratch/$impl.dat"); fi
        input=/dev/null
        if [[ $module == unlocked ]]; then
            extra+=("$scratch/unlocked-$impl.dat")
            input="$scratch/first"
            printf A >"$input"
        fi
        expected=0
        case "$module" in
            process) expected=39 ;;
            execpath) expected=41 ;;
            pattr) expected=42; extra+=(default) ;;
            thread_meta|identity) expected=50 ;;
            spawn) expected=47 ;;
            strftime) expected=40 ;;
            procfd) expected=49 ;;
            accounts) expected=50 ;;
            iconv) expected=61 ;;
            random) expected=59 ;;
            search) expected=57 ;;
            fsstat) expected=56 ;;
            termios) expected=55 ;;
            pow) expected=54 ;;
            wctype) expected=53 ;;
            tmpfile) expected=51 ;;
            event) expected=57 ;;
            fpos) extra+=("$scratch/$impl-fpos") ;;
            msg) expected=36 ;;
            sigwait) expected=49 ;;
            readbuf) extra+=("$scratch/$impl-readbuf") ;;
            seek) extra+=("$scratch/$impl-seek-a" "$scratch/$impl-seek-b") ;;
            lines) extra+=("$scratch/$impl-lines") ;;
            fsmeta|vector)
                mkdir "$scratch/$module-$impl"
                extra+=("$scratch/$module-$impl")
                if [[ $module == vector ]]; then expected=32; else expected=31; fi ;;
            civil) extra+=(records); expected=31 ;;
            temp) mkdir "$scratch/temp-$impl"; extra+=("$scratch/temp-$impl" positive); expected=33 ;;
            timezone) expected=32 ;;
            jump) expected=48 ;;
        esac
        if [[ $module == posix ]]; then
            mkdir "$scratch/$impl"
            extra+=("$scratch/$impl")
            expected=26
        fi
        if [[ $module == linux ]]; then
            mkdir "$scratch/$module-$impl"
            extra+=("$scratch/$module-$impl")
            expected=27
        fi
        if [[ $module == dirfd ]]; then
            mkdir "$scratch/$module-$impl"
            extra+=("$scratch/$module-$impl")
            expected=28
        fi
        if [[ $module == sync ]]; then expected=28; fi
        if [[ $module == net ]]; then expected=29; fi
        if [[ $module == sigmask ]]; then expected=47; fi
        if [[ $module == dirlife ]]; then expected=30; mkdir "$scratch/dirfd-$impl"; extra+=("$scratch/dirfd-$impl"); fi
        rc=0
        launch=()
        environment=(BOOT_TEST=fixture)
        if [[ $module == accounts ]]; then
            mkdir "$scratch/$module-$impl"
            cp tests/accounts/synthetic-* "$scratch/$module-$impl/"
            launch=(env -C "$scratch/$module-$impl")
        elif [[ $module == spawn || $module == procfd || $module == tmpfile ]]; then
            mkdir "$scratch/$module-$impl"
            launch=(env -C "$scratch/$module-$impl")
        elif [[ $module == fsstat ]]; then
            mkdir "$scratch/$module-$impl"
            launch=(env -C "$scratch/$module-$impl")
        elif [[ $module == execpath ]]; then
            mkdir "$scratch/execpath-$impl"
            launch=(env -C "$scratch/execpath-$impl")
        elif [[ $module == locale || $module == strftime ]]; then
            environment+=(LC_ALL=C)
        fi
        timeout 10 env -i "${environment[@]}" "${launch[@]}" "$(realpath "$out/$impl")" "${extra[@]}" <"$input" > "$out/$impl.stdout" 2> "$out/$impl.stderr" || rc=$?
        if [[ $rc != "$expected" ]]; then
            printf 'failed: %s/%s status %s, expected %s\n' "$module" "$impl" "$rc" "$expected" >&2
            exit 1
        fi
    done
    cmp "$out/musl.stdout" "$out/velc.stdout"
    cmp "$out/musl.stderr" "$out/velc.stderr"
    fi
    case "$module" in
        float_sticky)
            test "$(wc -l <"$out/velc.stdout")" -eq 960
            echo 'PASS binary64 hex sticky: 960 masked status/control comparisons' ;;
        termios)
            grep -q '0288927a4ed5f395' "$out/velc.stdout"
            echo 'PASS termios: native PTY, modes and exhaustive native 16-bit speed input cases' ;;
        wmem)
            grep -Fxq "wmem 262852 checks 41326ce91ff52055" "$out/velc.stdout"
            echo "PASS wmem: 262852 same-object native signed wide-memory observations";;
        event)
            echo "PASS event descriptors: private epoll/eventfd and timer delivery, short read, close and errno" ;;
        accounts)
            if nm "$out/musl" | awk '$NF == "__nscd_query" {found=1} END {exit !found}'; then
                echo "accounts fixture linked a real cache query" >&2; exit 1
            fi
            bash tests/usershell/check.sh "$core" "$MUSL_PREFIX"
            echo 'PASS accounts: synthetic passwd/group rows, native layout, bounded output and no host database' ;;
        scale)
            test "$(wc -l < "$out/velc.stdout")" = 51872
            bash tests/scale/owned.sh tests/scale/smoke.c "$out/owned" "$core" "$MUSL_PREFIX"
            bash tests/scale/oracle.sh tests/scale/oracle.sha256 "$out/oracle" "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test" ;;
        atan)
            test "$(wc -l < "$out/velc.stdout")" = 84528
            bash tests/atan/owned.sh tests/atan/smoke.c "$out/owned" "$core" "$MUSL_PREFIX" ;;
        sqrt)
            grep -Fxq 'sqrtdiff 161600 calls digest aff9d609eb30d50f' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/sqrt.so" -u sqrt -u sqrtf "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/sqrt/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/sqrt.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS sqrt: 161600 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        trig32)
            grep -Fxq 'f32strict 2432896 calls digest cc1453c19535fb4d' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/trig32.so" -u sinf -u cosf -u tanf -u sincosf "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/trig32/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/trig32.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS trig32: 2432896 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        float32)
            grep -Fxq 'f32strict 2432896 calls digest 812504e0ee50c32d' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/float32.so" -u expf -u exp2f -u logf -u powf "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/float32/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/float32.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS float32: 2432896 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        log)
            grep -Fxq 'logdiff 267744 calls digest 550529b5dcc9de47' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/log.so" -u log "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/log/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/log.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS log: 267744 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        trig)
            grep -Fxq 'trigstrict 2445568 calls digest bd6c1defb79ed517' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/trig.so" -u sin -u cos -u tan -u sincos "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/trig/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/trig.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS trig: 2445568 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        exp)
            grep -Fxq 'expdiff 257504 calls digest ca9b43d92f245dfe' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/exp.so" -u exp -u exp2 "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/exp/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/exp.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS exp: 257504 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        fmod)
            grep -Fxq 'fmoddiff 240000 calls digest f4c7fd91e9c9dae5' "$out/velc.stdout"
            ld -shared -Bsymbolic-functions -z noexecstack -z defs -o "$out/fmod.so" -u fmod -u fmodf "$core/libvelc.a"
            "$musl" -std=c11 -DSHARED -O2 -fno-builtin -Wall -Wextra -Werror tests/fmod/smoke.c -o "$out/pair"
            "$MUSL_SO" "$out/pair" "$(realpath "$out/fmod.so")" "$MUSL_SO" > "$out/pair.stdout"
            cmp "$out/musl.stdout" "$out/pair.stdout"
            echo 'PASS fmod: 240000 exact per-call observations of native bits, MXCSR/x87 flags and owner identity' ;;
        procfd)
            echo 'PASS process/fd: isolated flock, read-only or rejected priority, private pty and vfork self-exec' ;;
        strftime)
            test "$stdout_bytes" = 303849000
            echo 'PASS strftime: 303849000 exact C-locale record bytes and guard boundaries' ;;
        rng)
            "$musl" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -DCONCURRENT -c tests/rng/smoke.c -o "$out/threads.o"
            ld -static -z noexecstack -o "$out/threads" "$core/crt1.o" "$out/threads.o" "$core/libvelc.a"
            timeout 5 "$out/threads" >"$out/threads.stdout"
            cmp "$out/musl.stdout" "$out/threads.stdout"
            echo 'PASS RNG: paired deterministic streams and native threaded recurrence' ;;
        identity)
            rc=0
            timeout 5 env -i LC_ALL=C "$out/velc" threaded || rc=$?
            test "$rc" = 50
            bash tests/getresid/check.sh "$core" "$MUSL_PREFIX"
            echo 'PASS identity wrappers: invalid-only paired kernel effects and rejection after native thread creation' ;;
        spawn)
            "$musl" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c tests/spawn/flags.c -o "$out/flags.o"
            ld -static -z noexecstack -o "$out/flags-velc" "$core/crt1.o" "$out/flags.o" "$core/libvelc.a"
            "$musl" -static -no-pie "$out/flags.o" -o "$out/flags-musl"
            for library in musl velc; do
                # The same argv[0] for both.
                ln -sf "flags-$library" "$out/flags-program"
                timeout 20 env -i LC_ALL=C PATH=/usr/bin:/bin "$out/flags-program" >"$out/flags-$library.out"
            done
            cmp "$out/flags-musl.out" "$out/flags-velc.out"
            echo 'PASS spawn: same-object actions, attribute flags, errno and error publication' ;;
        locale)
            test "$(tail -c8 "$out/velc.stdout" | od -An -tu8 | tr -d '[:space:]')" = 2793
            timeout 5 env -i LC_ALL=C "$out/velc" negative
            for control in 1:44 2:39; do
                rc=0
                timeout 5 env -i LC_ALL=C "$out/velc" negative "${control%:*}" || rc=$?
                test "$rc" = "${control#*:}"
                echo "locale without failure ${control%:*}: exit $rc"
            done
            echo 'PASS built-in locales: 2793 paired records plus unsupported names rejected' ;;
        pattr)
            for variant in custom capped; do
                size=262144
                if [[ $variant == capped ]]; then size=16777216; fi
                "$musl" -static -no-pie -Wl,-z,stack-size="$size" -o "$out/musl-$variant" "$out/smoke.o"
                ld -static -z noexecstack -z stack-size="$size" -o "$out/velc-$variant" "$core/crt1.o" "$out/smoke.o" "$core/libvelc.a"
                test -z "$(nm -u "$out/velc-$variant")"
                if readelf -lW "$out/velc-$variant" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
                for impl in musl velc; do
                    rc=0; timeout 5 env -i "$out/$impl-$variant" "$variant" || rc=$?
                    test "$rc" = 42
                done
            done
            bash tests/attr-identities/check.sh "$core" "$MUSL_PREFIX"
            echo 'PASS pthread attributes: empty, custom and capped GNU_STACK requests' ;;
        jump)
            grep -Fxq 'guarded jump contexts and masks passed' "$out/velc.stdout"
            # Drain the enlarged symbol table so pipefail doesn't turn a match into SIGPIPE.
            readelf -Ws "$core/velc_c.o" | grep -E 'FUNC +GLOBAL +HIDDEN +[0-9]+ +__sigsetjmp_tail$' >/dev/null ;;
        temp)
            for impl in velc musl; do
                denied="$scratch/temp-$impl-denied"
                mkdir "$denied"
                status=0
                timeout 8 env -i "$out/$impl" "$denied" "$impl" >"$out/$impl-denied.out" || status=$?
                test "$status" = 34
                test -z "$(ls -A "$denied")"
            done
            cmp "$out/musl-denied.out" "$out/velc-denied.out"
            status=0
            timeout 8 env -i "$out/velc" "$scratch/temp-velc-denied" flags >"$out/flags.out" || status=$?
            test "$status" = 35
            echo 'PASS temporary creation: exclusive open, suffix frame, collision bound, entropy denial, anonymous-flag rejection' ;;
        timezone)
            for side in musl velc; do
                bad=0; timeout 5 env -i "$out/$side" bad >"$out/$side-bad.out" || bad=$?
                test "$bad" = 33
            done
            test -s "$out/velc-bad.out"
            cmp "$out/musl-bad.out" "$out/velc-bad.out"
            for side in musl velc; do
                leap=0; timeout 5 env -i "$out/$side" leap >"$out/$side-leap.out" || leap=$?
                test "$leap" = 34
                test "$(wc -c <"$out/$side-leap.out")" -eq 816
            done
            cmp "$out/musl-leap.out" "$out/velc-leap.out"
            echo 'PASS POSIX TZ: 26 explicit rules, 541866 calls, leap-February boundaries and text that is not a rule' ;;
        fnmatch)
            python3 - "$out/velc.stdout" <<'PYMATCH'
import sys
from pathlib import Path
data=Path(sys.argv[1]).read_bytes()
at=0
pairs=0
while at<len(data):
    pattern=data.index(0,at)
    name=data.index(0,pattern+1)
    at=name+1+32
    pairs+=1
if at!=len(data) or pairs*32!=2002656:
    raise SystemExit("bad fnmatch fixture")
print("PASS fnmatch: 2002656 C-byte matches across all 32 flag combinations")
PYMATCH
            ;;
        float)
            for side in musl velc; do timeout 20 "$out/$side" --negative >"$out/$side-long.out"; done
            diff "$out/musl-long.out" "$out/velc-long.out"
            echo 'PASS binary64 formatted output: 14960 paired conversions, mixed spill and precision bounds' ;;
        mb)
            echo 'PASS multibyte: 9892625 C and C.UTF-8 observations' ;;
        scan)
            python3 - "$out/velc.stdout" <<'PYSCAN'
from pathlib import Path
import sys
words=memoryview(Path(sys.argv[1]).read_bytes()).cast("Q")
at=rows=0
while at<len(words):
    for _ in range(2):
        while at<len(words) and words[at]!=0:
            at+=1
        at+=1
    at+=37
    rows+=1
if at!=len(words) or rows!=12663:
    raise SystemExit("incomplete sscanf matrix")
print("PASS sscanf: 12663 exact byte and numeric cases")
PYSCAN
            bash tests/file-scan/check.sh "$core" "$MUSL_PREFIX"
            bash tests/file-scan/upstream.sh "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test"
            bash tests/file-scan-float/check.sh "$core" "$MUSL_PREFIX"
            bash tests/file-scan-float/upstream.sh "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test"
            ;;
        wide)
            test "$(tail -c8 "$out/velc.stdout" | od -An -tu8 | tr -d '[:space:]')" = 268882
            echo 'PASS wide: 268882 checked observations' ;;
        fenv)
            grep -Fxq 'fenvdiff 393216 states digest 8a2264d401d36399' "$out/velc.stdout" ;;
        decomp)
            grep -Fxq 'decompdiff 1200000 calls digest 2991ea464bbb2f96' "$out/velc.stdout" ;;
        round)
            grep -Fxq 'rounddiff 969600 calls digest a4db61b15f6caab3' "$out/velc.stdout" ;;
        math)
            grep -Fxq 'bitdiff 1024200 calls digest 3b16133c11e8731b' "$out/velc.stdout" ;;
        civil)
            echo 'PASS UTC conversion: 332216 complete records, normalized calendar and time fields' ;;
        seek)
            for side in musl velc; do timeout 5 "$out/$side" --flush-fault >"$out/$side-fault.out"; done
            diff "$out/musl-fault.out" "$out/velc-fault.out" ;;
        lines)
            for side in musl velc; do timeout 5 "$out/$side" "$scratch/line-fault" fault >"$out/$side-fault.out"; done
            diff "$out/musl-fault.out" "$out/velc-fault.out" ;;
        fsmeta)
            # Validate emitted selection, never invoke the global sync operation.
            objdump -d --disassemble=sync "$core/fsmeta.o" > "$out/writeback.txt"
            grep -Fq '$0xa2,%eax' "$out/writeback.txt"
            grep -Fq syscall "$out/writeback.txt" ;;
    esac
    if [[ $module == getopt ]]; then
        test "$(wc -c < "$out/velc.stdout")" = 22506136
        test "$(wc -c < "$out/velc.stderr")" = 7177
        printf 'PASS getopt: 13000 seeded argv, permutation, long option and stderr cases\n'
    fi
    if [[ $module == paths ]]; then
        test "$(tail -c8 "$out/velc.stdout" | od -An -tu8 | tr -d " ")" = 24076
    fi
    if [[ $module == net ]]; then
        grep -Fq 'address digest: 3d54b69cd7f4a645' "$out/velc.stdout"
        echo 'PASS network: socketpair and TCP/UDP loopback, checked IP formatting and guard digest'
    fi
    if [[ $module == integer ]]; then
        test "$(tail -c8 "$out/velc.stdout" | od -An -tu8 | tr -d " ")" = 724909
        printf 'PASS integer ABI: 724909 division, magnitude, bit-scan and swab results\n'
    fi
    if [[ $module == intparse ]]; then
        test "$(wc -c < "$out/velc.stdout")" -eq $(((423945 + 1) * 24))
        test "$(tail -c24 "$out/velc.stdout" | od -An -tu8 -N8 | tr -d " ")" = 423945
        printf 'PASS integer conversions: 423945 aligned return/end-pointer/errno records\n'
    fi
    if [[ $module == netdb ]]; then
      for side in musl velc; do timeout 20 "$out/$side" --negative >"$out/$side-flags.out"; done
      diff "$out/musl-flags.out" "$out/velc-flags.out"
      bash tests/netdb/local-check.sh "$(realpath "$core")" "$musl"
      bash tests/netdb/owned.sh tests/netdb/smoke.c "$out/owned" "$core" "$MUSL_PREFIX"
    fi
    if [[ $module == stdio ]]; then
      "$out/velc" --negative
      bash tests/default-stdio/check.sh "$core" "$MUSL_PREFIX"
      bash tests/stdio-ext/check.sh "$core" "$MUSL_PREFIX"
      bash tests/scan-count/check.sh "$core" "$MUSL_PREFIX"
      bash tests/psignal/check.sh "$core" "$MUSL_PREFIX"
      bash tests/account-output/check.sh "$core" "$MUSL_PREFIX"
      bash tests/host-error/check.sh "$core" "$MUSL_PREFIX"
      bash tests/close-detach/check.sh "$core" "$MUSL_PREFIX"
      bash tests/scan-alloc/check.sh "$core" "$MUSL_PREFIX"
      bash tests/scan-wide-alloc/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide-scan-alloc/check.sh "$core" "$MUSL_PREFIX"
      bash tests/stdio-compat/check.sh "$core" "$MUSL_PREFIX"
      bash tests/seek-identity/check.sh "$core" "$MUSL_PREFIX"
      bash tests/cookie/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wmemstream/check.sh "$core" "$MUSL_PREFIX"
      bash tests/err/check.sh "$core" "$MUSL_PREFIX"
      bash tests/fgetln/check.sh "$core" "$MUSL_PREFIX"
      bash tests/fgets-batch/check.sh "$core"
      bash tests/freopen/check.sh "$core" "$MUSL_PREFIX"
      bash tests/bulk-write/check.sh "$core" "$MUSL_PREFIX"
      bash tests/stream-fast/check.sh "$core" "$MUSL_PREFIX"
      bash tests/memstream/check.sh "$core" "$MUSL_PREFIX"
      bash tests/swprintf/check.sh "$core" "$MUSL_PREFIX"
      bash tests/swprintf/upstream.sh "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test"
      bash tests/wide-file/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide-file/upstream.sh "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test"
      bash tests/fwprintf/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide80/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide-positional/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide-scan/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide-scan-lazy/check.sh "$core" "$MUSL_PREFIX"
      bash tests/wide-scan/upstream.sh "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test"
      bash tests/memstream/upstream.sh "$core" "$MUSL_PREFIX" "$VELC_REFS/libc-test"
    fi
    if [[ $out != "$scratch/$module" ]]; then stdout_bytes=$(wc -c < "$out/velc.stdout"); fi
    printf 'PASS static %s: exact output vs musl (%s bytes stdout) and archive binding\n' "$module" "$stdout_bytes"
done
if [[ $3 != rest ]]; then exit 0; fi
# Failures and short progress: the same object with musl and with velc.
out="target/tests/$(basename "$core")-streams"
"$musl" -std=c11 -Wall -Wextra -Werror -O2 -fno-pie -fno-builtin -fstack-protector-all \
    -c tests/streams/faults.c -o "$out/faults.o"
"$musl" -static -no-pie -Wl,--wrap=malloc -o "$out/faults-musl" "$out/faults.o"
ld -static -z noexecstack --wrap=malloc \
    -Map="$out/faults.map" -o "$out/faults" "$core/crt1.o" "$out/faults.o" "$core/libvelc.a"
grep -Fq "$core/libvelc.a(stdio-" "$out/faults.map"
test -z "$(nm -u "$out/faults")"
if readelf -lW "$out/faults" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
"$out/faults-musl" "$scratch/faults.dat" >"$out/faults-musl.txt"
"$out/faults" "$scratch/faults.dat" >"$out/faults.txt"
diff "$out/faults-musl.txt" "$out/faults.txt"
echo 'PASS stdio failures: no memory, signals, parts, EIO, a full device and a size limit as with musl'
out="target/tests/$(basename "$core")-stdio"
"$musl" -std=c11 -Wall -Wextra -Werror -O2 -fno-pie -fno-builtin -fstack-protector-all \
    -c tests/stdio/allocated.c -o "$out/allocated.o"
"$musl" -static -no-pie -o "$out/allocated-musl" "$out/allocated.o"
ld -static -z noexecstack -Map="$out/allocated.map" -o "$out/allocated-velc" \
    "$core/crt1.o" "$out/allocated.o" "$core/libvelc.a"
grep -Fq "$core/libvelc.a(stdio-" "$out/allocated.map"
test -z "$(nm -u "$out/allocated-velc")"
"$out/allocated-musl" >"$out/allocated-musl.bin"
"$out/allocated-velc" >"$out/allocated-velc.bin"
cmp "$out/allocated-musl.bin" "$out/allocated-velc.bin"
test "$(wc -c <"$out/allocated-velc.bin")" -eq 165648
echo 'PASS allocated formatting: 165648 exact output bytes, heap/pipe/stack, embedded nul'
out="target/tests/$(basename "$core")-signal"
mkdir -p "$out"
"$musl" -std=gnu17 -O2 -Wall -Wextra -Werror -fno-pie -fno-builtin -fstack-protector-all \
    -c tests/signal/smoke.c -o "$out/smoke.o"
"$musl" -static -no-pie -o "$out/musl" "$out/smoke.o"
ld -static -z noexecstack -Map="$out/velc.map" -o "$out/velc" \
    "$core/crt1.o" "$out/smoke.o" "$core/libvelc.a"
grep -Fq "$core/libvelc.a(velc_c-sigaltstack" "$out/velc.map"
test -z "$(nm -u "$out/velc")"
if readelf -lW "$out/velc" | grep -E 'INTERP|DYNAMIC'; then exit 1; fi
python3 - "$out" <<'PY'
from pathlib import Path
import resource, signal, subprocess, sys
resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
for args, status, output in [
    ([],37,b"signal ABI+delivery passed\n"),
    (["a"],-signal.SIGABRT,b"abort handler\n"),
    (["i"],-signal.SIGABRT,b""),
    (["b"],-signal.SIGABRT,b""),
    (["f"],-signal.SIGABRT,b""),
]:
    def run(impl):
        result=subprocess.run([Path(sys.argv[1])/impl,*args],capture_output=True,timeout=5)
        return result.returncode,result.stdout,result.stderr
    ref=run("musl")
    measured=run("velc")
    if ref[:2] != (status,output) or ref != measured:
        raise SystemExit(f"signal mismatch {args}: {ref} != {measured}")
print("PASS signal delivery: flag roundtrips, alternate stack, four isolated termination controls")
PY
bash tests/signal/xsi-check.sh "$core" "$MUSL_PREFIX"

# The file that tmpfile makes, and its failure without a free descriptor.
out="target/tests/${core##*/}-tmpfile"
"$musl" -O2 -Wall -Wextra -Werror -fno-pie -c tests/tmpfile/fault.c -o "$out/fault.o"
"$musl" -static -no-pie "$out/fault.o" -o "$out/fault-musl"
ld -static -z noexecstack -Map="$out/fault.map" "$core/crt1.o" "$out/fault.o" "$core/libvelc.a" -o "$out/fault-velc"
grep -Fq "$core/libvelc.a(tmpfile-" "$out/fault.map"
test -z "$(nm -u "$out/fault-velc")"
for library in musl velc; do
    timeout 10 "$out/fault-$library" >"$out/fault-$library.out"
done
cmp "$out/fault-musl.out" "$out/fault-velc.out"
echo 'PASS tmpfile: name, mode, flags, errno and failure equal to the reference'
