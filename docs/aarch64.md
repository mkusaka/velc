# Linux AArch64

velc on 64-bit little-endian ARM Linux, compared with musl 1.2.6
(`9fa28ece75d8a2191de7c5bb53bed224c5947417`). Everything here runs natively.
Results of the x86-64 build are never counted for this target.

## Build and check

The host is AArch64 Linux with GCC, G++, binutils, Python 3.11 or later and
Rust 1.100.1. `verus.sh` downloads and checks the official AArch64 Linux
release of Verus 0.2026.12.27.fb52791 with Z3 4.16.0. `refs.sh` also fetches
the matching source for the bounded checks.

From the repository root, in Bash:

```sh
WORK="$PWD/target/aarch64"
REFS="$WORK/refs"
VERUS=$(tools/aarch64/verus.sh "$WORK/verus")
tools/aarch64/refs.sh "$REFS"                 # pinned references and proof tools
tools/aarch64/check.sh "$WORK" "$REFS" "$VERUS"      # all groups
tools/aarch64/check.sh "$WORK" "$REFS" "$VERUS" build # build and audit only
```

Keep these variables in the same shell when running selected groups.

Full CI runs all of this together with `make check` and the applications on x86-64
(`.github/workflows/ci.yml`). One job builds the SDK; the others audit and test those
same files. The bounded checks need only Kani and the pinned sources. The same
runner script selects the AArch64 list with `--arch aarch64`; x86-64 runs its
own list natively and does not change this target's coverage. The musl
bug cases run without concurrent suites on their machine. `MUTANTS=K/N`
selects part K of N, keeping each function with its positive control and balancing
versions per unit as well as across the full list. `passed` requires all jobs except for unchecked prose
or a commit on main with successful full evidence on a check branch.

`refs.sh` produces musl with these hashes (GCC 14.2.0, binutils 2.44):

    e762ee14a81c002c2f58f17d158e585c4b656ad3d9a33e02585829d05b18bd9a  libc.a
    d6f868e2370b902c1a27ec8fdca044f655f3bbb722ad9f813cab5844646ea305  libc.so

`$WORK/sdk` is a prefix with headers, start files, `libc.a`, `libc.so` and a
compiler driver. `libc.so` is also the dynamic linker.

```sh
"$WORK/sdk/bin/velc-cc" hello.c -o hello              # static, the default
"$WORK/sdk/bin/velc-cc" -static-pie hello.c -o hello
"$WORK/sdk/bin/velc-cc" -dynamic hello.c -o hello     # interpreter: $WORK/sdk/lib/libc.so
"$WORK/sdk/bin/velc-cc" -shared part.c -o libpart.so
```

Do not install `libc.so` as the interpreter of a system.

## Suites

Each suite states its unit of comparison and its categories in its own
documentation. A case in which both libraries fail in the same way is counted
apart from a match.

| suite | what is compared |
|---|---|
| `abi/headers.py` | types, layouts, constants, macros and visibility in every header, C and C++ |
| `abi/dynsym.py`, `archive` | exported names, bindings and sizes; replaceable archive members |
| `driver` | link modes and rejected options of `velc-cc` |
| `gaps`, `locale`, `timezone`, `process`, `regex` | functions by area |
| `memstr` | memory, string and conversion functions at every size, alignment and page end |
| `dns` | parsers of DNS messages on damaged messages in memory, and the resolver with a local name server that sends them |
| `paths` | `realpath` on random paths with links, loops and closed directories |
| `threads`, `dynamic` | pthread fixtures; the dynamic linker on the same ELF files |
| `stdio`, `scan` | random sequences of stream operations and of scanf calls |
| `fmtfp` | printed floating-point numbers, with flags and errors |
| `strtonum` | integers and floating-point numbers read from text, with end pointers, flags and errors |
| `fuzz` (`tests/fuzz`) | parsers of foreign input on inputs found with coverage, also on x86-64 |
| `math`, `quad` | results and exception flags in every rounding mode |
| `edges` (`tests/math-edges`) | the same at every threshold of musl's C and next to it, also on x86-64 |
| `every` | functions of one `float`, one wide character or four bytes of text on all 2^32 arguments; hours of processor time, so not part of `check.sh` |
| `upstream` | libc-test `18e28496adee3d84fefdda6efcb9c5b8996a2398`, unmodified |
| `project` | the programs under `tests/`, in three link modes |
| `apps` | the test suites of Lua, GNU Make, SQLite and BusyBox |

## Proofs

`tools/aarch64/verify.py` checks each unit with its AArch64 configuration and
requires the object of the verifier to equal that of the official compiler.
Proofs cover the contracts written in the source, mostly arithmetic, bounds and
state machines. Pointers, system calls, assembly and the composition of whole
functions are trusted, as in [the x86-64 scope](../verification/README.md).
In `quad` (binary128) and `strtod` (conversion of text) only the integer steps
of the arithmetic are proven: products, quotients, lost bits and the rounding.
That `strtod` reads nothing behind the end of the text is proven too. The square
root, addition, the mathematical functions and the value of decimal and
hexadecimal text are not.
`verification/mutants.py` holds wrong versions of proven functions that the
verifier must reject. `verification/mutation.py` makes others by rule and shows which
of them neither the proof nor a test notices.

[Every public function](porting/proof-map.tsv) has a row for each target, with
three verdicts that `verification/proof_map.py` derives from the source, the
ledger and the built libraries: safety, the result, and termination. Each says who
proved it, Verus or a complete check by Kani, or what is missing. A check by Kani within
limits is not a proof, and neither is `by form`, code without anything that could go on
for ever. Tests count for none of them. `--check` fails if the table is out of
date. [The counts](porting/proof-summary.md) also say what is missing alone.

[Every unsafe or trusted place](porting/trust-ledger.tsv) in the source has a row
with its operations, its written safety condition and its Verus status, for both
targets; [the counts](porting/trust-summary.md) are separate for each. The table
is made by [`tools/ledger/ledger.py`](../tools/ledger/README.md), which parses the
source, and `--check` fails if it is out of date. Code outside `verus!` is
unverified there, also in a unit that passes Verus. The column `provable` says
whether a proof is possible at all, or whose promise the place rests on.

[Every musl source file](porting/musl-map.tsv) is mapped to the units that
define its public names; the file is made by `tools/aarch64/upstream_map.py`.

## Differences from musl

Where musl has undefined behaviour or a memory error, velc defines a result:

- `fread` and `fwrite` fail with `EOVERFLOW` if the size in bytes overflows. An
  overflowing file position fails. `fgetws` with a negative size and `pclose`
  of another stream fail with `EINVAL`.
- A `printf` format that mixes numbered and other arguments fails with `EINVAL`.
- A stream callback that claims more than it was asked for is an error.
- `fmemopen` with size zero writes nothing, and writing to `stdin` fails.
- The scanf cases listed in [its README](../crates/velc-scan/README.md).
- `regexec` reports the end of the subject where musl reports an offset after it.
- `dn_expand` returns -1 for a name before the start of the message. musl reads
  it if the memory before the message is readable.
- If the bytes that follow a pending partial character are invalid, `mbsrtowcs`
  and `mbsnrtowcs` leave the source pointer at the start of the string. musl
  leaves it one byte before the string.

Chosen differences:

- If a private condition is signaled in favour of a thread whose deadline passes
  before it runs again, `pthread_cond_timedwait` returns 0. musl may return
  `ETIMEDOUT` there although the signal is used up.
- `mkstemp` and its relatives take their names from the kernel's random source.
- `fmal` is correctly rounded where musl's binary128 version is not.
- `strtof` and its relatives round a hexadecimal number once. musl rounds twice
  where fewer than 32 bits are wanted, so that `0x1ffffff0f` with `FE_UPWARD`
  becomes `0x1.000002p+33` instead of `0x1p+33`. `strtold` also looks at every
  digit, where musl takes all behind the 29th for one half.
- `iconv` follows the standard for the four-byte characters of GB18030. musl
  gives other characters after U+D7FF, for example U+3404C for U+10000.
- `iconv` refuses an unknown escape in ISO-2022-JP with `EILSEQ`. musl adds the
  second and the third byte, so that `ESC ( 0xC2` counts as `ESC $ B`.
- `printf` with the flag `0` and a width writes spaces before `%ls`, `%S`, `%lc` and
  `%C`. This is undefined in C. musl counts the padding but does not write it.

## Known gaps

- Some mathematical functions may differ from the exact value as musl does. The
  suites compare with musl, not with exact values, except for `fmal`.
- `sys/kd.h`, `sys/vt.h` and `sys/soundcard.h` need kernel headers, as in musl.
- Speed has not been brought to musl's level everywhere; see the benchmarks.
