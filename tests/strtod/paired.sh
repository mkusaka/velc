#!/usr/bin/env bash
# Temporary native conversion measurement; never part of the library build.
set -euo pipefail
[[ -s tests/strtod/pair.py && -s tools/env.sh && -s tools/aarch64/check.sh && -s tools/lab/quick.py ]]
if [[ decimal-profile == decimal-profile || decimal-profile == dec80 ]]; then
    [[ -s tests/strtod/decimal-profile.c && -s tests/strtod/decimal-profile.py && -s crates/velc-strtod/src/decimal_workspace.rs ]]
    command -v objdump >/dev/null; command -v nm >/dev/null; command -v gcc >/dev/null
fi
if [[ decimal-profile == mowith ]]; then
    [[ -s tests/gettext-legacy/mo.c && -s tests/aarch64/gaps/run.py && -s tests/aarch64/gaps/catalogs.c && -s tests/aarch64/gaps/translations.c && -s tests/aarch64/locale/run.py ]]
fi
if [[ decimal-profile == scale || decimal-profile == qrem ]]; then
    [[ -s tests/scan-float/differential.c && -s crates/velc-scan/src/real.rs && -s tests/aarch64/quad/strtod.c ]]
    command -v gcc >/dev/null
fi
if [[ decimal-profile == qrem && $(uname -m) == aarch64 ]]; then
    [[ -s tests/strtod/qrem.rs && -s tests/strtod/qrem.c && -s ${VERUS:?}/libvstd.rlib && -s crates/velc-quad/src/soft.rs && -s crates/velc-quad/src/exact.rs ]]
fi
if [[ decimal-profile == count ]]; then
    [[ -s tests/gettext-legacy/negative.sh && -s tests/scan-wide-bytes/matrix.c && -s crates/velc-scan/src/lib.rs ]]
    if [[ $(uname -m) == aarch64 ]]; then
        [[ -x ${VERUS:?}/verus && -s tests/gettext-legacy/mo.c && -s tests/aarch64/gaps/run.py && -s tests/aarch64/gaps/catalogs.c && -s tests/aarch64/gaps/translations.c ]]
        command -v gcc >/dev/null
    fi
fi
if [[ decimal-profile == maps ]]; then test -s tests/strtod/maps.py; fi
if [[ $(uname -m) == aarch64 ]]; then test -s "${SDK:?}/lib/libc.a" && test -s "${MUSL:?}/lib/libc.a" || exit 1; else test -s target/velc/libvelc.a; fi
d=$(mktemp -d)
finish() {
    if [[ -s $d/last ]]; then
        python3 - "$d/last" <<'PY'
from pathlib import Path
import sys
text=Path(sys.argv[1]).read_text(errors='replace')[-3400:]
print('::notice title=check::'+text.replace('%','%25').replace('\r','%0D').replace('\n','%0A'))
PY
    fi
    rm -rf "$d"
}
trap finish EXIT
if [[ $(uname -m) == x86_64 ]]; then
    source tools/env.sh
    export PATH=$PWD/tools/with-crates:$PATH MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
fi
case decimal-profile in
tiny)
    printf '%s\n' '#include <stdlib.h>' '#include <stdio.h>' '#include <errno.h>' '#include <fenv.h>' '#include <string.h>' >"$d/probe.c"
    printf '%s\n' 'int main(void){
        const char *values[]={"1e-4940","-1e-4940","1e-4933","1e-4964","3.36210314311209350626267781732175260e-4932","0x1p-16494"};
        int modes[]={FE_TONEAREST,FE_DOWNWARD,FE_UPWARD,FE_TOWARDZERO};
        for (int j=0;j<4;j++) for(int i=0;i<6;i++){
            if(fesetround(modes[j])||feclearexcept(FE_ALL_EXCEPT))return 1;
            char *end;errno=91;long double x=strtold(values[i],&end);int err=errno,flags=fetestexcept(FE_ALL_EXCEPT);
            unsigned long long w[2];memcpy(w,&x,16);if(*end)return 2;
            printf("%d %d %016llx%016llx errno=%d U%d I%d\n",j,i,w[1],w[0],err,!!(flags&FE_UNDERFLOW),!!(flags&FE_INEXACT));
        }
    }' >>"$d/probe.c"
    for what in musl velc; do
        extra=(); if [[ $what == velc ]]; then extra=("$WORK/run/objs/strtod.o"); fi
        "$MUSL/bin/musl-gcc" -static -O1 -fno-builtin -frounding-math "$d/probe.c" "${extra[@]}" -o "$d/tiny"
        echo "$what" >>"$d/last"; "$d/tiny" >>"$d/last"
    done
    exit 0 ;;
proof)
    verus --crate-type lib --edition 2024 --crate-name velc_strtod --compile -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj -Dwarnings crates/velc-strtod/src/standalone.rs -o "$d/strtod.o" >"$d/proof" 2>&1 || { grep -A14 -E '^(error|thread|failed)' "$d/proof" >"$d/last" || tail -22 "$d/proof" >"$d/last"; exit 1; }
    grep 'verification results' "$d/proof" >"$d/last"
    cmp "$SDK/strtod.o" "$d/strtod.o"; size "$d/strtod.o" >>"$d/last"
    for check in s64-divisor-negative deeper-min-dec80-negative; do bash "tests/strtod/$check.sh" >>"$d/last" 2>&1; done
    exit 0 ;;
esac
base=e12c51e9f865f1e6559ded5865400c02812124eaae4e8679ada1fbbf9e99124b
survey=ac7869c7e740e1eaa2cb4455dc9478c62393be84fa13cf92d77c03a8277ed77c
git fetch --no-tags --depth=1 origin "$base" "$survey"
git archive "$survey":tests/slice-survey bench.c run.py | tar xf - -C "$d"
cp tests/strtod/pair.py "$d/"
if [[ decimal-profile == decimal-profile || decimal-profile == dec80 ]]; then
    cp tests/strtod/decimal-profile.{py,c} "$d/"
    (cd "$d"; python3 decimal-profile.py)
    if [[ decimal-profile == decimal-profile ]]; then exit 0; fi
    export TRIAL=bracket-dec80
fi
if [[ decimal-profile == maps ]]; then
    cp tests/strtod/maps.py "$d/"
    cd "$d"
    python3 maps.py >maps.out
    python3 - <<'PY'
from pathlib import Path
rows=Path('maps.out').read_text().splitlines()
for name in ('fscanf','sscanf'):
    keys=[i for i,r in enumerate(rows) if r.startswith('LINK ') and ' '+name+' v ' in r]
    lines=rows[keys[0]:rows.index('END '+name+' v')]
    s='\n'.join(r for r in lines if r.startswith(('SYM','TOP','CHECK','SECTIONS','LINK','RO','EDGE')))
    for j in range(0,len(s),3600):
        print(f'::notice title={name} {j:05d}::'+s[j:j+3600].replace('%','%25').replace('\n','%0A'))
PY
    exit 0
fi
if [[ decimal-profile == afactors ]]; then
    cp -a "$WORK/run/objs" "$d/objs"
    cp tests/strtod/outer.rs crates/velc-strtod/src/scaled.rs
    python3 tests/strtod/afactors.py "$d"
    exit 0
fi
mkdir "$d/base"; git archive "$base" | tar xf - -C "$d/base"
if [[ $(uname -m) == x86_64 ]]; then
    (cd "$d/base"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
    export BASE=$d/base/target/velc
    size "$BASE"/{strtod,scan}.o "$SDK"/{strtod,scan}.o >"$d/last"
    python3 verification/entries.py x86_64 --check "$SDK/libvelc-units.a" "$SDK/ldso.o" >>"$d/last" 2>&1
    python3 tests/archive/size.py "$MUSL" "$SDK"
    if [[ decimal-profile == mocmp || decimal-profile == mowith ]]; then
        git fetch --no-tags --depth=1 origin ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f
        mkdir "$d/prior-source"
        git archive ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f | tar xf - -C "$d/prior-source"
        (cd "$d/prior-source"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
        export PRIOR=$d/prior-source/target/velc
        cc -nostdinc -isystem abi/musl/include -O2 -fno-builtin -std=c11 -c tests/gettext-legacy/mo.c -o "$d/mo.o"
        printf 'int main(void){return 0;}\n' | cc -x c -c -o "$d/main.o" -
        for lib in "$PRIOR" "$SDK"; do
            ld -static -z noexecstack -o "$d/mo" "$lib/crt1.o" "$d/mo.o" "$lib/libvelc.a"
            "$d/mo" >>"$d/last"
            for root in fscanf sscanf; do
                ld -static -z noexecstack -u "$root" -o "$d/link" "$lib/crt1.o" "$d/main.o" "$lib/libvelc.a"
                size "$d/link" >>"$d/last"
                nm -SC "$d/link" | grep -E ' memcmp$|__mo_lookup$|Mo>::translation' >>"$d/last" || true
            done
        done
    fi
    if [[ decimal-profile == count || decimal-profile == scale || decimal-profile == qrem || decimal-profile == dec80 || decimal-profile == bound ]]; then
        git fetch --no-tags --depth=1 origin ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f
        mkdir "$d/prior-source"
        git archive ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f | tar xf - -C "$d/prior-source"
        (cd "$d/prior-source"; python3 tools/lab/quick.py; bash tools/quick-build.sh default)
        export PRIOR=$d/prior-source/target/velc
        size "$PRIOR/scan.o" "$PRIOR/strtod.o" >>"$d/last"
        sha256sum "$BASE/scan.o" "$PRIOR/scan.o" "$SDK/scan.o" >>"$d/last"
        if [[ decimal-profile == qrem ]]; then
            sha256sum "$PRIOR/strtod.o" "$SDK/strtod.o" >>"$d/last"
            cmp "$PRIOR/strtod.o" "$SDK/strtod.o"
            cmp "$PRIOR/scan.o" "$SDK/scan.o"
        fi
    fi
    if [[ decimal-profile == compare4 ]]; then
        git fetch --no-tags --depth=1 origin 3a3cacfa5c7afb80c932f5f1aa9c3e904f6a8e0df2c485e3467c8958a1b875a9
        mkdir "$d/prior-source"
        git archive 3a3cacfa5c7afb80c932f5f1aa9c3e904f6a8e0df2c485e3467c8958a1b875a9 crates/velc-strtod | tar xf - -C "$d/prior-source"
        cp -a "$SDK" "$d/prior"; export PRIOR=$d/prior TRIAL=bracket-final
        rustc --crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj -Dwarnings --extern vstd="$VERUS_DIR/libvstd.rlib" -Ldependency="$VERUS_DIR" "$d/prior-source/crates/velc-strtod/src/standalone.rs" -o "$PRIOR/strtod.o"
        python3 tools/split_unit.py "$PRIOR/libvelc.a" $(ar t "$PRIOR/libvelc-units.a" | awk -v p="$PRIOR/" '{print p $0}')
        size "$PRIOR/strtod.o" >>"$d/last"
        sha256sum "$BASE/scan.o" "$SDK/scan.o" "$PRIOR/strtod.o" >>"$d/last"
    fi
    if [[ decimal-profile == xpin ]]; then
        for phase in after before; do
            if [[ $phase == before ]]; then cp tests/strtod/pre_stage3.rs crates/velc-strtod/src/scaled.rs; fi
            rustc --crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj -Dwarnings --extern vstd="$VERUS_DIR/libvstd.rlib" -Ldependency="$VERUS_DIR" crates/velc-strtod/src/standalone.rs -o "$d/$phase.o"
            objdump -drC "$d/$phase.o" | tail -n+4 >"$d/$phase.dump"
        done
        sha256sum "$SDK/strtod.o" "$d/after.o" "$d/before.o" "$d/after.dump" "$d/before.dump" >>"$d/last"
        if cmp -s "$d/after.dump" "$d/before.dump"; then echo 'identical disassembly and relocations' >>"$d/last"; else diff -u "$d/before.dump" "$d/after.dump" | head -16 >>"$d/last" || true; fi
    fi
    if [[ decimal-profile == xstage ]]; then
        cp -a "$SDK" "$d/current"
        SDK=$BASE python3 tests/strtod/xstage.py "$d"
        exit 0
    fi
else
    (cd "$d/base"; tools/aarch64/check.sh "$d/old" "$REFS" "$VERUS" library)
    export BASE=$d/old/sdk/lib
    size "$d/old/objs/strtod.o" "$d/old/objs/scan.o" "$WORK/run/objs/strtod.o" "$WORK/run/objs/scan.o" >"$d/last"
    if [[ decimal-profile == mocmp || decimal-profile == mowith ]]; then
        git fetch --no-tags --depth=1 origin ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f
        mkdir "$d/prior-source"
        git archive ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f | tar xf - -C "$d/prior-source"
        (cd "$d/prior-source"; tools/aarch64/check.sh "$d/prior" "$REFS" "$VERUS" library)
        export PRIOR=$d/prior/sdk/lib
        size "$d/prior/objs/strtod.o" "$d/prior/objs/scan.o" >>"$d/last"
        sha256sum "$d/prior/objs/scan.o" "$WORK/run/objs/scan.o" >>"$d/last"
        python3 tests/aarch64/gaps/run.py --musl "$MUSL" --velc "$SDK/lib" --out "$d/catalogs.json" --jobs 2 catalogs translations >>"$d/last"
        python3 tests/aarch64/locale/run.py --musl "$MUSL" --velc "$SDK/lib" --out "$d/locale.json" >>"$d/last"
        "$MUSL/bin/musl-gcc" -static -O2 -fno-builtin -std=c11 -c tests/gettext-legacy/mo.c -o "$d/mo.o"
        gcc -static -no-pie -nostdlib -Wl,--build-id=none -o "$d/mo-pin" "$MUSL/lib/crt1.o" "$d/mo.o" -Wl,--start-group "$MUSL/lib/libc.a" -lgcc -lgcc_eh -Wl,--end-group
        "$d/mo-pin" >"$d/pin-output"
        for lib in "$PRIOR" "$SDK/lib"; do
            gcc -static -no-pie -nostdlib -Wl,--build-id=none -o "$d/mo" "$lib/crt1.o" "$d/mo.o" -Wl,--start-group "$lib/libc.a" -lgcc -lgcc_eh -Wl,--end-group
            "$d/mo" >"$d/mo-output"
            cmp "$d/pin-output" "$d/mo-output"
            printf 'MO 6006 hits/18018 misses vs musl: ' >>"$d/last"
            head -1 "$d/mo-output" >>"$d/last"
            printf 'int main(void){return 0;}\n' | cc -x c -c -o "$d/main.o" -
            for root in fscanf sscanf; do
                gcc -static -no-pie -nostdlib -Wl,--build-id=none -Wl,-u,"$root" -o "$d/link" "$lib/crt1.o" "$d/main.o" -Wl,--start-group "$lib/libc.a" -lgcc -lgcc_eh -Wl,--end-group
                size "$d/link" >>"$d/last"
                nm -SC "$d/link" | grep -E ' memcmp$|__mo_lookup$|Mo>::translation' >>"$d/last" || true
            done
        done
    fi
    if [[ decimal-profile == count ]]; then
        git fetch --no-tags --depth=1 origin ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f
        mkdir "$d/prior-source"
        git archive ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f | tar xf - -C "$d/prior-source"
        (cd "$d/prior-source"; tools/aarch64/check.sh "$d/prior" "$REFS" "$VERUS" library)
        export PRIOR=$d/prior/sdk/lib
        size "$d/prior/objs/scan.o" >>"$d/last"
        sha256sum "$d/old/objs/scan.o" "$d/prior/objs/scan.o" "$WORK/run/objs/scan.o" >>"$d/last"
        git fetch --no-tags --depth=1 origin ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f
        mkdir "$d/stage4-source"
        git archive ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f | tar xf - -C "$d/stage4-source"
        (cd "$d/stage4-source"; tools/aarch64/check.sh "$d/stage4" "$REFS" "$VERUS" library)
        sha256sum "$PRIOR/libc.a" >>"$d/last"
        python3 tests/aarch64/gaps/run.py --musl "$MUSL" --velc "$PRIOR" --out "$d/catalogs.json" --jobs 2 catalogs translations >>"$d/last"
        gcc -nostdinc -isystem "$MUSL/include" -O2 -fno-builtin -fno-pie -fno-stack-protector -std=c11 -c tests/gettext-legacy/mo.c -o "$d/mo.o"
        printf 'int main(void){return 0;}\n' | gcc -fno-pie -x c -c -o "$d/main.o" -
        for lib in "$MUSL/lib" "$d/stage4/sdk/lib" "$PRIOR" "$SDK/lib"; do
            link() {
                gcc -static -no-pie -nostdlib -Wl,--build-id=none -o "$d/test" "$lib/crt1.o" "$@" -Wl,--start-group "$lib/libc.a" -lgcc -lgcc_eh -Wl,--end-group
            }
            link "$d/mo.o"
            "$d/test" >"$d/output"
            if [[ $lib == "$MUSL/lib" ]]; then cp "$d/output" "$d/pin"; fi
            cmp "$d/output" "$d/pin"
            printf 'MO 6006 hits/18018 misses %s: ' "$lib" >>"$d/last"
            head -1 "$d/output" >>"$d/last"
            for root in fscanf sscanf; do
                link "$d/main.o" -Wl,-u,"$root"
                size "$d/test" >>"$d/last"
                nm -SC "$d/test" | grep -E ' memcmp$|__mo_lookup$|Mo>::translation' >>"$d/last" || true
            done
        done
        (cd "$d"; SDK="$PRIOR" PRIOR="$d/stage4/sdk/lib" TRIAL=stage5b python3 pair.py)
        export TRIAL=stage6
        PATH="$VERUS:$PATH" bash tests/gettext-legacy/negative.sh >>"$d/last"
    fi
    if [[ decimal-profile == scale || decimal-profile == qrem || decimal-profile == bound ]]; then
        git fetch --no-tags --depth=1 origin ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f
        mkdir "$d/prior-source"
        git archive ad6ce6c176dedadf9f38a5d3fbbde392a7dcbd31591c21dd2946001b5c07ed1f | tar xf - -C "$d/prior-source"
        (cd "$d/prior-source"; tools/aarch64/check.sh "$d/prior" "$REFS" "$VERUS" library)
        export PRIOR=$d/prior/sdk/lib
        size "$d/prior/objs/scan.o" "$d/prior/objs/strtod.o" >>"$d/last"
        sha256sum "$d/prior/objs/scan.o" "$WORK/run/objs/scan.o" >>"$d/last"
        if [[ decimal-profile == qrem ]]; then
            rustc --crate-name remainder_check --edition 2024 --crate-type lib -Cpanic=abort -Copt-level=3 -Ccodegen-units=1 --emit=obj --extern "vstd=$VERUS/libvstd.rlib" -L "dependency=$VERUS" tests/strtod/qrem.rs -o "$d/qrem.o"
            gcc -O2 -fno-builtin tests/strtod/qrem.c "$d/qrem.o" -lm -o "$d/qrem"
            "$d/qrem" >>"$d/last"
        fi
        printf 'int main(void){return 0;}\n' | gcc -fno-pie -x c -c -o "$d/main.o" -
        for lib in "$PRIOR" "$SDK/lib"; do
            gcc -static -no-pie -nostdlib -Wl,--build-id=none -o "$d/test" "$lib/crt1.o" "$d/main.o" -Wl,-u,fscanf -Wl,--start-group "$lib/libc.a" -lgcc -lgcc_eh -Wl,--end-group
            nm -SC "$d/test" | grep -E 'fmod|Div>::div|floatscan::round|::remainder|::real::convert|scale_text' >>"$d/last" || true
        done
    fi
    if [[ decimal-profile == atail || decimal-profile == ahex ]]; then
        cp -a "$WORK/run/objs" "$d/objs"
        python3 tests/strtod/decimal-profile.py "$d"
        exit 0
    fi
fi
cd "$d"
python3 pair.py
