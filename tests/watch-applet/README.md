# Original BusyBox 1.37.0 watch, two private no-title frames

This opt-in Linux x86-64 static test uses the untouched pinned 115-applet profile and exact same applet objects for both providers. It invokes only watch. Its original parser, argv concatenation, ANSI clear/flush loop and one-second inter-frame wait run directly. Exact output is two copies of ESC[H ESC[J followed by the fixed child output. A distinct command argument must fail without executing the worker.

Original watch always calls system and has no direct-exec option. This lane links only its system boundary to a fixture adapter that accepts exactly fixture-command emit, forks and directly execveat's one privately built static worker using an inherited, preopened executable fd. It waits for and reaps each worker; after the second successful frame the adapter terminates the watch process. No shell, command evaluation, terminal, ambient file access, or external communication is used. Kernel filters deny named exec, wrong fd/flags, replacing/closing the worker fd, ambient opens, numeric PID signals and sockets; positive and self-only negative gates are required. This fixture is not an arbitrary-code sandbox, does not establish title/PTY behavior or production system/shell semantics, and requires Linux seccomp and execveat.

    python3 tests/watch-applet/check.py --core target/velc --musl "$MUSL_PREFIX" \
        --checkout "$VELC_REFS/busybox-1.37.0" --profile tests/apps/busybox-wide-profile.json
