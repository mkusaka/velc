import sys
count=[0,0]; daz_cases=[0,0]
for line in sys.stdin:
    w,r,daz,x,out=line.split();w,r,daz=int(w),int(r),int(daz);x,out=int(x,16),int(out,16)
    p,eb=(52,11) if w==0 else (23,8)
    sb=1<<(p+eb);b=(1<<(eb-1))-1
    e=(x&(sb-1))>>p;m=x&((1<<p)-1)
    if e==2*b+1:continue
    if e:m|=1<<p
    if not e and daz and m:
        want=x&sb
        daz_cases[w]+=1
    elif m==0:want=x&sb
    else:
        n=m<<(p+1-m.bit_length())
        assert 1<<p<=n<1<<(p+1)
        want=(x&sb)|(b<<p)|(n&((1<<p)-1))
    assert want==out,(line,want)
    count[w]+=1
print(f"PASS significand finite exact normalization: {count}; DAZ signed zeros: {daz_cases}")
assert min(count)>1000 and min(daz_cases)>100
