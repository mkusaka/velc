"""Check first-mismatch routing, address bounds and the call frame of x86 memcmp."""
from dataclasses import dataclass, replace

from memcpy_arm import Value, M, all_of, any_of, bv, diff, eq, le, lt, minus, norm, plus
from memcmp_x86_blocks import BLOCKS
from memcmp_x86_decode import Imm, Mem

LOOPS = {
    "dispatch": {0x50: (128, 1), 0xd2: (128, 2), 0x132: (128, 0), 0x270: (64, None),
                 0x30e: (64, None), 0x3d4: (64, None), 0x3f0: (16, None), 0x46d: (1, None)},
    "sse2": {0x20: (128, None), 0x160: (64, None), 0x240: (16, None), 0x2bd: (1, None)},
}
SAVED = ((15, Value("save15")), (14, Value("save14")), (3, Value("save3")))


@dataclass(frozen=True)
class Data:
    base: str
    at: str
    size: int


@dataclass(frozen=True)
class Scan:
    at: str
    size: int
    stride: int
    bits: int
    sentinel: int | None = None


@dataclass(frozen=True)
class Difference:
    at: str


@dataclass(frozen=True)
class State:
    pc: int
    regs: tuple
    stack: tuple = ()
    path: tuple = ()
    faults: tuple = ()
    c: str | None = None
    z: str | None = None
    trace: frozenset = frozenset()


def mod64(n):
    return f"(mod {n} {1<<64})"


def mod32(n):
    return f"(mod {n} {1<<32})"


def scan_result(width, count, before, zero, arbitrary=False):
    """TZCNT when present; legacy BSF pass-through when absent (I17)."""
    before = mod64(before)
    if arbitrary:
        legacy = "undefined-word"
    elif width == 32:
        legacy = f"(ite clear-upper {mod32(before)} {before})"
    else:
        legacy = before
    return f"(ite {zero} (ite bmi1 {width} {legacy}) {count})"


class Route:
    def __init__(self, flavor, insns, touched):
        self.flavor = flavor
        self.insns = insns
        self.touched = touched
        self.cursor = 1 if flavor == "dispatch" else 0
        self.saved = SAVED if flavor == "dispatch" else ()
        self.loops = LOOPS[flavor]
        self.defs = []
        self.rem = 0
        self.seen = set()

    def term(self, text, flag=False):
        name = f"t{len(self.defs)}"
        self.defs.append(f"(define-fun {name} () {'Bool' if flag else 'Int'} {text})")
        return name

    @staticmethod
    def write(s, dest, value):
        if not isinstance(dest, int) or dest in (4, 5, 12, 13):
            raise ValueError("unexpected memory, SP or unspilled callee-saved destination in memcmp")
        return replace(s, regs=s.regs[:dest] + (value,) + s.regs[dest+1:])

    @staticmethod
    def fault(s, *bad):
        return replace(s, faults=s.faults+bad)

    @staticmethod
    def value(r):
        if not isinstance(r, Value):
            raise ValueError("unexpected use of unmodeled data in memcmp")
        return r

    def add(self, a, b, sub=False):
        a,b = self.value(a),self.value(b)
        op = minus if sub else plus
        if sub and a.base == b.base:
            return Value(self.term(op(a.term,b.term)))
        if not b.base or not sub and not a.base:
            return Value(self.term(op(a.term,b.term)),a.base or b.base)
        return Value(self.term(op(a.raw(),b.raw())))

    def reg(self, s, arg):
        return Value(bv(arg.value)) if isinstance(arg, Imm) else s.regs[arg]

    def number(self, val, width):
        return f"(mod {self.value(val).raw()} {1<<width})"

    def address(self,s,m):
        if m.base < 0:
            raise ValueError("unexpected RIP-relative access")
        val = self.add(s.regs[m.base], Value(bv(m.disp)))
        return val if m.index is None else self.add(val,s.regs[m.index])

    def load(self,s,m,width):
        addr = self.address(s,m)
        return self.read(s,addr,width//8)

    def read(self,s,addr,width):
        if addr.base not in ('p','q'):
            raise ValueError("expected memcmp load relative to one input")
        return self.fault(s,lt("n",bv(width)),lt(minus("n",bv(width)),addr.term)),Data(addr.base,addr.term,width)

    def pair(self,s,a,b):
        if not isinstance(a,Data) or not isinstance(b,Data) or a.base==b.base or a.size!=b.size:
            raise ValueError("expected corresponding memcmp value loads")
        return self.fault(s,diff(a.at,b.at),lt("first",a.at)),a.at,a.size

    @staticmethod
    def condition(s, cc):
        z,c = s.z,s.c
        if cc in (2,3,6,7) and c is None or cc in (4,5,6,7) and z is None:
            raise ValueError(f"branch uses unavailable flags at +{s.pc:#x}")
        return {2:c,3:f"(not {c})",4:z,5:f"(not {z})",6:f"(or {c} {z})",7:f"(not (or {c} {z}))"}[cc]

    def step(self,s,arbitrary):
        at = s.pc
        if at in s.trace:
            raise ValueError(f"unexpected memcmp cycle at +{at:#x}")
        self.seen.add(at)
        after, op, width, args = self.insns[at]
        s = replace(s,pc=after,trace=s.trace|{at})
        if at in BLOCKS[self.flavor]:
            block = BLOCKS[self.flavor][at]
            cursor = self.value(s.regs[block.cursor]).raw()
            for reg,base in ((7,'p'),(6,'q')):
                ptr = self.value(s.regs[reg])
                if ptr.base != base:
                    raise ValueError("block starts with wrong input pointer")
                s,_ = self.read(s,self.add(ptr,Value(cursor)),block.length)
                s = self.fault(s,diff(ptr.term,'0'))
            s = self.fault(s,lt('first',cursor))
            next_at = at
            while next_at < block.end:
                self.seen.add(next_at)
                next_at = self.insns[next_at][0]
            for r in self.touched[at]:
                s = self.write(s,r,None)
            s = replace(s,pc=block.end,c=None,z=None)
            if block.result is None:
                good = le(plus(cursor,bv(block.length)),'first')
                s = replace(s,z=self.term(good if block.equal_flag else f"(not {good})",True))
            else:
                result_width = 64 if block.length==64 else 32
                s = self.write(s,block.result,Scan(cursor,block.length,1,result_width,16 if block.length==16 else None))
            return (s,),None
        if op == 'nop':
            return (s,),None
        if op == 'ret':
            return (),s
        if op == 'jmp':
            return (replace(s,pc=args[0]),),None
        if op == 'branch':
            condition = self.condition(s,args[0])
            return (replace(s,pc=args[1],path=s.path+(condition,)),replace(s,path=s.path+(f"(not {condition})",))),None
        if op == 'push':
            (d,) = args
            if len(s.stack) >= 3 or d not in (3, 14, 15):
                raise ValueError("memcmp push outside its temporary ABI frame")
            s = replace(s,stack=s.stack+((d,s.regs[d]),))
        elif op == 'pop':
            (d,) = args
            if not s.stack or s.stack[-1][0]!=d:
                raise ValueError("wrong memcmp restoration slot")
            s = self.write(replace(s,stack=s.stack[:-1]),d,s.stack[-1][1])
        elif op == 'call' and self.flavor=='dispatch' and at==0x527:
            if s.stack != SAVED:
                raise ValueError("unaligned or unsaved detection call")
            # The separately bound C leaf preserves callee-saved registers and
            # returns a valid level. It may write its dispatch-cache state.
            for r in (0,1,2,6,7,8,9,10,11):
                s = self.write(s,r,Value('detected') if r==0 else None)
            s = replace(s,c=None,z=None)
        elif op == 'lea':
            s = self.write(s,args[0],self.address(s,args[1]))
        elif op == 'mov':
            dest,src = args
            if isinstance(src,Mem):
                s,val = self.load(s,src,width)
            else:
                val = self.reg(s,src)
                if width!=64:
                    val = Value(self.number(val,width))
            if width not in (16,32,64) or width==16 and not isinstance(val,Data):
                raise ValueError("unmodeled partial memcmp move")
            s = self.write(s,dest,val)
        elif op == 'zx':
            dest,src,small = args
            if width != 32 or small != 8:
                raise ValueError("unmodeled memcmp zero extension")
            if isinstance(src,Mem) and src.base == -1:
                if self.flavor != 'dispatch' or at != 0xf:
                    raise ValueError("unexpected read of memcmp dispatch state")
                val = Value('level')
            elif isinstance(src,Mem):
                s,val = self.load(s,src,small)
            else:
                val = self.reg(s,src)
                if not isinstance(val,Data) or val.size != 1:
                    val = Value(self.number(val,small))
            s = self.write(s,dest,val)
        elif op in ('add','sub','cmp','xor'):
            dest,src = args
            a = self.reg(s,dest)
            if isinstance(src,Mem):
                s,b = self.load(s,src,width)
            else:
                b = self.reg(s,src)
            if op=='xor' and isinstance(a,Data):
                s,ptr,size = self.pair(s,a,b)
                if size*8 != width:
                    raise ValueError("wrong scalar XOR width")
                s = self.write(replace(s,c=None,z=None),dest,Scan(ptr,size,8,64 if size==8 else 32))
            elif op=='xor' and dest==src and isinstance(src,int) and width==32:
                s = self.write(replace(s,c='false',z='true'),dest,Value('0'))
            elif op in ('sub','cmp') and isinstance(a,Data):
                s,ptr,size = self.pair(s,a,b)
                if size!=1 or a.base!='p' or b.base!='q':
                    raise ValueError("byte comparison must subtract unsigned right from unsigned left")
                s = replace(s,c=None,z=self.term(diff(ptr,'first'),True))
                if op=='sub' and width==32:
                    s = self.write(s,dest,Difference(ptr))
                elif op!='cmp' or width!=8:
                    raise ValueError("unexpected final byte subtraction width")
            elif op=='cmp':
                x,y = self.number(a,width),self.number(b,width)
                s = replace(s,c=self.term(f"(< {x} {y})",True),z=self.term(f"(= {x} {y})",True))
            elif op in ('add','sub') and width==64:
                val = self.add(a,b,op=='sub')
                s = self.write(s,dest,val)
                s = replace(s,c=self.term(lt(a.raw(),b.raw()),True) if op=='sub' else None,z=self.term(eq(val.raw(),'0'),True))
            else:
                raise ValueError("unexpected scalar memcmp arithmetic")
        elif op=='or' and width==32 and args[1]==Imm(1<<16):
            val = s.regs[args[0]]
            if not isinstance(val,Scan) or val.size!=2 or val.stride!=8:
                raise ValueError("unexpected short comparison sentinel")
            s = self.write(replace(s,c=None,z=None),args[0],replace(val,sentinel=16))
        elif op=='tzcnt':
            dest,src = args
            scan = s.regs[src]
            if not isinstance(scan, Scan) or scan.bits != width or scan.size == 2 and scan.sentinel != 16:
                raise ValueError("wrong source, width or short sentinel of first-set-bit search")
            first = norm(scan.at)
            present = f"(< first (+ {first} {scan.size}))"
            if scan.stride==8:
                rem = f"bit-rest{self.rem}"
                self.rem += 1
            else:
                rem = '0'
            nonzero = f"(+ (* {scan.stride} (- first {first})) {rem})"
            if scan.sentinel is not None:
                val = f"(ite {present} {nonzero} {scan.sentinel})"
            else:
                val = scan_result(width, nonzero, self.value(s.regs[dest]).raw(), f"(not {present})", arbitrary)
            s = self.write(replace(s,c=None,z=None),dest,Value(self.term(val)))
        elif op=='shr' and width==32 and args[1]==Imm(3):
            val = self.number(self.reg(s,args[0]),32)
            s = self.write(replace(s,c=None,z=None),args[0],Value(self.term(f"(div {val} 8)")))
        elif op=='sete':
            value = self.number(self.reg(s,args[0]),64)
            if s.z is None:
                raise ValueError("SETE has no modeled comparison")
            s = self.write(s,args[0],Value(self.term(f"(+ (* (div {value} 256) 256) (ite {s.z} 1 0))")))
        else:
            raise ValueError(f"unexpected {op} on memcmp route at +{at:#x}")
        return (s,),None

    def entry(self,start):
        r = [None]*16
        r[7],r[6],r[2] = Value('0','p'),Value('0','q'),Value('n')
        for i,val in self.saved:
            r[i] = val
        if start:
            size, level = self.loops[start]
            r[self.cursor] = Value('cur')
            if size == 128:
                r[9 if self.flavor=='dispatch' else 1] = Value(minus('n','cur'))
            if level is not None:
                r[0] = r[8] = Value(bv(level))
        return State(start,tuple(r),stack=self.saved if start else ())

    def invariant(self,s,start,at):
        size,level = self.loops[start]
        want = [le(at,'first'),eq(self.value(s.regs[7]).raw(),'p'),eq(self.value(s.regs[6]).raw(),'q'),
                eq(self.value(s.regs[2]).raw(),'n'), eq(self.value(s.regs[self.cursor]).raw(),at)]
        if size==128:
            remain = self.value(s.regs[9 if self.flavor=='dispatch' else 1]).raw()
            want += [le(bv(128),minus('n',at)),eq(remain,minus('n',at))]
        if level is not None:
            want += [eq(self.number(s.regs[0],8),bv(level)),eq(self.number(s.regs[8],32),bv(level))]
        if s.stack != self.saved:
            want.append('false')
        return all_of(want)

    def paths(self,start,arbitrary):
        todo = [self.entry(start)]
        while todo:
            s = todo.pop()
            if s.trace and s.pc in self.loops:
                yield s,s.pc
                continue
            edges,terminal = self.step(s,arbitrary)
            todo.extend(edges)
            if terminal:
                yield terminal,None

    def bad(self,s,start,end):
        faults = list(s.faults)
        if end is None:
            r = s.regs[0]
            if isinstance(r,Difference):
                faults.extend([eq('first','n'),diff(r.at,'first')])
            else:
                faults.extend([diff(self.number(r,32),'0'),diff('first','n')])
            if s.stack:
                faults.append('true')
            for reg,expected in self.saved:
                faults.append(diff(self.value(s.regs[reg]).raw(),expected.raw()))
        else:
            cur = self.value(s.regs[self.cursor]).raw()
            faults.append(f"(not {self.invariant(s,end,cur)})")
            if start == end:
                faults.append(le(cur,'cur'))
            elif start and self.loops[start][0] <= self.loops[end][0]:
                raise ValueError("unsupported memcmp inter-loop transition")
        return all_of([*s.path,any_of(faults)])

    def script(self, only=None, arbitrary=False, witness=False):
        queries = []
        for start in (0,*self.loops):
            if only is not None and only!=start:
                continue
            bad = any_of([self.bad(s,start,end) for s,end in self.paths(start,arbitrary)])
            queries += [f'(echo "{start:x}")',"(push 1)"]
            if start:
                queries.append(f"(assert {self.invariant(self.entry(start),start,'cur')})")
            queries += [f"(assert {bad})","(check-sat)","(pop 1)"]
        if only is None:
            missed = {at for at, ins in self.insns.items() if ins[1]!='nop'} - self.seen
            if missed:
                raise ValueError(f"unmodeled memcmp instructions: {[hex(x) for x in sorted(missed)]}")
        names = ('p','q','n','first','cur','save15','save14','save3','level','detected','undefined-word')
        return "\n".join(["(set-logic QF_LIA)",*(f"(declare-const {n} Int)" for n in names),
                          "(declare-const bmi1 Bool)","(declare-const clear-upper Bool)",
                          *(f"(declare-const bit-rest{i} Int) (assert (<= 0 bit-rest{i} 7))" for i in range(self.rem)),
                          *(f"(assert (<= 0 {n} {M-1}))" for n in names[:8]),
                          "(assert (<= first n))",f"(assert (<= (+ p n) {M-1}))",f"(assert (<= (+ q n) {M-1}))",
                          f"(assert (<= 0 undefined-word {M-1}))",
                          "(assert (or (<= 0 level 2) (= level 255)))","(assert (<= 0 detected 2))",
                          *(("(assert (= n 5))", "(assert (= first 4))", "(assert (= cur 0))",
                             "(assert (= undefined-word 0))", "(assert (not bmi1))") if witness else ()),
                          *self.defs,*queries])