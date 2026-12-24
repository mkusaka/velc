import json,random,statistics,subprocess,sys
cpu,path,rounds=sys.argv[1:]
r=random.Random(50049)
names=['old','aa','new','musl','glibc']
shapes=list(range(10))
groups={k:[] for k in shapes}
with open(path,'x') as f:
    for j in range(int(rounds)):
        r.shuffle(shapes)
        for k in shapes:
            order=names[:]
            r.shuffle(order)
            row={x:list(map(int,subprocess.check_output(['taskset','-c',cpu,'./'+x,str(k)],timeout=10).split())) for x in order}
            assert len({tuple(v[1:]) for v in row.values()})==1, (k,row)
            f.write(json.dumps([j,k,row])+'\n'); f.flush()
            groups[k].append(row)
print('shape old A/A candidate musl glibc ns/call | paired A/A and candidate deltas %, median [Q1,Q3]')
for k,rows in groups.items():
    med=lambda x:round(statistics.median(a[x][0]/a[x][1] for a in rows),1)
    def paired(x):
        d=[100*(a[x][0]/a['old'][0]-1) for a in rows]
        return tuple(round(v,1) for v in statistics.quantiles(d,n=4,method='inclusive'))
    print(k,*map(med,names),'|',paired('aa'),paired('new'))
