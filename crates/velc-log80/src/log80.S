.text
/* x86-64 System V long double is passed in a stack slot and returned in ST(0).
 * Constants and FYL2X/FYL2XP1 are native x87 operations, not libm calls.
 * The FYL2XP1 cutoff is selected by the separately verified Rust predicate.
 */
.section .text.logl,"ax",@progbits
.p2align 4
.globl logl
.type logl,@function
logl:
    fldln2
    fld tbyte ptr [rsp+8]
    fyl2x
    ret
.size logl,.-logl

.section .text.log2l,"ax",@progbits
.p2align 4
.globl log2l
.type log2l,@function
log2l:
    fld1
    fld tbyte ptr [rsp+8]
    fyl2x
    ret
.size log2l,.-log2l

.section .text.log10l,"ax",@progbits
.p2align 4
.globl log10l
.type log10l,@function
log10l:
    fldlg2
    fld tbyte ptr [rsp+8]
    fyl2x
    ret
.size log10l,.-log10l

.section .text.log1pl,"ax",@progbits
.p2align 4
.globl log1pl
.type log1pl,@function
log1pl:
    .cfi_startproc
    mov edi,dword ptr [rsp+14]
    sub rsp,8
    .cfi_def_cfa_offset 16
    call {small}
    add rsp,8
    .cfi_def_cfa_offset 8
    fldln2
    fld tbyte ptr [rsp+8]
    test al,al
    jz .Lnormal
    fyl2xp1
    ret
.Lnormal:
    fld1
    faddp st(1),st(0)
    fyl2x
    ret
    .cfi_endproc
.size log1pl,.-log1pl
.section .note.GNU-stack,"",@progbits
