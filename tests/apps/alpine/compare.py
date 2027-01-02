#!/usr/bin/env python3
"""compare.py --velc LIBC_SO --work DIR [--musl LIBC_SO] [--lock] [REGEX]

Runs the cases of cases*.sh in two Alpine roots that differ in one file, the
dynamic linker /lib/ld-musl-ARCH.so.1: Alpine's musl and velc's libc.so.
Needs Linux with unprivileged user namespaces; downloads only pinned files.
--musl adds a third root with an unpatched musl 1.2.6 for the cases that differ.
--lock resolves PACKAGES again, with the network, and rewrites packages-ARCH.lock;
it runs no case."""
import argparse, difflib, hashlib, os, pathlib, re, shutil, signal, subprocess, sys, tempfile, time, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
MIRROR = "https://dl-cdn.alpinelinux.org/alpine/v3.25"
ROOTFS = {  # alpine-minirootfs-3.25.1 (musl 1.2.6 with Alpine's patches)
    "x86_64": "b1382140c8e6c1b83d2aa7a1e2f1ea96d049110e9e75f79ea64af63ec0fa5a53",
    "aarch64": "ec3045bc27d4fdb0a6f4405f7f8a71058477832225c03f853f062e949d442964",
}
PACKAGES = """bash coreutils grep sed gawk findutils tar xz zstd
    python3 python3-tests perl ruby redis nginx curl openssl git sqlite postgresql18 nodejs gcc g++ musl-dev make
    git-daemon linux-headers icu-data-full ruby-libs postgresql18-client""".split()
SOURCES = {  # the upstream test suites of the installed programs, unpacked in /src
    "https://busybox.net/downloads/busybox-1.38.0.tar.bz2":
        "34f9ea6ff8636f2c9241153b9114eefa9e65674a45318ae1ef95bb5f31c53bb2",
    "https://ftp.gnu.org/gnu/bash/bash-5.3.tar.gz":
        "0d5cd86965f869a26cf64f4b71be7b96f90a3ba8b3d74e27e8e9d9d5550f31ba",
    "https://ftp.gnu.org/gnu/gawk/gawk-5.3.2.tar.xz":
        "f8c3486509de705192138b00ef2c00bbbdd0e84c30d5c07d23fc73a9dc4cc9cc",
    "https://ftp.gnu.org/gnu/grep/grep-3.12.tar.xz":
        "2649b27c0e90e632eadcd757be06c6e9a4f48d941de51e7c0f83ff76408a07b9",
    "https://ftp.gnu.org/gnu/sed/sed-4.10.tar.xz":
        "b8e72182b2ec96a3574e2998c47b7aaa64cc20ce000d8e9ac313cc07cecf28c7",
    "https://ftp.gnu.org/gnu/coreutils/coreutils-9.11.tar.xz":
        "394024eda0a5955217ceda9cd1201e65dc8fa3aa29c2951135a49521d57c3cc3",
}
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

def chroot(root, argv, timeout=TIMEOUT, user=False):
    """(status, stdout, stderr, seconds) of argv in the root, in a process namespace of its own."""
    # The shell of the host stays process 1, so signals act on the program as usual.
    inner = ('mount --rbind /dev "$1/dev"; mount -t tmpfs shm "$1/dev/shm"; '
             'mount -t proc proc "$1/proc" 2>/dev/null || mount --rbind /proc "$1/proc"; shift; "$@"; exit $?')
    # A server that refuses to run as root gets a user namespace in which the files of the root are its own.
    enter = (["unshare", "--user", "--map-user=70", "--map-group=70", f"--root={root}", "--wd=/"] if user
             else ["chroot", str(root)])
    start = time.monotonic()
    # Into files, and only their first megabytes back: a case that loops must not fill the memory.
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        p = subprocess.Popen(["unshare", "--mount", "--pid", "--fork", "--kill-child", "sh", "-c", inner, "sh", str(root), *enter, *argv],
                             env=ENV, stdin=subprocess.DEVNULL, stdout=out, stderr=err, start_new_session=True)
        try:
            status = p.wait(timeout)
        except subprocess.TimeoutExpired:
            os.killpg(p.pid, signal.SIGKILL)
            p.wait()
            status = "timeout"
        out.seek(0), err.seek(0)
        return status, out.read(1 << 22), err.read(1 << 20), time.monotonic() - start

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
    sources = [fetch(url, work / url.rsplit("/", 1)[1], want) for url, want in SOURCES.items()]
    return tarball, packages, sources

def base_root(work, arch, lock):
    root = work / "base"
    tarball, packages, sources = download(work, arch, lock)
    print(f"rootfs {tarball.name} sha256 {digest(tarball)}")
    root.mkdir()
    subprocess.run(["tar", "-xzf", tarball, "--no-same-owner", "-C", root], check=True)
    (root / "pkgs").mkdir()
    (root / "src").mkdir()
    for f in sources:
        subprocess.run(["tar", "-xf", f, "--no-same-owner", "-C", root / "src"], check=True)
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
    # Only root is mapped, so a script that gives a file to a service account fails; the files are there.
    status, out, err, _ = chroot(root, ["/bin/sh", "-c", "apk add --no-network /pkgs/*.apk"], 900)
    if status != 0:
        print(f"apk add: status {status}\n" + "\n".join((out + err).decode(errors="replace").splitlines()[-40:]))
    checked(root, ["/bin/sh", "-c", "command -v bash python3 perl ruby redis-server nginx curl git initdb node g++"])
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
    """Sections of cases*.sh: '== name [bash] [user] [SECONDSs]', then the script.
    The lines before the first section of a file go in front of each of its scripts."""
    found = []
    for path in sorted(HERE.glob("cases*.sh")):
        head, start = "", len(found)
        for line in path.read_text().split("\n"):
            if line.startswith("== "):
                name, *flags = line[3:].split()
                seconds = [int(f[:-1]) for f in flags if f[-1] == "s" and f[:-1].isdigit()]
                found.append((name, "bash" if "bash" in flags else "sh", "user" in flags,
                              seconds[0] if seconds else TIMEOUT, [head]))
            elif len(found) > start:
                found[-1][4].append(line + "\n")
            else:
                head += line + "\n"
    names = [c[0] for c in found]
    assert len(names) == len(set(names)), "two cases with one name"
    return [(*c[:4], "".join(c[4])) for c in found]

def run(root, case):
    _, shell, user, timeout, script = case
    shutil.rmtree(root / "tmp/w", ignore_errors=True)
    (root / "tmp/w").mkdir()
    (root / "tmp/case").write_text("cd /tmp/w\n" + script)
    status, out, err, secs = chroot(root, ["/bin/" + shell, "/tmp/case"], timeout, user)
    # Lines "info ..." are measurements: shown, not compared.
    lines = out.split(b"\n")
    info = [l.decode(errors="replace") for l in lines if l.startswith(b"info ")]
    return status, b"\n".join(l for l in lines if not l.startswith(b"info ")), err, secs, info

def show(a, b):
    """Both statuses and what differs in the two streams."""
    print(f"  status: musl {a[0]}, velc {b[0]}")
    for kind, x, y in (("out", a[1], b[1]), ("err", a[2], b[2])):
        xs, ys = (t.decode(errors="replace").splitlines() for t in (x, y))
        lines = list(difflib.unified_diff(xs, ys, "musl", "velc", n=2, lineterm=""))
        for line in lines[2:150]:
            print(f"    {kind}| {line[:300]}")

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
    if args.lock:  # it had the network, so no case runs
        return
    # loopback of the private network namespace
    checked(base, ["/sbin/ip", "link", "set", "lo", "up"])
    libs = {"musl": base / f"lib/ld-musl-{arch}.so.1", "velc": args.velc}
    if args.musl:
        libs["ref"] = args.musl
    roots = {k: swapped(base, work / k, arch, v) for k, v in libs.items()}
    for k, v in libs.items():
        print(f"{k}: sha256 {digest(roots[k] / f'lib/ld-musl-{arch}.so.1')}")
    results, slower = {}, []
    for case in cases():
        name = case[0]
        if not re.search(args.pattern, name):
            continue
        a, b = run(roots["musl"], case), run(roots["velc"], case)
        ta, tb, verdict = a[3], b[3], None
        # Run both again before a difference or a slowdown is believed.
        if a[:3] != b[:3] or tb > 1.3 * ta + 0.3:
            a2, b2 = run(roots["musl"], case), run(roots["velc"], case)
            ta, tb = min(ta, a2[3]), min(tb, b2[3])
            if a[:3] != a2[:3]:
                verdict = "UNSTABLE"
            elif a[:3] == b[:3] and a[:3] != b2[:3]:
                verdict, b = "DIFFERS", b2
        if not verdict:
            # Equal failure tests nothing, unless the case says why musl fails it.
            expected = re.search(r"^# fails under musl: \S", case[4], re.M)
            verdict = "DIFFERS" if a[:3] != b[:3] else "same" if a[0] == 0 else "same-failure" if expected else "BOTH-FAIL"
        results[name] = verdict
        slow = tb > 1.3 * ta + 0.3
        if slow:
            slower.append(f"{name} {ta:.2f} -> {tb:.2f} s")
        print(f"{verdict:12} {name}  musl {a[0]} {ta:.2f} s, velc {b[0]} {tb:.2f} s{'  SLOWER' if slow else ''}  ({a[1].count(b'\n')} lines)", flush=True)
        for side, r in (("musl", a), ("velc", b)):
            for line in r[4]:
                print(f"    {side} {line}")
        if verdict == "DIFFERS" or verdict == "UNSTABLE" and b[:3] not in (a[:3], a2[:3]):
            show(a, b)
            if "ref" in roots:
                c = run(roots["ref"], case)
                print(f"  unpatched musl equals: {'Alpine musl' if c[:3] == a[:3] else 'velc' if c[:3] == b[:3] else 'neither'}")
        elif verdict in ("same-failure", "BOTH-FAIL"):
            print("\n".join("    " + l[:300] for l in (a[1] + a[2]).decode(errors="replace").splitlines()[-15:]))
    count = {v: list(results.values()).count(v) for v in sorted(set(results.values()))}
    print(f"{arch}: {len(results)} cases {count}")
    print(f"differs: {[n for n, v in results.items() if v == 'DIFFERS']}")
    print(f"unstable: {[n for n, v in results.items() if v == 'UNSTABLE']}")
    print(f"fails under both: {[n for n, v in results.items() if v == 'BOTH-FAIL']}")
    print(f"over 1.3 times musl: {slower}")
    sys.exit(bool({"DIFFERS", "BOTH-FAIL"} & set(results.values())) or not results)

main()
