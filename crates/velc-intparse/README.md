# velc Linux x86-64 integer conversions

The static parser is independent Rust `no_std` code. It does not use an
existing libc parser, stdio, heap allocation, or a syscall. The only
external symbol is velc's per-thread `__errno_location`. It is not included
in the standalone DSO, which must not assume ownership of a host CRT's
TLS. Symbols match the pinned musl static reference: nine public C
functions and six weak aliases in the `__strto*_internal` family.

## Reproduce

Run `make static-tests audit` at the project root after bootstrap and refs.
This uses the final static library, independently verified and checked for
weak binding, raw output equality and absence of host runtime imports.

The same C object is linked into both the exact musl 1.2.6 executable and
freestanding velc. It reports 423,945 records of (result bits, end pointer
offset, errno), which are compared byte-for-byte, not just by digest.
Inputs exercise all bases, unsupported bases with representable base
integers, ASCII and high bytes, UTF-8 byte sequences, guarded memory
edges, sign and hexadecimal-prefix corner cases, signed and unsigned
bounds, wrap of negative unsigned values, and overflows followed by valid
digits or punctuation. `atoi/atol/atoll` tests stay in their defined
representable result domains. Evidence: `check.log`; detailed Verus report
is produced as `verification.json`.

`bash bench.sh` measures six illustrative workloads through actual ABI
symbols, using the same C object with candidate/musl/glibc static runtimes.
It verifies workload totals across binaries, shuffles the order each
round, pins the CPU, and preserves individual repetitions in `bench.csv`.
The CPU is virtualized, so report the host/conditions and profile rather
than inferring general performance.

## Proof and trust

Verus sees the actual compiled control source. The ordinary rustc object
and the Verus-compiled object must be byte-for-byte identical. The proof
covers ASCII whitespace and digits, sign and radix/prefix handling,
maximal accepted digit span and end offset, controlled reads before or
at the first NUL, exact mathematical recurrence for strict conversions,
representable-input recurrence for the simpler `ato*` functions, signed
and unsigned limits, saturation, negative two's-complement result,
overflow, and the errno outcome that determines whether to store it.

The proof is conditional on the standard C caller obligations: readable
NUL-terminated input, an optional aligned/writable nonaliasing end
pointer, and a velc CRT initialized for the thread. Trusted are
two promises of the C caller, which `prefix` and `lend` of `velc_base::caller`
state: the string and the end slot are there. Trusted is also the actual
errno TLS store. Every byte load and the end pointer store are proved to
have a right to their memory. The C ABI and weak linker aliases are tested,
not proved. Out-of-range `ato*` C inputs are outside the claim; the
execution intentionally uses defined Rust wrapping arithmetic. This
scope is Linux x86-64 LP64 and ASCII digit/whitespace semantics, not full
libc, locale integration, scanf or floating-point parsing.
