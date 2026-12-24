# AArch64 benchmarks

`run.py` compares velc with musl on native AArch64 Linux. `bench.c` has one
case per operation; each is one object linked statically with each library. The
verdicts, the noise control and the fixed limits are described in `run.py`.

```sh
python3 benches/aarch64/run.py --musl REFS/musl-prefix --velc WORK/sdk/lib --work NEW
python3 benches/aarch64/run.py ... --before OLD/sdk/lib --glibc memcpy strtod
```

`apps.py` does the same for process startup and for Lua, SQLite, GNU Make and
BusyBox, with the programs that `tests/aarch64/apps/run.py` has built:

```sh
python3 benches/aarch64/apps.py --musl REFS/musl-prefix --velc WORK/sdk/lib --apps WORK/apps --work NEW
```

Run nothing else at the same time. A result holds for the machine it was made
on; `result.json` records the kernel, CPU, load, every round and the arguments.
