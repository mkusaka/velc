# 0168: Separate x86-64 child startup cost from launch overhead

**2027-01-01 · Measured**

Two native runs (53169940700 and 53174282941) paired static Velc and musl
1.2.6 empty programs on a pinned CPU, with an identical Velc A/A control,
rotated order, and two link layouts. The parent calls the same host
`posix_spawn` and `wait4` for both libraries. A separate `waitpid` series
retains the original survey method. The independently linked entry shim
measures TSC cycles from ELF entry to the start of `main`; it does not time
writing its result. The explicit TLS probe checks an initialized word
and zero-filled TLS storage separately from the empty program.

| Paired excess, Velc minus musl | First run, no pad / pad112 | Repeat, no pad / pad112 |
|---|---:|---:|
| `wait4` wall per child, µs | 7.59 / 8.06 | 11.99 / 13.05 |
| Child user CPU per child, µs | 7.06 / 7.95 | 8.23 / 8.26 |
| Child system CPU per child, µs | 0.69 / 1.40 | 3.28 / 3.05 |
| Parent CPU per child, µs | −0.03 / 0.10 | 0.09 / −0.03 |
| ELF entry to `main`, no PT_TLS, cycles | 27,720 / 28,625 | 24,790 / 23,580 |
| ELF entry to `main`, 528 B PT_TLS, cycles | 3,035 / 1,210 | 3,088 / 2,710 |

The gap is chiefly in the child, not the parent's launch CPU. The wait
interval includes the child's execution, so it is not a measure of wait
syscall overhead alone. `wait4` accounting is rounded and also includes
child work outside libc startup. The entry shim localizes the excess to
before `main` without converting TSC cycles to CPU-accounting time.

`crates/velc-rt/src/lib.rs` (`init_tls` → `populate` → `populate_at`) maps a
new record even without PT_TLS. Musl's `src/env/__init_tls.c`
(`static_init_tls`) uses `builtin_tls` until the required size exceeds its
capacity. In the repeat trace Velc maps 2,656 B for the empty program; musl
has no mmap. Both set FS and the clear-TID address. With 528 B PT_TLS, both
map (3,184 B Velc and 760 B musl) and their pre-main gap is much smaller.
This supports testing a no-mmap first record; it does not price each
syscall, fault, or record store separately.

No runtime change. A static first record must not be returned to the
mapping reaper, even when the initial thread exits while others remain.
A later trial must prove placement, ownership, failure cleanup and
non-reclamation, including static PIE and dynamic-startup fallback. See
[0088](0088-caller-stack-tls.md) for related ownership constraints.
