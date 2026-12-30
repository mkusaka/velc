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
old_patch='H4sIAO09NWsAA9VbbXPbxhH+zl9xsWcUwARhUqLeaFujxpM2naZR6njaD54MewKOIioQYABQtOLov3d37w64O4AvsuzOlKMRCeCwt9jXZ/cOcTKbscHgJqkYfxkVvBLlyzuRRoM1T6qXZRG9jEajsCjZ9barvSSLxUc2i8d8PI5PwnB8Or6+Po3HbDQcnozHvcFgsJ1+r9/v75jj8pINTs+CU9an/3B4J4pV+Q371GPiYyWKjD17+4zNMraoPk5XWZpHt95ywl4sVhX7+6oSHwM2F2k8Ye8LHt2K+HW5WopiMsnyYsHTyeQHuHgRsLyaw9l60NWySvLs9YEz+EdeVhcwOsoX5mg16i2evfDZ4IJ5cDU5OvR7DD+F+G2VFKJkamDEF8IjGpd+wJw5eBSJsvSWAbu69ZB1HEPswQ9JDz/uXWmar0XsGffICcLrPL4PmPskRZ4vvPYE4R1PV8LzYaYBziKycoWMF+zNGzZkf/whfx3qG1hSsp/yTMDJCzUo6PW33/k4TsJbMDNJw5wD9Y+fVFRaDd7cZ29I2a+02MtVWnlqvul0Wc0LwePpAs2itpWgvh+Z8DUHSn5wOONpKdSX34t3+o4kX1ZwaYsP2aOULx0OxWF0zQ/DcHY2EmJ2eriHLzmUtviUMxJ96/gcfQv+n6FvLVfXrLpfCvYdL0GnzPvLPC+rf/LidZJVYPfKLcgNfJAyjs+XIpMy9lm5FBH6YlnlBb8RHup2Yt0VsNsJ+wnsvyQ/uc7zVKtywatozvAWfQY/0rou2G3IK21tyjjx8wsoyYOZ9QiwDnkqXFYF2DE7OGBFmJTTJEsqTx22TQtO34azlN/g4ejwTNrwZ07gGPgy5UnmHdTT+g1x/FhTe8nM5e8A+WHfIJef2HB1dMgemABThCO88OD3mENulZXJTSbiySSJjXlDdA0fZ7mln9uGosmIolSj1ZGKPg89+EPbGZ0M0XhGJ6PGetAaajPI10l242UTlvGK1P02X2VVCZzXP0CbcDlgYZiB2+FwH57vgUxLW9USbGJG9IC49F6vkj6rYvvPolgkZQlWFjB9RTHdffG3lVjBxP/Ar+Zs21yVcDGi60H5qpow75c5L0QcsB+TmfCdMN9YJxkzGC1ajAxfcGJwMXQMUp3sNEvi9LLbNvcjv8Ec7UnbRulMTJbZxeiT7dMhWlsp/ghhhL/7HtNc1W+608iXRE2NlzmkHmmdbe6QAqBn/zHJ8Hk4aL7mCjICiGZiyilgvEyFAPiB1PNbAaY/BAkEe2QNqZ4tCaMeoHLFiRien58dR5Arxkez+PD4fI9c0RDZkiaaQejl4+EoGB2xvvqGU+CJEfqvB85yoDCWzqFJduc3wOhAuslFcz1fZ8b1q3UGiEmK3MP5IQDYY30MNqw3ePnyJbvKGGRmCAfJHXDNlrya04n1PE/FIL/+j4gqyChFka8BfsQgSTHLC0FjxMdozrMbEfYGIlst2Hte3Ijq9bf8AvT6s6ToNaARtPsdEQI2Dr7l6iSw0kdG3oKrpwJSZMlWYOh5lt4znjEex+D9JZiJPSVEuyxOMKiQyQEMrJI0VZyGvb4R6tq8vePrffhivTrqKt6mFZHxwGYlwYClENL2TscHGDpUHscbYajfXJHJuoLBdbCTs0wmWprLdtJc+kETZ/R4fMINY5k7tn74hbqBEhncYseHhYoilFuVm3eN0nHDzWzj8TFmNvklLR6A5vQm96RQG5F+nt032FVnFdRwiTcB6qLvV82YvEa0Suo0927Rf9om6092WKbUyqt8kUSQOu54kfCs+gYfCwdHHXdo7m4QImpXe8OiV+1hOeqIlWu+hCkQcb+TJtqIBw0sVLKYSsfAIqS+foDyiaRWm7PiHuwWcCip7FSq7LRR2U1yJ6bXMLSlNYK1Hsk5BrXQ4Ws0/ouNGm2eqgiHVtkz5yWgwdFlwOCWgNU4xrerlAWI4HH6uysrsNSCr6FygQQO/6aFmJkVS7fYtjvZE6jucseF9iPDeNGjdWSsHVOq7Hh8RMUHfUn82IJ8KthPZU5qMo6PEQ9j8b9B6P9mkAEg3mPUleZINQ4DEqCLki1kjoI8AdGaQEvJ70s8lr5WsqQKLcgZpTA0boDsTMFOI+PBvHAgHd0MnqTUfKafFUrvOs4oC1m4wIkCFRpcGOUZsA6p1VflDoZCQibeosGFCqx9xiQb55BpdosISMLefMJ+oPnQ9Sbse/gPU9VKMcRACj45CU5AwfDlKhgjKpbfhkCR3wkDAImA/H6KWXVC1AKI25AxJ+wFsc7eJ5CvgC1lbarT0Fin3THwALCHQ3n8Gk/g8eiyFq5h1vYVpgcPazAuheDJcQBA/RCAnnk4AmmQoBc5hMPYGjoy/bJjKotsiE6oLxssLuzqwGBvJwkVi6RrfWKA501in1qu5r+iSgwVeTI+D0Zj1j85HgaHo7YqbwH0ll1wMMv9VlPtnZitSp5eGLH2Otfu/NcMe3o8ZRFPU8zaHBgkvxYAFeF8nJRLjKKiAI99/iHJUsDmHk/X4NH+r72BzZhq8nRwRnGo4U21ARuG4nsz+mP6+Q7OOd098vW6uycrqwUkKOUs5CnwU5ILhfQWuM6vU0Cb9RU0jE6+N6GNL8J832K+xZKbrLakFKqJTGsjX9EnsVCjXgka2rJxo27xHFj3Ne3I1vRO7tHC30V/oWk92OFDdxaVIGYJGGEtinUSi8JzSRlj6IxM+P0tCf9JabkWzH4Zv52b+25u9qYBUyAIeaXuILb/VK7xX7VxKpoaBg9MMYBpZU0BccJqvDawEEMbjgtpGqqbX0mvofnX/NYAgTTGR1Ya5NbxNA58sxGbjbhtTOPiSdRcqDFk/xFMVV0w8gvxUQtQDwEzgFtgfgjYeJ6KI05nkFMTlq+yJS9u4aJW6yae1EMptKbbNfZVtBSK/ZS9+yen464k/vQAqyP/FVbRGOkVWAQkLe5EwTjEqJkoRBZBJZ/DIdkp4yn28u91tQuPepODF8MIagmAZGxER5X1L2m+lnW1NMIr7PQ3hXTN3ut3yc28utBuJYeZS0r2uMBNcUhRrhVpePEvYMhblcnvjWnBKISpScTcavE1naB7EZWRFk5PghFgqZOzMX639ACxKCnnHo9w/gk96GMSgpccOT3M2qjauaoBIxTd5JxmOYMf5GAykZJbBKxAQVEg0itVdAaKpoa0EZy7qCwVFYg5Oc9k0MfWblV6djhV4y7lQGsKk/uGPikHvYbCmjJ/IL/OixgrVvK2N3j10kTPuonunjd6tZSNoD4kmrJCvAxUX3xkcfOwCc0+KR/VKlFKIo2Bm5hynTbaQQgpZYeZ/PuikF1lCTEt/LoHvYBN9yHJtpIk1UwdzTQEhnL5xUDS6pi64LHEHFL4dStZ1+swRCukq2bfZNyOYat2NTyl6rPLiDjl2b2+7DiiEYexh2Al7x323jFHp+nLW9x5sVhxZ97TE5zej5mfdHoyko9aMTVoOE0hz+BErqYhEUhIFOrOqZNzOmy3Bb5QoJMJ508M0GUSsxjmLvJ7VgqwukwkKHxs5+bYnAbTKGS3W2AdgjmnDNnVqkJnj8FmKNWULM7RiNBoKqpMDKatJTFBN3mibsO+ExXE24Wg9dXOSposzxObuwHUPRB22Vo3LKBUJ1+A/E++gUnTw1N6ycehbOLozyLaaiR0PD8G1Q0isPZuuA2F00PqGJ0ejbpMQynSq9uDWewaQ3tGvcT3YC40kAmggHWvHtv8iCtkVfptSf4Vsr+hDn4XRY4DSrkQgMPIdHAU1Ka80G30UK4eqPpXlrYolwTKWjkZTsMV7Z9REZISbRxZangE+TPiFJUg9Yl0tsXaaG8FRYQJeycDg9roooGKXOVEMeMvO/bRUMCFxhL4iyKoV+SJ7uDi6nY61PVa00FHFY2OUVXnweHY0dWTedxES++dsff/7EncXPzAAAeZymBO3agj2QHlGbusNbYBSKfFQZ6UomoYS+ft2IGgnHHTHa09BDQf8oXjrsyVGetumSubcfVtht7qFmC/ebDuzTcW6V7/odfv9Z9/AJCezBJMS8siX87BtaJfrX6GpSIN2Yyuxm79BOx6QoHcVFS/sdQdtXWzpcpSJQrDQqMwTcAO2jp/RBuiTa9pOKjQ2G5addZUU4hOxb1ry3XWJcQ22VSISBtq994O1A42aS6PbBjRPU3DqFuogSsCE99vlW1HpWHtQeswbNWyqQ28hpcELp/Yy7G3sW1kvHuD2lfiyYxPuiWjGl1Z7tcNJzn5J9pBKIEjxfC5L6M3fAFX3kxeoh1VMsjPfN9qEOkpVAKr6XdkBiMxUKPK7VF1d650k+F0fEbl7enJMaaNDW2Gp7hEA0B1A7yr392M2r/pVT/UKlsXfOmZYHefTpge94huWLNOqJtQcnfil+yFfQZbugb5CixZEvWiPDZYkh2y/Vpk+FElhFPxbO2UuaWUUbfr7lmrplG3Nh6FH16Woqgky2bNSifMolU10aFW1Zda68umWFAidjvPNi5sRu9uMZNft+y5Jf96vxyFGR0UslxHBBlYZIhpwoLa49smjwKqmbWUU1fZto+31BEOG5vtILB0Cbh5sosgM3L27u1bVA7yFB51yxYua5DePh+dn53P+HEYzkbRTFzPhnts47IJbdnKZQ+kNdmz4+DojPXx+3ikdkrU/YRyjfJumrlZ3oIQeh9h5zIe4ghZXb+vqyWMenJtXnZuwUkTsn3OJC3cBBqyP0OhTbWTUXxRKzcvYpbhFiU8lMRlId69AGg+zn1XY9rNE/UDORDqs9YA3f34HSCoewHQgjpPwQgbkUevb4tGLy5qlt1Fxn3ltAlqOi9NSA99VKfmsNVYt97auPDdRcx6j6suMswKo97Yb61ydizFfkVNqLan2bWUG9qbPb3utgAVZN9A/JxMLAEEzPVF3dc0CxW3+gMWvqnBKk5W72hv6kIHaTpbvOrE3IEUvzwYJceQlJwwZW0zcMDDC6ksq3FrgtX9lmlt17C3z1nrFP8zsGzNujuhK17M7d0Pwebn27xmXItLCp/6vY9VhkElXzW4QVE0JGpIyiucFUWzZ61l6Cw9mcqYbwbp1j26KNASoS0E0zzz5oEy/KCxe4zhWCxYFPSdekXU4LsNH/v7zQ2ME/DbyIFFx3NYqDp2jbTR167VCQPqygd+sI1CIVqlRXfvlIwvatOf3LW2qlQjBDM5Zn2ugUKSyf16aXJd8OIeI63a4g0iWiQl7eirR8/gHHsLl3EXW0UoQ6MDBTXC3qANEPrPP0QgYPqhrtFCM/Zh8DVC8+UwAz3YLxE6bw/ul9UgoTk9FPudjIVc2rLMQL4Wt+8uIqL+JVLXrvfrBqbFK8StDzdAd/l23UbobgCTLVGp/bKeZaxdML42NUSkJeBINsMlHbW9DC0MgxGXXjjBhR/qMijzCqhLj3GG7Iz2GORZJ/K0gHQ8FVm8oRG9CVBteAfVfflUP6J8P7EZv/v10/YrpnqhXL9f2o1fL9XLkPpdUuvVTYeE0c9rXnPtbOV1vjzKOtaKNXw1KezDwrbOXOcMXd013YnAre21DBTwseOt7k65cLPV1NDrnPK95pPzkfti8/MPq6zkM+GBgd1OSyHXoN+wZyGYURViiRd2v876DO3Qfi9603uvX8M0nfeid1uk/Sb0U+3z8nEG+n9lk25kca1M+hmGu/8C/zCAhd4/AAA='
extra_task='bench'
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
set -euo pipefail
# Named locks link their owner into the TLS robust list. AArch64 uses the native thread layout.
for version in old new; do
    nm -g --defined-only "$version/wait.o" | awk -v tag="$version" 'NF==3 {print $3,tag "_" $3}' > "$version/names"
    objcopy --redefine-syms="$version/names" "$version/wait.o" "$version/bench.o"
done
cat > run.c <<'C'
#define _GNU_SOURCE
#include <assert.h>
#include <pthread.h>
#include <sched.h>
#include <time.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
typedef int op(void *);
extern op old___pthread_mutex_lock,old___pthread_mutex_unlock,new___pthread_mutex_lock,new___pthread_mutex_unlock;
extern op old_mtx_lock,old_mtx_unlock,new_mtx_lock,new_mtx_unlock;
static op *locks[]={old___pthread_mutex_lock,new___pthread_mutex_lock,old_mtx_lock,new_mtx_lock};
static op *unlocks[]={old___pthread_mutex_unlock,new___pthread_mutex_unlock,old_mtx_unlock,new_mtx_unlock};
static _Alignas(64) uint32_t word[16];
static _Alignas(64) unsigned long value;
static pthread_barrier_t start,done;
static int cpu[2],n,which;
static void pin(int i){cpu_set_t set;CPU_ZERO(&set);CPU_SET(cpu[i],&set);assert(!sched_setaffinity(0,sizeof set,&set));}
static void run(void){op *lock=locks[which],*unlock=unlocks[which];for(int i=0;i<n;i++){assert(!lock(word));value++;assert(!unlock(word));}}
static void *peer(void *p){pin(1);for(;;){pthread_barrier_wait(&start);if(!n)return 0;run();pthread_barrier_wait(&done);}}
static long stamp(void){struct timespec ts;assert(!clock_gettime(CLOCK_MONOTONIC,&ts));return 1000000000L*ts.tv_sec+ts.tv_nsec;}
int main(void){
    cpu_set_t allowed;assert(!sched_getaffinity(0,sizeof allowed,&allowed));int j=0;
    for(int i=0;i<CPU_SETSIZE&&j<2;i++)if(CPU_ISSET(i,&allowed))cpu[j++]=i;
    assert(j==2);pin(0);pthread_t tid;assert(!pthread_barrier_init(&start,0,2));assert(!pthread_barrier_init(&done,0,2));assert(!pthread_create(&tid,0,peer,0));
    unsigned kind[]={0,1,2,128,129,130,1};
    for(int r=0;r<=20;r++)for(int k=0;k<7;k++)for(int t=1;t<=2;t++)for(int i=0;i<2;i++){
        memset(word,0,sizeof word);word[0]=kind[k];which=(i^(r&1))+(k==6?2:0);
        n=t==1?300000:65000;value=0;long begin=stamp();if(t==2)pthread_barrier_wait(&start);run();if(t==2)pthread_barrier_wait(&done);
        long delta=stamp()-begin;assert(value==n*t && !word[1] && !word[2]);if(r)printf("%d %d %d %.4f\n",k,t,which&1,(double)delta/value);
    }
    n=0;pthread_barrier_wait(&start);assert(!pthread_join(tid,0));
}
C
if [[ $(uname -m) == aarch64 ]]; then
    (cd "$OLDPWD"; tools/aarch64/check.sh "$WORK/run" "$REFS" "$VERUS" library)
    cc=("$SDK/bin/velc-cc" -mno-outline-atomics)
    libs=()
else
    cc=("$MUSL_PREFIX/bin/musl-gcc")
    libs=(deps/rustc/velc_lock.o)
fi
for order in 'old/bench.o new/bench.o' 'new/bench.o old/bench.o'; do
    "${cc[@]}" -static -O2 -pthread -fno-pie -no-pie -Wl,--gc-sections run.c $order "${libs[@]}" -o timing
    timeout 150 ./timing >> samples
done
python3 - <<'PY'
from statistics import median,quantiles
from collections import defaultdict
s=defaultdict(list)
for row in open('samples'):
    k,t,i,d=row.split();s[int(k),int(t),int(i)].append(float(d))
for k,name in enumerate(['normal','recursive','checked','shared','shared-rec','shared-checked','C11-rec']):
    for t in (1,2):
        a,b=s[k,t,0],s[k,t,1];assert len(a)==len(b)==40
        print('ns/pair',name,t,*[list(map(lambda v:round(v,3),quantiles(x,method='inclusive'))) for x in (a,b)],'paired',round(median(y/x for x,y in zip(a,b)),4))
PY

)
run_orders() {
    python3 verification/writes.py --wrong
    CARGO_NET_OFFLINE=false python3 - --verus "$1" --out "$2/orders" --jobs 3 <<'PY'
import sys
sys.path.insert(0, 'verification')
import orders as o
o.TESTS = {k:v for k,v in o.TESTS.items() if k in ('mutex2','mutex3','borrowed2','retire2','named2','cond2','again_mutex2')}
o.ROWS = [r for r in o.ROWS if r[0] == o.NORMAL]
print(o.TESTS, [x[1] for x in o.ROWS])
sys.exit(o.main())
PY
}
mutants_named() {
    python3 - "$@" <<'PY'
import sys
sys.path.insert(0,'verification')
import mutants as m
names='__pthread_mutex_unlock mtx_unlock unlock_entry unlock_and_end lock keeps let_go give_back finish unlock unlock_any unlock_answer mutex_unlock destroy mtx_destroy pthread_mutex_destroy retire record_end on_take on_release open_mutex'.split()
m.ROWS=[r for r in m.ROWS if r[0]=='wait' and r[1] in ('normal.rs','standalone.rs','mutex_state.rs','c11.rs') and (r[2] in names or r[2] in (None,'const'))]
print(sorted(set(str(r[2]) for r in m.ROWS)), len(m.ROWS))
sys.exit(m.main())
PY
}
regen() (
    if [[ $(uname -m) == x86_64 ]]; then parser; else CARGO_NET_OFFLINE=false cargo fetch --quiet --locked --manifest-path tools/ledger/Cargo.toml; fi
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
        if ((code==0)); then compare_wait; if [[ $extra_task == regen ]]; then regen; fi; fi
        exit "$code" ;;
    mutants) mutants_named --verus "$verus" --jobs "$jobs" "$@" ;;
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
    bash tools/work-static.sh target/work all "$@"; case $extra_task in bench|layout) compare_wait ;; review) compare_wait; parser; export CARGO_TARGET_DIR=$PWD/target/ledger; python3 verification/proof_map.py --test ;; regen) regen ;; orders) run_orders "$VERUS_DIR" target/work ;; esac ;;
mutants) mutants_named --jobs "$jobs" "$@" ;;
suites)
    build
    pattern=$(IFS='|'; echo "$*")
    python3 tools/lab/commands.py . "target/work.json" 2 "$pattern" ;;
script) parser; bash -euo pipefail -c "$*" ;;
command) parser; build; MUSL=$MUSL_PREFIX SDK=$ROOT/target/velc bash -euo pipefail -c "$*" ;;
*) unknown ;;
esac
