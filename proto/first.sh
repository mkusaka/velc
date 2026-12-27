#!/usr/bin/env bash
# All checks of the prototype that need no library: the crates, then the border.
here=$(dirname -- "${BASH_SOURCE[0]}")
code=0
for part in ${PARTS:-check border}; do echo "=== $part"; bash "$here/$part.sh" || code=1; done
exit $code
