#!/usr/bin/env python3
"""Selected deterministic native runtime parity for the pinned static BusyBox 115."""
import argparse
from dataclasses import dataclass
from hashlib import md5, sha1, sha256, sha3_256, sha512
import io
import base64
import bz2
import fcntl
import gzip
import lzma
import json
import os
from pathlib import Path
import resource
import re
import select
import signal
import stat
import subprocess
import tarfile
import tempfile
import time
import zipfile

import busybox_wide as owned

MATH = frozenset(("atan2","cos","exp","log","pow","sin"))
PINNED_INPUTS = "fd74c90e1855e40e417eba4275c158b337ff11f25355942d6860b1b267f030e5"
TIME_NS = 946684800 * 1_000_000_000
BYTE_LIMIT = 256 * 1024
ENV = {"LC_ALL": "C", "TZ": "UTC0", "PATH": "", "VELC_FIXTURE": "verified"}
SOURCE = b"alpha\nbeta\n"
CODEC_SAMPLE = b"alpha\x00beta\n" * 64 + bytes(range(256))
COMPRESSED = {
    "bz2": bz2.compress(CODEC_SAMPLE,compresslevel=9),
    "gzip": gzip.compress(CODEC_SAMPLE,mtime=0),
    "lzma": lzma.compress(CODEC_SAMPLE,format=lzma.FORMAT_ALONE),
    "xz": lzma.compress(CODEC_SAMPLE,format=lzma.FORMAT_XZ),
}
DECODE = {"bz2": bz2.decompress, "gzip": gzip.decompress, "lzma": lzma.decompress}
EXCLUDED_REASONS = {
    "id":"host account identities are outside fixture-only testing",
    "whoami":"host account identity is outside fixture-only testing",
    "nproc":"host CPU topology is outside fixture-only testing",
    "timeout":"signal-timing enforcement and background supervisors are outside this gate",
    "watch":"terminal control, timed repetition and an ongoing subprocess are out of scope",
}
LIMITED_COVERAGE = {
    "flock":"private-file acquisition and nonblocking contention only",
    "nohup":"private child output and exit only; signal disposition/background mode not tested",
    "shuf":"singleton result only; no random-order or distribution assertion",
    "sleep":"immediate zero and no timing assertion",
    "usleep":"immediate zero and no timing assertion",
    "ts":"literal prefix and line preservation only; no wall or elapsed clock assertion",
    "tty":"only a private non-terminal stdin pipe; no host terminal is opened",
    "stat":"terse deterministic fields only (path, size, mode, link count, modification time)",
    "clear":"writes terminal control bytes to capture only; no host terminal is touched",
    "logname":"synthetic LOGNAME only; no host identity",
    "uname":"only the Linux sysname; no host name, version, architecture or other fields retained",
    "nice":"zero adjustment on the private test child, then exec the same arm's ELF",
    "time":"format literal and private child status only; no timing or accounting values retained",
    "yes":"bounded private pipe prefix and SIGPIPE on close; no unbounded capture",
}


@dataclass(frozen=True)
class Case:
    row: str
    command: tuple
    expected: bytes
    payload: bytes = b""
    status: int = 0
    stderr: bytes = b""
    effects: tuple = ()
    math: str = ""
    projection: str = ""


def awk(fn, expression, x, y, answer):
    return Case("awk-" + fn, ("awk", "-v", "x="+x, "-v", "y="+y,
        'BEGIN { printf("%.9f\\n", '+expression+') }'), answer, math=fn)


CASES = (
    Case("logname-synthetic", ("logname",), b"velc_fixture_user\n"),
    Case("uname-linux-only", ("uname", "-s"), b"Linux\n"),
    Case("nice-zero-private-child", ("nice", "-n", "0", "./busybox", "echo", "fixture"), b"fixture\n"),
    Case("time-private-child-status", ("time", "-f", "fixture status=%x", "./busybox", "echo", "fixture"),
         b"fixture\n", stderr=b"fixture status=0\n"),
    Case("yes-bounded-private-pipe", ("yes", "private", "line"), b"private line\n" * 7,
         status=-signal.SIGPIPE, projection="bounded-yes"),
    awk("sin", "sin(x)", "0.5", "0", b"0.479425539\n"),
    awk("cos", "cos(x)", "-0.5", "0", b"0.877582562\n"),
    awk("exp", "exp(x)", "-0.75", "0", b"0.472366553\n"),
    awk("log", "log(x)", "3.5", "0", b"1.252762968\n"),
    awk("atan2", "atan2(x,y)", "2", "-3", b"2.553590050\n"),
    awk("pow", "x ^ y", "2.5", "1.5", b"3.952847075\n"),
    Case("awk-fields", ("awk", "-F:", '{ sum += $2 } END { print sum }'),
         b"11\n", b"alpha:3\nbeta:8\n"),
    Case("ar-list", ("ar", "t", "small.ar"), b"one.txt\n"),
    Case("ar-print", ("ar", "p", "small.ar", "one.txt"), SOURCE),
    Case("cpio-list", ("cpio", "-it"), b"one.txt\n", b"@cpio", stderr=b"1 blocks\n"),
    Case("date-explicit-utc", ("date", "-u", "-d", "@946684800", "+%Y-%m-%dT%H:%M:%S"),
         b"2000-01-01T00:00:00\n"),
    Case("diff-identical", ("diff", "source", "source"), b""),
    Case("diff-unified", ("diff", "-u", "-L", "before", "-L", "after", "source", "other"),
         b"--- before\n+++ after\n@@ -1,2 +1,2 @@\n alpha\n-beta\n+gamma\n", status=1),
    Case("env-values", ("env", "-i", "B=2", "A=one"), b"B=2\nA=one\n"),
    Case("expr-basic", ("expr", "5", "*", "9"), b"45\n"),
    Case("expr-ere", ("expr", "ab42", ":", r"ab\([0-9][0-9]\)"), b"42\n"),
    Case("find-bounded-regex", ("find", "nest", "-maxdepth", "1", "-type", "f",
         "-regex", "nest/[a-z][a-z]*[.]txt", "-print0"), b"nest/leaf.txt\0"),
    Case("find-mode-size", ("find", "nest", "-maxdepth", "1", "-type", "f",
         "-perm", "0640", "-size", "4c", "-print"), b"nest/leaf.txt\n"),
    Case("getopt-parse", ("getopt", "ab:", "-a", "-b", "hi", "tail"), b" -a -b hi -- tail\n"),
    Case("grep-ere", ("grep", "-En", "^(alpha|gamma) [0-9]+$", "words"),
         b"1:alpha 7\n3:gamma 42\n"),
    Case("grep-context", ("grep", "-A", "1", "beta", "words"), b"beta 8\ngamma 42\n"),
    Case("grep-no-match", ("grep", "-F", "missing", "words"), b"", status=1),
    Case("egrep-ere", ("egrep", "^(alpha|beta)", "words"), b"alpha 7\nbeta 8\n"),
    Case("fgrep-literal", ("fgrep", "[x]"), b"literal [x]\n", b"x\nliteral [x]\n"),
    Case("ls-bounded", ("ls", "-1", "nest/deeper", "nest/leaf.txt"),
         b"nest/leaf.txt\n\nnest/deeper:\nnested.txt\n"),
    Case("patch-apply", ("patch", "-p0"), b"patching file source\n",
         b"--- source\n+++ source\n@@ -1,2 +1,2 @@\n alpha\n-beta\n+delta\n",
         effects=(("source", ("file", 0o644, b"alpha\ndelta\n")),)),
    Case("printf-integer", ("printf", "%04x:%s\\n", "19", "ok"), b"0013:ok\n"),
    Case("printf-floating", ("printf", "%.3f\\n", "123.125"), b"123.125\n"),
    Case("seq-exact", ("seq", "1", "2", "7"), b"1\n3\n5\n7\n"),
    Case("sha3sum-input", ("sha3sum", "-a", "256"), b"@sha3", b"abc"),
    Case("stat-file", ("stat", "-t", "source"), b"source 11 81a4 1 946684800\n"),
    Case("stat-symlink", ("stat", "-t", "relative"), b"relative 6 a1ff 1 946684800\n"),
    Case("sed-regular", ("sed", "-E", "s/^([a-z]+) ([0-9]+)$/\\2=\\1/", "words"),
         b"7=alpha\n8=beta\n42=gamma\n"),
    Case("sed-edit", ("sed", "-i", "s/beta/stone/", "source"), b"",
         effects=(("source", ("file", 0o644, b"alpha\nstone\n")),)),
    Case("tar-list", ("tar", "-tf", "small.tar"), b"one.txt\n"),
    Case("tar-extract", ("tar", "-xf", "small.tar", "-C", "dest"), b"",
         effects=(("dest/one.txt", ("file", 0o644, SOURCE)),)),
    Case("test-true", ("test", "-f", "source"), b""),
    Case("test-false", ("test", "16", "-lt", "4"), b"", status=1),
    Case("test-bracket", ("[", "-d", "nest", "]"), b""),
    Case("test-double-bracket", ("[[", "3", "-lt", "5", "]]"), b""),
    Case("uudecode-private", ("uudecode", "-o", "decoded", "small.uue"), b"",
         effects=(("decoded", ("file", 0o644, SOURCE)),)),
    Case("uuencode-base64", ("uuencode", "-m", "file.txt"), b"begin-base64 644 file.txt\nYWxwaGEKYmV0YQo=\n====\n", SOURCE),
    Case("unzip-list-pipe", ("unzip", "-p", "small.zip", "one.txt"), SOURCE),
    Case("xargs-nul-group", ("xargs", "-0", "-n", "2", "./busybox", "echo"), b"red field blue\ngreen\n",
         b"red field\0blue\0green\0"),
    Case("basename-suffix", ("basename", "nested/file.txt", ".txt"), b"file\n"),
    Case("head-file", ("head", "-n", "1", "source"), b"alpha\n"),
    Case("cat-binary", ("cat",), b"alpha\0beta\n", b"alpha\0beta\n"),
    Case("realpath-private", ("realpath", "relative"), b"@root/source\n"),
    Case("readlink-private", ("readlink", "relative"), b"source\n"),
    Case("ln-private", ("ln", "-s", "source", "new.link"), b"",
         effects=(("new.link", ("link", 0, "source")),)),
    Case("touch-new", ("touch", "fresh"), b"",
         effects=(("fresh", ("file", 0o644, b"")),)),
    Case("truncate-private", ("truncate", "-s", "5", "source"), b"",
         effects=(("source", ("file", 0o644, b"alpha")),)),
    Case("sort-uniq-exact", ("sort", "-u"), b"a\nz\n", b"z\na\nz\n"),
    Case("wc-select", ("wc", "-l"), b"2\n", SOURCE),
)

# Expected results are fixture oracles, not values harvested from the candidate.
def digest_line(function,payload):
    return function(payload).hexdigest().encode()+b"  -\n"


def codec_case(name,kind,args):
    return Case(f"{name}-decode",(name,*args),CODEC_SAMPLE,COMPRESSED[kind])


CASES += (
    Case("ascii-control-chart", ("ascii",), b"@ascii", projection="ascii"),
    Case("base32-encode", ("base32",), base64.b32encode(b"op\0en")+b"\n", b"op\0en"),
    Case("base64-decode", ("base64", "-d"), b"op\0en", base64.b64encode(b"op\0en")+b"\n"),
    codec_case("bunzip2","bz2",("-c",)),
    codec_case("bzcat","bz2",()),
    Case("bzip2-compress", ("bzip2","-c"), b"@compress", CODEC_SAMPLE, projection="bz2"),
    Case("chmod-private", ("chmod","640","source"), b"",
         effects=(("source",("file",0o640,SOURCE)),)),
    Case("cksum-known-vector", ("cksum",), b"1219131554 3\n", b"abc"),
    Case("clear-control-stream", ("clear",), b"\x1b[H\x1b[J"),
    Case("cmp-distinct", ("cmp","source","other"), b"source other differ: char 7, line 2\n", status=1),
    Case("cmp-equal", ("cmp","source","source"), b""),
    Case("comm-intersection", ("comm","-12","source","other"), b"alpha\n"),
    Case("cp-private", ("cp","source","copied"), b"", effects=(("copied",("file",0o644,SOURCE)),)),
    Case("cut-colon", ("cut","-d",":","-f","2"), b"two\nsix\n", b"one:two:three\nfive:six:seven\n"),
    Case("dd-block", ("dd","if=source","of=output","bs=5","count=2"), b"",
         stderr=b"2+0 records in\n2+0 records out\n",
         effects=(("output",("file",0o644,b"alpha\nbeta")),)),
    Case("dirname-slashes", ("dirname","x/y///file.txt"), b"x/y\n"),
    Case("dos2unix-stream", ("dos2unix",), b"one\ntwo\n", b"one\r\ntwo\r\n"),
    Case("du-private-size", ("du","-k","source"), b"@blocks", projection="fixture-blocks"),
    Case("echo-arguments", ("echo","alpha","","beta gamma"), b"alpha  beta gamma\n"),
    Case("expand-column", ("expand","-t","4"), b"a   b\n", b"a\tb\n"),
    Case("factor-breakdown", ("factor","360","257"), b"360: 2 2 2 3 3 5\n257: 257\n"),
    Case("false-status", ("false",), b"", status=1),
    Case("flock-held-child", ("flock","-n","lock","./busybox","echo","held"), b"held\n"),
    Case("flock-contention", ("flock","-n","lock","./busybox","echo","unreachable"), b"", status=1),
    Case("fold-width", ("fold","-w","4"), b"abcd\nefgh\nijk\n", b"abcdefghijk\n"),
    codec_case("gunzip","gzip",("-c",)),
    Case("gzip-compress", ("gzip","-c"), b"@compress",CODEC_SAMPLE,projection="gzip"),
    Case("hexdump-word-in", ("hexdump", "-C"), b"00000000  61 62 63 00                                       |abc.|\n00000004\n", b"abc\0"),
    Case("link-private-alias", ("link","source","z-link"), b"",
         effects=(("z-link",("hardlink",0o644,"source")),)),
    codec_case("lzma","lzma",("-dc",)),
    Case("md5sum-stdin", ("md5sum",), digest_line(md5,b"abc"), b"abc"),
    Case("mkdir-private", ("mkdir","fresh"), b"", effects=(("fresh",("dir",0o755)),)),
    Case("mkfifo-private", ("mkfifo","queue"), b"", effects=(("queue",("fifo",0o644)),)),
    Case("mv-private-rename", ("mv","source","renamed"), b"",
         effects=(("source",("absent",)),("renamed",("file",0o644,SOURCE)))),
    Case("nl-numbering", ("nl",), b"     1\talpha\n       \n     2\tomega\n", b"alpha\n\nomega\n"),
    Case("nohup-private-child", ("nohup","./busybox","echo","survives"), b"survives\n"),
    Case("od-offsets", ("od","-b"), b"0000000 001 177 377\n0000003\n", b"\1\x7f\xff"),
    Case("paste-parallel", ("paste","source","other"), b"alpha\talpha\nbeta\tgamma\n"),
    Case("printenv-private", ("printenv","VELC_FIXTURE"), b"verified\n"),
    Case("pwd-fixture", ("pwd",), b"@root\n"),
    Case("rev-lines", ("rev",), b"esrever\ncbA\n", b"reverse\nAbc\n"),
    Case("rm-private", ("rm","source"), b"", effects=(("source",("absent",)),)),
    Case("rmdir-private", ("rmdir","dest"), b"", effects=(("dest",("absent",)),)),
    Case("sha1sum-stdin", ("sha1sum",), digest_line(sha1,b"abc"), b"abc"),
    Case("sha256sum-stdin", ("sha256sum",), digest_line(sha256,b"abc"), b"abc"),
    Case("sha512sum-stdin", ("sha512sum",), digest_line(sha512,b"abc"), b"abc"),
    Case("shuf-one-item", ("shuf","-n","1"), b"only\n", b"only\n"),
    Case("sleep-zero", ("sleep","0"), b""),
    Case("split-lines", ("split","-l","2","source","chunk"), b"",
         effects=(("chunkaa",("file",0o644,SOURCE)),)),
    Case("strings-binary", ("strings",), b"visible\nsecond\n", b"abc\0visible\0x\1second\0"),
    Case("sum-known-vector", ("sum",), b"16556     1 \n", b"abc"),
    Case("tac-lines", ("tac",), b"two\none\n", b"one\ntwo\n"),
    Case("tail-last-two", ("tail","-n","2"), b"b\nc\n", b"a\nb\nc\n"),
    Case("tee-private", ("tee","copy"), b"abc\0\n", b"abc\0\n",
         effects=(("copy",("file",0o644,b"abc\0\n")),)),
    Case("tr-letter-ranges", ("tr","a-z","A-Z"), b"TOKYO-2026\n", b"tokyo-2026\n"),
    Case("true-status", ("true",), b""),
    Case("ts-literal-prefix", ("ts","prefix"), b"prefix alpha\nprefix beta\n", SOURCE),
    Case("tsort-order", ("tsort",), b"a\nb\nc\n", b"a b\nb c\n"),
    Case("tty-private-pipe", ("tty",), b"not a tty\n", status=1),
    Case("unexpand-leading", ("unexpand",), b"\tX\n", b"        X\n"),
    Case("uniq-sorted-stdin", ("uniq",), b"a\nb\na\n", b"a\na\nb\na\n"),
    Case("unix2dos-stream", ("unix2dos",), b"one\r\ntwo\r\n", b"one\ntwo\n"),
    Case("unlink-local-symlink", ("unlink","relative"), b"", effects=(("relative",("absent",)),)),
    codec_case("unlzma","lzma",("-c",)),
    codec_case("unxz","xz",("-c",)),
    Case("usleep-zero", ("usleep","0"), b""),
    Case("which-private-path", ("which","private-command"), b"./private-command\n"),
    Case("xxd-byte-stream", ("xxd","-p"), b"746573740001\n", b"test\0\1"),
    codec_case("xz","xz",("-dc",)),
    codec_case("zcat","gzip",()),
)


def member(name, content):
    fields = [name+"/", "0", "0", "0", "100644", str(len(content))]
    header = "".join(f"{a:<{n}}" for a,n in zip(fields,[16,12,6,6,8,10])).encode()+b"`\n"
    return header + content + (b"\n" if len(content)%2 else b"")


def newc(name, blob, serial, mode):
    prefix=b"070701"+b"".join(f"{a:08x}".encode() for a in
        (serial,mode,0,0,1,946684800,len(blob),0,0,0,0,len(name)+1,0))
    header=prefix+name.encode()+b"\0"
    return header+b"\0"*((-len(header))%4)+blob+b"\0"*((-len(blob))%4)


def initial(root, exe, command):
    for p,b in [("source",SOURCE),("other",b"alpha\ngamma\n"),("words",b"alpha 7\nbeta 8\ngamma 42\n")]:
        (root/p).write_bytes(b)
        (root/p).chmod(0o644)
        os.utime(root/p,ns=(TIME_NS,TIME_NS))
    (root/"relative").symlink_to("source")
    os.utime(root/"relative",ns=(TIME_NS,TIME_NS),follow_symlinks=False)
    (root/"dest").mkdir(mode=0o755)
    (root/"nest/deeper").mkdir(parents=True)
    (root/"nest/leaf.txt").write_bytes(b"leaf")
    (root/"nest/leaf.txt").chmod(0o640)
    (root/"nest/deeper/nested.txt").write_bytes(b"skip")
    if command[0] == "ar":
        (root/"small.ar").write_bytes(b"!<arch>\n"+member("one.txt",SOURCE))
    elif command[0] == "tar":
        with tarfile.open(root/"small.tar","w",format=tarfile.USTAR_FORMAT) as archive:
            info=tarfile.TarInfo("one.txt"); info.mode=0o644
            info.mtime=946684800; info.size=len(SOURCE)
            archive.addfile(info,io.BytesIO(SOURCE))
    elif command[0] == "unzip":
        with zipfile.ZipFile(root/"small.zip","w") as archive:
            archive.writestr(zipfile.ZipInfo("one.txt"),SOURCE)
    elif command[0] == "uudecode":
        (root/"small.uue").write_bytes(b"begin-base64 644 file.txt\nYWxwaGEKYmV0YQo=\n====\n")
    elif command[0] in {"xargs","flock","nohup","nice","time"}:
        # The only spawned command is this private link to this arm's same checked ELF.
        (root/"busybox").symlink_to(exe)
        if command[0]=="flock": (root/"lock").write_bytes(b"")
    elif command[0]=="which":
        f=root/"private-command"
        f.write_bytes(b"private fixture; never executed\n"); f.chmod(0o755)


def ascii_chart(raw):
    # Validate all 128 decimal/hex pairs and glyphs, independent of spacing.
    controls=b"NUL SOH STX ETX EOT ENQ ACK BEL BS HT NL VT FF CR SO SI DLE DC1 DC2 DC3 DC4 NAK SYN ETB CAN EM SUB ESC FS GS RS US".split()
    lines=raw.split(b"\n")
    if len(lines)!=18 or lines[0].split()!=[b"Dec",b"Hex"]*8 or lines[-1]!=b"":
        raise ValueError("ASCII chart header or row count differed")
    for index,row in enumerate(lines[1:-1]):
        cells=[]
        for column in range(8):
            value=index+16*column
            label=(controls[value] if value<32 else
                b"DEL" if value==127 else b"" if value==32 else bytes([value]))
            cells.append(rb" *"+f"{value} {value:02x}".encode()+rb" "+re.escape(label))
        if re.fullmatch(b"".join(cells)+rb" *",row) is None:
            raise ValueError(f"ASCII decimal/hex/control chart differed at row {index}")

def snapshot(root, timestamps, exe):
    rows={}
    seen={}
    paths=sorted(root.rglob("*"))
    if len(paths)>64: raise ValueError("fixture entry count exceeded")
    for p in paths:
        rel=p.relative_to(root).as_posix()
        m=p.lstat()
        perms=stat.S_IMODE(m.st_mode)
        if stat.S_ISLNK(m.st_mode):
            if rel=="busybox" and os.readlink(p)==str(exe):
                rows[rel]=("link",0,"@arm")  # Private helper points to this arm only.
            else:
                rows[rel]=("link",0,os.readlink(p))
        elif stat.S_ISREG(m.st_mode):
            if m.st_size>BYTE_LIMIT:
                raise ValueError("fixture regular file exceeded limit")
            if m.st_nlink>1:
                first=seen.setdefault((m.st_dev,m.st_ino),rel)
                if first!=rel:
                    rows[rel]=("hardlink",perms,first)
                    continue
            rows[rel]=("file",perms,p.read_bytes())
        elif stat.S_ISDIR(m.st_mode):
            rows[rel]=("dir",perms)
        elif stat.S_ISFIFO(m.st_mode):
            rows[rel]=("fifo",perms)
        else:
            raise ValueError(f"unexpected fixture type: {rel}")
    for rel in timestamps:
        if rel not in rows:
            raise ValueError("missing explicit timestamp target")
        rows["@mtime/"+rel]=("mtime",(root/rel).stat().st_mtime_ns//1_000_000_000)
    return rows


def limit():
    resource.setrlimit(resource.RLIMIT_FSIZE,(BYTE_LIMIT,BYTE_LIMIT))
    resource.setrlimit(resource.RLIMIT_CORE,(0,0))


def bounded_yes(proc,n):
    # Read only the asserted prefix; closing the private pipe terminates the
    # original applet. Bound both the read and the post-close wait.
    deadline=time.monotonic()+5
    data=bytearray()
    while len(data)<n:
        remain=max(deadline-time.monotonic(),0)
        if not select.select([proc.stdout],[],[],remain)[0]:
            raise subprocess.TimeoutExpired(proc.args,5)
        part=os.read(proc.stdout.fileno(),n-len(data))
        if not part:
            break
        data.extend(part)
    proc.stdout.close()
    proc.wait(timeout=max(deadline-time.monotonic(),0.01))
    return bytes(data)


def checks(exe,case,where):
    try:
        with tempfile.TemporaryDirectory(prefix="fixture-",dir=where) as tmp:
            root=Path(tmp)
            initial(root,exe,case.command)
            dates=[rel for rel,v in case.effects if v[0]=="mtime"]
            before=snapshot(root,dates,exe)
            data=case.payload
            if data==b"@cpio":
                data=newc("one.txt",SOURCE,1,0o100644)+newc("TRAILER!!!",b"",2,0)
                data+=b"\0"*((-len(data))%512)
            env={**ENV,"HOME":str(root)}
            if case.command[0]=="which": env["PATH"]="."
            if case.command[0]=="logname": env["LOGNAME"]="velc_fixture_user"
            lock=open(root/"lock","rb") if case.row=="flock-contention" else None
            try:
                if lock: fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
                with tempfile.TemporaryFile(dir=where) as out,tempfile.TemporaryFile(dir=where) as err:
                    piped=case.projection=="bounded-yes"
                    with subprocess.Popen(case.command,executable=exe,cwd=root,
                        stdin=subprocess.DEVNULL if piped else subprocess.PIPE,
                        stdout=subprocess.PIPE if piped else out,stderr=err,env=env,
                        start_new_session=True,umask=0o022,preexec_fn=limit) as proc:
                        try:
                            if piped:
                                stdout=bounded_yes(proc,len(case.expected))
                            else:
                                proc.communicate(data,timeout=5)
                        except subprocess.TimeoutExpired:
                            os.killpg(proc.pid,signal.SIGKILL)
                            proc.wait()
                            raise
                    out.seek(0);err.seek(0)
                    if not piped:
                        stdout=out.read(BYTE_LIMIT+1)
                    stderr=err.read(BYTE_LIMIT+1)
            finally:
                if lock: lock.close()
            if proc.returncode<0 and proc.returncode!=case.status:
                raise ValueError(f"signal {-proc.returncode}")
            if len(stdout)>=BYTE_LIMIT or len(stderr)>=BYTE_LIMIT:
                raise ValueError("process output exceeded limit")
            stdout=stdout.replace(os.fsencode(root),b"@root")
            stderr=stderr.replace(os.fsencode(root),b"@root")
            if case.command[0]=="stat":
                # Terse output uses no account lookups. The skip includes inode/device,
                # numeric ownership, storage accounting and load-dependent time metadata.
                # Exact public stdout remains compared for every other invocation.
                words=stdout.rstrip(b"\n").split(b" ")
                if not stdout.endswith(b"\n") or len(words)!=15 or not all(
                        re.fullmatch(rb"[0-9a-fA-F]+",x) for x in words[1:]):
                    raise ValueError("stat -t did not produce its expected numeric layout")
                stdout=b" ".join(words[i] for i in (0,1,3,8,12))+b"\n"
            expected=(sha3_256(data).hexdigest().encode()+b"  -\n"
                      if case.expected==b"@sha3" else case.expected)
            if case.projection=="fixture-blocks":
                expected=f"{((root/'source').stat().st_blocks+1)//2}\tsource\n".encode()
            elif case.projection=="ascii":
                ascii_chart(stdout)
                expected=stdout
            elif case.projection in DECODE:
                # Verify the independent content oracle; keep the raw encoded
                # bytes in the paired observation (including the codec framing).
                try:
                    if DECODE[case.projection](stdout)!=CODEC_SAMPLE:
                        raise ValueError("compressed data did not decode to the fixture")
                except (OSError,EOFError,ValueError,lzma.LZMAError) as exc:
                    raise ValueError("invalid compressed fixture stream") from exc
                expected=stdout
            wanted=before.copy()
            for rel,value in case.effects:
                if value[0]=="absent":
                    del wanted[rel]
                else:
                    wanted[("@mtime/"+rel) if value[0]=="mtime" else rel]=value
            after=snapshot(root,dates,exe)
            return (proc.returncode,stdout,stderr,after), (case.status,expected,case.stderr,wanted)
    except (OSError, subprocess.TimeoutExpired) as exc:
        raise ValueError(f"launch/runtime failed: {exc}") from exc


def compact(value):
    code,o,e,tree=value
    records=[(path,tuple(("sha256:"+sha256(part).hexdigest()) if isinstance(part,bytes) else part for part in parts))
             for path,parts in sorted(tree.items())]
    return dict(status=code, stdout_sha256=sha256(o).hexdigest(), stderr_sha256=sha256(e).hexdigest(),
                effects_sha256=sha256(json.dumps(records).encode()).hexdigest())


def diagnosis(actual,expected):
    a,o,e,t=actual
    b,u,v,w=expected
    reasons=[]
    if a!=b: reasons.append(f"status {a} != {b}")
    if o!=u: reasons.append(f"stdout {o[:256]!r} != {u[:256]!r}")
    if e!=v: reasons.append(f"stderr {e[:256]!r} != {v[:256]!r}")
    if t!=w: reasons.append("private fixture state differs: "+str(sorted(k for k in t.keys()|w.keys() if t.get(k)!=w.get(k))))
    return reasons


def static_identity(elf, recorded):
    if elf.is_symlink() or not elf.is_file() or owned.digest(elf)!=recorded["elf_sha256"]:
        raise ValueError(f"stale or invalid ELF: {elf.name}")
    if owned.cmd(["nm","-u",elf]).stdout or re.search(r"\b(?:INTERP|DYNAMIC)\b", owned.cmd(["readelf","-lW",elf]).stdout):
        raise ValueError(f"runtime fallback link rejected: {elf.name}")


def math_ownership(tree,root,musl,core,reference_only):
    # The original awk object must require all six external calls.
    original=owned.cmd(["nm","-A","-u",tree/"editors/lib.a"]).stdout
    imports=set(re.findall(r":awk[.]o:[ \t]+U[ \t]+(\w+)$",original,re.M))
    if not MATH<=imports:
        raise ValueError("AWK math import witness incomplete")
    rows={}
    for label,archive in (("musl",musl/"lib/libc.a"),("velc",core/"libvelc.a")):
        if label=="velc" and reference_only:
            continue
        # Map every name to a unique strong definition in the approved host-free archive.
        definitions=owned.cmd(["nm","-A","--defined-only",archive]).stdout
        symbols=owned.cmd(["nm","--defined-only",root/label]).stdout
        map_text=(root/(label+".map")).read_text()
        seen={}
        for function in sorted(MATH):
            members=re.findall(r"^"+re.escape(str(archive))+r":([^:\n]+):[0-9a-fA-F]+ T "+function+r"$",definitions,re.M)
            if len(members)!=1 or re.search(r"^[0-9a-fA-F]+ T "+function+r"$",symbols,re.M) is None:
                raise ValueError(f"{label}/{function}: unique strong archive/final ELF ownership required")
            if f"{archive}({members[0]})" not in map_text:
                raise ValueError(f"{label}/{function}: archive member absent from link map")
            seen[function]=members[0]
        rows[label]=seen
    return rows


def execute_suite(report,out,reference_only,tree,musl,core):
    if report["reference"]["status"] or not report["negative_missing_runtime"]:
        raise ValueError("unverified link evidence")
    if not reference_only and report["candidate"]["status"]:
        raise ValueError("candidate static link failed; no native runtime claim")
    static_identity(out/"musl",report["reference"])
    if not reference_only:
        static_identity(out/"velc",report["candidate"])
        # Reuse the genuine, already identified 115-applet static pair. No
        # shell, external command, account, or network is used by these programs.
        script=Path(__file__).resolve().parents[1]/"regex-bytes"/"awk.py"
        result=subprocess.run(["python3",str(script),str(out/"musl"),str(out/"velc")],
                              stdout=subprocess.PIPE,text=True,check=True)
        rows=[json.loads(line) for line in result.stdout.splitlines()]
        if len(rows)!=28 or len({(r["locale"],r["case"]) for r in rows})!=28 or not all(r["match"] for r in rows):
            raise ValueError("structured awk coverage incomplete")
        (out/"structured-awk.jsonl").write_text(result.stdout)
        print("PASS original BusyBox awk: 28 structured stdin comparisons on the same 115-applet static pair")
    witness=math_ownership(tree,out,musl,core,reference_only)
    selected=sorted({c.command[0] for c in CASES})
    if len(report["applets"])!=115 or not set(selected)<=set(report["applets"]):
        raise ValueError("fixture applet not present in verified profile")
    excluded=sorted(set(report["applets"])-set(selected))
    if set(excluded)!=set(EXCLUDED_REASONS): raise ValueError(f"unclassified exclusions: {excluded}")
    rows=[];failed=False
    for case in CASES:
        row=dict(row=case.row,applet=case.command[0])
        if case.command[0]=="stat": row["stdout_projection"]="path, size, mode, link count, mtime; remaining host fields ignored"
        if case.math: row["awk_kernel"]=case.math
        if case.projection: row["semantic_oracle"]=case.projection
        try:
            ref,wanted=checks(out/"musl",case,out)
            error=diagnosis(ref,wanted)
            if error:
                row.update(result="reference-rejected",diagnostic=error)
            elif reference_only:
                row.update(result="reference-validated",reference=compact(ref))
            else:
                cand, _=checks(out/"velc",case,out)
                error=diagnosis(cand,ref)
                if error:
                    row.update(result="candidate-difference",diagnostic=error,
                        reference=compact(ref),candidate=compact(cand))
                else:
                    row.update(result="matched",reference=compact(ref),candidate=compact(cand))
        except ValueError as exc:
            row.update(result="run-rejected",diagnostic=[str(exc)])
        if row["result"] not in ("matched","reference-validated"):
            failed=True
            print(row["row"], row["result"], *row["diagnostic"])
        rows.append(row)
    static_identity(out/"musl",report["reference"])
    if not reference_only: static_identity(out/"velc",report["candidate"])
    return dict(schema=1,kind="reference fixture validation only" if reference_only else "selected native runtime parity",
        success=not failed,object_pair=report,awk_math_archive_owners=witness,selected_applets=selected,
        excluded_applets=excluded,excluded_reasons=EXCLUDED_REASONS,limited_coverage=LIMITED_COVERAGE,rows=rows)


def write(out,name,data):
    (out/name).write_text(json.dumps(data,indent=2)+"\n")


def main():
    p=argparse.ArgumentParser()
    for name in ("musl","core","profile","out"):
        p.add_argument("--"+name,type=Path,required=True)
    group=p.add_mutually_exclusive_group(required=True)
    group.add_argument("--checkout",type=Path)
    group.add_argument("--built-tree",type=Path)
    p.add_argument("--reference-fixtures-only",action="store_true")
    a=p.parse_args()
    out=a.out.resolve()
    out.mkdir(parents=True,exist_ok=False)
    core=a.core.resolve()
    musl=a.musl.resolve()
    profile=json.loads(a.profile.read_text())
    with tempfile.TemporaryDirectory(dir=out) as tmp:
        if a.checkout:
            tree=Path(tmp)/"src";tree.mkdir()
            owned.build(a.checkout.resolve(),tree,musl,profile,out/"upstream.log")
        else:
            tree=a.built_tree.resolve()
        report=owned.probe(tree,musl,core,out,profile)
        if a.built_tree and report["app_object_manifest_sha256"]!=PINNED_INPUTS:
            raise ValueError("unrecognized prebuilt object manifest")
        report["source_provenance"]=("built from pinned git archive" if a.checkout else "prior pinned input manifest")
        write(out,"link-report.json",report)
        try:
            runtime=execute_suite(report,out,a.reference_fixtures_only,tree,musl,core)
        except ValueError as exc:
            write(out,"runtime-report.json",dict(schema=1,success=False,kind="refused",reason=str(exc),object_pair=report))
            p.exit(1,str(exc)+"\n")
        write(out,"runtime-report.json",runtime)
    print(f"{runtime['kind']}: {sum(x['result'] in ('matched','reference-validated') for x in runtime['rows'])}"
          f"/{len(CASES)} rows; {len(runtime['selected_applets'])}/115 selected applets")
    if not runtime["success"]:
        p.exit(1)

if __name__=="__main__":
    main()
