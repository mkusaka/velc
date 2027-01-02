#!/usr/bin/env bash
# Real verifier-negative control. This never touches the source tree.
set -euo pipefail
source "$(dirname "$0")/../tools/env.sh"
cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
python3 verification/boundary.py --negative
mkdir -p target
# Two levels below target/copies, where env.sh links the shared crates.
temp=$(mktemp -d target/copies/control-XXXXXXXX)
trap 'rm -rf -- "$temp"' EXIT
# Keep known file/line failure checks below. A separate receipt records the
# compiler entry, changed source bytes and actual machine-readable verdict.
real_verus=$(type -P verus)
mkdir "$temp/receipts"
verus() { python3 verification/mutation_receipts.py run "$temp" "$real_verus" "$@"; }
mkdir "$temp/crates"
cp -R crates/velc-{ffi,mem,string,ctype,sort,integer,path,bytes,math,fnmatch,mb,lock} "$temp/crates/"
# A unit of one source file that uses the entries of velc-base.
shared_contracts_stub() {
    printf '#![no_std]\nuse velc_base::defined;\nmod %s;\n' "$1" \
        >"$temp/$1/standalone.rs"
}
for fixture in search transfer sort; do
    python3 - "$temp" "$fixture" <<'PY'
from pathlib import Path
import sys
work = Path(sys.argv[1])
for name in ("velc-string/src/verified_find.rs", "velc-mem/src/lib.rs", "velc-sort/src/lib.rs"):
    body=(Path("crates")/name).read_text()
    if name.startswith("velc-sort") and sys.argv[2]=="sort":
        start=body.index("unsafe fn sift(")
        end=body.index("\nspec fn ordered",start)
        sift=body[start:end]
        before="if cmp>=0 {"
        assert sift.count(before)==1
        assert "traced_compare(s,root,largest,Tracked(m.borrow()),Ghost(calls))" in sift
        body=body[:start]+sift.replace(before,before.replace(">=", "<="),1)+body[end:]
    if name.startswith("velc-string") and sys.argv[2]=="search":
        start=body.index("unsafe fn matches(")
        end=body.index("\npub(super) open spec fn zview",start)
        matcher=body[start:end]
        text="return Counted {value:Some(pos), pairs:Ghost(setup+work)};"
        assert matcher.count(text)==1
        body=body[:start]+matcher.replace(text,text.replace("Some(pos)", "None"),1)+body[end:]
    if name.startswith("velc-mem") and sys.argv[2]=="transfer":
        a=body.index('fn moving(')
        b=body.index('fn setting(',a)
        segment=body[a:b]
        marker="\n    c.dst as *mut c_void\n}"
        assert segment.count(marker)==1
        body=body[:a]+segment.replace(marker, "\n    core::ptr::null_mut()\n}")+body[b:]
    (work/"crates"/name).write_text(body)
PY
    if verus --output-json --compile --crate-name velc --crate-type=lib --edition 2021 \
        --emit=obj -C panic=abort -C opt-level=3 -C relocation-model=pic -C codegen-units=1 \
        -C target-cpu=x86-64 -C force-unwind-tables=no \
        "$temp/crates/velc-ffi/src/lib.rs" -o "$temp/$fixture.o" \
        >"$temp/$fixture.json" 2>"$temp/$fixture.stderr"; then
        echo "verifier accepted $fixture negative control" >&2; exit 1
    fi
    test ! -e "$temp/$fixture.o"
    pattern="postcondition not satisfied"
    if [[ $fixture == sort ]]; then pattern="assertion failed"; fi
    grep -q "$pattern" "$temp/$fixture.stderr" || {
        tail -32 "$temp/$fixture.stderr" >&2; exit 1;
    }
    grep -qE 'verified_find.rs|velc-mem/src/lib.rs|velc-sort/src/lib.rs' "$temp/$fixture.stderr"
    printf 'PASS %s intentional verification failure, no emitted object\n' "$fixture"
done
# Additional real proof failures: alter executable logic, not trusted adapters.
for unit in alloc rt base stdio signal sync boot jump ldso ldso_tls dl rng mremap procfd strftime accounts sqrt trig32 float32 trig exp fmod event stdio_perror stdio_popen stdio_wprintf stdio_wprintf_ptr stdio_wide80 stdio_wide_positional stdio_default_readv stdio_fast_waiter stdio_ungetwc accounts_align accounts_colon tmpfile wctype atan pow log netdb termios fsstat search_probe avl pow_mask legacyip ipc random scandir namedsem glob atfork; do
    src_unit="$unit"
    if [[ $unit == signal || $unit == jump || $unit == sync ]]; then src_unit=thread; fi
    if [[ $unit == rng ]]; then src_unit=os; fi
    if [[ $unit == atan || $unit == trig || $unit == trig32 || $unit == fmod || $unit == sqrt || $unit == exp || $unit == float32 || $unit == log || $unit == pow ]]; then src_unit=math; fi
    if [[ $unit == mremap ]]; then src_unit=linux; fi
    if [[ $unit == stdio_wide_positional || $unit == stdio_default_readv || $unit == stdio_fast_waiter ]]; then src_unit=stdio; fi
    if [[ $unit == stdio_wide80 ]]; then src_unit=stdio; fi
    if [[ $unit == ldso_tls ]]; then src_unit=ldso; fi
    if [[ $unit == stdio_perror ]]; then src_unit=stdio; fi
    if [[ $unit == stdio_ungetwc ]]; then src_unit=stdio; fi
    if [[ $unit == stdio_wprintf || $unit == stdio_wprintf_ptr ]]; then src_unit=stdio; fi
    if [[ $unit == stdio_popen ]]; then src_unit=stdio; fi
    if [[ $unit == accounts_align || $unit == accounts_colon ]]; then src_unit=accounts; fi
    case "$unit" in atfork) src_unit=process;; scandir) src_unit=dirfd;; search_probe) src_unit=search;; pow_mask) src_unit=math;; legacyip) src_unit=net_unit;; esac
    work=$(stage_verifier_sources "$temp/$unit" "$src_unit")
    crate=$src_unit
    case "$unit" in
        legacyip)
            source_file=legacy.rs
            sed -i 's/{if v<=255 {Some(v as u8)}/{if v<255 {Some(v as u8)}/' "$work/$source_file"
            ;;
        ipc)
            source_file=standalone.rs
            sed -i 's/^{n<=65535}$/{n<65535}/' "$work/$source_file"
            ;;
        glob)
            source_file=standalone.rs
            sed -i 's/^{if i>=n{None}/{if i>n{None}/' "$work/$source_file"
            ;;
        atfork)
            source_file=atfork.rs
            sed -i 's/Some(n-1-i)/Some(i)/' "$work/$source_file"
            ;;
        scandir)
            source_file=scan.rs
            sed -i 's/{ callback != 0 }/{ callback > 0 }/' "$work/$source_file"
            ;;
        namedsem)
            source_file=standalone.rs
            sed -i 's/^{if r>=0x7fffffff /{if r>0x7fffffff /' "$work/$source_file"
            ;;
        random)
            source_file=standalone.rs
            sed -i 's/^ if bytes<8 {None}/ if bytes<9 {None}/' "$work/$source_file"
            ;;
        search_probe)
            source_file=standalone.rs
            sed -i 's/;h\&mask}/;h}/' "$work/$source_file"
            ;;
        pow_mask)
            source_file=pow.rs
            sed -i 's/^    let mask = 0xfffffffff8000000u64;/    let mask = 0xfffffffff0000000u64;/' "$work/$source_file"
            ;;
        avl)
            source_file=standalone.rs
            sed -i "s/Some((true,m,m,m+1))/Some((true,m,m+1,m+1))/" "$work/$source_file"
            ;;
        fsstat)
            source_file=standalone.rs
            sed -i "s/favail:f.ffree,fsid/favail:f.files,fsid/" "$work/$source_file"
            ;;
        termios)
            source_file=standalone.rs
            sed -i 's/Some(patch(c,0x100f0000,spd<<16))/Some(patch(c,0x100f0000,spd<<15))/' "$work/$source_file"
            ;;
        wctype)
            source_file=standalone.rs
            sed -i 's/^{i+1}$/{i}/' "$work/$source_file"
            ;;
        pow)
            source_file=pow.rs
            sed -i 's/if e<1023 {return 0;}/if e<1023 {return 1;}/' "$work/$source_file"
            ;;
        log)
            source_file=log.rs
            sed -i 's/else if i>0x7ff0000000000000u64 {3}/else if i>0x7ff0000000000000u64 {0}/' "$work/$source_file"
            ;;
        tmpfile)
            source_file=standalone.rs
            sed -i 's/{!adopted}/{adopted}/' "$work/$source_file"
            ;;
        event)
            source_file=standalone.rs
            sed -i 's/result==usize::MAX-37/result==usize::MAX-36/' "$work/$source_file"
            ;;
        accounts_align)
            crate=accounts
            source_file=standalone.rs
            sed -i 's/Some(((16-offset)%16/Some(((15-offset)%16/' "$work/$source_file"
            ;;
        accounts_colon)
            crate=accounts
            source_file=standalone.rs
            sed -i 's/{byte==58 \&\& index!=0}/{byte==59 \&\& index!=0}/' "$work/$source_file"
            ;;
        netdb)
            source_file=standalone.rs
            sed -i 's/{if i+1<n{Some(i+1)}/{if i+1<n{Some(i)}/' "$work/$source_file"
            ;;
        accounts)
            source_file=standalone.rs
            sed -i 's/{n<cap}/{n<=cap}/' "$work/$source_file"
            ;;
        fmod)
            source_file=fmod.rs
            sed -i 's/if a<b {return (x,0);}/if a<b {return (0,0);}/' "$work/$source_file"
            ;;
        exp)
            source_file=exp.rs
            sed -i 's/if e<969 {1}/if e<969 {0}/' "$work/$source_file"
            ;;
        atan)
            source_file=atan.rs
            sed -i 's/else if mag>=0x4410000000000000{6}/else if mag>=0x4410000000000000{5}/' "$work/$source_file"
            ;;
        trig)
            source_file=trig.rs
            sed -i 's/else {j>=2})/else {j>2})/' "$work/$source_file"
            ;;
        float32)
            source_file=float32.rs
            sed -i 's/if a>=0x42b00000 {3}/if a>=0x42b00000 {4}/' "$work/$source_file"
            ;;
        trig32)
            source_file=trig32.rs
            sed -i 's/if z<=4 {Some(z+k)}/if z<=3 {Some(z+k)}/' "$work/$source_file"
            ;;
        sqrt)
            source_file=sqrt.rs
            sed -i 's/bits << 1 == 0 || bits == 0x7ff0000000000000/bits << 1 == 0 || bits == 0xfff0000000000000/' "$work/$source_file"
            ;;
        rng)
            source_file=rng.rs
            sed -i '0,/x.wrapping_add(1)/s//if s == 0 {0} else {x.wrapping_add(1)}/' "$work/$source_file"
            ;;
        procfd)
            source_file=standalone.rs
            sed -i 's/{20-v}/{19-v}/' "$work/$source_file"
            ;;
        strftime)
            source_file=standalone.rs
            sed -i 's/wrapping_add(371)/wrapping_add(372)/' "$work/$source_file"
            ;;
        alloc)
            source_file=resize_tx.rs
            sed -i 's/copy(p, next, n, /copy(p, next, 0, /' "$work/$source_file"
            ;;
        rt)
            crate=runtime
            source_file=startup_checks.rs
            sed -i 's/3 => PhdrKind::Reject,/3 => PhdrKind::Ignore,/' "$work/$source_file"
            ;;
        base)
            source_file=auxv.rs
            sed -i 's/prev.secure = prev.secure || value != 0/prev.secure = value != 0/' "$work/$source_file"
            ;;
        jump)
            source_file=jump.rs
            sed -i 's/^    if input == 0 { 1 } else { input }/    if input == 0 { 0 } else { input }/' "$work/$source_file"
            ;;
        dl)
            source_file=standalone.rs
            sed -i 's/old.allocated,pending:false/old.allocated,pending:true/' "$work/$source_file"
            ;;
        ldso)
            source_file=stores.rs
            sed -i 's/store(at, 0, self.base.wrapping_add(self.addend)/store(at, 0, self.base/' "$work/$source_file"
            ;;
        ldso_tls)
            source_file=plan.rs
            sed -i 's/Some((0usize.wrapping_sub(end), end))/Some((0usize.wrapping_sub(least), end))/' "$work/$source_file"
            ;;
        boot)
            source_file=lib.rs
            sed -i 's/base.wrapping_add(entry)/base.wrapping_add(0)/' "$work/$source_file"
            ;;
        sync)
            source_file=rwlock/state.rs
            sed -i 's/if word==0 {Ok(EXCLUSIVE)}/if word==0 {Ok(1)}/' "$work/$source_file"
            ;;
        signal)
            source_file=signal.rs
            sed -i 's/(35 <= sig \&\& sig <= 64)/(34 <= sig \&\& sig <= 64)/' "$work/$source_file"
            ;;
        stdio_wprintf_ptr)
            crate=stdio
            source_file=wide_print.rs
            sed -i 's/{if debit<physical{Some(debit+1)}/{if debit<physical{Some(debit)}/' "$work/$source_file"
            ;;
        stdio_wprintf)
            crate=stdio
            source_file=wide_print.rs
            sed -i 's/{len<cap}/{len<=cap}/' "$work/$source_file"
            ;;
        stdio_wide80)
            crate=stdio
            source_file=wide_print.rs
            sed -i "s/matches!(c,b'a'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')/matches!(c,b'd'|b'A'|b'e'|b'E'|b'f'|b'F'|b'g'|b'G')/" "$work/$source_file"
            ;;
        stdio_fast_waiter)
            crate=stdio
            source_file=stream_lock.rs
            sed -i 's/^ word|0x8000_0000$/ word|0x4000_0000/' "$work/$source_file"
            ;;
        stdio_default_readv)
            crate=stdio
            source_file=buffer_math.rs
            sed -i 's/Some((n,got-front))/Some((n,got-front-1))/' "$work/$source_file"
            ;;
        mremap)
            crate=linux
            source_file=checks.rs
            sed -i 's/else{Ok(if flags\&2!=0{fifth}else{0})}/else{Ok(if flags\&2==0{fifth}else{0})}/' "$work/$source_file"
            ;;
        stdio_wide_positional)
            crate=stdio
            source_file=wide_positional.rs
            sed -i 's/{old==0||old==new||/{old==0||old!=new||/' "$work/$source_file"
            ;;
        stdio_ungetwc)
            crate=stdio
            source_file=wide_streams.rs
            sed -i 's/Some(used+n)/Some(used)/' "$work/$source_file"
            ;;
        stdio_perror)
            source_file=perror.rs
            sed -i 's/{if prefix{0}else{3}}/{if prefix{1}else{3}}/' "$work/$source_file"
            ;;
        stdio_popen)
            crate=stdio
            source_file=popen.rs
            sed -i 's/if reading{(0,1)}else{(1,0)}/if reading{(0,0)}else{(1,0)}/' "$work/$source_file"
            ;;
        stdio)
            source_file=vararg_verified.rs
            sed -i 's/Some((false,gp as usize,gp+STEP))/Some((false,gp as usize,gp))/' "$work/$source_file"
            ;;
    esac
    if cmp -s "crates/velc-$src_unit/src/$source_file" "$work/$source_file"; then
        echo "mutation missing for $unit" >&2; exit 1
    fi
    entry=standalone.rs
    if [[ ! -e $work/$entry ]]; then entry=lib.rs; fi
    if verus --output-json --compile --crate-name "velc_$crate" --crate-type lib \
       --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
       -Ccodegen-units=1 --emit obj -o "$temp/$unit.o" "$work/$entry" \
       >"$temp/$unit.json" 2>"$temp/$unit.stderr"; then
        echo "verifier accepted $unit negative control" >&2; exit 1
    fi
    test ! -e "$temp/$unit.o"
    failure="(pre|post)condition not satisfied"
    if [[ $unit == pow_mask ]];then failure="(assertion failed|postcondition not satisfied|precondition not satisfied|requires not satisfied)";fi
    grep -Eq "$failure" "$temp/$unit.stderr" || {
        tail -32 "$temp/$unit.stderr" >&2; exit 1;
    }
    grep -q "$source_file" "$temp/$unit.stderr"
    printf 'PASS %s intentional proof failure, no emitted object\n' "$unit"
done


# Packed intervals cannot encode a gap independently of the next start.
# Invert the first two ends to make the shipped partition invalid instead.
cp -R crates/velc-wctype/src "$temp/wctype-gap"
sed -i -e 's/0x0000800, 0x0000901,/0x0000a00, 0x0000901,/' \
    -e 's/^    8, 9, 13, 31,/    10, 9, 13, 31,/' "$temp/wctype-gap/table.rs"
! cmp -s "$temp/wctype-gap/table.rs" crates/velc-wctype/src/table.rs
status=0
velc-with rustc --crate-name velc_wctype --crate-type lib --edition 2024 -Cpanic=abort --emit=obj \
   --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" "$temp/wctype-gap/standalone.rs" \
   -o "$temp/wctype-gap-rustc.o" >"$temp/wctype-gap-rustc.log" 2>&1 || status=$?
test "$status" -eq 1
test ! -e "$temp/wctype-gap-rustc.o"
if ! grep -Fq 'E0080' "$temp/wctype-gap-rustc.log" ||
   ! grep -Fq 'next <= hi && hi <= 0x10ffff' "$temp/wctype-gap-rustc.log"; then
    head -30 "$temp/wctype-gap-rustc.log" >&2
    exit 1
fi
echo 'PASS wide table partition: plain rustc rejected the inverted ends; no emitted object'

# compute_only rejects in Verus's evaluator, before the SMT receipt stage.
status=0
"$real_verus" --output-json --compile --crate-name velc_wctype --crate-type lib --edition 2024 \
   -Cpanic=abort --emit=obj -o "$temp/wctype-gap.o" "$temp/wctype-gap/standalone.rs" \
   >"$temp/wctype-gap.json" 2>"$temp/wctype-gap.log" || status=$?
test "$status" -eq 1
test ! -e "$temp/wctype-gap.o"
python3 - "$temp/wctype-gap.json" <<'PY'
import json, sys
with open(sys.argv[1]) as f:
    assert json.load(f)["verification-results"]["success"] is False
PY
if ! grep -Fxq 'error: expression simplifies to false' "$temp/wctype-gap.log" ||
   ! grep -Fq 'assert(valid_chunk(' "$temp/wctype-gap.log"; then
    head -30 "$temp/wctype-gap.log" >&2
    exit 1
fi
echo 'PASS wide table partition: invalid packed interval rejected by its proof; no emitted object'

# A reused property slot can leave the partition valid but change a class.
# Rebuild the pinned oracle, and refuse the wrong packed table independently.
MUSL_CC="$MUSL_PREFIX/bin/musl-gcc" python3 crates/velc-wctype/source/generate.py --check
mkdir -p "$temp/wctype-counter/src"
cp -R crates/velc-wctype/source "$temp/wctype-counter/source"
sed 's/0x0000800, 0x0000901,/0x0000800, 0x0000900,/' crates/velc-wctype/src/table.rs >"$temp/wctype-counter/src/table.rs"
! cmp -s "$temp/wctype-counter/src/table.rs" crates/velc-wctype/src/table.rs
if MUSL_CC="$MUSL_PREFIX/bin/musl-gcc" python3 "$temp/wctype-counter/source/generate.py" --check \
   >"$temp/wctype-counter.log" 2>&1; then exit 1; fi
grep -Fxq 'AssertionError: table contents changed' "$temp/wctype-counter.log"
echo 'PASS wide table round trip: oracle rejected a reused packed property slot'

python3 verification/trig32_certificate.py crates/velc-math/src/trig32.rs

python3 verification/trig_certificate.py crates/velc-math/src/trig.rs
sed 's/0xA2F983/0xA2F982/' crates/velc-math/src/trig.rs >"$temp/corrupt-trig.rs"
! cmp -s "$temp/corrupt-trig.rs" crates/velc-math/src/trig.rs
if python3 verification/trig_certificate.py "$temp/corrupt-trig.rs" >"$temp/corrupt-trig.log" 2>&1; then exit 1; fi
grep -q AssertionError "$temp/corrupt-trig.log"; echo 'PASS corrupt binary64 table rejected'

# The decomposition module needs the same representation boundary and SSE
# helper in a control crate as in the shipped core.
stage_decomp() {
    mkdir -p "$temp/$1"
    cp crates/velc-math/src/decomp{,_sse}.rs "$temp/$1/"
    printf '#![no_std]\nuse velc_math::representation::{decode_binary32, decode_binary64, encode_binary32, encode_binary64};\nmod decomp;\n' >"$temp/$1/$2.rs"
}

# Alter the exponent returned by the exported ilogb/logb normal-input path.
stage_decomp ilogb standalone
sed -i 's/(0, e as i32 - 1023)/(0, e as i32 - 1022)/' "$temp/ilogb/decomp.rs"
! cmp -s crates/velc-math/src/decomp.rs "$temp/ilogb/decomp.rs"
if verus --output-json --compile --crate-name velc_ilogb --crate-type lib \
   --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
   -Ccodegen-units=1 --emit obj -o "$temp/ilogb.o" "$temp/ilogb/standalone.rs" \
   >"$temp/ilogb.json" 2>"$temp/ilogb.stderr"; then
    echo 'verifier accepted exponent negative control' >&2
    exit 1
fi
test ! -e "$temp/ilogb.o"
if ! grep -q 'postcondition not satisfied' "$temp/ilogb.stderr" || ! grep -q 'decomp.rs' "$temp/ilogb.stderr"; then
    tail -n 30 "$temp/ilogb.stderr" >&2
    exit 1
fi
echo 'PASS ilogb intentional proof failure, no emitted object'

# Exercise the actual mixed-precision step, not a copied spec.
mkdir -p "$temp/toward"
cp crates/velc-math/src/toward.{rs,S} "$temp/toward/"
printf '#![no_std]\nmod toward;\n' >"$temp/toward/standalone.rs"
sed -i '/let bits = if zero {/,/let e =/s/x.wrapping_add(1)/x.wrapping_add(2)/' "$temp/toward/toward.rs"
! cmp -s crates/velc-math/src/toward.rs "$temp/toward/toward.rs"
if verus --output-json --compile --crate-name velc_toward --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/toward.o" "$temp/toward/standalone.rs" \
    >"$temp/toward.json" 2>"$temp/toward.stderr"; then
    echo 'verifier accepted mixed precision step negative control' >&2
    exit 1
fi
test ! -e "$temp/toward.o"
grep -q 'postcondition not satisfied' "$temp/toward.stderr"
grep -q 'toward.rs' "$temp/toward.stderr"
echo 'PASS toward intentional proof failure, no emitted object'

# Demonstrate rejection of a two-rank increase in the real binary80 step.
mkdir -p "$temp/adjacent80"
cp crates/velc-math/src/adjacent80.{rs,S} "$temp/adjacent80/"
printf '#![no_std]\nmod adjacent80;\n' >"$temp/adjacent80/standalone.rs"
python3 - "$temp/adjacent80/adjacent80.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
needle='(m.wrapping_add(1),se,false)'
assert s.count(needle)==2
p.write_text(s.replace(needle,'(m.wrapping_add(2),se,false)',1))
PY
if verus --output-json --compile --crate-name velc_adjacent80 --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/adjacent80.o" "$temp/adjacent80/standalone.rs" \
    >"$temp/adjacent80.json" 2>"$temp/adjacent80.stderr"; then
    echo 'verifier accepted binary80 step negative control' >&2
    exit 1
fi
test ! -e "$temp/adjacent80.o"
grep -Eq '(pre|post)condition not satisfied' "$temp/adjacent80.stderr"
grep -q 'adjacent80.rs' "$temp/adjacent80.stderr"
echo 'PASS adjacent80 intentional proof failure, no emitted object'

# Mutate the native binary64 infinity-versus-NaN route.
mkdir -p "$temp/hypot"
cp crates/velc-math/src/hypot.rs "$temp/hypot/"
shared_contracts_stub hypot
sed -i 's/if ey==2047 {return (0,0);}/if ey==2047 {return (1,0);}/' "$temp/hypot/hypot.rs"
! cmp -s crates/velc-math/src/hypot.rs "$temp/hypot/hypot.rs"
if verus --output-json --compile --crate-name velc_hypot --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/hypot.o" "$temp/hypot/standalone.rs" \
    >"$temp/hypot.json" 2>"$temp/hypot.stderr"; then
    echo 'verifier accepted pinned hypot precedence negative control' >&2
    exit 1
fi
test ! -e "$temp/hypot.o"
grep -q 'postcondition not satisfied' "$temp/hypot.stderr"
grep -q 'hypot.rs' "$temp/hypot.stderr"
echo 'PASS hypot intentional proof failure, no emitted object'

# Mutate the actual binary64 log10 domain route for negative finite input.
mkdir -p "$temp/logbase"
cp crates/velc-math/src/logbase.rs "$temp/logbase/"
cp -R crates/velc-math/src/logbase "$temp/logbase/"
printf '#![no_std]\nmod logbase;\n' >"$temp/logbase/standalone.rs"
sed -i '0,/else if i>0x7ff0000000000000 {4}/s//else if i>0x7ff0000000000000 {3}/' "$temp/logbase/logbase.rs"
! cmp -s crates/velc-math/src/logbase.rs "$temp/logbase/logbase.rs"
if verus --output-json --compile --crate-name velc_logbase --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/logbase.o" "$temp/logbase/standalone.rs" \
    >"$temp/logbase.json" 2>"$temp/logbase.stderr"; then
    echo 'verifier accepted invalid logarithm domain mutation' >&2
    exit 1
fi
test ! -e "$temp/logbase.o"
grep -q 'postcondition not satisfied' "$temp/logbase.stderr"
grep -q 'logbase.rs' "$temp/logbase.stderr"
echo 'PASS logbase intentional proof failure, no emitted object'

# Both Lua trigonometric dispatch proofs must reject modified executable masks.
for unit in lua_tan lua_inverse; do
    mkdir -p "$temp/$unit"
    if [[ $unit == lua_tan ]]; then
        cp crates/velc-math/src/trig.rs "$temp/$unit/standalone.rs"
        sed -i 's/^ n&1!=0$/ n\&2!=0/' "$temp/$unit/standalone.rs"
        sed -i 's/^    n \& 1 != 0$/    n \& 2 != 0/' "$temp/$unit/standalone.rs"
        ! cmp -s crates/velc-math/src/trig.rs "$temp/$unit/standalone.rs"
    else
        cp crates/velc-math/src/inverse.rs "$temp/$unit/"
        printf '#![no_std]\nmod inverse;\n' >"$temp/$unit/standalone.rs"
        sed -i 's/ i\&0xffffffff00000000$/ i\&0xffff000000000000/' "$temp/$unit/inverse.rs"
        ! cmp -s crates/velc-math/src/inverse.rs "$temp/$unit/inverse.rs"
    fi
    if verus --output-json --compile --crate-name "velc_$unit" --crate-type lib \
        --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
        -Ccodegen-units=1 --emit obj -o "$temp/$unit.o" "$temp/$unit/standalone.rs" \
        >"$temp/$unit.json" 2>"$temp/$unit.stderr"; then exit 1; fi
    test ! -e "$temp/$unit.o"
    grep -q 'postcondition not satisfied' "$temp/$unit.stderr"
    echo "PASS $unit intentional proof failure, no emitted object"
done

# Alter the actual binary64 cube-root compensation grid.
mkdir -p "$temp/cbrt"
cp crates/velc-math/src/cbrt.rs "$temp/cbrt/"
printf '#![no_std]\nmod cbrt;\n' >"$temp/cbrt/standalone.rs"
sed -i 's/let r=w\&0xffffffffc0000000;/let r=w\&0xffffffff80000000;/' "$temp/cbrt/cbrt.rs"
! cmp -s crates/velc-math/src/cbrt.rs "$temp/cbrt/cbrt.rs"
if verus --output-json --compile --crate-name velc_cbrt --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/cbrt.o" "$temp/cbrt/standalone.rs" \
    >"$temp/cbrt.json" 2>"$temp/cbrt.stderr"; then exit 1; fi
test ! -e "$temp/cbrt.o"
grep -q 'postcondition not satisfied' "$temp/cbrt.stderr"
echo 'PASS cbrt intentional proof failure, no emitted object'

# Alter the executable near-one mantissa reduction, not the specification.
mkdir -p "$temp/near"
cp crates/velc-math/src/near.rs "$temp/near/"
shared_contracts_stub near
sed -i 's/(t\&0xfffff)+0x3fe6a09e/(t\&0xeffff)+0x3fe6a09e/' "$temp/near/near.rs"
! cmp -s crates/velc-math/src/near.rs "$temp/near/near.rs"
if verus --output-json --compile --crate-name velc_near --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/near.o" "$temp/near/standalone.rs" \
    >"$temp/near.json" 2>"$temp/near.stderr"; then exit 1; fi
test ! -e "$temp/near.o"
grep -q 'postcondition not satisfied' "$temp/near.stderr"
echo 'PASS near intentional proof failure, no emitted object'

# Reject a changed native tanh route, specifically bypassing expm1 in one zone.
work=$(stage_verifier_sources "$temp/hyper" math)
sed -i 's/else if h>c {3}/else if h>c {4}/' "$work/hyper.rs"
! cmp -s crates/velc-math/src/hyper.rs "$work/hyper.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/hyper.o" "$work/lib.rs" \
    >"$temp/hyper.json" 2>"$temp/hyper.stderr"; then exit 1; fi
test ! -e "$temp/hyper.o"
grep -q 'postcondition not satisfied' "$temp/hyper.stderr"
echo 'PASS hyper intentional proof failure, no emitted object'

# The pinned libc has a distinct binary32 negative acosh domain route.
work=$(stage_verifier_sources "$temp/invhyper" math)
sed -i 's/else if h<c \&\& (!f || !neg) {1}/else if h<c {1}/' "$work/invhyper.rs"
! cmp -s crates/velc-math/src/invhyper.rs "$work/invhyper.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/invhyper.o" "$work/lib.rs" \
    >"$temp/invhyper.json" 2>"$temp/invhyper.stderr"; then exit 1; fi
test ! -e "$temp/invhyper.o"
grep -q 'postcondition not satisfied' "$temp/invhyper.stderr"
echo 'PASS invhyper intentional proof failure, no emitted object'

# Drop a real quotient bit: the executable signed publication contract rejects it.
work=$(stage_verifier_sources "$temp/remquo" math)
sed -i 's/let b=a\&0x7fffffff;/let b=a\&0x3fffffff;/' "$work/remquo.rs"
! cmp -s crates/velc-math/src/remquo.rs "$work/remquo.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/remquo.o" "$work/lib.rs" \
    >"$temp/remquo.json" 2>"$temp/remquo.stderr"; then exit 1; fi
test ! -e "$temp/remquo.o"
grep -Eq 'requires not satisfied|assertion failed|postcondition not satisfied' "$temp/remquo.stderr"
echo 'PASS remquo intentional proof failure, no emitted object'

# Flip the first-NaN result for both precision selection routes.
mkdir -p "$temp/selection"
cp crates/velc-math/src/{selection,representation}.rs "$temp/selection/"
printf '#![no_std]\nextern crate self as velc_math;\nmod representation;\nmod selection;\n' > "$temp/selection/standalone.rs"
sed -i 's/if op==2{0}else{1}/if op==2{1}else{0}/' "$temp/selection/selection.rs"
! cmp -s crates/velc-math/src/selection.rs "$temp/selection/selection.rs"
if verus --output-json --compile --crate-name velc_sel --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/selection.o" "$temp/selection/standalone.rs" \
    >"$temp/selection.json" 2>"$temp/selection.stderr"; then exit 1; fi
test ! -e "$temp/selection.o"
grep -q 'postcondition not satisfied' "$temp/selection.stderr"
echo 'PASS selection intentional proof failure, no emitted object'

# Mutate the actual binary32 signed-scale key while holding its contract fixed.
work=$(stage_verifier_sources "$temp/powf" math)
sed -i 's/let out=x.wrapping_add(if negative{65536}else{0});/let out=x.wrapping_add(if negative{32768}else{0});/' "$work/float32/powf.rs"
! cmp -s crates/velc-math/src/float32/powf.rs "$work/float32/powf.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/powf.o" "$work/lib.rs" \
    >"$temp/powf.json" 2>"$temp/powf.stderr"; then exit 1; fi
test ! -e "$temp/powf.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/powf.stderr"
echo 'PASS powf intentional proof failure, no emitted object'

# Move the actual atan2f small-ratio optimization to the wrong sign quadrant.
work=$(stage_verifier_sources "$temp/atan32" math)
sed -i 's/else if sx \&\& b+0x0d000000 < a {6}/else if !sx \&\& b+0x0d000000 < a {6}/' "$work/atan32.rs"
! cmp -s crates/velc-math/src/atan32.rs "$work/atan32.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/atan32.o" "$work/lib.rs" \
    >"$temp/atan32.json" 2>"$temp/atan32.stderr"; then exit 1; fi
test ! -e "$temp/atan32.o"
grep -q 'postcondition not satisfied' "$temp/atan32.stderr"
echo 'PASS atan32 intentional proof failure, no emitted object'

# Change the actual compensated binary32 sqrt grid while retaining the contract.
mkdir -p "$temp/inverse32"
cp crates/velc-math/src/inverse32.rs "$temp/inverse32/"
printf '#![no_std]\nmod inverse32;\n' > "$temp/inverse32/standalone.rs"
sed -i 's/let r=v\&0xfffff000;/let r=v\&0xffff0000;/' "$temp/inverse32/inverse32.rs"
! cmp -s crates/velc-math/src/inverse32.rs "$temp/inverse32/inverse32.rs"
if verus --output-json --compile --crate-name velc_inverse32 --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/inverse32.o" "$temp/inverse32/standalone.rs" \
    >"$temp/inverse32.json" 2>"$temp/inverse32.stderr"; then exit 1; fi
test ! -e "$temp/inverse32.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/inverse32.stderr"
echo 'PASS inverse32 intentional proof failure, no emitted object'

# Check the actual parity decision for the tanf reciprocal path.
mkdir -p "$temp/tanf"
cp crates/velc-math/src/trig32.rs "$temp/tanf/standalone.rs"
cp crates/velc-math/src/trig32/tanf.rs "$temp/tanf/"
sed -i 's/^    n\&1!=0$/    n\&2!=0/;s/^    n \& 1 != 0$/    n \& 2 != 0/' "$temp/tanf/tanf.rs"
! cmp -s crates/velc-math/src/trig32/tanf.rs "$temp/tanf/tanf.rs"
if verus --output-json --compile --crate-name velc_trig32 --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/tanf.o" "$temp/tanf/standalone.rs" \
    >"$temp/tanf.json" 2>"$temp/tanf.stderr"; then exit 1; fi
test ! -e "$temp/tanf.o"
grep -q 'postcondition not satisfied' "$temp/tanf.stderr"
echo 'PASS tanf intentional proof failure, no emitted object'

# Stage complete standalone owners without changing receipt input paths.
stage_suffix_owner() {
    local case_name=$1 unit=$2 work
    work=$(stage_verifier_sources "$temp/.closure-$case_name" "$unit")
    mv -T -- "$work" "$temp/$case_name"
}

# The down-rounding entry must not use the upward x87 control word.
stage_suffix_owner x87round x87round
sed -i 's/let h=match mode{1=>7u16/let h=match mode{1=>11u16/' "$temp/x87round/standalone.rs"
! cmp -s crates/velc-x87round/src/standalone.rs "$temp/x87round/standalone.rs"
if verus --output-json --compile --crate-name velc_x87round --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    --emit obj -o "$temp/x87round.o" "$temp/x87round/standalone.rs" \
    >"$temp/x87round.json" 2>"$temp/x87round.stderr"; then exit 1; fi
test ! -e "$temp/x87round.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/x87round.stderr"
echo 'PASS x87round intentional proof failure, no emitted object'
# A projected binary80 imaginary zero must preserve the input sign.
work=$(stage_verifier_sources "$temp/complex" math)
sed -i 's/{1|(ye\&0x8000)}else{0}/{1}else{0}/' "$work/complex.rs"
! cmp -s crates/velc-math/src/complex.rs "$work/complex.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    --emit obj -o "$temp/complex.o" "$work/lib.rs" \
    >"$temp/complex.json" 2>"$temp/complex.stderr"; then exit 1; fi
test ! -e "$temp/complex.o"
grep -q 'postcondition not satisfied' "$temp/complex.stderr"
echo 'PASS complex intentional proof failure, no emitted object'

# Changing the actual f32 tail split violates the dyadic decomposition.
stage_suffix_owner erf erf
sed -i 's/let r=x\&0xffffe000;/let r=x\&0xfff00000;/' "$temp/erf/standalone.rs"
! cmp -s crates/velc-erf/src/standalone.rs "$temp/erf/standalone.rs"
if verus --output-json --compile --crate-name velc_erf --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/erf.o" "$temp/erf/standalone.rs" \
    >"$temp/erf.json" 2>"$temp/erf.stderr"; then exit 1; fi
test ! -e "$temp/erf.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/erf.stderr"
echo 'PASS erf intentional proof failure, no emitted object'

# An altered log1pl cutoff no longer proves the actual x87 route.
work=$(stage_verifier_sources "$temp/log80" math)
sed -i 's/let r=(high \& 0x7fff_ffff)<=0x3ffd_9400;/let r=(high \& 0x7fff_ffff)<=0x3ffd_9300;/' "$work/log80.rs"
! cmp -s crates/velc-math/src/log80.rs "$work/log80.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/log80.o" "$work/lib.rs" \
    >"$temp/log80.json" 2>"$temp/log80.stderr"; then exit 1; fi
test ! -e "$temp/log80.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/log80.stderr"
echo 'PASS log80 intentional proof failure, no emitted object'

# The actual expl exponent band cannot shift its lower threshold.
work=$(stage_verifier_sources "$temp/exp80" math)
sed -i 's/if e<0x3fdf {0}/if e<0x3ef0 {0}/' "$work/exp80.rs"
! cmp -s crates/velc-math/src/exp80.rs "$work/exp80.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/exp80.o" "$work/lib.rs" \
    >"$temp/exp80.json" 2>"$temp/exp80.stderr"; then exit 1; fi
test ! -e "$temp/exp80.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/exp80.stderr"
echo 'PASS exp80 intentional proof failure, no emitted object'

# A wrong last step, and the wrong saturation beyond the exact reconstruction band that an old proof allowed.
for unit in scale scale_total; do
    mkdir -p "$temp/$unit"
    cp crates/velc-bytes/src/scale.rs "$temp/$unit/"
    printf '#![no_std]\npub mod scale;\n' >"$temp/$unit/standalone.rs"
    case $unit in
        scale) sed -i 's/Plan{stage:bias as u32,final_word:(n+bias)as u32,repeat:0}/Plan{stage:bias as u32,final_word:(n+bias+1)as u32,repeat:0}/' "$temp/$unit/scale.rs" ;;
        scale_total) sed -i 's/if left<=bias{left}else{bias}/if left<=bias{left}else{bias-1}/' "$temp/$unit/scale.rs" ;;
    esac
    ! cmp -s crates/velc-bytes/src/scale.rs "$temp/$unit/scale.rs"
    if verus --output-json --compile --crate-name velc_scale --crate-type lib \
        --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
        -Ccodegen-units=1 --emit obj -o "$temp/$unit.o" "$temp/$unit/standalone.rs" \
        >"$temp/$unit.json" 2>"$temp/$unit.stderr"; then exit 1; fi
    test ! -e "$temp/$unit.o"
    grep -q 'postcondition not satisfied' "$temp/$unit.stderr"
    echo "PASS $unit intentional proof failure, no emitted object"
done

# The actual exponent gap shortcut must not shift its proved threshold.
stage_suffix_owner hypot80 hypot80
sed -i 's/else if hi-lo>64{1}/else if hi-lo>63{1}/' "$temp/hypot80/standalone.rs"
! cmp -s crates/velc-hypot80/src/standalone.rs "$temp/hypot80/standalone.rs"
if verus --output-json --compile --crate-name velc_hypot80 --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/hypot80.o" "$temp/hypot80/standalone.rs" \
    >"$temp/hypot80.json" 2>"$temp/hypot80.stderr"; then exit 1; fi
test ! -e "$temp/hypot80.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/hypot80.stderr"
echo 'PASS hypot80 intentional proof failure, no emitted object'

# The executable paired tiny paths must retain their own reference cutoffs.
for leaf in trig trig32; do
    mkdir -p "$temp/sincos-$leaf"
    cp "crates/velc-math/src/$leaf.rs" "$temp/sincos-$leaf/standalone.rs"
    if [[ $leaf == trig ]]; then
        sed -i '/^ if ix<0x00100000 {0}/s/0x3e46a09e/0x3e500000/' "$temp/sincos-$leaf/standalone.rs"
    else
        cp crates/velc-math/src/trig32/tanf.rs "$temp/sincos-$leaf/"
        sed -i 's/^{ a<0x00100000 }$/{ a<0x00800000 }/' "$temp/sincos-$leaf/standalone.rs"
    fi
    ! cmp -s "crates/velc-math/src/$leaf.rs" "$temp/sincos-$leaf/standalone.rs"
    if verus --output-json --compile --crate-name "velc_$leaf" --crate-type lib \
        --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
        -Ccodegen-units=1 --emit obj -o "$temp/sincos-$leaf.o" "$temp/sincos-$leaf/standalone.rs" \
        >"$temp/sincos-$leaf.json" 2>"$temp/sincos-$leaf.stderr"; then exit 1; fi
    test ! -e "$temp/sincos-$leaf.o"
    grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/sincos-$leaf.stderr"
done
echo 'PASS sincos intentional proof failure, no emitted object'

# Each exp2 leaf must reject a wrong real overflow/underflow decisions.
for leaf in exp float32; do
    work=$(stage_verifier_sources "$temp/exp2-$leaf" math)
    if [[ $leaf == exp ]]; then
        sed -i 's/let upper=k\&0x8000_0000==0;/let upper=k\&0x4000_0000==0;/' "$work/$leaf.rs"
    else
        sed -i '/^ else if bits>=0xc316_0000/s/0xc316_0000/0xc317_0000/' "$work/$leaf.rs"
    fi
    ! cmp -s "crates/velc-math/src/$leaf.rs" "$work/$leaf.rs"
    if verus --output-json --compile --crate-name velc_math --crate-type lib \
        --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
        -Ccodegen-units=1 --emit obj -o "$temp/exp2-$leaf.o" "$work/lib.rs" \
        >"$temp/exp2-$leaf.json" 2>"$temp/exp2-$leaf.stderr"; then exit 1; fi
    test ! -e "$temp/exp2-$leaf.o"
    grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/exp2-$leaf.stderr"
done
echo 'PASS exp2 intentional proof failure, no emitted object'

# Replacing the imaginary sign source by the magnitude sign changes complex bits.
work=$(stage_verifier_sources "$temp/csqrt" math)
sed -i '/^ let r=(a\&0x7fff_ffff)|(b\&0x8000_0000);$/s/(b\&0x8000_0000)/(a\&0x8000_0000)/' "$work/csqrt.rs"
! cmp -s crates/velc-math/src/csqrt.rs "$work/csqrt.rs"
if verus --output-json --compile --crate-name velc_math --crate-type lib \
    --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/csqrt.o" "$work/lib.rs" \
    >"$temp/csqrt.json" 2>"$temp/csqrt.stderr"; then exit 1; fi
test ! -e "$temp/csqrt.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/csqrt.stderr"
echo 'PASS csqrt intentional proof failure, no emitted object'

# Corrupt the exponent of the actual fractional output from modf.
stage_decomp decomp-values lib
sed -i 's/let ep = exp - shift as u64;/let ep = exp - shift as u64 + 1;/' "$temp/decomp-values/decomp.rs"
! cmp -s crates/velc-math/src/decomp.rs "$temp/decomp-values/decomp.rs"
if verus --output-json --compile --crate-name velc_math_decomp --crate-type lib \
    --edition 2021 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 --emit obj -o "$temp/decomp-values.o" "$temp/decomp-values/lib.rs" \
    >"$temp/decomp-values.json" 2>"$temp/decomp-values.stderr"; then exit 1; fi
test ! -e "$temp/decomp-values.o"
if ! grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$temp/decomp-values.stderr"; then
    tail -n 30 "$temp/decomp-values.stderr" >&2
    exit 1
fi
echo 'PASS decomp_values intentional proof failure, no emitted object'

python3 verification/mutation_receipts.py seal "$temp" target/tests/global-mutation-owners.json
