#!/usr/bin/env python3
"""Compare process startup and real programs under musl and velc.

Uses the programs that tests/aarch64/apps/run.py built, whose objects are the
same on both sides: a static program is linked with either library, a dynamic
one is started by either libc.so. Every round runs musl, musl again and velc in
a rotated order on one CPU. The first round only fills the caches and is
reported as `cold`; it follows the building of the inputs, so it is a hint and
takes no part in the verdict. The verdicts are those of run.py, taken from the
median wall time of the other rounds.
"""
import argparse
import json
import os
import pathlib
import platform
import statistics
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from run import NOISE, TOLERANCE  # noqa: E402

LUA = {
    "strings": "local t={} for i=1,60000 do t[#t+1]=('%d:%s'):format(i,('x'):rep(i%40)) end "
               "local s=table.concat(t,',') local n=0 for w in s:gmatch('%d+') do n=n+#w end print(n,#s:gsub('x+','y'):upper())",
    "numbers": "local s=0 for i=1,60000 do s=s+tonumber(string.format('%.14g',i/7)) end print(s)",
    "tables": "local t={} for i=1,120000 do t[i]=(i*7919)%100003 end table.sort(t) local h={} "
              "for i=1,#t do h['k'..t[i]]=i end local n=0 for k in pairs(h) do n=n+#k end print(n)",
    "math": "local s=0 for i=1,400000 do local x=i*0.001 s=s+math.sin(x)*math.exp(-x*0.01)+math.log(x)+x^0.3 end print(s)",
}
SQL = """create table t(a integer primary key,b real,c text);
insert into t with recursive n(i) as (select 1 union all select i+1 from n where i<30000)
 select i,i*1.25/7,'row '||(i*7919%100003) from n;
create index u on t(c); select count(*),sum(b),max(c) from t where c like 'row 1%';
select substr(c,1,6) k,count(*),avg(b) from t group by k order by 2 desc,1 limit 20;
update t set b=b+1 where a%3=0; select printf('%.6f',total(b)) from t; delete from t where a%5=0; select count(*) from t;
"""


def inputs(work):
    """Fixed text and scripts."""
    words = "alpha beta gamma delta epsilon zeta eta theta iota kappa".split()
    seed, lines = 1, []
    for i in range(15000):
        seed = (seed * 1103515245 + 12345) & 0x7FFFFFFF
        lines.append(f"{seed} {words[seed % 10]} {words[seed // 10 % 10]}-{i} {seed / 1000:.3f}")
    (work / "text").write_text("\n".join(lines) + "\n")
    (work / "sql").write_text(SQL)
    (work / "makefile").write_text("all: " + " ".join(f"t{i}" for i in range(3000)) + "\n" +
                                   "".join(f"t{i}: v := $(subst a,b,$(patsubst %.c,%.o,a.c b{i}.c))\nt{i}: ; @:\n" for i in range(3000)))


def cases(work):
    text = work / "text"
    yield "startup/static", "hello", 400, []
    for name, chunk in LUA.items():
        yield f"lua/{name}", "lua", 1, ["-e", chunk]
    yield "sqlite/mixed", "sqlite", 1, [":memory:", f".read {work / 'sql'}"]
    yield "make/targets", "make", 1, ["-f", work / "makefile"]
    for name, count, arguments in (
            ("sort", 1, ["sort", "-k2", text]), ("sort-n", 1, ["sort", "-n", text]), ("grep-E", 1, ["grep", "-E", "a[a-z]+-[0-9]*7 ", text]),
            ("grep-F", 8, ["grep", "-F", "kappa-14", text]), ("sed", 1, ["sed", "s/\\([a-z]*\\)-\\([0-9]*\\)/\\2+\\1/", text]),
            ("awk", 1, ["awk", "{s+=$4; n[$2]++} END {for (k in n) print k, n[k]; print s}", text]), ("wc", 12, ["wc", text]),
            ("gzip", 1, ["gzip", "-c", text]), ("sha256sum", 12, ["sha256sum", text]), ("cat", 20, ["cat", text]),
            ("sh", 1, ["sh", "-c", "i=0; while [ $i -lt 60000 ]; do i=$((i+1)); x=${i#1}; done; echo $x"])):
        yield f"busybox/{name}", "busybox", count, arguments


PROGRAMS = {"lua": "lua", "sqlite": "sqlite3", "make": "make", "busybox": "busybox"}


def link_hello(work, side, lib):
    ends = [[lib / "crti.o"], [lib / "crtn.o"]] if (lib / "crti.o").exists() else [[], []]
    obj = work / "hello.o"
    subprocess.run(["gcc", "-O2", "-c", "-x", "c", "-", "-o", obj], input=b"int main(void) { return 0; }\n", check=True)
    subprocess.run(["gcc", "-static", "-no-pie", "-nostdlib", "-o", work / f"hello-{side}", lib / "crt1.o", *ends[0], obj,
                    "-Wl,--start-group", lib / "libc.a", "-lgcc", "-lgcc_eh", "-Wl,--end-group", *ends[1]], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--musl", type=pathlib.Path, required=True, help="reference prefix")
    parser.add_argument("--velc", type=pathlib.Path, required=True, help="library directory of the SDK")
    parser.add_argument("--apps", type=pathlib.Path, required=True, help="output directory of tests/aarch64/apps/run.py")
    parser.add_argument("--work", type=pathlib.Path, required=True, help="new directory")
    parser.add_argument("--rounds", type=int, default=9)
    parser.add_argument("--cpu", type=int, default=0)
    parser.add_argument("only", nargs="*", help="parts of case names")
    args = parser.parse_args()
    if platform.machine() != "aarch64":
        raise SystemExit("native aarch64 required")
    args.work.mkdir(parents=True)
    work = args.work.resolve()
    subprocess.run(["gcc", "-O2", "-o", work / "repeat", HERE / "repeat.c"], check=True)
    inputs(work)
    libs = {"musl": args.musl.resolve() / "lib", "velc": args.velc.resolve()}
    for side, lib in libs.items():
        link_hello(work, side, lib)
    subprocess.run(["gcc", "-pie", "-nostdlib", "-o", work / "hello-dynamic", libs["musl"] / "Scrt1.o", work / "hello.o",
                    libs["musl"] / "libc.so"], check=True)
    todo = []
    for name, program, count, arguments in cases(work):
        for mode in ("static", "dynamic"):
            if program == "hello" and mode == "dynamic":
                name = "startup/dynamic"
            label = name if program == "hello" else f"{name}/{mode}"
            if args.only and not any(o in label for o in args.only):
                continue
            commands = {}
            for side in ("musl", "velc"):
                if program == "hello":
                    start = [work / f"hello-{side}"] if mode == "static" else [libs[side] / "libc.so", work / "hello-dynamic"]
                elif mode == "static":
                    start = [args.apps / f"{program}-static" / f"run-{side}" / PROGRAMS[program]]
                else:
                    start = [libs[side] / "libc.so", args.apps / f"{program}-dynamic" / "run-musl" / PROGRAMS[program]]
                commands[side] = [str(x) for x in [*start, *arguments]]
            commands["musl-again"] = commands["musl"]
            todo.append((label, count, commands))
    order = ["musl", "musl-again", "velc"]
    result = {}
    env = {"PATH": "/usr/bin:/bin", "LC_ALL": "C", "TZ": "UTC"}
    for label, count, commands in todo:
        rounds = {side: [] for side in order}
        for i in range(args.rounds + 1):
            for side in order[i % 3:] + order[:i % 3]:
                out = subprocess.run(["taskset", "-c", str(args.cpu), work / "repeat", str(count), *commands[side]],
                                     check=True, capture_output=True, text=True, env=env, cwd=work, timeout=300).stdout
                wall, cpu = map(int, out.split())
                rounds[side].append((wall / count, cpu / count))
        wall = {side: statistics.median(w for w, _ in rounds[side][1:]) for side in order}
        cpu = {side: statistics.median(c for _, c in rounds[side][1:]) for side in order}
        noise = abs(wall["musl"] - wall["musl-again"]) / min(wall["musl"], wall["musl-again"])
        ratio = wall["velc"] / min(wall["musl"], wall["musl-again"], key=lambda x: abs(x - wall["velc"]))
        if noise > NOISE:
            verdict = "undetermined"
        elif abs(ratio - 1) <= max(TOLERANCE, 3 * noise):
            verdict = "equal"
        else:
            verdict = "slower" if ratio > 1 else "faster"
        result[label] = {"verdict": verdict, "ratio": ratio, "noise": noise, "wall_us": wall, "cpu_us": cpu, "count": count,
                         "cold_us": {side: rounds[side][0][0] for side in order}, "rounds": rounds}
        print(f"{verdict:12} {label:28} {ratio:.2f}  wall us musl {wall['musl']:.0f} again {wall['musl-again']:.0f} velc {wall['velc']:.0f}"
              f"  cpu {cpu['musl']:.0f} {cpu['velc']:.0f}", flush=True)
    counts = {}
    for row in result.values():
        counts[row["verdict"]] = counts.get(row["verdict"], 0) + 1
    (work / "result.json").write_text(json.dumps({"kernel": platform.release(), "load": os.getloadavg(), "arguments": sys.argv[1:],
                                                  "counts": counts, "cases": result}, indent=1) + "\n")
    print(json.dumps(counts))


if __name__ == "__main__":
    main()
