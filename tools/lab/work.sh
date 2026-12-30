#!/usr/bin/env bash
# work.sh TASK [NAME...]: one part of the checks on the processor of this machine, for work in progress.
# A pass here is no evidence for a release; ci.yml runs everything before a change goes to main.
#
#   verify UNIT...     prove and lint the units, and compare the objects of Verus and rustc
#   mutants UNIT...    the wrong versions of the units; MUTANTS=K/N for a part
#   bounded HARNESS... Kani (AArch64)
#   orders TEST...     the weak memory litmus tests (AArch64)
#   contracts NAME...  the trusted functions against their contracts (AArch64)
#   suites GROUP...    AArch64: groups of tools/aarch64/check.sh
#                      x86-64: the commands of make check that match one of these patterns
#   script COMMAND     a command with the tools but without a library, such as tests/syncfs/negative.sh
#   command COMMAND    a command after a build, with MUSL and SDK set
#
# No name means all. The x86-64 library of "suites" and "command" is built without proofs.
# AArch64 needs WORK, REFS and VERUS as tools/aarch64/check.sh does. On x86-64 run it with ci-x86.sh.
old_patch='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'
extra_task='layout'
if [[ ! ${PROBE:-} ]]; then
    export PROBE=1
    rc=0; log=$(mktemp)
    bash "$0" "$@" > "$log" 2>&1 || rc=$?
    grep '^::notice title=chunk' "$log" || true
    grep -v '^::notice title=chunk' "$log" > "$log.rest" || true
    tail -40 "$log.rest"
    echo "::notice title=verification::$(tail -c 3700 "$log.rest" | sed 's/%/%25/g' | awk '{printf "%s%%0A",$0}')"
    exit "$rc"
fi
compare_wait() (
    set -euo pipefail
    if [[ $(uname -m) == aarch64 ]]; then
        v=$VERUS; extra=(-Ctarget-feature=-outline-atomics -Cforce-unwind-tables=no)
    else
        v=$VERUS_DIR; extra=()
    fi
    d=$(mktemp -d); mkdir "$d/old" "$d/new" "$d/crates"
    python3 tools/crates.py --plain --out "$d/deps" --verus "$v"
    mapfile -t plain < <(python3 tools/crates.py --plain --out "$d/deps" --verus "$v" --imports rustc) && wait $!
    cp rust-toolchain.toml "$d"; cp -R crates/velc-wait "$d/crates/"; cd "$d"
    for version in new old; do
        if [[ $version == old ]]; then echo "$old_patch" | base64 -d | gzip -d | git apply -R; fi
        rustc --crate-name velc_wait --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -D warnings "${extra[@]}" "${plain[@]}" --extern "vstd=$v/libvstd.rlib" -L "dependency=$v" -o "$version/wait.o" crates/velc-wait/src/standalone.rs
        (cd "$version"; objdump -dr wait.o > wait.asm; size wait.o; sha256sum wait.o; nm -S wait.o | grep -E '(pthread_mutex_(un)?lock|mtx_(un)?lock)$')
    done
    if cmp -s old/wait.o new/wait.o; then cmp old/wait.asm new/wait.asm; echo OBJECT-DISASSEMBLY-identical; exit; fi
    diff -u old/wait.asm new/wait.asm | grep '^@@' || true
echo ZnJvbSBwYXRobGliIGltcG9ydCBQYXRoCmltcG9ydCBzeXMKaG9tZT1QYXRoKCdjcmF0ZXMvdmVsYy13YWl0L3NyYycpCnZhcmlhbnQ9aW50KHN5cy5hcmd2WzFdKTsgcD1ob21lLydub3JtYWwucnMnOyBuPXAucmVhZF90ZXh0KCkKaWYgdmFyaWFudD09MToKICAgIGZvciBmaWxlLG5hbWUgaW4gWygnc3RhbmRhbG9uZS5ycycsJ19fcHRocmVhZF9tdXRleF91bmxvY2snKSwoJ2MxMS5ycycsJ210eF91bmxvY2snKV06CiAgICAgICAgZj1ob21lL2ZpbGU7IHQ9Zi5yZWFkX3RleHQoKTsgaD10LmluZGV4KGYnZm4ge25hbWV9KHA6ICptdXQgTXV0ZXgsJyk7IGE9dC5pbmRleCgnXG57XG4nLGgpKzM7IHQ9dFs6aF0rdFtoOmFdLnJlcGxhY2UoJ3A6ICptdXQgTXV0ZXgnLCdwOiBjb3JlOjpwdHI6Ok5vbk51bGw8TXV0ZXg+JykrJyAgICBsZXQgcCA9IHAuYXNfcHRyKCk7XG4nK3RbYTpdOyBmLndyaXRlX3RleHQodCkKaWYgdmFyaWFudD09MjoKICAgIGE9bi5pbmRleCgnICAgIGlmIG0ua2luZCA9PSAwIHsnLG4uaW5kZXgoJ2ZuIHVubG9ja19lbnRyeSgnKSk7IGI9bi5pbmRleCgnICAgICAgICBsZXQgKGNvZGUsJyxhKTsgYz1uLmluZGV4KCcgICAgfSBlbHNlIHtcbiAgICAgICAgbGV0IG0nLGIpOyBkPW4uaW5kZXgoJyAgICAgICAgZmluaXNoKFNsb3c6Ok90aGVyJyxjKQogICAgbj1uWzphXSsnICAgIGxldCBhY3Rpb24gPSAnK25bYTpiXS5sc3RyaXAoKSsnJycgICAgICAgIGxldCBTb21lKGF0KSA9IHdha2UgZWxzZSB7IHJldHVybiAwOyB9OwogICAgICAgIFNsb3c6Oldha2UoYXQsIFRyYWNrZWQoaW52KSwgVHJhY2tlZChzaGFyZSkpCicnJytuW2M6ZF0rJycnICAgICAgICBTbG93OjpPdGhlcihtLCBUcmFja2VkKHJpZ2h0KSkKICAgIH07CiAgICBmaW5pc2goYWN0aW9uLCBUcmFja2VkKGJvZHkpKS4wCn0KCn0KJycnCmlmIHZhcmlhbnQgaW4gKDMsNCw1LDYsNyw4KToKICAgIG5hbWU9WydsZXRfZ28nLCdnaXZlX2JhY2snLCdzd2FwX2F0JywndW5sb2NrX2VudHJ5JywnY291bnQnLCdhZGRyZXNzJ11bdmFyaWFudC0zXTsgcG9zPW4uaW5kZXgoJ2ZuICcrbmFtZSsnKCcpOyBhPW4ucmluZGV4KCcjW2lubGluZShhbHdheXMpXScsMCxwb3MpOyBuPW5bOmFdK25bYTpdLnJlcGxhY2UoJyNbaW5saW5lKGFsd2F5cyldJywnI1tpbmxpbmVdJywxKQppZiB2YXJpYW50PT05OgogICAgYT1uLmluZGV4KCcgICAgbGV0IG0gPSBtYXRjaCB0YXJnZXQgeycpOyBiPW4uaW5kZXgoJyAgICBsZXQgYXQgPSBhZGRyZXNzJyxhKTsgbj1uWzphXSsnJycgICAgbGV0IG0gPSBtYXRjaCB0YXJnZXQgewogICAgICAgIFRhcmdldDo6Qm9ycm93ZWQobSkgPT4gbSwKICAgICAgICBUYXJnZXQ6OlByaXZhdGUocCkgPT4gdnN0ZDo6cmF3X3B0cjo6cHRyX3JlZihwLCBUcmFja2VkKGxhc3QudHJhY2tlZF9ib3Jyb3coKSkpLAogICAgfTsKJycnK25bYjpdOyBuPW4ucmVwbGFjZSgnUHJpdmF0ZSgqbXV0IE11dGV4KSwgQm9ycm93ZWQoJlwnYSBNdXRleCknLCAnQm9ycm93ZWQoJlwnYSBNdXRleCksIFByaXZhdGUoKm11dCBNdXRleCknKQppZiB2YXJpYW50PT0xMDoKICAgIGE9bi5pbmRleCgnICAgIG1hdGNoIHRhcmdldCB7XG4gICAgICAgIFRhcmdldDo6UHJpdmF0ZShwKSA9PiB7Jyk7IGI9bi5pbmRleCgnICAgICAgICBUYXJnZXQ6OkJvcnJvd2VkKG0pID0+IHsnLGEpOyBjPW4uaW5kZXgoJyAgICB9XG4gICAgKG9sZCwgVHJhY2tlZChzaGFyZSkpJyxiKTsgZD1uLmluZGV4KCcgICAgICAgIFRhcmdldDo6UHJpdmF0ZShwKSA9PiB7JyxhKTsgbj1uWzpkXStuW2I6Y10rbltkOmJdK25bYzpdCmlmIHZhcmlhbnQ9PTExOgogICAgbj1uLnJlcGxhY2UoJyAgICAgICAgbGV0IG0gPSB2c3RkOjpyYXdfcHRyOjpwdHJfcmVmKHAsIFRyYWNrZWQob3RoZXIudHJhY2tlZF91bndyYXAoKSkpOycsJycpOyBuPW4ucmVwbGFjZSgnICAgICAgICBmaW5pc2goU2xvdzo6T3RoZXIobSwgVHJhY2tlZChyaWdodCkpLCBUcmFja2VkKGJvZHkpKS4wJywnICAgICAgICByZXR1cm4gZmluaXNoKFNsb3c6Ok90aGVyKG0sIFRyYWNrZWQocmlnaHQpKSwgVHJhY2tlZChib2R5KSkuMDsnKQppZiB2YXJpYW50IGluICgxMiwxMyk6CiAgICBhPW4uaW5kZXgoJyAgICBpZiBtLmtpbmQgPT0gMCB7JyxuLmluZGV4KCdmbiB1bmxvY2tfZW50cnkoJykpOyBiPW4uaW5kZXgoJyAgICAgICAgbGV0ICh3YWtlLCcsYSk7IGM9bi5pbmRleCgnICAgIH0gZWxzZSB7XG4gICAgICAgIGxldCBtJyxiKTsgZD1uLmluZGV4KCcgICAgfVxufScsYyk7IG90aGVyPW5bYysxMzpkXTsgb3RoZXI9b3RoZXIucmVwbGFjZSgnICAgICAgICBmaW5pc2goU2xvdzo6T3RoZXIobSwgVHJhY2tlZChyaWdodCkpLCBUcmFja2VkKGJvZHkpKS4wJywnICAgICAgICByZXR1cm4gZmluaXNoKFNsb3c6Ok90aGVyKG0sIFRyYWNrZWQocmlnaHQpKSwgVHJhY2tlZChib2R5KSkuMDsnKTsgcGFydD1uW2I6Y107IHBhcnQ9cGFydC5yZXBsYWNlKCcgICAgICAgIGxldCAod2FrZSwgVHJhY2tlZChzaGFyZSkpID0gZ2l2ZV9iYWNrKFRhcmdldDo6UHJpdmF0ZShwKSwgR2hvc3QoZmFsc2UpLCBUcmFja2VkKGludiksIFRyYWNrZWQob3duKSwgVHJhY2tlZChsYXN0KSwgVHJhY2tlZCgmbXV0IGJvZHkuZXllcykpOycsJycnICAgICAgICBsZXQgYXQgPSBhZGRyZXNzKCZtLmhlbGQpOwogICAgICAgIGxldCAod2FpdGluZywgVHJhY2tlZChvd24pKSA9IGNvdW50KG0sIFRyYWNrZWQoaW52KSwgVHJhY2tlZChvd24pLCBUcmFja2VkKCZtdXQgYm9keS5leWVzKSk7CiAgICAgICAgbGV0IChvbGQsIFRyYWNrZWQoc2hhcmUpKSA9IGxldF9nbyhUYXJnZXQ6OlByaXZhdGUocCksIFRyYWNrZWQoaW52KSwgVHJhY2tlZChvd24pLCBUcmFja2VkKGxhc3QpLCBUcmFja2VkKCZtdXQgYm9keS5leWVzKSwgR2hvc3QoMCkpOwogICAgICAgIGxldCB3YWtlID0gaWYgZXhpdF93YWtlcyh1bmxvY2tfd2FrZXMob2xkKSwgd2FpdGluZykgeyBTb21lKGF0KSB9IGVsc2UgeyBOb25lIH07JycnKTsgbj1uWzphXSsnICAgIGlmIG0ua2luZCAhPSAwIHtcbicrb3RoZXIrJyAgICB9XG4nK25bYTpiXS5zcGxpdCgnXG4nLDEpWzFdK3BhcnQrbltkKzY6XQogICAgaWYgdmFyaWFudD09MTM6IG49bi5yZXBsYWNlKCdsZXQgKG9sZCwgVHJhY2tlZChzaGFyZSkpID0gbGV0X2dvKFRhcmdldDo6UHJpdmF0ZShwKSwgVHJhY2tlZChpbnYpLCBUcmFja2VkKG93biksIFRyYWNrZWQobGFzdCksIFRyYWNrZWQoJm11dCBib2R5LmV5ZXMpLCBHaG9zdCgwKSk7JywnbGV0IG9sZCA9IHN3YXBfYXQocCwgUmVsZWFzZSwgVHJhY2tlZDo6YXNzdW1lX25ldygpLCBUcmFja2VkOjphc3N1bWVfbmV3KCksIFRyYWNrZWQ6OmFzc3VtZV9uZXcoKSk7JykKcC53cml0ZV90ZXh0KG4pCg== | base64 -d > layout.py
    echo "$old_patch" | base64 -d | gzip -d | git apply
    cp -R crates saved
    for i in {1..12}; do
        cp -R saved/velc-wait/src/. crates/velc-wait/src/
        python3 layout.py "$i"
        if rustc --crate-name velc_wait --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj "${plain[@]}" --extern "vstd=$v/libvstd.rlib" -L "dependency=$v" -o "$i.o" crates/velc-wait/src/standalone.rs 2>err; then sha256sum "$i.o"; else head -6 err; fi
    done

)
run_orders() {
    python3 verification/writes.py --wrong
    CARGO_NET_OFFLINE=false python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','borrowed2','retire2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
regen() (
    parser
    export CARGO_TARGET_DIR=$PWD/target/ledger
    gens=(tools/ledger/ledger.py verification/proof_map.py verification/contracts.py tests/contracts/table.py)
    for t in "${gens[@]}"; do python3 "$t"; done
    python3 tools/ledger/ledger.py
    for t in "${gens[@]}"; do python3 "$t" --check; done
    python3 tools/ledger/test.py; python3 verification/proof_map.py --test
    git diff --stat -- docs/porting tests/contracts
    git diff --binary -- docs/porting tests/contracts | xz -9 | base64 -w 3500 > target/payload
    [[ $(wc -l < target/payload) -le 8 ]]
    i=0; while read -r line; do ((++i)); echo "::notice title=chunk$i::$line"; done < target/payload
)
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."
task=${1:?TASK}
shift
jobs=${JOBS:-$(nproc)}
export PYTHONDONTWRITEBYTECODE=1 VELC_VERIFY_JOBS=${VELC_VERIFY_JOBS:-4}
unknown() { echo "no task $task on $(uname -m)" >&2; exit 2; }

if [[ $(uname -sm) == 'Linux aarch64' ]]; then
    verus=$(realpath -- "${VERUS:?}")
    export VERUS_Z3_PATH=$verus/z3 VERUS=$verus MUSL=$REFS/musl-prefix SDK=$WORK/run/sdk
    out=$WORK/run
    mkdir -p "$out/log"
    build() { tools/aarch64/check.sh "$out" "$REFS" "$verus" build "$@"; }
    case $task in
    verify)
        python3 - "$@" <<'P'
import sys
sys.path.insert(0, "tools/aarch64")
import build
unknown = set(sys.argv[1:]) - {u[0] for u in build.units(None)}
if unknown:
    sys.exit(f"no such units: {sorted(unknown)}; files of a crate that is no unit are proved in the units that include them")
P
        code=0
        python3 tools/aarch64/build.py --lint --out "$out/lint" --verus "$verus" --jobs "$jobs" "$@" || code=$?
        python3 tools/aarch64/verify.py --out "$out/verify" --verus "$verus" --jobs "$jobs" "$@" || code=$?
        if ((code)); then
            for log in "$out"/verify/*.verus.log; do
                if grep -q '^error' "$log"; then echo "== $log"; grep -A14 '^error' "$log" | head -n 300; fi
            done
        fi
        if ((code==0)); then compare_wait; fi
        exit "$code" ;;
    mutants) python3 verification/mutants.py --verus "$verus" --jobs "$jobs" "$@" ;;
    bounded)
        python3 verification/bounded.py --kani "$REFS/kani" --vstd "$REFS/verus/source/vstd" --out "$out/bounded" \
            --jobs $((jobs / 2 + 1)) "$@" ;;
    orders) run_orders "$verus" "$out" ;;
    contracts)
        build
        python3 tests/contracts/run.py --verus "$verus" --lib "$SDK/lib" --out "$out/contracts" --jobs "$jobs" "$@" ;;
    suites)
        code=0
        build "$@" || code=$?
        for failed in "$out"/log/*.failed; do
            [[ ! -e $failed ]] || { echo "== $failed"; tail -n 60 "${failed%.failed}.log"; }
        done
        exit "$code" ;;
    script) bash -euo pipefail -c "$*" ;;
    command) build; bash -euo pipefail -c "$*" ;;
    *) unknown ;;
    esac
    exit
fi

[[ $(uname -sm) == 'Linux x86_64' ]] || { echo 'needs Linux' >&2; exit 2; }
source tools/env.sh
# The parser of tools/ledger, which no cache of this machine has; Cargo.lock has the hashes.
parser() {
    CARGO_NET_OFFLINE=false cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml ||
        echo 'no crates for tools/ledger: ledger.py, contracts.py and proof_map.py cannot run here' >&2
}
build() {
    python3 tools/lab/quick.py
    bash tools/quick-build.sh "${MODE:-matrix}"
}
case $task in
verify)
    known=" $(python3 verification/components.py modules) ldso "
    for unit; do
        # The core and the startup code are proved by the whole build only.
        [[ $known == *" $unit "* ]] || set --
    done
    if (($# == 0)); then
        # Work in progress has no pin yet.
        sed '/^python3 verification\/boundary\.py$/d' tools/build.sh >tools/work-build.sh
        exec bash tools/work-build.sh default
    fi
    # The script of the release with other units, so that the options are the same.
    sed 's/^    all) modules+=(ldso) ;;$/    all) modules=("${@:3}") ;;/' tools/static.sh >tools/work-static.sh
    ! cmp -s tools/static.sh tools/work-static.sh || { echo 'tools/static.sh changed; adapt work.sh' >&2; exit 2; }
    mkdir -p target/work
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench|layout) compare_wait ;; regen) regen ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) python3 verification/mutants.py --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
