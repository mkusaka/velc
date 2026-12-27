.section .text.sscanf,"ax",@progbits
.p2align 4
.globl sscanf
.type sscanf,@function
sscanf:
.cfi_startproc
    sub rsp, 88
.cfi_adjust_cfa_offset 88
    mov [rsp + 16], rdx
    mov [rsp + 24], rcx
    mov [rsp + 32], r8
    mov [rsp + 40], r9
    mov dword ptr [rsp + 48], 16
    mov dword ptr [rsp + 52], 304
    lea rax, [rsp + 96]
    mov [rsp + 56], rax
    mov [rsp + 64], rsp
    lea rdx, [rsp + 48]
    call vsscanf
    add rsp, 88
.cfi_adjust_cfa_offset -88
    ret
.cfi_endproc
.size sscanf, .-sscanf
.weak __isoc99_sscanf
.set __isoc99_sscanf, sscanf
.section .note.GNU-stack,"",@progbits

.section .text.fscanf,"ax",@progbits
.p2align 4
.globl fscanf
.type fscanf,@function
fscanf:
.cfi_startproc
    sub rsp, 88
.cfi_adjust_cfa_offset 88
    mov [rsp + 16], rdx
    mov [rsp + 24], rcx
    mov [rsp + 32], r8
    mov [rsp + 40], r9
    mov dword ptr [rsp + 48], 16
    mov dword ptr [rsp + 52], 304
    lea rax, [rsp + 96]
    mov [rsp + 56], rax
    mov [rsp + 64], rsp
    lea rdx, [rsp + 48]
    call vfscanf
    add rsp, 88
.cfi_adjust_cfa_offset -88
    ret
.cfi_endproc
.size fscanf, .-fscanf

.section .text.scanf,"ax",@progbits
.p2align 4
.globl scanf
.type scanf,@function
scanf:
.cfi_startproc
    sub rsp, 88
.cfi_adjust_cfa_offset 88
    mov [rsp + 8], rsi
    mov [rsp + 16], rdx
    mov [rsp + 24], rcx
    mov [rsp + 32], r8
    mov [rsp + 40], r9
    mov dword ptr [rsp + 48], 8
    mov dword ptr [rsp + 52], 304
    lea rax, [rsp + 96]
    mov [rsp + 56], rax
    mov [rsp + 64], rsp
    lea rsi, [rsp + 48]
    call vscanf
    add rsp, 88
.cfi_adjust_cfa_offset -88
    ret
.cfi_endproc
.size scanf, .-scanf
.weak __isoc99_fscanf
.set __isoc99_fscanf, fscanf
.weak __isoc99_vfscanf
.set __isoc99_vfscanf, vfscanf
.weak __isoc99_scanf
.set __isoc99_scanf, scanf
.weak __isoc99_vscanf
.set __isoc99_vscanf, vscanf
.section .note.GNU-stack,"",@progbits
