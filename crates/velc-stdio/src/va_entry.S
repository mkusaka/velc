.text
.hidden __velc_stdin_data, __velc_stdout_data, __velc_stderr_data
.macro entry name, vname, offset, argreg
.section .text.\name,"ax",@progbits
.p2align 4
.globl \name
.type \name,@function
\name:
.cfi_startproc
    sub rsp, 216
.cfi_adjust_cfa_offset 216
    mov [rsp], rdi
    mov [rsp + 8], rsi
    mov [rsp + 16], rdx
    mov [rsp + 24], rcx
    mov [rsp + 32], r8
    mov [rsp + 40], r9
    movaps [rsp + 48], xmm0
    movaps [rsp + 64], xmm1
    movaps [rsp + 80], xmm2
    movaps [rsp + 96], xmm3
    movaps [rsp + 112], xmm4
    movaps [rsp + 128], xmm5
    movaps [rsp + 144], xmm6
    movaps [rsp + 160], xmm7
    mov dword ptr [rsp + 176], \offset
    mov dword ptr [rsp + 180], 48
    lea rax, [rsp + 224]
    mov [rsp + 184], rax
    mov [rsp + 192], rsp
    lea \argreg, [rsp + 176]
    call \vname
    add rsp, 216
.cfi_adjust_cfa_offset -216
    ret
.cfi_endproc
.size \name, .-\name
.endm

.hidden __velc_vmon, __velc_vmon_l
entry strfmon, __velc_vmon, 24, rcx
entry strfmon_l, __velc_vmon_l, 32, r8
entry snprintf, vsnprintf, 24, rcx
entry fprintf, vfprintf, 16, rdx
entry printf, vprintf, 8, rsi
entry warn, vwarn, 8, rsi
entry warnx, vwarnx, 8, rsi
entry err, verr, 16, rdx
entry errx, verrx, 16, rdx
entry sprintf, vsprintf, 16, rdx
entry asprintf, vasprintf, 16, rdx
entry dprintf, vdprintf, 16, rdx
entry syslog, __velc_vsyslog, 16, rdx
entry swprintf, vswprintf, 24, rcx
entry fwprintf, vfwprintf, 16, rdx
entry wprintf, vwprintf, 8, rsi
entry fwscanf, vfwscanf, 16, rdx
entry swscanf, vswscanf, 16, rdx
entry wscanf, vwscanf, 8, rsi
.weak __isoc99_fwscanf, __isoc99_swscanf, __isoc99_wscanf
.set __isoc99_fwscanf, fwscanf
.set __isoc99_swscanf, swscanf
.set __isoc99_wscanf, wscanf
.weak __isoc99_vfwscanf, __isoc99_vswscanf, __isoc99_vwscanf
.set __isoc99_vfwscanf, vfwscanf
.set __isoc99_vswscanf, vswscanf
.set __isoc99_vwscanf, vwscanf
.section .note.GNU-stack,"",@progbits
