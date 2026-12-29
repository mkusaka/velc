"""Run from the repository root with integration history. No checkout or ref changes."""
from collections import Counter
from itertools import combinations
import subprocess

from merge import HEADER, REPORTS, combine, git, rows

TIPS = '69b19e56 b2c27a73 a1c8026c 3113ba73'.split()
MERGES = 'e325d157 d0dfd75a 40d7ffdc'.split()
ENTRIES = 'docs/porting/entries.tsv'


def show(tree, path):
    return subprocess.check_output(['git', 'show', f'{tree}:{path}'], text=True)


def measure(pairs):
    counts = [Counter() for _ in range(4)]
    for a, b in pairs:
        args = ('merge-tree', '--write-tree', '--name-only', '--no-messages', a, b)
        before = subprocess.run(['git', *args], stdout=subprocess.PIPE, text=True)
        after = git(*args)
        paths = []
        for i, result in enumerate((before, after)):
            tree, *files = result.stdout.splitlines()
            assert result.returncode == bool(files), result
            paths.append(set(files))
            counts[i].update(files)
            for path in files:
                counts[i + 2][path] += sum(line.startswith('<<<<<<< ') for line in show(tree, path).splitlines())
        print(a, b, len(paths[0]), '->', len(paths[1]))
        reports = {'docs/porting/' + name for name in REPORTS}
        assert paths[1] == paths[0] - reports - {ENTRIES}
        for path in reports & paths[0]:
            assert show(tree, path) == 'REGENERATE\n'
        if ENTRIES in paths[0]:
            assert show(tree, ENTRIES) == show('f8df2203', ENTRIES)
            print('entries match repaired table byte for byte')
    print('files before/after, marker blocks before/after')
    for path in sorted(counts[0]):
        print(*(c[path] for c in counts), path)
    print(*(sum(c.values()) for c in counts), 'total')


if __name__ == '__main__':
    line = 'f\tx86_64\towner\tcode\t-\t-\n'
    original = rows(HEADER + '\n' + line)
    changed = rows(HEADER + '\n' + line.replace('owner', 'new'))
    assert combine(original, {}, original) == HEADER + '\n'
    for reject in (lambda: rows(HEADER + '\n' + line * 2),
                   lambda: combine(original, {}, changed),
                   lambda: combine({}, original, changed)):
        try:
            reject()
        except ValueError:
            continue
        raise AssertionError('accepted ambiguous entries')
    measure(combinations(TIPS, 2))
    measure((m + '^1', m + '^2') for m in MERGES)
