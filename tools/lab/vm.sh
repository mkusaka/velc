# Sourced by the other scripts.
set -euo pipefail
vm=${VELC_VM:-velc-arm64} lab=${VELC_LAB:-w}
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
# Run the script on stdin in the machine, with these assignments before it.
guest() {
    { printf 'cd ~ && cd %q || exit 1\n[ ! -e ~/.cargo/env ] || . ~/.cargo/env\n' "$lab"
      [ $# = 0 ] || printf '%q\n' "$@"
      cat; } | limactl shell --workdir / "$vm" bash -s
}
