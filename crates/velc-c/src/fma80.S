/* Native binary80 Dekker algorithm; see LICENSE-FMA80 and source hash. */
	.text
	.section	.text.fmal,"ax",@progbits
	.globl	fmal
	.type	fmal, @function
fmal:
	push	r12
	push	rbp
	push	rbx
	sub	rsp, 80
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	__fpclassifyl@PLT
	pop	rbx
	pop	rbp
	cmp	eax, 1
	jle	.Lfma80_3
	push	QWORD PTR 136[rsp]
	push	QWORD PTR 136[rsp]
	call	__fpclassifyl@PLT
	pop	r10
	pop	r11
	cmp	eax, 1
	jle	.Lfma80_3
	push	QWORD PTR 152[rsp]
	push	QWORD PTR 152[rsp]
	call	__fpclassifyl@PLT
	pop	r8
	pop	r9
	cmp	eax, 1
	jle	.Lfma80_8
	fldz
	mov	edx, 0
	fld	TBYTE PTR 112[rsp]
	fucomip	st, st(1)
	setnp	al
	cmovne	eax, edx
	test	al, al
	jne	.Lfma80_49
	fld	TBYTE PTR 128[rsp]
	fucomi	st, st(1)
	setnp	dl
	cmove	eax, edx
	test	al, al
	jne	.Lfma80_50
	fld	TBYTE PTR 144[rsp]
	fucomip	st, st(2)
	fstp	st(1)
	jp	.Lfma80_51
	jne	.Lfma80_52
	fld	TBYTE PTR 112[rsp]
	fmulp	st(1), st
	jmp	.Lfma80_1
.Lfma80_49:
	fstp	st(0)
	jmp	.Lfma80_3
.Lfma80_50:
	fstp	st(0)
	fstp	st(0)
.Lfma80_3:
	fld	TBYTE PTR 112[rsp]
	fld	TBYTE PTR 128[rsp]
	fmulp	st(1), st
	fld	TBYTE PTR 144[rsp]
	faddp	st(1), st
.Lfma80_1:
	add	rsp, 80
	pop	rbx
	pop	rbp
	pop	r12
	ret
.Lfma80_51:
	fstp	st(0)
	jmp	.Lfma80_9
.Lfma80_52:
	fstp	st(0)
.Lfma80_9:
	lea	rdi, 52[rsp]
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	frexpl@PLT
	lea	rdi, 72[rsp]
	fstp	TBYTE PTR 16[rsp]
	push	QWORD PTR 152[rsp]
	push	QWORD PTR 152[rsp]
	call	frexpl@PLT
	fstp	TBYTE PTR 48[rsp]
	add	rsp, 32
	lea	rdi, 60[rsp]
	push	QWORD PTR 152[rsp]
	push	QWORD PTR 152[rsp]
	call	frexpl@PLT
	fstp	TBYTE PTR 48[rsp]
	call	fegetround@PLT
	mov	edx, DWORD PTR 76[rsp]
	mov	esi, DWORD PTR 72[rsp]
	mov	edi, DWORD PTR 68[rsp]
	mov	ebx, eax
	call	{spread}
	pop	rsi
	pop	rdi
	cmp	eax, -64
	jl	.Lfma80_44
	cmp	eax, 128
	jg	.Lfma80_17
	push	QWORD PTR 40[rsp]
	neg	eax
	push	QWORD PTR 40[rsp]
	mov	edi, eax
	call	scalbnl@PLT
	pop	rbp
	pop	r12
.Lfma80_18:
	xor	edi, edi
	fstp	TBYTE PTR 32[rsp]
	call	fesetround@PLT
	fld	QWORD PTR .Lfma80_C4[rip]
	fld	TBYTE PTR [rsp]
	mov	ebp, DWORD PTR 56[rsp]
	add	ebp, DWORD PTR 52[rsp]
	fld	st(0)
	fmul	st, st(2)
	fld	st(1)
	fsub	st, st(1)
	faddp	st(1), st
	fsub	st(1), st
	fld	TBYTE PTR 16[rsp]
	fmul	st(3), st
	fld	st(0)
	fsub	st, st(4)
	faddp	st(4), st
	fsub	st, st(3)
	fld	st(1)
	fmul	st, st(4)
	fxch	st(2)
	fmul	st, st(1)
	fxch	st(4)
	fmul	st, st(3)
	faddp	st(4), st
	fld	st(1)
	fadd	st, st(4)
	fsub	st(2), st
	fxch	st(2)
	faddp	st(4), st
	fmulp	st(2), st
	fxch	st(1)
	faddp	st(2), st
	fld	TBYTE PTR 32[rsp]
	fld	st(0)
	fadd	st, st(2)
	fld	st(0)
	fsub	st, st(3)
	fld	st(1)
	fsub	st, st(1)
	fsubr	st, st(4)
	fxch	st(1)
	fsubr	st, st(3)
	faddp	st(1), st
	fldz
	fxch	st(2)
	fucomi	st, st(2)
	fstp	st(2)
	jp	.Lfma80_53
	je	.Lfma80_45
	fstp	st(2)
	fstp	st(2)
	jmp	.Lfma80_19
.Lfma80_53:
	fstp	st(2)
	fstp	st(2)
.Lfma80_19:
	test	ebx, ebx
	jne	.Lfma80_46
	fld	st(0)
	fadd	st, st(3)
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fld	st(0)
	fsub	st, st(2)
	fsub	st(1), st
	fxch	st(2)
	fsubrp	st(1), st
	fxch	st(3)
	fsubrp	st(1), st
	faddp	st(2), st
	fldz
	fxch	st(2)
	fucomi	st, st(2)
	fstp	st(2)
	jp	.Lfma80_32
	jne	.Lfma80_32
	fstp	st(1)
	jmp	.Lfma80_25
.Lfma80_55:
	fstp	st(1)
.Lfma80_25:
	sub	rsp, 16
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 32[rsp]
	call	ilogbl@PLT
	fld	TBYTE PTR 16[rsp]
	add	eax, ebp
	fld	TBYTE PTR 32[rsp]
	fadd	st(1), st
	fxch	st(1)
	fld	st(0)
	fstp	TBYTE PTR 32[rsp]
	pop	rdi
	pop	r8
	cmp	eax, -16382
	jl	.Lfma80_27
	fstp	st(1)
	sub	rsp, 16
	mov	edi, ebp
	fstp	TBYTE PTR [rsp]
	call	scalbnl@PLT
	pop	rcx
	pop	rsi
	jmp	.Lfma80_1
.Lfma80_44:
	mov	edi, 32
	call	feraiseexcept@PLT
	push	QWORD PTR 152[rsp]
	push	QWORD PTR 152[rsp]
	call	__fpclassifyl@PLT
	pop	rdx
	pop	rcx
	cmp	eax, 4
	jne	.Lfma80_47
.Lfma80_12:
	cmp	ebx, 2048
	je	.Lfma80_13
	cmp	ebx, 3072
	je	.Lfma80_14
	cmp	ebx, 1024
	je	.Lfma80_15
	jmp	.Lfma80_8
.Lfma80_54:
	fstp	st(0)
.Lfma80_8:
	fld	TBYTE PTR 144[rsp]
	jmp	.Lfma80_1
.Lfma80_47:
	mov	edi, 16
	call	feraiseexcept@PLT
	jmp	.Lfma80_12
.Lfma80_14:
	fld	TBYTE PTR 144[rsp]
	fldz
	fcomi	st, st(1)
	fstp	st(1)
	fld	TBYTE PTR 112[rsp]
	seta	dl
	fcomip	st, st(1)
	fld	TBYTE PTR 128[rsp]
	fxch	st(1)
	seta	al
	fcomi	st, st(1)
	fstp	st(1)
	seta	cl
	xor	eax, ecx
	cmp	dl, al
	jne	.Lfma80_54
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	push	QWORD PTR 168[rsp]
	push	QWORD PTR 168[rsp]
	call	nextafterl@PLT
	add	rsp, 32
	jmp	.Lfma80_1
.Lfma80_15:
	fldz
	fld	TBYTE PTR 112[rsp]
	fcomip	st, st(1)
	fld	TBYTE PTR 128[rsp]
	fxch	st(1)
	seta	dl
	fcomip	st, st(1)
	fstp	st(0)
	seta	al
	cmp	dl, al
	jne	.Lfma80_8
	fld	DWORD PTR .Lfma80_C1[rip]
	jmp	.Lfma80_42
.Lfma80_13:
	fldz
	fld	TBYTE PTR 112[rsp]
	fcomip	st, st(1)
	fld	TBYTE PTR 128[rsp]
	fxch	st(1)
	seta	dl
	fcomip	st, st(1)
	fstp	st(0)
	seta	al
	cmp	dl, al
	je	.Lfma80_8
	fld	DWORD PTR .Lfma80_C2[rip]
.Lfma80_42:
	fstp	TBYTE PTR [rsp]
	push	QWORD PTR 8[rsp]
	push	QWORD PTR 8[rsp]
	push	QWORD PTR 168[rsp]
	push	QWORD PTR 168[rsp]
	call	nextafterl@PLT
	add	rsp, 32
	jmp	.Lfma80_1
.Lfma80_17:
	movabs	r11, -9223372036854775808
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	push	1
	push	r11
	call	copysignl@PLT
	add	rsp, 32
	jmp	.Lfma80_18
.Lfma80_45:
	fstp	st(0)
	fstp	st(0)
	fxch	st(2)
	fstp	TBYTE PTR 32[rsp]
	mov	edi, ebx
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	fesetround@PLT
	fld	TBYTE PTR [rsp]
	sub	rsp, 16
	mov	edi, ebp
	fstp	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 32[rsp]
	faddp	st(1), st
	fstp	TBYTE PTR 16[rsp]
	fld	TBYTE PTR 48[rsp]
	fstp	TBYTE PTR [rsp]
	call	scalbnl@PLT
	fld	TBYTE PTR 16[rsp]
	pop	r9
	pop	r10
	faddp	st(1), st
	jmp	.Lfma80_1
.Lfma80_46:
	fxch	st(2)
	fstp	TBYTE PTR 32[rsp]
	fxch	st(1)
	mov	edi, 32
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	fetestexcept@PLT
	mov	edi, 32
	mov	r12d, eax
	call	feclearexcept@PLT
	mov	edi, ebx
	call	fesetround@PLT
	fld	TBYTE PTR 16[rsp]
	sub	rsp, 16
	mov	edi, ebp
	fld	TBYTE PTR 48[rsp]
	faddp	st(1), st
	fld	TBYTE PTR 16[rsp]
	faddp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	scalbnl@PLT
	sub	rsp, 16
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 32[rsp]
	call	ilogbl@PLT
	fld	TBYTE PTR 32[rsp]
	add	rsp, 32
	cmp	eax, -16382
	jl	.Lfma80_48
.Lfma80_22:
	test	r12d, r12d
	je	.Lfma80_1
	mov	edi, 32
	fstp	TBYTE PTR [rsp]
	call	feraiseexcept@PLT
	fld	TBYTE PTR [rsp]
	jmp	.Lfma80_1
.Lfma80_48:
	fstp	st(0)
	mov	edi, 32
	call	fetestexcept@PLT
	fld	TBYTE PTR [rsp]
	test	eax, eax
	je	.Lfma80_22
	fstp	st(0)
	mov	edi, 16
	call	feraiseexcept@PLT
	fld	TBYTE PTR [rsp]
	jmp	.Lfma80_1
.Lfma80_32:
	mov	rax, QWORD PTR [rsp]
	test	al, 1
	jne	.Lfma80_55
	fstp	TBYTE PTR 16[rsp]
	fmul	DWORD PTR .Lfma80_C2[rip]
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	push	QWORD PTR 24[rsp]
	push	QWORD PTR 24[rsp]
	call	nextafterl@PLT
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 48[rsp]
	add	rsp, 32
	jmp	.Lfma80_25
.Lfma80_27:
	fstp	st(0)
	fld	TBYTE PTR 16[rsp]
	fsub	st, st(1)
	fld	TBYTE PTR 16[rsp]
	fsub	st, st(1)
	fsubp	st(2), st
	fld	TBYTE PTR [rsp]
	fsubrp	st(1), st
	faddp	st(1), st
	fldz
	fxch	st(1)
	fucomi	st, st(1)
	fstp	st(1)
	jp	.Lfma80_33
	jne	.Lfma80_33
	fstp	st(0)
	jmp	.Lfma80_28
.Lfma80_56:
	fstp	st(0)
.Lfma80_28:
	push	QWORD PTR 24[rsp]
	mov	edi, ebp
	push	QWORD PTR 24[rsp]
	call	scalbnl@PLT
	pop	rax
	pop	rdx
	jmp	.Lfma80_1
.Lfma80_33:
	mov	rax, QWORD PTR 24[rsp]
	movzx	eax, ax
	add	eax, ebp
	mov	rax, QWORD PTR 16[rsp]
	setne	dl
	and	eax, 1
	cmp	dl, al
	je	.Lfma80_56
	fmul	DWORD PTR .Lfma80_C2[rip]
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	call	nextafterl@PLT
	fstp	TBYTE PTR 48[rsp]
	add	rsp, 32
	jmp	.Lfma80_28
	.size	fmal, .-fmal
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lfma80_C1:
	.long	-8388608
	.align 4
.Lfma80_C2:
	.long	2139095040
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Lfma80_C4:
	.long	1048576
	.long	1106247680
