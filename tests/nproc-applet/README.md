# Synthetic topology: original BusyBox nproc only

Run check.py with --core (built velc target/velc), --musl (pinned musl
prefix), --checkout (cached pinned BusyBox release) and --profile
(tests/apps/busybox-wide-profile.json). The gate checks the exact 115
applet profile and runs only nproc. One upstream static input closure is
used for both libraries. No symbol interposition is needed or tested in PIE.

The ordinary profile has LONG_OPTS disabled: --all and --ignore do not
change the count. A separate optional --long-options fixture build enables
the upstream flag support with the same applet list. It must not be
reported as the ordinary profile. The fixture retries the original
2048-byte affinity call with EINVAL, then supplies a 4096-byte synthetic
mask with nine set bits. The --all source uses opendir/readdir, not sysconf;
opendir is redirected to a preopened generated directory containing five
synthetic matching names plus noise. Actual libc fdopendir/readdir still
own the traversal. A child-only filter refuses real affinity/sysinfo,
post-preopen file opens, sockets, affinity mutation and execution of other
programs. No real CPU topology is used, and none of timeout/watch is run.
The actual native CPU helper gate (tests/sched-native/check.sh) is separate.
