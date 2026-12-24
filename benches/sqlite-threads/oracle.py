"""Compute expected query digest independently of libc and SQLite."""
N = 24000
Q = 1000
MASK = (1 << 64) - 1
def digest():
    h = 14695981039346656037
    def value(v):
        nonlocal h
        for b in v.to_bytes(8, "little"):
            h = ((h ^ b) * 1099511628211) & MASK
    groups = [[] for _ in range(4093)]
    stats = [[0, 0] for _ in range(97)]
    for i in range(N):
        k, v = i * 73 % 4093, (i * 127 + 31) % 100003
        groups[k].append((i, v))
        stats[k % 97][0] += 1
        stats[k % 97][1] += v
    for i in range(Q):
        rows = groups[i * 199 % 4093]
        for key, total in rows:
            value(key)
            value(total)
        value(len(rows))
    for k, (count, total) in enumerate(stats):
        value(k)
        value(count)
        value(total)
    return f"{h:016x}"
