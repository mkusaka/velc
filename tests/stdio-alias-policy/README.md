# The nine `*_unlocked` functions that lock

musl gives `clearerr_unlocked`, `feof_unlocked`, `ferror_unlocked`, `fflush_unlocked`,
`fgets_unlocked`, `fileno_unlocked`, `fputs_unlocked`, `fread_unlocked` and
`fwrite_unlocked` to the functions of the same name without `_unlocked`, as weak
aliases. They take the lock of the stream, and so do those of velc. The functions for
one character (`getc_unlocked`, `putc_unlocked`, `getchar_unlocked`, `putchar_unlocked`
and their other names) do not lock in either library.

`fixture.c` compares the addresses, uses every function while the caller owns the
lock, and lets a second thread wait for each of the nine. `check.sh CORE MUSL_PREFIX`
runs it with both libraries and compares the ELF symbols. On AArch64
`tests/aarch64/project/run.py` runs it and `tests/aarch64/abi/dynsym.py` compares the
addresses.
