#!/usr/bin/env python3
"""compare.py --velc LIBC_SO --work DIR [--musl LIBC_SO] [--lock] [REGEX]

Runs the cases of cases.sh in two Alpine roots that differ in one file, the
dynamic linker /lib/ld-musl-ARCH.so.1: Alpine's musl and velc's libc.so.
Needs Linux with unprivileged user namespaces; downloads only pinned files.
--musl adds a third root with an unpatched musl 1.2.6 for the cases that differ.
--lock resolves PACKAGES again and rewrites packages-ARCH.lock."""
import argparse, hashlib, os, pathlib, re, shutil, signal, subprocess, sys, time, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIRROR = "https://dl-cdn.alpinelinux.org/alpine/v3.25"
ROOTFS = {  # alpine-minirootfs-3.25.1 (musl 1.2.6 with Alpine's patches)
    "x86_64": "b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53",
    "aarch64": "ec3045bc27d4fdb0a6f4405f7f8a71058477832225c03f853f062e949d442964",
}
PACKAGES = "bash coreutils grep sed gawk findutils tar xz zstd".split()
ENV = {"PATH": "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "HOME": "/tmp/w",
       "LC_ALL": "C.UTF-8", "TZ": "UTC0"}
TIMEOUT = 60

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def fetch(url, path, want):
    if not path.exists():
        with urllib.request.urlopen(url, timeout=120) as r:
            path.write_bytes(r.read())
    if want and digest(path) != want:
        sys.exit(f"wrong checksum for {url}: {digest(path)}")
    return path

def chroot(root, argv, timeout=TIMEOUT):
    """(status, stdout, stderr, seconds) of argv in the root, in a process namespace of its own."""
    # The shell of the host stays process 1, so signals act on the program as usual.
    inner = 'mount --rbind /dev "$1/dev"; mount -t proc proc "$1/proc" 2>/dev/null || mount --rbind /proc "$1/proc"; chroot "$@"; exit $?'
    start = time.monotonic()
    p = subprocess.Popen(["unshare", "--mount", "--pid", "--fork", "--kill-child", "sh", "-c", inner, "sh", str(root), *argv],
                         env=ENV, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
    try:
        out, err = p.communicate(timeout=timeout)
        status = p.returncode
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        out, err = p.communicate()
        status = "timeout"
    return status, out, err, time.monotonic() - start

def checked(root, argv):
    status, out, err, _ = chroot(root, argv, 600)
    if status != 0:
        sys.exit(f"{argv}: {status}\n{out.decode(errors='replace')}{err.decode(errors='replace')}")
    return out.decode(errors="replace")

def download(work, arch, lock):
    """The root filesystem and the locked packages. Before the network is unshared."""
    name = f"alpine-minirootfs-3.25.1-{arch}.tar.gz"
    tarball = fetch(f"{MIRROR}/releases/{arch}/{name}", work / name, ROOTFS[arch])
    packages = []
    if not lock:
        (work / "dl").mkdir(exist_ok=True)
        for line in (HERE / f"packages-{arch}.lock").read_text().split("\n"):
            if line:
                repo, name, want = line.split()
                packages.append(fetch(f"{MIRROR}/{repo}/{arch}/{name}", work / "dl" / name, want))
    return tarball, packages

def base_root(work, arch, lock):
    root = work / "base"
    tarball, packages = download(work, arch, lock)
    print(f"rootfs {tarball.name} sha256 {digest(tarball)}")
    root.mkdir()
    subprocess.run(["tar", "-xzf", tarball, "--no-same-owner", "-C", root], check=True)
    (root / "pkgs").mkdir()
    pins = HERE / f"packages-{arch}.lock"
    if lock:
        shutil.copy("/etc/resolv.conf", root / "etc/resolv.conf")
        (root / "etc/apk/repositories").write_text(f"{MIRROR}/main\n{MIRROR}/community\n")
        checked(root, ["/sbin/apk", "update"])
        checked(root, ["/sbin/apk", "fetch", "--recursive", "--output", "/pkgs", *PACKAGES])
        lines = []
        for f in sorted((root / "pkgs").glob("*.apk")):
            for repo in ("main", "community"):
                try:
                    urllib.request.urlopen(urllib.request.Request(f"{MIRROR}/{repo}/{arch}/{f.name}", method="HEAD"), timeout=60)
                    break
                except urllib.error.HTTPError:
                    pass
            lines.append(f"{repo} {f.name} {digest(f)}\n")
        pins.write_text("".join(lines))
        print(f"--- {pins.name}\n{''.join(lines)}---")
    for f in packages:
        shutil.copy(f, root / "pkgs")
    (root / "etc/apk/repositories").write_text("")
    checked(root, ["/bin/sh", "-c", "apk add --no-network /pkgs/*.apk"])
    return root

def swapped(base, dest, arch, lib):
    """A copy of the base root with lib as its dynamic linker and C library."""
    subprocess.run(["cp", "-a", "--one-file-system", base, dest], check=True)
    loader = dest / f"lib/ld-musl-{arch}.so.1"
    alias = dest / f"lib/libc.musl-{arch}.so.1"
    if loader.is_symlink() or os.readlink(alias) != loader.name:
        sys.exit("the layout of /lib changed")
    loader.unlink()
    shutil.copyfile(lib, loader)
    loader.chmod(0o755)
    return dest

def cases():
    """Sections of cases.sh: '== name' or '== name bash', then the script."""
    found = []
    for line in (HERE / "cases.sh").read_text().split("\n"):
        if line.startswith("== "):
            name, _, shell = line[3:].partition(" ")
            found.append([name, shell or "sh", ""])
        elif found:
            found[-1][2] += line + "\n"
    names = [c[0] for c in found]
    assert len(names) == len(set(names)), "two cases with one name"
    return found

def run(root, shell, script):
    shutil.rmtree(root / "tmp/w", ignore_errors=True)
    (root / "tmp/w").mkdir()
    (root / "tmp/case").write_text("cd /tmp/w\n" + script)
    return chroot(root, ["/bin/" + shell, "/tmp/case"])

def show(label, r):
    status, out, err, secs = r
    print(f"  {label}: status {status}, {secs:.2f} s")
    for kind, text in (("out", out), ("err", err)):
        for line in text.decode(errors="replace").splitlines()[:80]:
            print(f"    {kind}| {line[:200]}")

def first_difference(a, b):
    for stream, x, y in (("out", a[1], b[1]), ("err", a[2], b[2])):
        xs, ys = x.split(b"\n"), y.split(b"\n")
        for i in range(max(len(xs), len(ys))):
            l, r = xs[i:i + 1], ys[i:i + 1]
            if l != r:
                print(f"  first differing {stream} line {i + 1}: musl {l and l[0][:200]} velc {r and r[0][:200]}")
                return

def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--velc", required=True, type=pathlib.Path)
    ap.add_argument("--work", required=True, type=pathlib.Path)
    ap.add_argument("--musl", type=pathlib.Path)
    ap.add_argument("--lock", action="store_true")
    ap.add_argument("pattern", nargs="?", default="")
    args = ap.parse_args()
    arch = os.uname().machine
    if not os.environ.get("VELC_ALPINE_NS"):
        shutil.rmtree(args.work, ignore_errors=True)
        args.work.mkdir(parents=True)
        download(args.work, arch, args.lock)
        net = [] if args.lock else ["--net"]
        os.environ["VELC_ALPINE_NS"] = "1"
        os.execvp("unshare", ["unshare", "--user", "--map-root-user", "--mount", *net, sys.executable, "-B", "-u", __file__, *sys.argv[1:]])
    os.umask(0o022)
    work = args.work.resolve()
    base = base_root(work, arch, args.lock)
    if not args.lock:  # loopback of the private network namespace
        checked(base, ["/sbin/ip", "link", "set", "lo", "up"])
    libs = {"musl": base / f"lib/ld-musl-{arch}.so.1", "velc": args.velc}
    if args.musl:
        libs["ref"] = args.musl
    roots = {k: swapped(base, work / k, arch, v) for k, v in libs.items()}
    for k, v in libs.items():
        print(f"{k}: sha256 {digest(roots[k] / f'lib/ld-musl-{arch}.so.1')}")
    results = {}
    for name, shell, script in cases():
        if not re.search(args.pattern, name):
            continue
        a, again, b = run(roots["musl"], shell, script), run(roots["musl"], shell, script), run(roots["velc"], shell, script)
        slow = max(a[3], again[3])
        if a[:3] != again[:3]:
            verdict = "UNSTABLE"
        elif a[:3] != b[:3]:
            verdict = "DIFFERS"
        elif b[3] > 3 * slow and b[3] - slow > 0.5:
            verdict = "SLOWER"
        else:
            verdict = "same" if a[0] == 0 else "same-failure"
        results[name] = verdict
        print(f"{verdict:12} {name}  musl {a[0]} {slow:.2f} s, velc {b[0]} {b[3]:.2f} s", flush=True)
        if verdict != "same":
            show("musl", a)
            if verdict != "same-failure":
                show("velc", b)
                first_difference(a, b)
                if "ref" in roots:
                    c = run(roots["ref"], shell, script)
                    print(f"  unpatched musl equals: {'Alpine musl' if c[:3] == a[:3] else 'velc' if c[:3] == b[:3] else 'neither'}")
    count = {v: list(results.values()).count(v) for v in sorted(set(results.values()))}
    print(f"{arch}: {len(results)} cases {count}")
    sys.exit(any(v not in ("same", "same-failure") for v in results.values()) or not results)

main()
