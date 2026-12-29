#!/usr/bin/env python3
"""timing.py RUN-LOG.zip: elapsed minutes in Actions logs, not invoices.

Queue starts at job evaluation, work at the first runner log. Attribute each
interval to the preceding step. Gaps on the last dependency chain include
scheduling and runner setup. No API requests.
"""
import collections
import datetime
import re
import sys
import zipfile


def lines(log, path):
    for line in log.read(path).decode('utf-8-sig', errors='replace').splitlines():
        if re.match(r'^\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d', line):
            yield datetime.datetime.fromisoformat(line[:26]), line[29:]


def measure(log):
    jobs, minutes = {}, collections.defaultdict(collections.Counter)
    for path in log.namelist():
        if '/' in path or not re.match(r'\d+_', path):
            continue
        name = path.split('_', 1)[1].removesuffix('.txt')
        system = list(lines(log, name + '/system.txt'))
        runner = next((line.partition(': ')[2] for _, line in system if 'Requested labels:' in line), 'unknown')
        start = last = None
        phase = 'setup'
        for stamp, line in lines(log, path):
            start = start or stamp
            if last:
                minutes[runner][phase] += (stamp - last).total_seconds() / 60
            last = stamp
            if line.startswith('##[group]Run '):
                step = line.removeprefix('##[group]Run ')
                if step.startswith(('actions/upload', 'actions/download', 'tar ', 'cd "$HOME"', 'mkdir -p "$WORK/refs"')):
                    phase = 'transfer'
                elif step.startswith('actions/checkout'):
                    phase = 'setup'
                else:
                    phase = 'prepare' if name.endswith('prepare') else 'work'
            if 'Final size is ' in line and ('-tools ' in line or '-built ' in line or '-library ' in line):
                print(line.split('Artifact ID')[0])
        if start:
            requested = min(start, system[0][0]) if system else start
            minutes[runner]['queue'] += (start - requested).total_seconds() / 60
            jobs[name] = requested, start, last
    for runner, row in minutes.items():
        print(runner, f"{sum(row.values()) - row['queue']:.2f} job-min", *(f'{k}={v:.2f}' for k, v in sorted(row.items())))
    begin = min(t[0] for t in jobs.values())
    end = max(t[2] for t in jobs.values())
    print(len(jobs), 'jobs, wall', end - begin)
    # Follow the latest finishing prerequisite, not the longest-running sibling.
    name = 'passed'
    chain = []
    while name in jobs:
        chain.append(name)
        if name == 'passed':
            name = max(jobs.keys() - {'passed'}, key=lambda n: jobs[n][2])
        elif name == 'tested':
            break
        elif name.endswith('prepare') or (name.endswith('bounded') and jobs[name][0] < jobs['aarch64 _ prepare'][2]):
            if jobs['tested'][2] > jobs[name][0]:
                break
            name = 'tested'
        elif name.startswith('x86_64 _ ') and name.split()[2] in ('test', 'apps', 'fuzz'):
            name = 'x86_64 _ verify'
        else:
            name = name.split()[0] + ' _ prepare'
    for name in reversed(chain):
        _, start, finish = jobs[name]
        print('wait', start - begin, 'then', name, finish - start)
        begin = finish


if __name__ == '__main__':
    with zipfile.ZipFile(sys.argv[1]) as archive:
        measure(archive)
