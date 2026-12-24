#!/usr/bin/env bash
# Source this file or let the Make targets source it. No network calls.
if [[ -z ${BASH_VERSION:-} ]]; then echo 'requires bash' >&2; exit 1; fi
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
export VELC_TOOLS=${VELC_TOOLS:-"$ROOT/.toolchain"}
export VELC_REFS=${VELC_REFS:-"$ROOT/.refs"}
if [[ -x $VELC_TOOLS/cargo/bin/rustup ]]; then
  export RUSTUP_HOME=$VELC_TOOLS/rustup
  export CARGO_HOME=$VELC_TOOLS/cargo
  export PATH=$CARGO_HOME/bin:$PATH
fi
if [[ -x $VELC_TOOLS/verus-x86-linux/verus ]]; then
  export PATH=$VELC_TOOLS/verus-x86-linux:$PATH
fi
if ! command -v verus >/dev/null || ! command -v cargo >/dev/null; then
  printf 'Missing Verus or Cargo. Run tools/bootstrap.sh first.\n' >&2
  return 2 2>/dev/null || exit 2
fi
VERUS_DIR=$(dirname "$(realpath "$(command -v verus)")")
export VERUS_DIR
# Cargo builds use the same zip-provided proc macros as the verifier.
# No crates.io dependency on an existing Rust libc or a host C runtime.
export CARGO_ENCODED_RUSTFLAGS="--extern"$'\x1f'"vstd=$VERUS_DIR/libvstd.rlib"$'\x1f'"-L"$'\x1f'"dependency=$VERUS_DIR"
export LC_ALL=C
export CARGO_NET_OFFLINE=true
export MUSL_PREFIX=$VELC_REFS/musl-prefix
export MUSL_SO=$MUSL_PREFIX/lib/libc.so
export MUSL_SRC=$VELC_REFS/musl

# A check that verifies a changed copy of one component copies only that
# component. Files it shares with others by a relative path are found through
# these links, which serve copies in $TMPDIR/X and in $TMPDIR/X/Y.
if [[ $0 == *negative* ]]; then
  export TMPDIR=$ROOT/target/copies/one
  mkdir -p "$TMPDIR"
  for shared in "$ROOT"/crates/velc-*; do
    for level in "$ROOT/target/copies" "$TMPDIR"; do
      [[ -e $level/${shared##*/} ]] || ln -s "$shared" "$level/" 2>/dev/null || [[ -e $level/${shared##*/} ]]
    done
  done
  unset shared level
fi
