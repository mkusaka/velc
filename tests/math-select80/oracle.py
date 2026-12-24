import sys
J=1<<63
def decode(se,m):
    e=se&32767
    if e==32767 or (e==0)==bool(m&J):return None
    return se>>15,m,max(1,e)-16446
count=0
for line in sys.stdin:
    r,k,xe,xm,ye,ym,oe,om,_=line.split()
    r,k=int(r),int(k)
    xe,xm,ye,ym,oe,om=[int(s,16) for s in (xe,xm,ye,ym,oe,om)]
    x,y=decode(xe,xm),decode(ye,ym)
    if not x or not y:continue
    sx,xm,ex=x;sy,ym,ey=y
    unit=min(ex,ey)
    a=(-xm if sx else xm)<<(ex-unit); b=(-ym if sy else ym)<<(ey-unit)
    if k<2:
        akey,bkey=(a,-sx),(b,-sy)
        choose_x=akey>=bkey if k==0 else akey<bkey
        want=(xe,xm) if choose_x else (ye,ym)
    elif a<=b:want=(0,0)
    else:
        d=a-b; high=unit+d.bit_length()-1
        grid=max(-16445,high-63)
        if unit>=grid:q,rem,den=d<<(unit-grid),0,1
        else:
            den=1<<(grid-unit);q,rem=divmod(d,den)
        q+=bool(rem and (r==2 or (r==0 and (2*rem>den or (2*rem==den and q&1)))))
        if q>=2*J:q>>=1;grid+=1
        if grid>16320:want=(0x7fff,J) if r in (0,2) else (0x7ffe,2*J-1)
        elif q<J:want=(0,q)
        else:want=(grid+16446,q)
    assert want==(oe,om),(line,want)
    count+=1
print(f"PASS select80 independent exact dyadic {count} finite records")
