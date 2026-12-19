# Original BusyBox 1.37.0 timeout: isolated static lane

This opt-in test rebuilds the untouched pinned 115-applet profile once, links the exact same objects against each native provider with no dynamic fallback, and invokes only timeout. All external input is fixed, no shell is used, and the worker is a tiny static file built privately for the test. Fast completion prints fast and exits 7. The slow worker prints slow-ready and must exit by actual SIGTERM before reaching its four-second sentinel exit. The original watcher, daemonization, wait, duration parser, and applet exec remain genuine. A pathname-private temporary working directory and an empty PATH are used.

This is not an unwrapped signal ABI test. The only BusyBox link adapter is kill: it validates the exact original leader PID and signal, and sends via an inherited kernel pidfd opened by that leader before exec. Kernel seccomp rules disallow numeric PID signals, creation of new pidfds, FD replacement/close of that exact slot, and external message reception. The fd stays tied to the original task even if the PID is reused or the supervising process disappears. Self-only preflight asserts numeric kill, duplicate replacement, extra pidfd and nonallowed signal are blocked, but the permitted pidfd signal-zero probe works. The supervisor is a local child subreaper and accepts exactly one detached watcher and one original leader; a missing watcher cannot be written up as success. Linux x86-64, pidfd, seccomp and subreaper are preconditions; absence does not pass. The applet may open /dev/null as in the original implementation. No ambient process inventory is accessed. Do not treat this fixture as a generic arbitrary-binary sandbox.

From the repository root:

    python3 tests/timeout-applet/check.py --core target/velc --musl "$MUSL_PREFIX" \
        --checkout "$VELC_REFS/busybox-1.37.0" --profile tests/apps/busybox-wide-profile.json

The run emits actual provider/binary identities and exact application results. No other applets are run.
