# Run Alpine's packages on velc against musl

**2027-01-03 · Adopted (first step)**

## Tried

Alpine is built on musl, so its binaries can use velc's `libc.so` as dynamic
linker and C library without a rebuild.
[compare.py](../../tests/apps/alpine/compare.py) builds an Alpine 3.25.1 root
(musl 1.2.6-r9), installs locked packages with `apk` offline, copies the root
and replaces the one file `/lib/ld-musl-<arch>.so.1`.

## Choices

- Alpine 3.25.1 has musl 1.2.6, with Alpine's patches. The reference root keeps
  Alpine's library; the unpatched build of this repository is a third root that
  is consulted when a case differs.
- Unprivileged user, mount, PID and network namespaces and `chroot`, so the
  same script runs on the AArch64 runner and in the x86-64 build container, and
  downloaded programs get neither root nor the network.
- The rootfs and every package are pinned by SHA-256 in
  [compare.py](../../tests/apps/alpine/compare.py) and `packages-<arch>.lock`.
  `run.sh --lock` rewrites the lock of one CPU.
- A weekly and manual workflow, not the landing run: it depends on a mirror
  outside the repository.

## Found

The 21 cases gave equal output and status on both CPUs, and no velc defect. A
wrong library (`/bin/true`) in velc's place made the cases differ. The cases
cover shells, file and text tools, `apk` and the compressors; they say little
about threads, sockets, locales or `dlopen`.

## Benefit and drawback

Unmodified distribution binaries exercise the loader, symbol set and behavior
with no fixtures of our own. The mirror drops superseded package versions, so
the run will fail on a download until the lock is renewed.

## What would change it

Move it into the landing run if it finds regressions that the other gates miss
and the downloads are kept by the project.
