.text
// Incoming x at +8; the saved RBX and 64-byte frame align all nested
// calls and leave an outgoing 16-byte binary80 slot at the frame base.
.macro begin name, route
.section .text.\name,"ax",@progbits
.p2align 4
.globl \name
.type \name,@function
\name:
    push rbx
    sub rsp,64
    movzx ebx,word ptr [rsp+88]
    mov edi,ebx
    mov esi,dword ptr [rsp+84]
    call \route
    mov rdx,qword ptr [rsp+80]
    mov qword ptr [rsp+16],rdx
    mov edx,ebx
    and edx,0x7fff
    mov word ptr [rsp+24],dx
.endm
.macro done name
    add rsp,64
    pop rbx
    ret
.size \name,.-\name
.endm

begin sinhl,{sinh_route}
    mov ecx,0x3f000000
    test ebx,0x8000
    jz .Lshalf
    mov ecx,0xbf000000
.Lshalf:
    mov dword ptr [rsp+48],ecx
    fld dword ptr [rsp+48]
    fstp tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+16]
    mov dword ptr [rsp+52],eax
    cmp eax,3
    je .Lshuge
    fstp tbyte ptr [rsp]
    call expm1l
    cmp dword ptr [rsp+52],2
    je .Lsmid
    fld tbyte ptr [rsp+80]
    cmp dword ptr [rsp+52],0
    je .Lstiny
    fstp st(0)
    fld st(0)
    fadd st(0),st(1)
    fld st(1)
    fmul st(0),st(2)
    fld1
    faddp st(3),st(0)
    fdivrp st(2),st(0)
    fsubrp st(1),st(0)
    fld tbyte ptr [rsp+32]
    fmulp st(1),st(0)
    jmp .Lsout
.Lstiny:
    fstp st(1)
    jmp .Lsout
.Lsmid:
    fld1
    fadd st(0),st(1)
    fdivr st(0),st(1)
    faddp st(1),st(0)
    fld tbyte ptr [rsp+32]
    fmulp st(1),st(0)
    jmp .Lsout
.Lshuge:
    fmul dword ptr [rip+.Lhalf]
    fstp tbyte ptr [rsp]
    call expl
    fld tbyte ptr [rsp+32]
    fmul st(0),st(1)
    fmulp st(1),st(0)
.Lsout:
done sinhl

begin coshl,{cosh_route}
    fld tbyte ptr [rsp+16]
    test eax,eax
    je .Lctiny
    cmp eax,1
    je .Lcnear
    cmp eax,2
    je .Lcmid
    fld dword ptr [rip+.Lhalf]
    fmulp st(1),st(0)
    fstp tbyte ptr [rsp]
    call expl
    fld st(0)
    fld tbyte ptr [rip+.Lhalf80]
    fmulp st(2),st(0)
    fmulp st(1),st(0)
    jmp .Lcout
.Lctiny:
    fadd dword ptr [rip+.Lhyper_pow120]
    fstp tbyte ptr [rsp+32]
    fld1
    jmp .Lcout
.Lcnear:
    fstp tbyte ptr [rsp]
    call expm1l
    fld st(0)
    fmul st(0),st(1)
    fld1
    fadd st(2),st(0)
    fxch st(2)
    fadd st(0),st(0)
    fdivp st(1),st(0)
    faddp st(1),st(0)
    jmp .Lcout
.Lcmid:
    fstp tbyte ptr [rsp]
    call expl
    fld st(0)
    fld1
    fdivrp st(2),st(0)
    faddp st(1),st(0)
    fmul dword ptr [rip+.Lhalf]
.Lcout:
done coshl

begin tanhl,{tanh_route}
    fld tbyte ptr [rsp+16]
    cmp eax,3
    je .Ltlarge
    cmp eax,2
    je .Ltupper
    cmp eax,1
    je .Ltmid
    fmul dword ptr [rip+.Lnegtwo]
    fstp tbyte ptr [rsp]
    call expm1l
    fld st(0)
    fchs
    fxch st(1)
    fadd dword ptr [rip+.Ltwo]
    fdivp st(1),st(0)
    jmp .Ltret
.Ltmid:
    fadd st(0),st(0)
    fstp tbyte ptr [rsp]
    call expm1l
    fld st(0)
    fadd dword ptr [rip+.Ltwo]
    fdivp st(1),st(0)
    jmp .Ltret
.Ltupper:
    fadd st(0),st(0)
    fstp tbyte ptr [rsp]
    call expm1l
    fld dword ptr [rip+.Ltwo]
    fadd st(1),st(0)
    fdivrp st(1),st(0)
    fld1
    fsubrp st(1),st(0)
    jmp .Ltret
.Ltlarge:
    fadd dword ptr [rip+.Lneg120]
    fldz
    fdivrp st(1),st(0)
    fld1
    faddp st(1),st(0)
.Ltret:
    test ebx,0x8000
    jz 1f
    fchs
1:
done tanhl

.purgem begin
.purgem done
.section .rodata.hyper80,"a",@progbits
.p2align 4
.Lhalf80:
    .quad 0x8000000000000000
    .short 0x3ffe
.Lhalf: .long 0x3f000000
.Ltwo: .long 0x40000000
.Lnegtwo: .long 0xc0000000
.Lhyper_pow120: .long 0x7b800000
.Lneg120: .long 0x03800000
.section .note.GNU-stack,"",@progbits
