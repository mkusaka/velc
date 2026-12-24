import collections,os,random,statistics,subprocess
os.sched_setaffinity(0,{min(os.sched_getaffinity(0))})
r=random.Random(5713)
v=collections.defaultdict(list);h=collections.defaultdict(set)
for i in range(15):
    cases=[(a,c) for a in ('musl','musl-control','velc','single','glibc') for c in ('0','1','2','3')]
    r.shuffle(cases)
    for a,c in cases:
        impl='musl' if a=='musl-control' else a
        n,d=subprocess.check_output(['./bench-'+impl,c],text=True).split()
        v[(a,c)].append(float(n));h[(a,c)].add(d)
for k,x in sorted(v.items()):
    print(*k,'median',statistics.median(x),'iqr',statistics.quantiles(x)[::2],*h[k])
