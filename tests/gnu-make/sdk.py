"""Replay the original make C compile commands using only the target SDK."""
from pathlib import Path
import re, shlex, subprocess, sys
root, base, log, output, driver = sys.argv[1:]
root, base, log, output = map(lambda x: Path(x).resolve(), (root, base, log, output))
output.mkdir()
builtin = subprocess.check_output(["cc", "-print-file-name=include"], text=True).strip()
seen = {}
for row in log.read_text().splitlines():
    if not row.startswith(driver + " ") or " -c -o " not in row:
        continue
    head = row.split(" &&", 1)[0]
    inlib = "libgnu_a-" in head
    head = re.sub(r"`[^`]+`", "../../make-4.4.1/lib/", head)
    args = shlex.split(head)[1:]
    obj = args[args.index("-o") + 1].replace("/", "_")
    assert obj not in seen, obj
    args = args[:args.index("-MT")] + ["-c", args[-1]]
    native = ["cc", "-nostdinc", "-isystem", str(root / "abi/musl/include"),
              "-isystem", builtin, "-Werror=implicit-function-declaration",
              *args, "-o", str(output / obj)]
    p = subprocess.run(native, cwd=base / "lib" if inlib else base,
                       capture_output=True, text=True)
    (output / (obj + ".log")).write_text(p.stderr)
    if p.returncode:
        raise SystemExit(f"{obj}: {p.stderr}")
    seen[obj] = args[-1]
assert sum(n.startswith("src_") for n in seen) == 30 and sum(n.startswith("libgnu_a-") for n in seen) == 4, seen
(output / "upstream-sources.tsv").write_text("".join(f"{k}\t{v}\n" for k,v in sorted(seen.items())))
