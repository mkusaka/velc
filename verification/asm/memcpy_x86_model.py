"""Decode and check disjoint x86-64 copy paths and 128-byte loop steps."""
from dataclasses import dataclass, replace

from memcpy_arm import Value, M, all_of, any_of, bv, diff, eq, le, lt, minus, plus

LOOPS = {2041: (0x1b0, 0x2f0, 0x670), 2057: (0x1b0, 0x290, 0x680), 1320: (0x1f0,)}
CALLS = {2041: (0x62f, 0x64b), 2057: (0x3d5, 0x65f), 1320: ()}
SAVED = ((15, Value("save15")), (14, Value("save14")), (3, Value("save3")))
NOP = tuple(bytes.fromhex(x) for x in ('6666666666662e0f1f840000000000', '6666662e0f1f840000000000',
                                      '66662e0f1f840000000000', '660f1f840000000000',
                                      '0f1f840000000000', '0f1f8000000000', '660f1f440000',
                                      '0f1f440000', '0f1f4000', '0f1f00', '6690', '90'))


@dataclass(frozen=True)
class Loaded:
    at: str
    size: str


@dataclass(frozen=True)
class FlagByte:
    cond: str


@dataclass(frozen=True)
class State:
    pc: int
    regs: tuple
    vec: tuple = (None,)*32
    stack: tuple = ()
    path: tuple = ()
    loads: tuple = ()
    stores: tuple = ()
    history: tuple = ()
    used_rep: bool = False
    c: str = "unset"
    z: str = "unset"
    trace: frozenset = frozenset()


class Copy:
    def __init__(self, code):
        self.code = code
        self.loops = LOOPS[len(code)]
        self.sse2 = len(code) == 1320
        self.overlap = 0x9f if self.sse2 else 0xa5
        self.saved = () if self.sse2 else SAVED
        self.defs = []
        self.seen = set()
        self.track_order = False

    def term(self, text, flag=False):
        name = f"t{len(self.defs)}"
        self.defs.append(f"(define-fun {name} () {'Bool' if flag else 'Int'} {text})")
        return name

    def arithmetic(self, a, b, sub=False):
        if not isinstance(a, Value) or not isinstance(b, Value):
            raise ValueError("copy reused a byte or unknown register as an address")
        calc = minus if sub else plus
        if sub and a.base == b.base:
            return Value(self.term(calc(a.term, b.term)))
        if not b.base or not sub and not a.base:
            return Value(self.term(calc(a.term, b.term)), a.base or b.base)
        return Value(self.term(calc(a.raw(), b.raw())))

    @staticmethod
    def numeric(reg, bits=64):
        if not isinstance(reg, Value):
            raise ValueError("unexpected arithmetic from a nonnumeric register")
        return f"(mod {reg.raw()} {1<<bits})"

    @staticmethod
    def condition(s, cc):
        if "unset" in (s.c,s.z):
            raise ValueError("branch flags unset")
        cond = {2:s.c,3:f"(not {s.c})",4:s.z,5:f"(not {s.z})",6:f"(or {s.c} {s.z})",7:f"(not (or {s.c} {s.z}))"}
        if cc not in cond:
            raise ValueError("unknown copy condition")
        return cond[cc]

    def step(self, s):
        at = pos = s.pc
        if at in s.trace:
            raise ValueError(f"unexpected loop at +{at:x}")
        self.seen.add(at)
        s = replace(s, trace=s.trace | {at})

        def take(n=1, signed=False):
            nonlocal pos
            if pos+n > len(self.code):
                raise ValueError("truncated instruction")
            v = int.from_bytes(self.code[pos:pos+n], 'little', signed=signed)
            pos += n
            return v

        def write(i, value, vector=False):
            nonlocal s
            if not vector and (i not in (0,1,2,3,6,7,8,9,10,11,14,15)
                               or self.sse2 and i in (3,14,15)):
                raise ValueError("unexpected register written")
            prop = 'vec' if vector else 'regs'
            old = getattr(s, prop)
            s = replace(s, **{prop: old[:i]+(value,)+old[i+1:]})

        def flags(x, y):
            nonlocal s
            s = replace(s,c=self.term(f"(< {x} {y})",True),z=self.term(f"(= {x} {y})",True))

        def transfer(ptr, reg, size, load, vector=False):
            nonlocal s
            if not isinstance(ptr, Value) or ptr.base != ('q' if load else 'p'):
                raise ValueError(f"copy access at +{at:x} has wrong base")
            if load:
                data = Loaded(ptr.term, bv(size))
                history = s.history+((data,s.stores),) if self.track_order else s.history
                s = replace(s,loads=s.loads+(data,),history=history)
                write(reg,data,vector)
            else:
                data = (s.vec if vector else s.regs)[reg]
                if not isinstance(data,Loaded):
                    raise ValueError("copy store did not receive a load")
                s = replace(s,stores=s.stores+((ptr.term,bv(size),data),))

        def branch(cc, length):
            delta=take(length,True)
            cond=self.condition(s,cc)
            return (replace(s,pc=pos+delta,path=s.path+(cond,)),replace(s,pc=pos,path=s.path+(f"(not {cond})",))),None

        # Check full NOP encodings rather than inferring a memory access from their addressing fields.
        for nop in NOP:
            if self.code.startswith(nop,at):
                return (replace(s,pc=at+len(nop)),),None
        if self.code.startswith(bytes.fromhex('c5f877'),at):
            return (replace(s,pc=at+3),),None  # VZEROUPPER; no scalar or memory effects
        opcode = take()
        prefix = opcode if opcode in (0x66,0xf3) else 0
        if prefix: opcode=take()
        rex=opcode if 0x40<=opcode<=0x4f else 0
        if rex: opcode=take()
        r,b,x=(8 if rex&m else 0 for m in (4,1,2))
        bits=64 if rex&8 else 16 if prefix==0x66 else 32

        def modrm():
            w=take()
            return w>>6, (w>>3&7)+r,(w&7)+b

        def address(mode, rm, disp8_scale=1):
            base = rm
            index = None
            if rm&7==4:
                sib=take()
                if sib>>6 or (sib>>3&7)==4 and not x:
                    raise ValueError("scaled or absent SIB index")
                base=(sib&7)+b
                index=(sib>>3&7)+x
            if mode==0 and base&7==5 or base==4 or mode>2:
                raise ValueError("unexpected PC-relative or stack memory operand")
            v=s.regs[base]
            if index is not None:
                v=self.arithmetic(v,s.regs[index])
            if mode:
                size=1 if mode==1 else 4
                v=self.arithmetic(v,Value(bv(take(size,True)*(disp8_scale if size==1 else 1))))
            return v

        if opcode == 0x0f:
            ext=take()
            if 0x82<=ext<=0x87 and not (prefix or rex):
                return branch(ext&15,4)
            md,rr,rm=modrm()
            if ext in (0x6f,0x7f) and prefix==0xf3 and not rex&8:
                transfer(address(md,rm),rr,16,ext==0x6f,True)
            elif 0x92<=ext<=0x97 and md==3 and rr==0 and rm in (0,1,2,3,8,9,10,11) and not prefix and rex in (0,0x41):
                write(rm,FlagByte(self.condition(s,ext&15)))
            elif ext==0xb6 and not(prefix or rex) and md==3 and rr==rm==0:
                write(0,Value(self.numeric(s.regs[0],8)))
            elif ext==0xb6 and not(prefix or rex) and md==0 and rr==0 and rm==5 and at in (0xa5,0x17c):
                if take(4,True):
                    raise ValueError('LEVEL reference not canonical')
                write(0,Value('level'))
            else: raise ValueError(f"unknown 0f opcode at +{at:x}")
        elif opcode in (0xc4,0xc5,0x62) and not(prefix or rex):
            if opcode==0xc5 and take()==0xfe:
                size,high,scale=32,0,1
            elif opcode==0xc4 and take(2)==0x7ec1:
                size,high,scale,b=32,0,1,8
            elif opcode==0x62:
                evex=take(3)
                if evex not in (0x48fee1,0x48fec1): raise ValueError(f'unsupported EVEX prefix at +{at:x}')
                size,high,scale,b=64,16,64,8 if evex==0x48fec1 else 0
            else: raise ValueError(f'unsupported vector prefix at +{at:x}')
            opc=take()
            if opc not in (0x6f,0x7f): raise ValueError('unsupported vector move')
            md,rr,rm=modrm()
            transfer(address(md,rm,scale),rr+high,size,opc==0x6f,True)
        elif 0x72<=opcode<=0x77 and not (prefix or rex):
            return branch(opcode&15,1)
        elif opcode in (0xe9,0xeb) and not (prefix or rex):
            delta=take(4 if opcode==0xe9 else 1,True)
            return (replace(s,pc=pos+delta),),None
        elif opcode==0xa4 and prefix==0xf3 and not rex:
            dst,src,count=s.regs[7],s.regs[6],self.numeric(s.regs[1])
            if (dst.base,src.base)!=('p','q'): raise ValueError('wrong REP bases')
            load=Loaded(src.term,count)
            s=replace(s,loads=s.loads+(load,),stores=s.stores+((dst.term,count,load),),used_rep=True)
            write(7,self.arithmetic(dst,Value(count)))
            write(6,self.arithmetic(src,Value(count)))
            write(1,Value('0'))
        elif opcode==0xe8 and not(prefix or rex) and at in CALLS[len(self.code)]:
            if take(4,True) or s.stack != SAVED:
                raise ValueError('CPU detection call frame or fixture displacement changed')
            # memory_x86_elf checks the detector's frame. Its cache and private
            # stack are disjoint from the copy ranges.
            for reg in (0,1,2,6,7,8,9,10,11):
                write(reg, Value('detected') if reg == 0 else None)
            s=replace(s,c='unset',z='unset')
        elif 0x50<=opcode<=0x5f and not prefix and rex in (0,0x41):
            reg=(opcode&7)+b
            if opcode<0x58:
                if len(s.stack) >= 3 or reg not in (3,14,15):
                    raise ValueError('copy push outside three-word saved-register frame')
                s=replace(s,stack=s.stack+((reg,s.regs[reg]),))
            else:
                saved,val=s.stack[-1]
                if saved!=reg: raise ValueError('copy epilogue pops a different register')
                s=replace(s,stack=s.stack[:-1])
                write(reg,val)
        elif opcode==0xc3 and not(prefix or rex):
            return (),s
        elif 0xb8<=opcode<=0xbf and not prefix and bits==32:
            write(opcode-0xb8+b,Value(bv(take(4))))
        elif opcode==0x3c and not(prefix or rex):
            flags(self.numeric(s.regs[0],8),bv(take()))
        elif opcode in (0x08,0x88,0x89,0x8a,0x8b,0x8d,0x01,0x29,0x31,0x39,0x81,0x83,0x84,0x85,0xf7,0xff):
            md,rr,rm=modrm()
            if opcode in (0x88,0x89,0x8a,0x8b) and md!=3:
                width=1 if opcode in (0x88,0x8a) else bits//8
                if width==1 and not rex and rr>=4: raise ValueError('high-byte register unsupported')
                transfer(address(md,rm),rr,width,opcode in (0x8a,0x8b))
            elif opcode==0x8d and not prefix:
                ptr=address(md,rm)
                write(rr,ptr if bits==64 else Value(self.term(self.numeric(ptr,32))))
            elif md!=3 or prefix:
                raise ValueError(f"bad copy operands +{at:x}")
            elif opcode==0x89 and bits==64:
                write(rm,s.regs[rr])
            elif opcode==0xf7 and rr==2 and bits==64:
                write(rm,Value(self.term(minus('-1',s.regs[rm].raw()))))
            elif opcode==0x31 and rr==rm:
                write(rm,Value('0'))
                flags('0','0')
            elif opcode in (0x08,0x84) and isinstance(s.regs[rr],FlagByte) and isinstance(s.regs[rm],FlagByte):
                joined=self.term(f"({'or' if opcode==0x08 else 'and'} {s.regs[rr].cond} {s.regs[rm].cond})",True)
                if opcode==0x08:
                    write(rm,FlagByte(joined))
                s=replace(s,c='false',z=self.term(f'(not {joined})',True))
            elif opcode==0x85 and rr==rm:
                s=replace(s,c='false',z=self.term(eq(s.regs[rm].raw(),'0'),True))
            elif opcode in (0x39,0x81,0x83) and (opcode==0x39 or rr==7):
                lhs=self.numeric(s.regs[rm],bits)
                imm=Value(bv(take(4 if opcode==0x81 else 1,True))) if opcode!=0x39 else s.regs[rr]
                flags(lhs,self.numeric(imm,bits))
            elif opcode==0x83 and rr==4 and bits==32:
                mask=take(signed=True)
                if mask<0 or mask & (mask+1): raise ValueError('unknown x86 copy mask')
                val=self.term(f'(mod {self.numeric(s.regs[rm],32)} {mask+1})')
                write(rm,Value(val))
                flags(val,'0')
            elif bits==64 and (opcode in (0x01,0x29) or (opcode,rr) in ((0x83,0),(0x83,5),(0xff,1))):
                sub=opcode in (0x29,0xff) or opcode==0x83 and rr==5
                v=s.regs[rr] if opcode in (0x01,0x29) else Value(bv(1 if opcode==0xff else take(signed=True)))
                raw=self.arithmetic(s.regs[rm],v,sub)
                carry=s.c if opcode==0xff else self.term(lt(s.regs[rm].raw(),v.raw()),True) if sub else 'unset'
                s=replace(s,c=carry,z=self.term(eq(raw.raw(),'0'),True))  # ADD carry is not used here.
                write(rm,raw)
            else: raise ValueError(f"unknown scalar instruction +{at:x}")
        else: raise ValueError(f"unknown opcode {opcode:x} at +{at:x}")
        return (replace(s,pc=pos),),None

    def entry(self, start):
        r = [None]*16
        r[7],r[6],r[2]=Value('0','p'),Value('0','q'),Value('n')
        r[15],r[14],r[3]=Value('save15'),Value('save14'),Value('save3')
        if start:
            r[8],r[9]=Value('cur'),Value(minus('n','cur'))
            if self.sse2:
                r[0],r[1] = Value(minus('0','cur')),Value('64')
            elif start==self.loops[1]:
                r[0]=Value('64')
        return State(start,tuple(r),stack=self.saved if start else ())

    def paths(self, start):
        todo=[self.entry(start)]
        while todo:
            s=todo.pop()
            if s.trace and (s.pc==self.overlap or s.pc in self.loops):
                yield s,s.pc
                continue
            edges,end=self.step(s)
            todo.extend(edges)
            if end: yield end,None

    def invariant(self, at, s, cursor):
        r=s.regs
        want=[eq(r[7].raw(),'p'), eq(r[6].raw(),'q'), eq(r[2].raw(),'n'),eq(r[8].raw(),cursor),le(cursor,'n'),lt('128',minus('n',cursor))]
        if self.sse2:
            want.extend([eq(r[0].raw(),minus('0',cursor)),eq(r[1].raw(),'64')])
        else:
            want.append(eq(r[9].raw(),minus('n',cursor)))
            if at==self.loops[1]: want.append(eq(r[0].raw(),'64'))
        if s.stack!=self.saved: want.append('false')
        return all_of(want)

    @staticmethod
    def within(at, size):
        return all_of([le(size,'n'),le(at,minus('n',size))])

    def fault(self, start, s, dest):
        if dest==self.overlap: return all_of(s.path)
        have=[lt('probe','cur')] if start else []
        bad=[f'(not {self.within(load.at,load.size)})' for load in s.loads]
        for at,size,load in s.stores:
            bad.extend([f'(not {self.within(at,size)})',diff(at,load.at),diff(size,load.size)])
            have.append(lt(minus('probe',at),size))
        if dest is None:
            goal='n'
            bad.append(diff(s.regs[0].raw(),'p'))
            bad.append('true' if s.stack or any(s.regs[i]!=v for i,v in SAVED) else 'false')
        else:
            goal=s.regs[8].raw()
            bad.append(f'(not {self.invariant(dest,s,goal)})')
            if start: bad.append(diff(goal,plus('cur','128')))
        bad.append(all_of([lt('probe',goal),f'(not {any_of(have)})']))
        return all_of([*s.path,any_of(bad)])

    def query(self, only=None):
        queries=[]
        for start in (0,*self.loops):
            if only is not None and start != only:
                continue
            fault=any_of([self.fault(start,s,end) for s,end in self.paths(start)])
            queries.extend([f'(echo "{start:x}")','(push 1)'])
            if start: queries.append(f'(assert {self.invariant(start,self.entry(start),"cur")})')
            queries.extend([f'(assert {fault})','(check-sat)','(pop 1)'])
        return '\n'.join(['(set-logic QF_LIA)',*(f'(declare-const {v} Int)' for v in ('p','q','n','probe','cur','save15','save14','save3','level','detected')),
                          *(f'(assert (<= 0 {v} {M-1}))' for v in ('p','q','n','probe','cur')),f'(assert (<= (+ p n) {M-1}))',f'(assert (<= (+ q n) {M-1}))',
                          '(assert (or (<= (+ p n) q) (<= (+ q n) p)))','(assert (or (<= 0 level 2) (= level 255)))','(assert (<= 0 detected 2))',*self.defs,*queries])
