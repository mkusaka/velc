"""Execute a dual-linked upstream BusyBox build, keeping results path-free."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

out, core = map(Path,sys.argv[1:3])
revision = sys.argv[3]
applets = sys.argv[4:]
binary = bytes(range(256)) * 1009
(out/"binary.in").write_bytes(binary)
(out/"plain.in").write_text("sample\nsecond\n")
lines=b"".join(f"row {i:03d}\n".encode() for i in range(251))
if "readlink" in applets:
    link=out/"sample.link"
    if not link.is_symlink():
        link.symlink_to("plain.in")
    if link.readlink() != Path("plain.in"):
        raise SystemExit("unexpected fixture link")
samples = {
    "basename": [(["/usr/local/bin/app"],b""), (["folder/"],b""),
                 (["a/b/c.txt",".txt"],b""), (["/"],b"")],
    "dirname": [(["/usr/local/bin/app"],b""), (["folder/"],b""),
                (["a//b///c"],b""), (["/"],b"")],
    "cut": [(["-d",":","-f","2"],b"a:b:c\nu:v:w\n"),
            (["-f","1"],b"a\tb\tc\nd\te\tf\n"), (["-b","1-3"],b"hello\nx\n")],
    "fold": [([],b"text\n"),([],b"x"*177+b"\n")],
    "head": [([],lines), (["plain.in"],b""), ([],b"no terminator")],
    "tail": [([],lines), (["plain.in"],b""), ([],b"no terminator")],
    "pwd": [([],b"")],
    "readlink": [(["sample.link"],b"")],
    "realpath": [(["./sample.link"],b""), (["plain.in"],b"")],
    "sleep": [(["0"],b"")],
    "sort": [([],b"pear\napple\npear\n"),([],b"z\nb\n\nb\na"), (["plain.in"],b"")],
    "tee": [([],b"short\n"),([],binary)],
    "tr": [(["a-z","A-Z"],b"velc-x86_64\n"), (["ab","CD"],b"abba\n"),(["ab","12"],b"")],
    "uniq": [([],b"z\nz\na\na\na\nb\n"),([],b"\n\nx\n"),([],b"single")],
    "wc": [([],b""), ([],lines), (["plain.in"],b"")],
    "echo": [
        ([], b""), (["hello, velc", "2026"], b""), (["-n","text"],b""),
        (["--",""],b""), (["text%08x","1","0"],b""),
        (["-e",r"a\tb\nc"],b""), (["", "a b", ""],b""),
        (["あいうえお", "ν"],b""), (["x"*16384, "z"],b""),
    ],
    "true": [([],b""),(["unparsed"],b"")],
    "false": [([],b""),(["unparsed"],b"")],
    "cat": [
        ([],binary), (["-"],binary[:5]), (["binary.in"],b""),
        (["-","plain.in","binary.in"],b"stdin\n"),
        (["does-not-exist","plain.in"],b""),
    ],
}

# Additional upstream cases. Filesystem effects are compared over fresh,
# isolated fixture trees, not inferred from the exit code or stdout.
import os
private_interp = os.environ.get("VELC_BB_PRIVATE_INTERP")
import stat
import tempfile
import base64
import hashlib
codec_inputs = [([],b""),([],b"abc"),([],binary[:7903]),(["binary.in"],b"")]
for n in ("base32","base64","md5sum","sha1sum","sha256sum","sha512sum","cksum","sum"):
    samples[n]=codec_inputs
samples.update({
    "ascii": [([],b"")],
    "clear": [([],b"")],
    "cmp": [(["plain.in","plain.in"],b""),(["plain.in","binary.in"],b"")],
    "comm": [(["plain.in","plain.in"],b"")],
    "expand": [([],b"a\tb\tc\n"),([],b"tail\t")],
    "factor": [(["12","257","1024"],b"")],
    "hexdump": [([],b""),([],b"abc"),([],binary[:515])],
    "nl": [([],b"a\n\nz\n"),(["plain.in"],b"")],
    "od": [([],b"abc"),([],binary[:4097]),(["plain.in"],b"")],
    "paste": [(["plain.in","plain.in"],b"")],
    "printenv": [(["LC_ALL"],b""),([],b"")],
    "rev": [([],b"abc\nxyz\n"),(["plain.in"],b"")],
    "strings": [([],b"abc\0qwerty\0\1\2data-field\n"),(["plain.in"],b"")],
    "tac": [([],b"one\ntwo\nthree\n"),(["plain.in"],b"")],
    "tsort": [([],b"a b\nb c\n")],
    "uname": [([],b"")],
    "unexpand": [([],b"        X\n"),([],b"A\tB      C")],
    "usleep": [(["0"],b"")],
    "which": [(["./velc"],b"")],
    "xxd": [([],b"abc"),([],binary[:517])],
})
filesystem={
    "chmod": [(["640","source"],b""),(["700","folder"],b"")],
    "cp": [(["source","copy"],b""),(["source","other"],b"")],
    "link": [(["source","other-link"],b"")],
    "ln": [(["source","other-link"],b""),(["-s","source","soft"],b"")],
    "mkdir": [(["fresh"],b"")],
    "mkfifo": [(["test.fifo"],b"")],
    "mv": [(["source","moved"],b""), (["source","other"],b"")],
    "rm": [(["source"],b"")],
    "rmdir": [(["folder"],b"")],
    "split": [([],b"a\nb\n"),(["-l","2"],lines)],
    "touch": [(["fresh"],b""),(["source"],b"")],
    "truncate": [(["-s","4","source"],b""),(["-s","2048","source"],b"")],
    "unlink": [(["source"],b"")],
}

import bz2
import gzip
import lzma
compress_payload = binary[:14011] + b"velc\n" * 373
codec_table = {
    "gunzip": gzip.compress(compress_payload,mtime=0),
    "bunzip2": bz2.compress(compress_payload),
    "unxz": lzma.compress(compress_payload),
    "unlzma": lzma.compress(compress_payload,format=lzma.FORMAT_ALONE),
}
for name,alias in [("xz","unxz"),("lzma","unlzma"),("bzcat","bunzip2"),("zcat","gunzip")]:
    codec_table[name]=codec_table[alias]
for name,content in codec_table.items():
    samples[name]=[(["-dc"] if name in {"xz","lzma"} else [],content)]
samples.update({
    "gzip": [([],compress_payload)], "bzip2": [([],compress_payload)],
    "dos2unix": [([],b"one\r\ntwo\r\nthree")],
    "unix2dos": [([],b"one\ntwo\nthree")],
    "dd": [([],b"0123456789"),(["bs=7","count=3"],b"1234567"*9)],
    "du": [(["plain.in"],b"")],
})
samples.update(filesystem)
def snapshot(root):
    entries=[]
    for p in sorted(root.iterdir()):
        meta=p.lstat()
        if stat.S_ISREG(meta.st_mode):
            info=(meta.st_size,sha256(p.read_bytes()).hexdigest())
        elif stat.S_ISLNK(meta.st_mode):
            info=str(p.readlink())
        else:
            info=None
        entries.append([p.name,meta.st_mode,meta.st_nlink,info])
    return entries

def run_case(label,applet,args,payload):
    def execute(where):
        if private_interp:
            chosen=Path(private_interp)
            if chosen.is_symlink():
                chosen.unlink()
            loader=(core/"libc.so" if label=="velc" else Path(os.environ["VELC_BB_MUSL_SO"]))
            chosen.symlink_to(loader)
        return subprocess.run([applet,*args],executable=str(out/("elf" if private_interp else label)),
            input=payload,capture_output=True,cwd=where,
            env={"LC_ALL":"C"},timeout=8,umask=0o022)
    if applet not in filesystem:
        proc=execute(out)
        state=[]
    else:
        with tempfile.TemporaryDirectory(dir=out) as loc:
            root=Path(loc)
            (root/"source").write_bytes(binary[:1207])
            (root/"source").chmod(0o644)
            (root/"other").write_bytes(b"x")
            (root/"folder").mkdir()
            os.utime(root/"source",ns=(0,0))
            proc=execute(root)
            if proc.returncode==0 and applet=="touch" and (root/args[-1]).stat().st_mtime_ns<=0:
                raise SystemExit("touch didn't initialize the timestamp")
            state=snapshot(root)
    return proc.returncode,proc.stdout,proc.stderr,state
records=[]
for applet in applets:
    for index,(args,payload) in enumerate(samples[applet]):
        def run(label):
            return run_case(label,applet,args,payload)
        reference = run("musl")
        expected = 1 if applet=="false" or "does-not-exist" in args else 0
        if applet=="cmp" and index==1:
            expected=1
        if reference[0] != expected:
            raise SystemExit(f"invalid {applet}/{index} reference: {reference[0]}")
        if applet=="echo" and index==1 and reference[1]!=b"hello, velc 2026\n":
            raise SystemExit("upstream echo result not recognized")
        if applet=="cat" and index==0 and reference[1]!=binary:
            raise SystemExit("upstream cat did not copy stdin")
        expected_first = {
            "basename": b"app\n", "dirname": b"/usr/local/bin\n",
            "cut": b"b\nv\n", "head": b"".join(lines.splitlines(keepends=True)[:10]),
            "tail": b"".join(lines.splitlines(keepends=True)[-10:]),
            "sort": b"apple\npear\npear\n", "tee": b"short\n",
            "tr": b"VELC-X86_64\n", "uniq": b"z\na\nb\n", "readlink": b"plain.in\n",
        }
        if index==0 and applet in expected_first and reference[1]!=expected_first[applet]:
            raise SystemExit(f"unexpected upstream {applet} case {index}: {reference[1][:70]!r}")
        if applet in codec_table and reference[1]!=compress_payload:
            raise SystemExit(f"wrong decompressed payload: {applet}")
        if applet in {"gzip","bzip2"}:
            unzip=gzip.decompress if applet=="gzip" else bz2.decompress
            if unzip(reference[1])!=compress_payload:
                raise SystemExit(f"wrong compressed payload: {applet}")
        if applet in {"md5sum","sha1sum","sha256sum","sha512sum"}:
            content=binary if args else payload
            digest=hashlib.new(applet.removesuffix("sum"),content).hexdigest().encode()
            if reference[1].split()[0] != digest:
                raise SystemExit(f"invalid upstream digest: {applet}")
        if applet in {"base32","base64"}:
            content=binary if args else payload
            encode=base64.b32encode if applet=="base32" else base64.b64encode
            if b"".join(reference[1].split())!=encode(content):
                raise SystemExit(f"invalid upstream codec: {applet}")
        candidate=run("velc")
        if candidate != reference:
            raise SystemExit(f"different exit status/stdout/stderr: {applet}/{index}, ref {(reference[0],len(reference[1]),len(reference[2]))}, candidate {(candidate[0],len(candidate[1]),len(candidate[2]))}")
        rc,stdout,stderr,state=reference
        records.append({"fixture_state":state,"applet":applet,"case":index,"exit_status":rc,
                        "stdout_size":len(stdout),"stdout_sha256":sha256(stdout).hexdigest(),
                        "stderr_size":len(stderr),"stderr_sha256":sha256(stderr).hexdigest()})
def digest(file):
    return sha256(file.read_bytes()).hexdigest()
if private_interp:
    data={"application":"BusyBox 1.37.0","upstream_commit":revision,
          "configuration":"no shell, private PT_INTERP, named applets only",
          "app_code_model":os.environ["VELC_BB_MODEL"],
          "applets":applets,"identical_elf":True,
          "missing_provider_link_control":True,
          "velc_loader_sha256":digest(core/"libc.so"),
          "musl_loader_sha256":digest(Path(os.environ["VELC_BB_MUSL_SO"])),
          "applet_inputs_sha256":digest(out/"inputs.sha256"),
          "elf_sha256":digest(out/"elf"),
          "known_scope":"Only listed dynamic applets and cases; not full BusyBox.",
          "observations":records}
    (out/"report.json").write_text(json.dumps(data,indent=2)+"\n")
    print(f"PASS dynamic BusyBox 1.37.0: {len(applets)} applets, {len(records)} cases, identical ELF")
    raise SystemExit(0)
data={"application":"BusyBox 1.37.0","upstream_commit":revision,
      "configuration":"allnoconfig, no shell, static, named applets only",
      "applets":applets,"identical_inputs":True,"no_host_libc":True,
      "missing_archive_control":True,"archive_sha256":digest(core/"libvelc.a"),
      "crt_sha256":digest(core/"crt1.o"),"applet_inputs_sha256":digest(out/"inputs.sha256"),
      "elf_sha256":{key:digest(out/key) for key in ("velc","musl")},
      "known_scope":"Only the listed static applets and cases; not full BusyBox.",
      "observations":records}
(out/"report.json").write_text(json.dumps(data,indent=2)+"\n")
print(f"PASS BusyBox 1.37.0 {','.join(applets)}: {len(records)} cases, identical objects, "
      "status/stdout/stderr, direct static ld and missing-runtime control")
