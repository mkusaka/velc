from pathlib import Path
from random import Random
import os
import sys
sys.set_int_max_str_digits(0)
rng=Random(int(os.environ.get("FP80_SEED","728193177")))

def show(m,e,pad=0,offset=0):
    if e>=0:return str((m<<e)*10**pad+offset)+"e-"+str(pad)
    return str(m*5**(-e)*10**pad+offset)+"e-"+str(-e+pad)

def lines():
    # Valid/special/partial forms, ASCII-only whitespace and correct prefix fallback.
    yield from ["", " ", ".", "+", "--1", "abc", "0", "-0", " +0x", "-0Xz", "0x.",
                "0x1p", "0x1p-", "0x1P+", "-0x.01p+2?", "0x1e", "0009", "9e", "9e-",
                "9e+", "0.3.1", "nan()", "NaN(a19_ex)", " NAN(unfinished", "-nan", "nan()x",
                "INF", "infi", "Infinity!", "-Inf", "iNfInit", "+i", "0e+99999",
                "12.345", "1.2345e1","1e1000000", "-1e1000000","1e-1000000","-1e-1000000",
                "18446744073709551615","18446744073709551616","18446744073709551617","0x1.0000000000000001p0"]
    for neg in ("","-"):
        # M112: the fourth cell is exactly 10^9 at offsets 0 and 1, without a merge.
        # The other offsets straddle the multiplication carry threshold.
        for delta in (-2, -1, 0, 1, 2):
            yield f"{neg}{34000000000000000001862645150 + delta}e-18!"
        # M111: below and at the first full-ring replacement, in each direction.
        # The 2045-cell case merges 737098268 | 536733696 on the third upscale.
        for cells, point in ((2043, -9), (2044, -9), (2045, -9), (2042, 36), (2043, 36)):
            yield neg + "100000000" + "0" * ((cells - 3) * 9) + f"000000001000000007e{point - 9*cells}!"
        # The first word fills after 16 significant digits, not 16 input bytes.
        for n in (15,16,17,18):
            for word in ('f'*n, '1'+'0'*(n-1), '8'+'0'*(n-2)+'1'):
                yield f"{neg}0x000{word}p-37!"
                yield f"{neg}0X.000{word.upper()}P+37!"
        # The 17-digit prefix ends at a halfway bit. Move the cut across a word.
        for lead in '1248':
            half=lead+'.'+'0'*15+lead
            for extra in (0,1,15,16,17,283):
                yield f"{neg}0x{half}{'0'*extra}p-10!"
                if extra:
                    yield f"{neg}0x{half}{'0'*(extra-1)}1p-10!"
        for exp in [-18000,-16575,-16480,-16448,-16447,-16446,-16445,-16444,-16443,
                    -16415,-16385,-16383,-16382,-16381,-64,-32,-1,0,1,32,64,16381,16382,16383,16384,16500,18000]:
            for mant in ("1","1.0000000000000001","1.0000000000000002","1.ffffffffffffffff","1.fffffffffffffffe","1.fffffffffffffffd","1.8","1.000000000000000001"):
                yield f"{neg}0x{mant}p{exp}!"
        for exp in [-17020,-16600,-16575,-16573,-5000,-4954,-4953,-4952,-4951,-4950,-4949,-4948,
                    -4933,-4932,-4931,-4930,-493,-45,-18,-1,0,1,19,40,4930,4932,4933,4934,4935,6000,9000,17000]:
            for mant in ("1","1.1","3.64","9.99"):
                yield f"{neg}{mant}e{exp}!"
        for sig,e,pad in [(1,-16446,3),(3,-16446,3),((1<<64)-1,-16446,3),
                           ((1<<64)+1,-16446,3),((1<<65)-1,16319,3),
                           ((1<<64)+1,-64,3),((1<<64)+3,-64,3),
                           (1,-16445,4),(1,-16382,4),(1<<64,16320,4)]:
            for delta in (-1,0,1):
                yield neg+show(sig,e,pad,delta)
    if os.environ.get("FP80_STRESS"):
        for sign in ("","-"):
            for e in (-16451,-16600,-16800,-16997,-17500,-20000,-25000,-26900,-32400,-32575,-32650,-40000):
                for delta in (-1,0,1):
                    yield sign+show(1,e,2,delta)
            # Long decimal significands with cancelling exponents make
            # ordinary-size x87 values at either side of the deep cap.
            for e in (-4900,-5500,-6800,-9780,-10800,-16000):
                for _ in range(3):
                    k=12000
                    mant=str(rng.randrange(1,10))+''.join(str(rng.randrange(10)) for _ in range(k))
                    yield sign+mant+"e"+str(e-k)
    if os.environ.get("FP80_STRESS")=="fresh":
        rng_tail=Random(0x68e7d441)
        for e in sorted({rng_tail.randrange(-44800,-26360) for _ in range(14)}):
            for sign in ("","-"):
                for delta in (-1,0,1):
                    yield sign+show(1,e,2,delta)
    for i in range(2300):
        hexes=i%2==0
        alphabet="0123456789abcdef" if hexes else "0123456789"
        n=rng.randrange(1,130)
        digits=''.join(rng.choice(alphabet) for _ in range(n))
        p=rng.randrange(0,n+1)
        digits=digits[:p]+'.'+digits[p:]
        exp=rng.choice([
            rng.randrange(-18000 if hexes else -5400,18000 if hexes else 5400),
            rng.randrange(-16620 if hexes else -5015,-16200 if hexes else -4800),
            rng.randrange(16100 if hexes else 4810,16600 if hexes else 5050),
            rng.randrange(-100,100)])
        yield f"{'-' if i%3==0 else '+' if i%7==0 else ''}{'0x' if hexes else ''}{digits}{'p' if hexes else 'e'}{exp}!"

Path("corpus.txt").write_text("".join(x+"\n" for x in lines()),encoding="ascii")

# M110: both providers use the same sticky-marked ring at these midpoint neighbors.
# The midpoint is ((2**64 + 5) / 2) times the binary80 minimum normal ULP.
Path("ring-witness.txt").write_text("".join(show(2**64+5,-16446,6890,d)+"!\n" for d in (-1,0,1)),encoding="ascii")
