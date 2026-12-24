#!/usr/bin/env python3
"""Pinned, interleaved benchmark matrix for Linux x86_64 memory primitives."""
from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import re
import statistics
import subprocess
import sys

HERE = Path(__file__).resolve().parent
FLAGS = ("-std=c11", "-O3", "-Wall", "-Wextra", "-Werror", "-fno-builtin", "-fno-lto", "-Wl,-z,now")
KEYS = ("op", "pattern", "size", "src_off", "dst_off", "slots", "stride")


def exec_(args, env, check=True):
    return subprocess.run([str(x) for x in args], check=check, text=True,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, env=env)


def sha256(path):
    with open(path, "rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def proc_first_block():
    with open("/proc/cpuinfo", encoding="utf-8") as f:
        return f.read().split("\n\n", 1)[0]


def build(cc, path, env):
    args = [cc, *FLAGS, HERE / "bench.c", "-ldl", "-o", path]
    exec_(args, env)
    return [str(x) for x in args]


def checked_matrix(path, rows):
    expected_samples = sorted({int(r["sample"]) for r in rows})
    if not expected_samples:
        raise RuntimeError(f"empty CSV {path}")
    group = {}
    for row in rows:
        key = tuple(row[k] for k in KEYS)
        sample = int(row["sample"])
        call_count = int(row["calls"])
        elapsed = int(row["elapsed_ns"])
        if sample in group.setdefault(key, {}) or call_count <= 0 or elapsed <= 0:
            raise RuntimeError(f"invalid or duplicate row in {path}: {row}")
        group[key][sample] = elapsed / call_count
    if any(sorted(values) != expected_samples for values in group.values()):
        raise RuntimeError(f"incomplete repetitions in {path}")
    return group


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--output", type=Path, required=True, help="new output directory")
    ap.add_argument("--cc", default="gcc", help="system glibc C compiler")
    ap.add_argument("--cpu", type=int, help="CPU number, defaults to first allowed CPU")
    ap.add_argument("--samples", type=int, default=5)
    ap.add_argument("--scale", type=int, default=1)
    ap.add_argument("--cache", choices=["hot", "rotate"], default="hot")
    ap.add_argument("--suite", choices=["core", "large"], default="core")
    ap.add_argument("--only", choices=["all", "memcpy", "memmove", "memset", "memcmp"], default="all")
    ap.add_argument("--rotate-mib", type=int, help="rotating working-set cap; defaults to 8 (core) or 64 (large)")
    ap.add_argument("--musl-prefix", type=Path, help="installed musl 1.2.6 root from make install")
    ap.add_argument("--musl-source", type=Path, help="record upstream git tag and make configuration for the musl baseline")
    ap.add_argument("--candidate", type=Path, help="true velc production shared ELF exporting all four symbols")
    ap.add_argument("--prior-candidate", type=Path, help="compare an earlier velc ELF in the same interleaved run")
    args = ap.parse_args()
    if args.prior_candidate and not args.candidate:
        ap.error("--prior-candidate needs --candidate")
    if platform.system() != "Linux" or platform.machine() != "x86_64":
        ap.error("requires Linux x86_64")
    if not (1 <= args.samples <= 100 and 1 <= args.scale <= 100):
        ap.error("samples and scale must be between 1 and 100")
    rotate_mib = args.rotate_mib if args.rotate_mib is not None else (64 if args.suite == "large" else 8)
    if not 1 <= rotate_mib <= 256:
        ap.error("--rotate-mib must be between 1 and 256")
    previous_affinity = sorted(os.sched_getaffinity(0))
    cpu = previous_affinity[0] if args.cpu is None else args.cpu
    if cpu not in previous_affinity:
        ap.error(f"CPU {cpu} not available: {previous_affinity}")
    os.sched_setaffinity(0, {cpu})
    out = args.output.resolve()
    out.mkdir(parents=True)
    # Avoid loader interposition and incidental glibc dispatch overrides.
    env = {**os.environ, "LC_ALL": "C"}
    removed_environment = []
    for key in list(env):
        if key.startswith("LD_") or key in {"GLIBC_TUNABLES", "MALLOC_CHECK_", "MALLOC_PERTURB_"}:
            removed_environment.append(key)
            del env[key]
    runner = out / "runner-glibc"
    build_cmds = {"glibc": build(args.cc, runner, env)}
    linked = exec_(["ldd", runner], env).stdout
    match = re.search(r"^\s*libc\.so\.6\s+=>\s+(\S+)", linked, re.M)
    if not match:
        raise RuntimeError(f"glibc runner did not link glibc:\n{linked}")
    glibc = Path(match[1]).resolve(strict=True)
    providers = {"glibc": glibc}
    prefixes = {"glibc": [runner, glibc, "baseline"]}
    versions = {"glibc": exec_(["getconf", "GNU_LIBC_VERSION"], env).stdout.strip()}
    musl_source = None
    if args.musl_source and not args.musl_prefix:
        ap.error("--musl-source requires --musl-prefix")
    if args.musl_source:
        source = args.musl_source.resolve(strict=True)
        head = exec_(["git", "-C", source, "rev-parse", "HEAD"], env).stdout.strip()
        tag = exec_(["git", "-C", source, "rev-parse", "refs/tags/v1.2.6^{commit}"], env).stdout.strip()
        if head != tag:
            raise RuntimeError(f"musl source HEAD {head} differs from v1.2.6 tag {tag}")
        tracked_changes = exec_(["git", "-C", source, "status", "--porcelain", "--untracked-files=no"], env).stdout
        if tracked_changes:
            raise RuntimeError("musl source has modified tracked files")
        config = source / "config.mak"
        musl_source = {"path": str(source), "commit": head, "tag": "v1.2.6",
                       "config_mak": config.read_text() if config.exists() else None}
    if args.musl_prefix:
        musl = (args.musl_prefix / "lib/libc.so").resolve(strict=True)
        version = exec_([musl], env, check=False).stderr.strip()
        if not re.search(r"^Version 1\.2\.6$", version, re.M):
            raise RuntimeError(f"explicit musl baseline must be 1.2.6, got: {version!r}")
        musl_runner = out / "runner-musl"
        build_cmds["musl"] = build(args.musl_prefix / "bin/musl-gcc", musl_runner, env)
        providers["musl"] = musl
        versions["musl"] = version
        prefixes["musl"] = [musl, "--library-path", musl.parent, musl_runner, musl, "baseline"]
    for name, path in (("velc", args.candidate), ("velc-prior", args.prior_candidate)):
        if path is None:
            continue
        candidate = path.resolve(strict=True)
        if any(candidate.samefile(p) or sha256(candidate) == sha256(p) for p in providers.values()):
            raise RuntimeError(f"{name} ELF is identical to another benchmark provider")
        candidate_dynamic = exec_(["readelf", "-dW", candidate], env).stdout
        if re.search(r"\(NEEDED\).*\[(?:libc\.so|libc\.musl)[^\]]*\]", candidate_dynamic):
            raise RuntimeError("freestanding candidate must not directly NEEDED-link a C runtime")
        providers[name] = candidate
        prefixes[name] = [runner, candidate, "candidate"]

    metadata = {
        "host": platform.uname()._asdict(), "cpu": cpu, "cpuinfo": proc_first_block(),
        "original_affinity": previous_affinity, "affinity": sorted(os.sched_getaffinity(0)),
        "clock": "CLOCK_MONOTONIC_RAW", "cache": args.cache,
        "samples": args.samples, "scale": args.scale,
        "suite": args.suite, "only": args.only, "rotate_mib": rotate_mib,
        "compiler": exec_([args.cc, "--version"], env).stdout.strip(),
        "build_commands": build_cmds, "glibc_ldd": linked, "musl_source": musl_source,
        "scrubbed_loader_environment_keys": sorted(removed_environment),
        "runner_source_sha256": sha256(HERE / "bench.c"),
        "runner_script_sha256": sha256(Path(__file__).resolve()),
        "providers": {
            name: {"path": str(p), "sha256": sha256(p),
                   "version": versions.get(name), "elf_dynamic": exec_(["readelf", "-dW", p], env).stdout,
                   "launch_prefix": [str(x) for x in prefixes[name]]}
            for name, p in providers.items()
        }
    }
    (out / "metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    rows = {backend: [] for backend in prefixes}
    orders = []
    backend_names = list(prefixes)
    for sample in range(args.samples):
        # Cyclic, reversed order after a full rotation; deterministic and logged.
        start = sample % len(backend_names)
        order = backend_names[start:] + backend_names[:start]
        if sample // len(backend_names) % 2:
            order.reverse()
        orders.append(order)
        for backend in order:
            cmd = [*prefixes[backend], 1, args.scale, args.cache, sample + 1, args.suite, args.only, rotate_mib]
            log = exec_(cmd, env, check=False)
            with (out / f"{backend}.log").open("a") as f:
                f.write(f"sample={sample} exit={log.returncode}\n{log.stderr}")
            if log.returncode:
                raise RuntimeError(f"{backend} timed run failed: {log.stderr}")
            parsed = list(csv.DictReader(io.StringIO(log.stdout)))
            if not parsed or any(int(r["cpu"]) != cpu or int(r["sample"]) != sample for r in parsed):
                raise RuntimeError(f"{backend} missing rows, wrong CPU or wrong repetition")
            p = out / f"{backend}.csv"
            with p.open("a") as f:
                writer = csv.DictWriter(f, fieldnames=list(parsed[0]))
                if sample == 0:
                    writer.writeheader()
                writer.writerows(parsed)
            rows[backend].extend(parsed)
    metadata["execution_order"] = orders
    (out / "metadata.json").write_text(json.dumps(metadata, indent=2) + "\n")
    matrices = {k: checked_matrix(out / (k + ".csv"), v) for k, v in rows.items()}
    if len({frozenset(m) for m in matrices.values()}) != 1:
        raise RuntimeError("backends returned differing case matrices")
    stats = {b: {k: statistics.median(r.values()) for k, r in m.items()}
             for b, m in matrices.items()}
    with (out / "summary.csv").open("w") as f:
        w = csv.writer(f)
        w.writerow([*KEYS, "backend", "samples", "median_ns_call", "min_ns_call", "max_ns_call",
                    "median_glibc_over_backend", "median_musl_over_backend",
                    "median_velc_prior_over_backend"])
        for key in sorted(next(iter(stats.values()))):
            for b, matrix in matrices.items():
                values = matrix[key].values()
                median = stats[b][key]
                w.writerow([*key, b, len(values), f"{median:.6f}", f"{min(values):.6f}",
                            f"{max(values):.6f}", f"{stats['glibc'][key] / median:.6f}",
                            f"{stats['musl'][key] / median:.6f}" if "musl" in stats else "",
                            f"{stats['velc-prior'][key] / median:.6f}" if "velc-prior" in stats else ""])
    print(f"{len(next(iter(stats.values())))} cases × {args.samples} samples × "
          f"{len(stats)} backends, CPU {cpu}, output {out}")


if __name__ == "__main__":
    try:
        main()
    except (RuntimeError, OSError, subprocess.CalledProcessError) as error:
        print(f"bench: {error}", file=sys.stderr)
        if isinstance(error, subprocess.CalledProcessError):
            print(error.stderr, file=sys.stderr)
        sys.exit(2)
