/* True binary80 tangent kernel. Algorithm and coefficients from
 * musl v1.2.6 src/math/__tanl.c (FreeBSD MSUN).
 * Copyright 2004 Sun Microsystems, Inc.
 * Copyright (c) 2008 Steven G. Kargl, David Schultz, Bruce D. Evans.
 * See LICENSE-SUN-TAN80. No x87 FPTAN or narrower bridge. */
.section .text.trig80,"ax",@progbits
.type .Lvelc_tan_kernel80,@function
.Lvelc_tan_kernel80:
    sub rsp,168
    mov dword ptr [rsp+144],edi
    mov dword ptr [rsp+148],0
    mov dword ptr [rsp+152],0
    fld tbyte ptr [rsp+176]
    fstp tbyte ptr [rsp+0]
    fld tbyte ptr [rsp+192]
    fstp tbyte ptr [rsp+16]
    fld tbyte ptr [rsp+0]
    fabs
    fld qword ptr [rip+.Ltan_bigarg]
    fxch st(1)
    fcomip st(0),st(1)
    fstp st(0)
    jb .Ltan_poly
    mov dword ptr [rsp+148],1
    fld tbyte ptr [rsp+0]
    fldz
    fcomip st(0),st(1)
    ja .Ltan_negative
    fstp st(0)
    jmp .Ltan_complement
.Ltan_negative:
    fchs
    fstp tbyte ptr [rsp+0]
    fld tbyte ptr [rsp+16]
    fchs
    fstp tbyte ptr [rsp+16]
    mov dword ptr [rsp+152],1
.Ltan_complement:
    fld tbyte ptr [rip+.Ltan_pi4]
    fld tbyte ptr [rsp+0]
    fsubp st(1),st(0)
    fld tbyte ptr [rip+.Ltan_pi4lo]
    fld tbyte ptr [rsp+16]
    fsubp st(1),st(0)
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+0]
    fldz
    fstp tbyte ptr [rsp+16]
.Ltan_poly:
    fld tbyte ptr [rsp+0]
    fld tbyte ptr [rsp+0]
    fmulp st(1),st(0)
    fstp tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+32]
    fmulp st(1),st(0)
    fstp tbyte ptr [rsp+48]
    fld qword ptr [rip+.Ltan_t33]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t29]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t25]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t21]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t17]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t13]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t9]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fld tbyte ptr [rip+.Ltan_t5]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+64]
    fld qword ptr [rip+.Ltan_t31]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t27]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t23]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t19]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t15]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fadd qword ptr [rip+.Ltan_t11]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fld tbyte ptr [rip+.Ltan_t7]
    faddp st(1),st(0)
    fld tbyte ptr [rsp+32]
    fmulp st(1),st(0)
    fstp tbyte ptr [rsp+80]
    fld tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+0]
    fmulp st(1),st(0)
    fstp tbyte ptr [rsp+96]
    fld tbyte ptr [rsp+16]
    fld tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+96]
    fld tbyte ptr [rsp+64]
    fld tbyte ptr [rsp+80]
    faddp st(1),st(0)
    fmulp st(1),st(0)
    fld tbyte ptr [rsp+16]
    faddp st(1),st(0)
    fmulp st(1),st(0)
    faddp st(1),st(0)
    fld tbyte ptr [rip+.Ltan_t3]
    fld tbyte ptr [rsp+96]
    fmulp st(1),st(0)
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+64]
    fld tbyte ptr [rsp+0]
    fld tbyte ptr [rsp+64]
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+48]
    cmp dword ptr [rsp+148],0
    je .Ltan_notbig
    mov eax,dword ptr [rsp+144]
    add eax,eax
    mov ecx,1
    sub ecx,eax
    mov dword ptr [rsp+156],ecx
    fild dword ptr [rsp+156]
    fstp tbyte ptr [rsp+96]
    fld tbyte ptr [rsp+96]
    fld tbyte ptr [rip+.Ltan_two]
    fld tbyte ptr [rsp+0]
    fld tbyte ptr [rsp+64]
    fld tbyte ptr [rsp+48]
    fld tbyte ptr [rsp+48]
    fmulp st(1),st(0)
    fld tbyte ptr [rsp+48]
    fld tbyte ptr [rsp+96]
    faddp st(1),st(0)
    fdivp st(1),st(0)
    fsubp st(1),st(0)
    faddp st(1),st(0)
    fmulp st(1),st(0)
    fsubp st(1),st(0)
    cmp dword ptr [rsp+152],0
    je .Ltan_finish
    fchs
    jmp .Ltan_finish
.Ltan_notbig:
    cmp dword ptr [rsp+144],0
    je .Ltan_direct
    fld tbyte ptr [rsp+48]
    fld tbyte ptr [rip+.Ltan_wide]
    faddp st(1),st(0)
    fld tbyte ptr [rip+.Ltan_wide]
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+64]
    fld tbyte ptr [rsp+32]
    fld tbyte ptr [rsp+0]
    fsubp st(1),st(0)
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp+80]
    fld tbyte ptr [rip+.Ltan_negativeone]
    fld tbyte ptr [rsp+48]
    fdivp st(1),st(0)
    fstp tbyte ptr [rsp+112]
    fld tbyte ptr [rsp+112]
    fld tbyte ptr [rip+.Ltan_wide]
    faddp st(1),st(0)
    fld tbyte ptr [rip+.Ltan_wide]
    fsubp st(1),st(0)
    fstp tbyte ptr [rsp+128]
    fld tbyte ptr [rip+.Ltan_one]
    fld tbyte ptr [rsp+128]
    fld tbyte ptr [rsp+32]
    fmulp st(1),st(0)
    faddp st(1),st(0)
    fstp tbyte ptr [rsp+96]
    fld tbyte ptr [rsp+128]
    fld tbyte ptr [rsp+112]
    fld tbyte ptr [rsp+96]
    fld tbyte ptr [rsp+128]
    fld tbyte ptr [rsp+80]
    fmulp st(1),st(0)
    faddp st(1),st(0)
    fmulp st(1),st(0)
    faddp st(1),st(0)
    jmp .Ltan_finish
.Ltan_direct:
    fld tbyte ptr [rsp+48]
 .Ltan_finish:
    add rsp,168
    ret
.size .Lvelc_tan_kernel80,.-.Lvelc_tan_kernel80
.section .rodata.trig80,"a",@progbits
.align 16
.Ltan_t3:
    .quad 0xaaaaaaaaaaaaaaa5
    .short 0x3ffd
.Ltan_t5:
    .quad 0x88888888888893c3
    .short 0x3ffc
.Ltan_t7:
    .quad 0xdd0dd0dd0dc13ba2
    .short 0x3ffa
.Ltan_pi4:
    .quad 0xc90fdaa22168c235
    .short 0x3ffe
.Ltan_pi4lo:
    .quad 0xece675d1fc8f8cbb
    .short 0xbfbc
.Ltan_two:
    .quad 0x8000000000000000
    .short 0x4000
.Ltan_one:
    .quad 0x8000000000000000
    .short 0x3fff
.Ltan_negativeone:
    .quad 0x8000000000000000
    .short 0xbfff
.Ltan_wide:
    .quad 0x8000000000000000
    .short 0x401f
.align 8
.Ltan_bigarg:
    .quad 0x3fe594317acc4ef9
.Ltan_t9:
    .quad 0x3f9664f4882cc1c2
.Ltan_t11:
    .quad 0x3f8226e355c17612
.Ltan_t13:
    .quad 0x3f6d6d3d185d7ff8
.Ltan_t15:
    .quad 0x3f57da354aa3f96b
.Ltan_t17:
    .quad 0x3f43559358685b83
.Ltan_t19:
    .quad 0x3f2f56242026b5be
.Ltan_t21:
    .quad 0x3f1977efc26806f4
.Ltan_t23:
    .quad 0x3f04275a09b3ceac
.Ltan_t25:
    .quad 0x3ef2f5e563e5487e
.Ltan_t27:
    .quad 0x3ec44c0d80cc6896
.Ltan_t29:
    .quad 0x3ee06b59141a6cb3
.Ltan_t31:
    .quad 0xbecb5abef3ba4b59
.Ltan_t33:
    .quad 0x3ec3835436c0c87f
