"""Independent semantic model; no SQLite dependency."""
h = 14695981039346656037
def absorb(v):
    global h
    for b in v.to_bytes(8, "little"):
        h = ((h ^ b) * 1099511628211) & ((1 << 64) - 1)
groups = [[] for _ in range(4093)]
stats = [[0, 0] for _ in range(97)]
for i in range(160000):
    k = i * 73 % 4093
    v = (i * 127 + 31) % 100003
    groups[k].append((i, v))
    stats[k % 97][0] += 1
    stats[k % 97][1] += v
for i in range(5000):
    rows = groups[i * 199 % 4093]
    for key, value in rows:
        absorb(key)
        absorb(value)
    absorb(len(rows))
for k, (count, total) in enumerate(stats):
    absorb(k)
    absorb(count)
    absorb(total)
print(f"{h:016x}")
