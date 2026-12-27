.text
// System V x86-64: two 16-byte stack slots, with exactly 10 significant bytes
// each. Complex long double has exactly this same argument layout. Return ST0.
.section .text.cabsl,"ax",@progbits
.globl cabsl
.type cabsl,@function
cabsl:
    jmp hypotl
.size cabsl,.-cabsl

.section .text.hypotl,"ax",@progbits
.globl hypotl
.type hypotl,@function
hypotl:
.cfi_startproc
    sub rsp,72
.cfi_adjust_cfa_offset 72
    mov rax,[rsp+80]
    movzx edi,word ptr [rsp+88]
    mov [rsp+32],rax
    and edi,0x7fff
    mov [rsp+40],di
    mov rax,[rsp+96]
    movzx esi,word ptr [rsp+104]
    mov [rsp+48],rax
    and esi,0x7fff
    mov [rsp+56],si
    call {rank}
    fld tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+48]
    test al,1
    jnz .Lordered
    fxch st(1)
.Lordered:
    shr al,1
    jz .Lspecial
    fldz
    fxch st(2)
    fucomi st(0),st(2)
    fstp st(2)
    jp .Lnonzero
    je .Ldrop_y
.Lnonzero:
    cmp al,1
    je .Lsum
    cmp al,2
    je .Ldown
    cmp al,3
    je .Lup
    fld1
    jmp .Lsave_scale
.Ldown:
    fld tbyte ptr [rip+.Lscale_down]
    fmul st(1),st(0)
    fmulp st(2),st(0)
    fld tbyte ptr [rip+.Lscale_up]
    jmp .Lsave_scale
.Lup:
    fld tbyte ptr [rip+.Lscale_up]
    fmul st(1),st(0)
    fmulp st(2),st(0)
    fld tbyte ptr [rip+.Lscale_down]
.Lsave_scale:
    fstp tbyte ptr [rsp]
// Compensated sum of squares adapted from pinned musl hypotl. Explicit x87
// scheduling retains its rounding and accumulating-status order. Each square
// uses Dekker's split xh=x-x*SPLIT+x*SPLIT, xl=x-xh and adds the low terms
// before the high terms. No contraction or binary64 narrowing.
    fld qword ptr [rip+.Lsplit]
    sub rsp,16
.cfi_adjust_cfa_offset 16
    fld st(1)
    fmul st(0),st(1)
    fld st(2)
    fsub st(0),st(1)
    faddp st(1),st(0)
    fld st(2)
    fsub st(0),st(1)
    fxch st(3)
    fmul st(0),st(0)
    fxch st(2)
    fmul st(0),st(4)
    fld st(4)
    fsub st(0),st(1)
    faddp st(1),st(0)
    fld st(4)
    fsub st(0),st(1)
    fxch st(5)
    fmul st(0),st(0)
    fld st(1)
    fmul st(0),st(2)
    fsub st(0),st(1)
    fxch st(2)
    fadd st(0),st(0)
    fmul st(0),st(6)
    faddp st(2),st(0)
    fxch st(5)
    fmul st(0),st(0)
    faddp st(1),st(0)
    fld st(1)
    fmul st(0),st(2)
    fsub st(0),st(3)
    fxch st(2)
    fadd st(0),st(0)
    fmul st(0),st(4)
    faddp st(2),st(0)
    fxch st(3)
    fmul st(0),st(0)
    faddp st(1),st(0)
    faddp st(2),st(0)
    fxch st(1)
    faddp st(2),st(0)
    faddp st(1),st(0)
    fstp tbyte ptr [rsp]
    call sqrtl
    fld tbyte ptr [rsp+16]
    add rsp,16
.cfi_adjust_cfa_offset -16
    fmulp st(1),st(0)
    jmp .Ldone

.Lspecial:
    // Classify the stored (x87 transported), rather than unexamined raw,
    // smaller operand. Canonical infinity overrides NaNs.
    fstp tbyte ptr [rsp+16]
    sub rsp,16
.cfi_adjust_cfa_offset 16
    fld st(0)
    fstp tbyte ptr [rsp]
    fstp tbyte ptr [rsp+16]
    call __fpclassifyl
    add rsp,16
.cfi_adjust_cfa_offset -16
    fld tbyte ptr [rsp]
    cmp eax,1
    fld tbyte ptr [rsp+16]
    fcmove st(0),st(1)
.Ldrop_y:
    fstp st(1)
    jmp .Ldone
.Lsum:
    faddp st(1),st(0)
.Ldone:
    add rsp,72
.cfi_adjust_cfa_offset -72
    ret
.cfi_endproc
.size hypotl,.-hypotl

.section .rodata,"a",@progbits
.p2align 4
.Lscale_up:
    .quad 0x8000000000000000
    .word 0x670f
.p2align 4
.Lscale_down:
    .quad 0x8000000000000000
    .word 0x18ef
.p2align 3
.Lsplit:
    .quad 0x41f0000000100000
.section .note.GNU-stack,"",@progbits
