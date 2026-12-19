#!/bin/sh
# Validation of ownership and raw collection, not a velc correctness/perf test.
set -eu
here=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' 0 HUP INT TERM
cc=${CC:-gcc}
"$cc" -std=c11 -O3 -Wall -Wextra -Werror -fno-builtin -fno-lto \
    "$here/bench.c" -ldl -o "$tmp/runner"
libc=$(ldd "$tmp/runner" | awk '$1 == "libc.so.6" {print $3}')
[ -n "$libc" ]
cpu=$(python3 -c 'import os; print(min(os.sched_getaffinity(0)))')
taskset -c "$cpu" "$tmp/runner" "$libc" baseline 1 1 hot 1 > "$tmp/baseline"
test "$(wc -l < "$tmp/baseline")" -eq 673
if taskset -c "$cpu" "$tmp/runner" "$tmp/runner" baseline 1 1 hot 1 \
        > "$tmp/wrong-owner.csv" 2> "$tmp/wrong-owner.log"; then
    echo >&2 "wrong-owner test should fail"
    exit 1
fi
grep -F 'refusing benchmark' "$tmp/wrong-owner.log"
test ! -s "$tmp/wrong-owner.csv"

cat > "$tmp/candidate.c" <<'SRC'
#include <stddef.h>
void *memcpy(void *dst, const void *src, size_t n) {
    unsigned char *d = dst;
    const unsigned char *s = src;
    for (size_t i = 0; i < n; i++) d[i] = s[i];
    return dst;
}
SRC
"$cc" -shared -fPIC -fno-builtin -O2 "$tmp/candidate.c" -o "$tmp/candidate.so"
if taskset -c "$cpu" "$tmp/runner" "$tmp/candidate.so" candidate 1 1 hot 1 \
        > "$tmp/partial.csv" 2> "$tmp/partial.log"; then
    echo >&2 "partial candidate test should fail"
    exit 1
fi
grep -E 'memmove.*(refusing benchmark|undefined symbol)' "$tmp/partial.log"
test ! -s "$tmp/partial.csv"

# A real dependency can make dlsym succeed for a symbol the candidate did not
# define. The owner check (not just a NULL check) must reject this case.
"$cc" -shared -fPIC -fno-builtin -O2 "$tmp/candidate.c" -Wl,--no-as-needed -lc \
    -Wl,--as-needed -o "$tmp/forwarded.so"
if taskset -c "$cpu" "$tmp/runner" "$tmp/forwarded.so" candidate 1 1 hot 1 \
        > "$tmp/forwarded.csv" 2> "$tmp/forwarded.log"; then
    echo >&2 "dependency fallback test should fail"
    exit 1
fi
grep -F 'memmove resolved from' "$tmp/forwarded.log"
test ! -s "$tmp/forwarded.csv"
cat > "$tmp/full.c" <<'SRC'
#include <stddef.h>
#include <stdint.h>
void *memcpy(void *dst, const void *src, size_t n) {
    unsigned char *d = dst;
    const unsigned char *s = src;
    for (size_t i = 0; i < n; i++) d[i] = s[i];
    return dst;
}
void *memmove(void *dst, const void *src, size_t n) {
    unsigned char *d = dst;
    const unsigned char *s = src;
    if ((uintptr_t)d <= (uintptr_t)s) {
        for (size_t i = 0; i < n; i++) d[i] = s[i];
    } else {
        for (size_t i = n; i > 0; i--) d[i - 1] = s[i - 1];
    }
    return dst;
}
void *memset(void *dst, int c, size_t n) {
    unsigned char *d = dst;
    for (size_t i = 0; i < n; i++) d[i] = (unsigned char)c;
    return dst;
}
int memcmp(const void *lhs, const void *rhs, size_t n) {
    const unsigned char *a = lhs;
    const unsigned char *b = rhs;
    for (size_t i = 0; i < n; i++)
        if (a[i] != b[i]) return (int)a[i] - (int)b[i];
    return 0;
}
SRC
"$cc" -shared -nostdlib -fPIC -fno-builtin -O2 "$tmp/full.c" -o "$tmp/full.so"
"$cc" -shared -nostdlib -fPIC -fno-builtin -O0 "$tmp/full.c" -o "$tmp/full-prior.so"
"$here/run.py" --cc "$cc" --cpu "$cpu" --samples 1 --candidate "$tmp/full.so" \
    --prior-candidate "$tmp/full-prior.so" --output "$tmp/positive"
test "$(wc -l < "$tmp/positive/velc.csv")" -eq 673
test "$(grep -c 'owner=.*full.so' "$tmp/positive/velc.log")" -eq 4
test "$(wc -l < "$tmp/positive/velc-prior.csv")" -eq 673
test "$(grep -c 'owner=.*full-prior.so' "$tmp/positive/velc-prior.log")" -eq 4
echo 'harness ownership and collection controls passed'
