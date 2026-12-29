/* Private medium x87 Payne-Hanek outer reducer.
 * Algorithm derived from musl v1.2.6 __rem_pio2l.c, credited in bridge80.S.
 * Full precision and rounding come directly from the x87 caller CW.
 * All spills are binary80 except for the pinned exact double constants. */
.section .text.trig80,"ax",@progbits
.macro storeoff dst
    fstp tbyte ptr [rsp+\dst]
.endm
.macro load80 src
    fld tbyte ptr [rsp+\src]
.endm
.macro loadc src
    fld tbyte ptr [rip+\src]
.endm
.macro product80 m,o
    load80 \m
    loadc \o
    fmulp st(1),st(0)
.endm
.macro suboff l,r
    load80 \l
    load80 \r
    fsubp st(1),st(0)
.endm
.macro round_split main,tail
    load80 0
    fmul qword ptr [rip+\main]
    load80 16
    fxch st(1)
    fsubp st(1),st(0)
    storeoff 32
    product80 0,\tail
    storeoff 48
.endm
.macro finer_split main,tail
    load80 0
    fmul qword ptr [rip+\main]
    storeoff 80
    suboff 32,80
    storeoff 96
    suboff 32,96
    load80 80
    fsubp st(1),st(0)
    product80 0,\tail
    fxch st(1)
    fsubp st(1),st(0)
    storeoff 48
    load80 96
    storeoff 32
.endm
.type .Lvelc_owned_rem_medium80,@function
.Lvelc_owned_rem_medium80:
    // scratch: fn 0, x 16, r 32, w 48, y0 64, temp 80/96,
    // control words 112 and 114, integer quotient 116.
    sub rsp,136
    mov qword ptr [rsp+120],rdi
    fnstcw word ptr [rsp+112]
    movzx eax,word ptr [rsp+112]
    or eax,0xc00
    mov word ptr [rsp+114],ax
    load80 144
    fld st(0)
    storeoff 16
    loadc .Linvpio2
    fmulp st(1),st(0)
    fadd dword ptr [rip+.Ltoint]
    fsub dword ptr [rip+.Ltoint]
    fld st(0)
    fldcw word ptr [rsp+114]
    fistp dword ptr [rsp+116]
    fldcw word ptr [rsp+112]
    storeoff 0
    mov eax,dword ptr [rsp+116]
    and eax,0x7fffffff
    round_split .Lp1,.Lt1
    suboff 32,48
    storeoff 64
    load80 64
    loadc .Lnegpio4
    fcomip st(0),st(1)
    fstp st(0)
    ja .Ladjust_down
    loadc .Lpio4
    load80 64
    fcomip st(0),st(1)
    fstp st(0)
    ja .Ladjust_up
.Linspect:
    mov dword ptr [rsp+116],eax
    movzx edi,word ptr [rsp+152]
    movzx esi,word ptr [rsp+72]
    xor edx,edx
    call {refine}
    test al,al
    jz .Lfinish
    finer_split .Lp2,.Lt2
    suboff 32,48
    storeoff 64
    movzx edi,word ptr [rsp+152]
    movzx esi,word ptr [rsp+72]
    mov edx,1
    call {refine}
    test al,al
    jz .Lfinish
    finer_split .Lp3,.Lt3
    suboff 32,48
    storeoff 64
.Lfinish:
    mov rdi,qword ptr [rsp+120]
    mov eax,dword ptr [rsp+116]
    load80 64
    fstp tbyte ptr [rdi]
    suboff 32,64
    load80 48
    fsubp st(1),st(0)
    fstp tbyte ptr [rdi+16]
    add rsp,136
    ret
.Ladjust_down:
    dec eax
    load80 0
    fld1
    fsubp st(1),st(0)
    storeoff 0
    round_split .Lp1,.Lt1
    suboff 32,48
    storeoff 64
    jmp .Linspect
.Ladjust_up:
    inc eax
    load80 0
    fld1
    faddp st(1),st(0)
    storeoff 0
    round_split .Lp1,.Lt1
    suboff 32,48
    storeoff 64
    jmp .Linspect
.size .Lvelc_owned_rem_medium80,.-.Lvelc_owned_rem_medium80
.section .rodata.trig80,"a",@progbits
.align 16
.Linvpio2:
    .quad 0xa2f9836e4e44152a
    .short 0x3ffe
.Lt1:
    .quad 0x973dcb3b399d747f
    .short 0xbfd7
.Lt2:
    .quad 0xc51701b839a25205
    .short 0x3fae
.Lt3:
    .quad 0xbb5bf6c7ddd660ce
    .short 0xbf85
.Lpio4:
    .quad 0xc90fdaa22168c235
    .short 0x3ffe
.Lnegpio4:
    .quad 0xc90fdaa22168c235
    .short 0xbffe
.align 8
.Lp1:
    .quad 0x3ff921fb54444000
.Lp2:
    .quad 0xbd72e7b967674000
.Lp3:
    .quad 0x3ae8a2e037074000
.Ltoint:
    .long 0x5f400000
