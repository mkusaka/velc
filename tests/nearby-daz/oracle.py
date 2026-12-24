import sys
count=[0,0]
for line in sys.stdin:
    w,r,daz,x,out=line.split();w,r,daz=int(w),int(r),int(daz)
    x,out=int(x,16),int(out,16)
    p,e=(52,11) if w==0 else (23,8)
    sb=1<<(p+e); b=(1<<(e-1))-1
    exponent=(x&(sb-1))>>p
    if exponent==2*b+1:continue
    sign=x&sb
    if exponent>=b+p:want=x
    else:
        m=(x&((1<<p)-1))+((1<<p) if exponent else 0)
        den=1<<(b+p-max(1,exponent))
        if daz and not exponent:m=0
        q,rho=divmod(m,den)
        if r==0:q+=2*rho>den or 2*rho==den and q&1
        elif (r==1 and sign!=0) or (r==2 and sign==0):q+=rho!=0
        if q==0:want=sign
        else:
            top=q.bit_length()-1
            want=sign|((top+b)<<p)|((q<<(p-top))&((1<<p)-1))
    assert want==out,(line,want)
    count[w]+=1
print(f"PASS nearbyint independent exact dyadic finite and DAZ: {count}")
assert min(count)>4000
