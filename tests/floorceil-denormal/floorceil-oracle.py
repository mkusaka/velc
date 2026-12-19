import sys
count=[0,0]; compatibility=[0,0]
for line in sys.stdin:
    op,r,daz,x,out=line.split();op,r,daz=int(op),int(r),int(daz)
    x,out=int(x,16),int(out,16)
    p,e=52,11
    sb=1<<(p+e);b=(1<<(e-1))-1
    exponent=(x&(sb-1))>>p
    if exponent==2*b+1:continue
    sign=x&sb
    if daz and not exponent and x&(sb-1):
        assert out==x,(line,x)
        compatibility[op]+=1
        continue
    if exponent>=b+p:want=x
    else:
        m=(x&((1<<p)-1))+((1<<p) if exponent else 0)
        den=1<<(b+p-max(1,exponent))
        q,rho=divmod(m,den)
        q+=bool(rho and ((op==0 and sign!=0) or (op==1 and sign==0)))
        if q==0:want=sign
        else:
            top=q.bit_length()-1
            want=sign|((top+b)<<p)|((q<<(p-top))&((1<<p)-1))
    assert want==out,(line,want)
    count[op]+=1
print(f"PASS floor/ceil finite exact (non-DAZ special): {count}; pinned DAZ raw passthrough: {compatibility}")
assert min(count)>4000 and min(compatibility)>100
