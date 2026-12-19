	.text
	.section	.text.cpowl,"ax",@progbits
	.globl	cpowl
	.type	cpowl, @function
cpowl:
	sub	rsp, 40
	fld	TBYTE PTR 80[rsp]
	fstp	TBYTE PTR 16[rsp]
	fld	TBYTE PTR 96[rsp]
	fstp	TBYTE PTR [rsp]
	push	QWORD PTR 72[rsp]
	push	QWORD PTR 72[rsp]
	push	QWORD PTR 72[rsp]
	push	QWORD PTR 72[rsp]
	call	clogl@PLT
	fld	st(1)
	fld	TBYTE PTR 48[rsp]
	fld	st(0)
	fmul	st, st(3)
	fld	TBYTE PTR 32[rsp]
	add	rsp, 32
	fld	st(0)
	fmulp	st(4), st
	fxch	st(1)
	fsubrp	st(3), st
	fld	st(0)
	fmul	st, st(4)
	fld	st(2)
	fmul	st, st(6)
	faddp	st(1), st
	fucomi	st, st(3)
	jp	.Lcpowl_main_5
	fstp	st(5)
	fstp	st(0)
	fstp	st(0)
	fstp	st(1)
.Lcpowl_main_2:
	fstp	TBYTE PTR 48[rsp]
	fstp	TBYTE PTR 64[rsp]
	add	rsp, 40
	jmp	cexpl@PLT
.Lcpowl_main_5:
	fstp	st(0)
	fstp	st(2)
	fxch	st(1)
	sub	rsp, 64
	fstp	TBYTE PTR 48[rsp]
	fstp	TBYTE PTR 32[rsp]
	fxch	st(1)
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	.Lcpowl_mul80
	add	rsp, 64
	jmp	.Lcpowl_main_2
	.size	cpowl, .-cpowl
	.text
	.section	.text.clean.part.0,"ax",@progbits
	.type	clean.part.0, @function
clean.part.0:
	fld	TBYTE PTR 8[rsp]
	fxam
	fnstsw	ax
	fstp	st(0)
	fldz
	test	ah, 2
	je	.Lcpowl_recover_1
	fstp	st(0)
	fldz
	fchs
.Lcpowl_recover_1:
	ret
	.size	clean.part.0, .-clean.part.0
	.section	.text..Lcpowl_mul80,"ax",@progbits

	.type	.Lcpowl_mul80, @function
.Lcpowl_mul80:
	sub	rsp, 72
	fld	TBYTE PTR 96[rsp]
	fld	TBYTE PTR 128[rsp]
	fld	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 112[rsp]
	fmulp	st(1), st
	fld	st(2)
	fmul	st, st(2)
	fld	TBYTE PTR 80[rsp]
	fmul	st, st(3)
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fld	TBYTE PTR 112[rsp]
	fmul	st, st(5)
	fld	st(0)
	fstp	TBYTE PTR 16[rsp]
	fld	st(3)
	fsub	st, st(3)
	fxch	st(2)
	faddp	st(1), st
	fucomi	st, st(0)
	jnp	.Lcpowl_recover_69
	fxch	st(1)
	fucomi	st, st(0)
	jp	.Lcpowl_recover_57
	fstp	st(5)
	fstp	st(3)
	fstp	st(0)
	fstp	st(0)
	jmp	.Lcpowl_recover_8
.Lcpowl_recover_69:
	fstp	st(4)
	fstp	st(4)
	fstp	st(0)
	fstp	st(0)
	jmp	.Lcpowl_recover_8
.Lcpowl_recover_74:
	fstp	st(2)
	fstp	st(2)
.Lcpowl_recover_8:
	add	rsp, 72
	fxch	st(1)
	ret
.Lcpowl_recover_57:
	fld	TBYTE PTR 80[rsp]
	fabs
	fld	st(0)
	fstp	TBYTE PTR 48[rsp]
	fld	st(6)
	fabs
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fxch	st(1)
	fucomip	st, st(1)
	ja	.Lcpowl_recover_70
	fld	TBYTE PTR 32[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	jbe	.Lcpowl_recover_54
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	jmp	.Lcpowl_recover_9
.Lcpowl_recover_70:
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
.Lcpowl_recover_9:
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	xor	eax, eax
	fld	TBYTE PTR 48[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	seta	al
	mov	DWORD PTR [rsp], eax
	fild	DWORD PTR [rsp]
	fld	TBYTE PTR 80[rsp]
	fxam
	fnstsw	ax
	fstp	st(0)
	fabs
	test	ah, 2
	je	.Lcpowl_recover_12
	fchs
.Lcpowl_recover_12:
	fstp	TBYTE PTR 80[rsp]
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	xor	eax, eax
	fld	TBYTE PTR 32[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	seta	al
	mov	DWORD PTR [rsp], eax
	fild	DWORD PTR [rsp]
	fxch	st(2)
	fxam
	fnstsw	ax
	fstp	st(0)
	fxch	st(1)
	fabs
	test	ah, 2
	je	.Lcpowl_recover_13
	fchs
.Lcpowl_recover_13:
	fld	st(0)
	fld	TBYTE PTR 112[rsp]
	fucomi	st, st(0)
	jp	.Lcpowl_recover_58
	fstp	st(0)
	fld	TBYTE PTR 112[rsp]
	fabs
	fxch	st(3)
	fucomi	st, st(0)
	jp	.Lcpowl_recover_17
	fstp	st(2)
	fxch	st(1)
	fld	st(0)
	fabs
	fld	st(0)
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fxch	st(4)
	fucomip	st, st(4)
	jbe	.Lcpowl_recover_59
	fstp	st(0)
	fstp	st(2)
	fxch	st(1)
	movss	xmm0, DWORD PTR .Lcpowl_recover_C4[rip]
	fld1
	movss	DWORD PTR [rsp], xmm0
.Lcpowl_recover_18:
	fld	TBYTE PTR 112[rsp]
	fxam
	fnstsw	ax
	fstp	st(0)
	fabs
	test	ah, 2
	je	.Lcpowl_recover_21
	fchs
.Lcpowl_recover_21:
	fstp	TBYTE PTR 112[rsp]
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	xor	eax, eax
	fld	TBYTE PTR 32[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	seta	al
	mov	DWORD PTR 16[rsp], eax
	fild	DWORD PTR 16[rsp]
	fxch	st(1)
	fxam
	fnstsw	ax
	fstp	st(0)
	fabs
	test	ah, 2
	je	.Lcpowl_recover_22
	fchs
.Lcpowl_recover_22:
	fld	st(0)
	fld	TBYTE PTR 80[rsp]
	fucomi	st, st(0)
	jp	.Lcpowl_recover_60
	fstp	st(0)
	fstp	st(1)
	fxch	st(1)
.Lcpowl_recover_23:
	fucomi	st, st(0)
	jp	.Lcpowl_recover_61
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_75:
	fxch	st(1)
.Lcpowl_recover_16:
	fld	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 112[rsp]
	fmul	st(1), st
	fld	st(2)
	fmul	st, st(4)
	fsubp	st(2), st
	fld	DWORD PTR [rsp]
	fmul	st(2), st
	fld	TBYTE PTR 80[rsp]
	fmulp	st(5), st
	fxch	st(1)
	fmulp	st(3), st
	fxch	st(3)
	faddp	st(2), st
	fxch	st(1)
	fmulp	st(2), st
	fxch	st(1)
	jmp	.Lcpowl_recover_8
.Lcpowl_recover_58:
	fstp	st(1)
	fxch	st(2)
	fstp	TBYTE PTR 128[rsp]
	fstp	TBYTE PTR 96[rsp]
	push	r8
	push	r8
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	r9
	pop	r10
	fstp	TBYTE PTR 112[rsp]
	fld	TBYTE PTR 128[rsp]
	fucomi	st, st(0)
	fld	TBYTE PTR 96[rsp]
	jp	.Lcpowl_recover_62
	fld	st(1)
	fabs
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fxch	st(1)
	fucomip	st, st(1)
	fstp	st(0)
	jbe	.Lcpowl_recover_63
	movss	xmm5, DWORD PTR .Lcpowl_recover_C4[rip]
	fldz
	movss	DWORD PTR [rsp], xmm5
	fld	DWORD PTR [rsp]
	fstp	TBYTE PTR 32[rsp]
	fxch	st(1)
	fxch	st(2)
	fxch	st(1)
	jmp	.Lcpowl_recover_18
.Lcpowl_recover_62:
	fstp	st(0)
	push	rcx
	push	rcx
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	movss	xmm1, DWORD PTR .Lcpowl_recover_C4[rip]
	pop	rsi
	pop	rdi
	movss	DWORD PTR [rsp], xmm1
	fld	TBYTE PTR 96[rsp]
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_59:
	fucomip	st, st(3)
	fstp	st(2)
	ja	.Lcpowl_recover_30
	movss	xmm2, DWORD PTR .Lcpowl_recover_C4[rip]
	movss	DWORD PTR [rsp], xmm2
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_17:
	fstp	st(1)
	fxch	st(1)
	fstp	TBYTE PTR 96[rsp]
	fxch	st(1)
	fstp	TBYTE PTR [rsp]
	push	r11
	push	r11
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	rax
	pop	rdx
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fld	TBYTE PTR [rsp]
	fucomip	st, st(1)
	fstp	st(0)
	fld	TBYTE PTR 96[rsp]
	jbe	.Lcpowl_recover_64
	movss	xmm7, DWORD PTR .Lcpowl_recover_C4[rip]
	fld1
	fldz
	fstp	TBYTE PTR 32[rsp]
	fxch	st(1)
	fxch	st(2)
	fxch	st(1)
	movss	DWORD PTR [rsp], xmm7
	jmp	.Lcpowl_recover_18
.Lcpowl_recover_64:
	movss	xmm3, DWORD PTR .Lcpowl_recover_C4[rip]
	movss	DWORD PTR [rsp], xmm3
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_54:
	fld	st(4)
	fabs
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 112[rsp]
	fabs
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fxch	st(1)
	fucomip	st, st(1)
	fstp	st(0)
	jbe	.Lcpowl_recover_65
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	movss	xmm1, DWORD PTR .Lcpowl_recover_C4[rip]
	fld1
	movss	DWORD PTR [rsp], xmm1
	jmp	.Lcpowl_recover_18
.Lcpowl_recover_65:
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fld	TBYTE PTR 32[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	ja	.Lcpowl_recover_33
	fxch	st(3)
	fabs
	fld	TBYTE PTR .Lcpowl_recover_C6[rip]
	fxch	st(1)
	fucomip	st, st(1)
	ja	.Lcpowl_recover_71
	fxch	st(2)
	fabs
	fld	st(2)
	fxch	st(1)
	fucomip	st, st(3)
	fstp	st(2)
	ja	.Lcpowl_recover_72
	fld	TBYTE PTR [rsp]
	fabs
	fucomip	st, st(2)
	ja	.Lcpowl_recover_73
	fld	TBYTE PTR 16[rsp]
	fabs
	fucomip	st, st(2)
	fstp	st(1)
	jbe	.Lcpowl_recover_74
	fstp	st(0)
	fstp	st(0)
	jmp	.Lcpowl_recover_24
.Lcpowl_recover_71:
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	jmp	.Lcpowl_recover_24
.Lcpowl_recover_72:
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	jmp	.Lcpowl_recover_24
.Lcpowl_recover_73:
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
.Lcpowl_recover_24:
	fld	TBYTE PTR 80[rsp]
	fucomi	st, st(0)
	jp	.Lcpowl_recover_66
	fstp	st(0)
	fxch	st(1)
.Lcpowl_recover_26:
	fucomi	st, st(0)
	jp	.Lcpowl_recover_67
.Lcpowl_recover_27:
	fld	TBYTE PTR 112[rsp]
	fucomi	st, st(0)
	jp	.Lcpowl_recover_68
	fstp	st(0)
	fxch	st(1)
.Lcpowl_recover_28:
	movss	xmm3, DWORD PTR .Lcpowl_recover_C4[rip]
	fucomi	st, st(0)
	movss	DWORD PTR [rsp], xmm3
	jnp	.Lcpowl_recover_75
	fxch	st(1)
	fstp	TBYTE PTR 96[rsp]
	push	rax
	push	rax
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	rdx
	pop	rcx
	fld	TBYTE PTR 96[rsp]
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_63:
	movss	xmm4, DWORD PTR .Lcpowl_recover_C4[rip]
	movss	DWORD PTR [rsp], xmm4
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_30:
	movss	xmm6, DWORD PTR .Lcpowl_recover_C4[rip]
	fldz
	movss	DWORD PTR [rsp], xmm6
	fld	DWORD PTR [rsp]
	fstp	TBYTE PTR 32[rsp]
	fxch	st(1)
	fxch	st(2)
	fxch	st(1)
	jmp	.Lcpowl_recover_18
.Lcpowl_recover_33:
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
	movss	xmm2, DWORD PTR .Lcpowl_recover_C4[rip]
	fldz
	movss	DWORD PTR [rsp], xmm2
	fld	DWORD PTR [rsp]
	fstp	TBYTE PTR 32[rsp]
	jmp	.Lcpowl_recover_18
.Lcpowl_recover_60:
	fstp	st(1)
	fxch	st(1)
	fstp	TBYTE PTR 128[rsp]
	fxch	st(1)
	fstp	TBYTE PTR 96[rsp]
	push	r8
	push	r8
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	r9
	pop	r10
	fstp	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 128[rsp]
	fld	TBYTE PTR 96[rsp]
	jmp	.Lcpowl_recover_23
.Lcpowl_recover_61:
	fxch	st(1)
	fstp	TBYTE PTR 128[rsp]
	push	rcx
	push	rcx
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	rsi
	pop	rdi
	fld	TBYTE PTR 128[rsp]
	fxch	st(1)
	jmp	.Lcpowl_recover_16
.Lcpowl_recover_66:
	fxch	st(1)
	fstp	TBYTE PTR 128[rsp]
	fxch	st(1)
	fstp	TBYTE PTR 96[rsp]
	push	rax
	push	rax
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	rax
	pop	rdx
	fstp	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 128[rsp]
	fld	TBYTE PTR 96[rsp]
	jmp	.Lcpowl_recover_26
.Lcpowl_recover_67:
	fxch	st(1)
	fstp	TBYTE PTR 128[rsp]
	push	r9
	push	r9
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	r10
	pop	r11
	fld	TBYTE PTR 128[rsp]
	fxch	st(1)
	jmp	.Lcpowl_recover_27
.Lcpowl_recover_68:
	fxch	st(2)
	fstp	TBYTE PTR 128[rsp]
	fstp	TBYTE PTR 96[rsp]
	push	rsi
	push	rsi
	fstp	TBYTE PTR [rsp]
	call	clean.part.0
	pop	rdi
	pop	r8
	fstp	TBYTE PTR 112[rsp]
	fld	TBYTE PTR 96[rsp]
	fld	TBYTE PTR 128[rsp]
	jmp	.Lcpowl_recover_28
	.size	.Lcpowl_mul80, .-.Lcpowl_mul80
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lcpowl_recover_C4:
	.long	2139095040
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lcpowl_recover_C6:
	.long	-1
	.long	-1
	.long	32766
	.long	0
