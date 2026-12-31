#!/usr/bin/env python3
"""The reviewed library sources behind the certificates in this directory.

One hash per file, for all certificates that read it. A new hash says that each
of them was reviewed against the new source; `git grep NAME` here lists them.
Run directly, this checks every row at once, without Gappa or the certificates."""
from hashlib import sha256
from pathlib import Path

CRATES = Path(__file__).resolve().parents[2] / 'crates'
REVIEWED = {
    'math/src/logbase.rs': '83b048090718b093726712d7dfb38ccebf26642bbac7cebde2a832334d966c8c',
    'math/src/logbase/table.rs': 'cb2c2083f1fba8df832f3f5a7ce7e15635135cb548cf4abd11b3448f3088677c',
    'math/src/exp.rs': '1b310e108a0053a1023f5e49aa93828c8d391ece31ae88345d396a6826d05205',
    'math/src/hyper.rs': 'b735bcdf122899a7907ba681dc63da6b17f737eef87596fe44fdaa7c8ef5e226',
    'math/src/near.rs': 'abe2f01e568b1ea8714412913212e834eaaee933d4c945f9f27bfd25a92a2524',
    'math/src/trig.rs': '91f10acb4cbe1f11ecca30848456ad94a3c977a9c14f3f62a2bda5984c56346a',
    'base/src/arch/fp.rs': 'f221e4d396da6401806f3d2645746ab10f355a62319b2849d0b10c6efd16dab8',
    'c/src/math.rs': 'f6ab9c71d86f88a0cda3123bfffc26290265afe01b250d3b3cb14d508d054319',
    'erf/src/standalone.rs': '6780372bee27e63e1dbd6ec94d0614268fa78b00e5f01697273ebab32a0d101f',
    'gamma/src/standalone.rs': '3fb81264c4bf307cda94f11c15154e9ec091d7b9964e5d5ff88fa9d917222d64',
}


def check(name, raw):
    if sha256(raw).hexdigest() != REVIEWED[name]:
        raise SystemExit(f'review the real-math certificates after a change to crates/velc-{name}')
    return raw.decode()


def reviewed(name):
    """The text of a source file, only if it is still the reviewed one."""
    return check(name, (CRATES / f'velc-{name}').read_bytes())


if __name__ == '__main__':
    for name in REVIEWED:
        text = reviewed(name)
        try:
            check(name, text.encode() + b'\n')
        except SystemExit:
            continue
        raise SystemExit(f'a changed {name} was accepted')
    print(f'{len(REVIEWED)} reviewed real-math sources unchanged; a changed copy of each refused')
