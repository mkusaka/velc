#!/usr/bin/env python3
"""Exercise the actual scope and result steps without a push or a YAML dependency."""
import os
import pathlib
import subprocess
import tempfile
import textwrap
from unittest.mock import patch

workflow = pathlib.Path('.github/workflows/ci.yml').read_text()
scope = textwrap.dedent(workflow.split("python3 - <<'PY'\n", 1)[1].split('\n          PY', 1)[0])
result = textwrap.dedent(workflow.split('  passed:\n', 1)[1].split('        run: |\n', 1)[1])


def prose(*paths, mode='100644', event='push', ref='refs/heads/check/topic'):
    # Supply only the diff. Scan real tracked references, including reviewed.json.
    diff = b''.join(f':100644 {mode} abc def M\0{path}\0'.encode() for path in paths)
    with tempfile.TemporaryDirectory() as tmp, patch.object(subprocess, 'check_output', return_value=diff):
        output = pathlib.Path(tmp) / 'output'
        with patch.dict(os.environ, GITHUB_OUTPUT=str(output), GITHUB_EVENT_NAME=event, GITHUB_REF=ref):
            try:
                exec(scope, {})
            except SystemExit as error:
                assert error.code == 0
        return output.exists() and output.read_text() == 'prose=true\n'


notes = ['docs/' + name + '.md' for name in ('handoff-20261229', 'handoff-evidence-20261230', 'structure', 'weak-memory')]
assert prose(*notes)
assert prose(*notes, event='pull_request', ref='refs/pull/1/merge')
assert not prose(*notes, ref='refs/heads/main')
assert not prose(*notes, ref='refs/heads/other')
assert not prose() and not prose(*notes, mode='120000')
for other in ('docs/porting/proof-summary.md', 'docs/assumptions.md', 'docs/SDK-BUNDLE.md',
              'docs/porting/entries.tsv', 'docs/new.md', 'tools/build.sh', 'docs/structure\n.md'):
    assert not prose(*notes, other), other


def passed(prose, tools, checks, tested='', scope='success'):
    env = dict(os.environ, PROSE=prose, SCOPE=scope, TOOLS=tools, CHECKS=checks, TESTED=tested)
    return not subprocess.run(['bash', '-euc', result], env=env).returncode


assert passed('true', 'skipped skipped', 'skipped')
assert passed('', 'success success', 'skipped', 'full')
assert passed('', 'success success', 'success')
assert not passed('', 'success success', 'success skipped')
assert not passed('true', 'skipped failure', 'skipped')
assert not passed('true', 'skipped skipped', 'cancelled')
assert not passed('true', 'skipped skipped', 'skipped', scope='failure')
