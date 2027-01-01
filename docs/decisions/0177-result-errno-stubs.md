# 0177: Check the errno results of four pinned stubs

**2027-01-01 · Adopted**

Pinned musl 1.2.6 `pathconf` and `fpathconf` use the same selector table.
A known selector does not set `errno`, even when the table returns -1.
An unknown selector returns -1 and writes EINVAL. The pathname and file
number are unused. Both weak utmp pathname names return -1 and write
ENOTSUP without looking at a pathname.

Verus proves the selector return and checks the actual EINVAL operand
where the unsupported branch writes. It does not prove an errno frame
for the supported branch. The first version returned a freely constructed
`Ghost(None)` there; an extra executing store could preserve that value.
Review 124 rejected the absence claim and the control that also changed
the ghost result. Remove the optional receipt and leave the two whole
results partial. The absence of a store is source and native evidence.

A9 supplies the current thread's writable word; E14 and E16 on AArch64
or E15 on x86-64 identify it, not its write permission. The positive
receipt describes the actual operand, not a later read or another thread.
The utmp body asserts its unconditional ENOTSUP operand; it has no
no-store alternative. The aliases still need the ELF identity and swapped
target checks. `getlogin_r` has no errno receipt or proved errno frame.
The spawn scheduler stubs are checked constant bodies and do not use an
optional receipt; their no-store behavior is visible in source and tested.

`tests/confquery/no-store-negative.sh` changes only the executable
supported branch and checks `_PC_ASYNC_IO` in both C entries. The original
returns -1 with incoming EBUSY; the wrong version must return -1 with
EINVAL instead. Verus still refuses wrong returns and changed operands on
the EINVAL and ENOTSUP writes. The bounded wrong raw write exercises one
aligned stack word, not live TLS. Native comparisons check the real TLS
observations against pinned musl.
