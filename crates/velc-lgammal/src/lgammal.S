	.text
	.section	.text.__lgammal_r,"ax",@progbits
	.globl	__lgammal_r
	.type	__lgammal_r, @function
__lgammal_r:
	push	r13
	push	r12
	push	rbp
	push	rbx
	mov	rbx, rdi
	sub	rsp, 72
	mov	rbp, QWORD PTR 112[rsp]
	mov	rsi, QWORD PTR 120[rsp]
	mov	rdi, rbp
	movzx	esi, si
	call	{tag}
	mov	DWORD PTR [rbx], 1
	mov	r12d, eax
	and	r12d, 2147483647
	cmp	r12d, 2147418111
	ja	.Llgammal_56
	shr	eax, 31
	mov	r13d, eax
	cmp	r12d, 1069580287
	jbe	.Llgammal_57
	test	eax, eax
	jne	.Llgammal_6
	lea	edx, -1073709056[r12]
	and	edx, -65537
	jne	.Llgammal_7
	test	rbp, rbp
	je	.Llgammal_38
	cmp	r12d, 1073774592
	jne	.Llgammal_8
	movss	xmm3, DWORD PTR .Llgammal_C2[rip]
	movss	DWORD PTR [rsp], xmm3
.Llgammal_9:
	fnstcw	WORD PTR 62[rsp]
	fld	TBYTE PTR 112[rsp]
	movzx	eax, WORD PTR 62[rsp]
	or	ah, 12
	mov	WORD PTR 60[rsp], ax
	fld	st(0)
	fldcw	WORD PTR 60[rsp]
	fistp	DWORD PTR 16[rsp]
	fldcw	WORD PTR 62[rsp]
	fild	DWORD PTR 16[rsp]
	mov	edx, DWORD PTR 16[rsp]
	sub	edx, 3
	fsubp	st(1), st
	fld	TBYTE PTR .Llgammal_C48[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C49[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C50[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C51[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C52[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C53[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C54[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C55[rip]
	fsubr	st, st(2)
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C56[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C57[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C58[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C59[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C60[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C61[rip]
	fsubp	st(1), st
	fdivp	st(1), st
	fld	st(1)
	fmul	DWORD PTR [rsp]
	faddp	st(1), st
	cmp	edx, 4
	ja	.Llgammal_60
	lea	rcx, .Llgammal_32[rip]
	movsxd	rax, DWORD PTR [rcx+rdx*4]
	add	rax, rcx
	jmp	rax
	.section	.rodata.__lgammal_r,"a",@progbits
	.align 4
	.align 4
.Llgammal_32:
	.long	.Llgammal_42-.Llgammal_32
	.long	.Llgammal_43-.Llgammal_32
	.long	.Llgammal_44-.Llgammal_32
	.long	.Llgammal_45-.Llgammal_32
	.long	.Llgammal_31-.Llgammal_32
	.section	.text.__lgammal_r
.Llgammal_56:
	fld	TBYTE PTR 112[rsp]
	fmul	st, st(0)
.Llgammal_52:
	add	rsp, 72
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	ret
.Llgammal_57:
	test	eax, eax
	je	.Llgammal_5
	fld	TBYTE PTR 112[rsp]
	mov	DWORD PTR [rbx], -1
	fchs
	fstp	TBYTE PTR 112[rsp]
.Llgammal_5:
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	logl@PLT
	pop	rsi
	pop	rdi
	fchs
	jmp	.Llgammal_52
.Llgammal_6:
	fld	TBYTE PTR 112[rsp]
	movss	xmm1, DWORD PTR .Llgammal_C2[rip]
	sub	rsp, 16
	movss	DWORD PTR 16[rsp], xmm1
	fchs
	fld	st(0)
	fstp	TBYTE PTR 32[rsp]
	fmul	DWORD PTR 16[rsp]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 48[rsp]
	call	floorl@PLT
	fld	TBYTE PTR 48[rsp]
	pxor	xmm0, xmm0
	fnstcw	WORD PTR 78[rsp]
	fsubrp	st(1), st
	movzx	edx, WORD PTR 78[rsp]
	or	dh, 12
	fadd	st, st(0)
	mov	WORD PTR 76[rsp], dx
	fld	st(0)
	fmul	DWORD PTR .Llgammal_C3[rip]
	fldcw	WORD PTR 76[rsp]
	fistp	DWORD PTR 48[rsp]
	fldcw	WORD PTR 78[rsp]
	mov	ecx, DWORD PTR 48[rsp]
	add	ecx, 1
	mov	edx, ecx
	shr	edx, 31
	add	edx, ecx
	sar	edx
	cvtsi2ss	xmm0, edx
	mulss	xmm0, DWORD PTR 16[rsp]
	movss	DWORD PTR 48[rsp], xmm0
	fsub	DWORD PTR 48[rsp]
	pop	rax
	fld	TBYTE PTR .Llgammal_C4[rip]
	pop	rcx
	fmulp	st(1), st
	cmp	edx, 2
	je	.Llgammal_10
	cmp	edx, 3
	je	.Llgammal_11
	cmp	edx, 1
	je	.Llgammal_12
	push	0
	push	0
.Llgammal_54:
	sub	rsp, 16
	xor	edi, edi
	fstp	TBYTE PTR [rsp]
	call	__velc_lgammal_sin
	add	rsp, 32
.Llgammal_13:
	fldz
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	jp	.Llgammal_19
	je	.Llgammal_14
	ja	.Llgammal_15
.Llgammal_19:
	fchs
	jmp	.Llgammal_20
.Llgammal_12:
	push	0
	push	0
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	call	__velc_lgammal_cos
	add	rsp, 32
	jmp	.Llgammal_13
.Llgammal_10:
	push	0
	fchs
	push	0
	jmp	.Llgammal_54
.Llgammal_11:
	push	0
	push	0
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	call	__velc_lgammal_cos
	add	rsp, 32
	fchs
	jmp	.Llgammal_13
.Llgammal_14:
	fstp	st(0)
	fld	TBYTE PTR 112[rsp]
	fsub	st, st(0)
	fld1
	fdivrp	st(1), st
	jmp	.Llgammal_52
.Llgammal_15:
	mov	DWORD PTR [rbx], -1
.Llgammal_20:
	fld	TBYTE PTR 16[rsp]
	sub	rsp, 16
	fmulp	st(1), st
	fld	TBYTE PTR .Llgammal_C4[rip]
	fdivrp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	logl@PLT
	lea	eax, -1073709056[r12]
	fstp	TBYTE PTR 48[rsp]
	pop	r11
	pop	rbx
	test	eax, -65537
	jne	.Llgammal_39
	test	rbp, rbp
	je	.Llgammal_40
	cmp	r12d, 1073774592
	jne	.Llgammal_41
	fld	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR 112[rsp]
	jmp	.Llgammal_9
.Llgammal_39:
	fld	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR 112[rsp]
.Llgammal_7:
	cmp	r12d, 1073774591
	ja	.Llgammal_22
	cmp	r12d, 1073669734
	jbe	.Llgammal_58
	cmp	r12d, 1073733029
	jbe	.Llgammal_28
	fld	TBYTE PTR 112[rsp]
	fsub	DWORD PTR .Llgammal_C6[rip]
	fldz
.Llgammal_25:
	fld	TBYTE PTR .Llgammal_C8[rip]
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C9[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C10[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C11[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C12[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C13[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C14[rip]
	fadd	st, st(3)
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C15[rip]
	faddp	st(1), st
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C16[rip]
	faddp	st(1), st
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C17[rip]
	faddp	st(1), st
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C18[rip]
	faddp	st(1), st
	fdivp	st(1), st
	fxch	st(2)
	fmul	DWORD PTR .Llgammal_C2[rip]
	faddp	st(2), st
	faddp	st(1), st
	jmp	.Llgammal_29
.Llgammal_60:
	fstp	st(1)
.Llgammal_29:
	test	r13d, r13d
	je	.Llgammal_52
.Llgammal_21:
	fld	TBYTE PTR 32[rsp]
	fsubrp	st(1), st
	jmp	.Llgammal_52
.Llgammal_58:
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	logl@PLT
	pop	r9
	pop	r10
	fchs
	cmp	r12d, 1073658697
	jbe	.Llgammal_24
	fld1
	fld	TBYTE PTR 112[rsp]
	fsubrp	st(1), st
	fxch	st(1)
	jmp	.Llgammal_25
.Llgammal_24:
	cmp	r12d, 1073540402
	jbe	.Llgammal_26
	fld	TBYTE PTR .Llgammal_C5[rip]
	fld	TBYTE PTR 112[rsp]
	fsubrp	st(1), st
	fxch	st(1)
	jmp	.Llgammal_27
.Llgammal_28:
	cmp	r12d, 1073716645
	jbe	.Llgammal_8
	fld	TBYTE PTR .Llgammal_C7[rip]
	fld	TBYTE PTR 112[rsp]
	fsubrp	st(1), st
	fldz
.Llgammal_27:
	fld	TBYTE PTR .Llgammal_C19[rip]
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C20[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C21[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C22[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C23[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C24[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C25[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Llgammal_C26[rip]
	fadd	st, st(3)
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C27[rip]
	faddp	st(1), st
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C28[rip]
	faddp	st(1), st
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C29[rip]
	faddp	st(1), st
	fmul	st, st(3)
	fld	TBYTE PTR .Llgammal_C30[rip]
	faddp	st(1), st
	fmulp	st(3), st
	fld	TBYTE PTR .Llgammal_C31[rip]
	faddp	st(3), st
	fdivrp	st(2), st
	fld	TBYTE PTR .Llgammal_C32[rip]
	faddp	st(2), st
	fxch	st(1)
	fsub	QWORD PTR .Llgammal_C33[rip]
	faddp	st(1), st
	jmp	.Llgammal_29
.Llgammal_41:
	fld	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR 112[rsp]
.Llgammal_8:
	fld1
	fld	TBYTE PTR 112[rsp]
	fsubrp	st(1), st
	fstp	TBYTE PTR 112[rsp]
	fldz
.Llgammal_26:
	fld	TBYTE PTR .Llgammal_C34[rip]
	fld	TBYTE PTR 112[rsp]
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C35[rip]
	faddp	st(2), st
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C36[rip]
	faddp	st(2), st
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C37[rip]
	faddp	st(2), st
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C38[rip]
	faddp	st(2), st
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C39[rip]
	faddp	st(2), st
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C40[rip]
	fsubp	st(2), st
	fmul	st(1), st
	fld	TBYTE PTR .Llgammal_C41[rip]
	fadd	st, st(1)
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C42[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C43[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C44[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C45[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C46[rip]
	faddp	st(1), st
	fdivp	st(2), st
	fmul	DWORD PTR .Llgammal_C47[rip]
	faddp	st(1), st
	faddp	st(1), st
	jmp	.Llgammal_29
.Llgammal_22:
	cmp	r12d, 1073905663
	jbe	.Llgammal_59
	cmp	r12d, 1078034431
	ja	.Llgammal_37
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	logl@PLT
	fld1
	fld	TBYTE PTR 128[rsp]
	fdivr	st, st(1)
	fld	st(0)
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C65[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C66[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C67[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C68[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C69[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Llgammal_C70[rip]
	fsubp	st(1), st
	fmulp	st(1), st
	fld	TBYTE PTR .Llgammal_C71[rip]
	faddp	st(1), st
	fmulp	st(1), st
	fld	TBYTE PTR .Llgammal_C72[rip]
	faddp	st(1), st
	fld	TBYTE PTR 128[rsp]
	pop	rcx
	fsub	DWORD PTR .Llgammal_C2[rip]
	fxch	st(3)
	pop	rsi
	fsubrp	st(2), st
	fxch	st(2)
	fmulp	st(1), st
	faddp	st(1), st
	jmp	.Llgammal_29
.Llgammal_59:
	movss	xmm4, DWORD PTR .Llgammal_C2[rip]
	movss	DWORD PTR [rsp], xmm4
	jmp	.Llgammal_9
.Llgammal_31:
	fld	st(1)
	fadd	DWORD PTR .Llgammal_C62[rip]
	jmp	.Llgammal_33
.Llgammal_45:
	fld1
.Llgammal_33:
	fld	st(2)
	fadd	DWORD PTR .Llgammal_C63[rip]
	fmulp	st(1), st
.Llgammal_34:
	fld	st(2)
	fadd	DWORD PTR .Llgammal_C3[rip]
	fmulp	st(1), st
.Llgammal_35:
	fld	st(2)
	fadd	DWORD PTR .Llgammal_C64[rip]
	fmulp	st(1), st
	fxch	st(1)
.Llgammal_36:
	fstp	TBYTE PTR [rsp]
	fxch	st(1)
	fadd	DWORD PTR .Llgammal_C6[rip]
	sub	rsp, 16
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	logl@PLT
	fld	TBYTE PTR 16[rsp]
	pop	rdi
	pop	r8
	faddp	st(1), st
	jmp	.Llgammal_29
.Llgammal_44:
	fld1
	jmp	.Llgammal_34
.Llgammal_43:
	fld1
	jmp	.Llgammal_35
.Llgammal_42:
	fld1
	fxch	st(1)
	jmp	.Llgammal_36
.Llgammal_37:
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	logl@PLT
	fld1
	fsubp	st(1), st
	fld	TBYTE PTR 128[rsp]
	pop	rax
	pop	rdx
	fmulp	st(1), st
	jmp	.Llgammal_29
.Llgammal_40:
	fldz
	jmp	.Llgammal_21
.Llgammal_38:
	fldz
	jmp	.Llgammal_52
	.size	__lgammal_r, .-__lgammal_r
	.weak	lgammal_r
	.set	lgammal_r,__lgammal_r
	.section	.text.lgammal,"ax",@progbits
	.globl	lgammal
	.type	lgammal, @function
lgammal:
	mov	rdi, QWORD PTR __signgam@GOTPCREL[rip]
	jmp	__lgammal_r@PLT
	.size	lgammal, .-lgammal
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Llgammal_C2:
	.long	1056964608
	.align 4
.Llgammal_C3:
	.long	1082130432
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Llgammal_C4:
	.long	560513589
	.long	-921707870
	.long	16384
	.long	0
	.align 16
.Llgammal_C5:
	.long	-674763324
	.long	-329577366
	.long	16381
	.long	0
	.section	.rodata.cst4
	.align 4
.Llgammal_C6:
	.long	1073741824
	.section	.rodata.cst16
	.align 16
.Llgammal_C7:
	.long	-1242432655
	.long	-1156136166
	.long	16383
	.long	0
	.align 16
.Llgammal_C8:
	.long	988437164
	.long	-250228511
	.long	16384
	.long	0
	.align 16
.Llgammal_C9:
	.long	640264184
	.long	-485326761
	.long	16389
	.long	0
	.align 16
.Llgammal_C10:
	.long	1262200120
	.long	-602222868
	.long	16392
	.long	0
	.align 16
.Llgammal_C11:
	.long	1436462129
	.long	-1773421879
	.long	16394
	.long	0
	.align 16
.Llgammal_C12:
	.long	-1492763169
	.long	-401478279
	.long	16393
	.long	0
	.align 16
.Llgammal_C13:
	.long	575062696
	.long	-1634416848
	.long	16392
	.long	0
	.align 16
.Llgammal_C14:
	.long	1214363083
	.long	-239949153
	.long	16388
	.long	0
	.align 16
.Llgammal_C15:
	.long	1316542656
	.long	-726883040
	.long	16392
	.long	0
	.align 16
.Llgammal_C16:
	.long	710255133
	.long	-1907707097
	.long	16395
	.long	0
	.align 16
.Llgammal_C17:
	.long	-785488885
	.long	-1604469369
	.long	16396
	.long	0
	.align 16
.Llgammal_C18:
	.long	1170695206
	.long	-2141461227
	.long	16396
	.long	0
	.align 16
.Llgammal_C19:
	.long	91143063
	.long	-1967364383
	.long	16385
	.long	0
	.align 16
.Llgammal_C20:
	.long	-1532554180
	.long	-1708364419
	.long	16390
	.long	0
	.align 16
.Llgammal_C21:
	.long	728430093
	.long	-1242714806
	.long	16393
	.long	0
	.align 16
.Llgammal_C22:
	.long	1732528707
	.long	-1430159923
	.long	16395
	.long	0
	.align 16
.Llgammal_C23:
	.long	-906947771
	.long	-1980601841
	.long	16396
	.long	0
	.align 16
.Llgammal_C24:
	.long	1544689541
	.long	-1607123787
	.long	16395
	.long	0
	.align 16
.Llgammal_C25:
	.long	691275616
	.long	-2038493572
	.long	16325
	.long	0
	.align 16
.Llgammal_C26:
	.long	-1710667408
	.long	-2133227900
	.long	16389
	.long	0
	.align 16
.Llgammal_C27:
	.long	-796121174
	.long	-199546204
	.long	16392
	.long	0
	.align 16
.Llgammal_C28:
	.long	-805036620
	.long	-1217909493
	.long	16395
	.long	0
	.align 16
.Llgammal_C29:
	.long	1686889428
	.long	-2141434977
	.long	16397
	.long	0
	.align 16
.Llgammal_C30:
	.long	-1449683855
	.long	-1479643427
	.long	16397
	.long	0
	.align 16
.Llgammal_C31:
	.long	761483951
	.long	-1517328977
	.long	16396
	.long	0
	.align 16
.Llgammal_C32:
	.long	-1388967224
	.long	-129309626
	.long	16324
	.long	0
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Llgammal_C33:
	.long	-1128035774
	.long	1069488569
	.section	.rodata.cst16
	.align 16
.Llgammal_C34:
	.long	1885869682
	.long	-1887423977
	.long	16385
	.long	0
	.align 16
.Llgammal_C35:
	.long	-615027730
	.long	-495744943
	.long	16389
	.long	0
	.align 16
.Llgammal_C36:
	.long	1712203499
	.long	-1171441729
	.long	16392
	.long	0
	.align 16
.Llgammal_C37:
	.long	-1921581812
	.long	-285791689
	.long	16393
	.long	0
	.align 16
.Llgammal_C38:
	.long	1434566442
	.long	-11269876
	.long	16393
	.long	0
	.align 16
.Llgammal_C39:
	.long	733203441
	.long	-1426017232
	.long	16392
	.long	0
	.align 16
.Llgammal_C40:
	.long	1891935259
	.long	-1313247488
	.long	16389
	.long	0
	.align 16
.Llgammal_C41:
	.long	-760578198
	.long	-1269035565
	.long	16388
	.long	0
	.align 16
.Llgammal_C42:
	.long	-1561172061
	.long	-317627035
	.long	16391
	.long	0
	.align 16
.Llgammal_C43:
	.long	1542270496
	.long	-171022488
	.long	16393
	.long	0
	.align 16
.Llgammal_C44:
	.long	1622834308
	.long	-324396169
	.long	16394
	.long	0
	.align 16
.Llgammal_C45:
	.long	479903339
	.long	-730131584
	.long	16394
	.long	0
	.align 16
.Llgammal_C46:
	.long	1444240185
	.long	-1881499922
	.long	16393
	.long	0
	.section	.rodata.cst4
	.align 4
.Llgammal_C47:
	.long	-1090519040
	.section	.rodata.cst16
	.align 16
.Llgammal_C48:
	.long	1576666607
	.long	-761420273
	.long	49161
	.long	0
	.align 16
.Llgammal_C49:
	.long	115871971
	.long	-190168009
	.long	16398
	.long	0
	.align 16
.Llgammal_C50:
	.long	-1874939164
	.long	-1388899710
	.long	16402
	.long	0
	.align 16
.Llgammal_C51:
	.long	-1543244098
	.long	-896254074
	.long	16404
	.long	0
	.align 16
.Llgammal_C52:
	.long	2075326266
	.long	-929300123
	.long	16405
	.long	0
	.align 16
.Llgammal_C53:
	.long	1925952717
	.long	-299904625
	.long	16404
	.long	0
	.align 16
.Llgammal_C54:
	.long	1997312948
	.long	-1315687909
	.long	16403
	.long	0
	.align 16
.Llgammal_C55:
	.long	-190742259
	.long	-518419622
	.long	16391
	.long	0
	.align 16
.Llgammal_C56:
	.long	1116499500
	.long	-326454930
	.long	16397
	.long	0
	.align 16
.Llgammal_C57:
	.long	-1480462448
	.long	-2016031670
	.long	16402
	.long	0
	.align 16
.Llgammal_C58:
	.long	-1875920761
	.long	-2087977830
	.long	16405
	.long	0
	.align 16
.Llgammal_C59:
	.long	-666129234
	.long	-198338829
	.long	16406
	.long	0
	.align 16
.Llgammal_C60:
	.long	-2407574
	.long	-691503511
	.long	16407
	.long	0
	.align 16
.Llgammal_C61:
	.long	-1117084473
	.long	-1883475251
	.long	16407
	.long	0
	.section	.rodata.cst4
	.align 4
.Llgammal_C62:
	.long	1086324736
	.align 4
.Llgammal_C63:
	.long	1084227584
	.align 4
.Llgammal_C64:
	.long	1077936128
	.section	.rodata.cst16
	.align 16
.Llgammal_C65:
	.long	-871835260
	.long	-1609395774
	.long	16375
	.long	0
	.align 16
.Llgammal_C66:
	.long	50609553
	.long	-159040095
	.long	16373
	.long	0
	.align 16
.Llgammal_C67:
	.long	-1429128228
	.long	-595012462
	.long	16372
	.long	0
	.align 16
.Llgammal_C68:
	.long	-1613853920
	.long	-1677097906
	.long	16372
	.long	0
	.align 16
.Llgammal_C69:
	.long	820377842
	.long	-804454254
	.long	16372
	.long	0
	.align 16
.Llgammal_C70:
	.long	61361544
	.long	-1240768330
	.long	16374
	.long	0
	.align 16
.Llgammal_C71:
	.long	-1431658548
	.long	-1431655766
	.long	16379
	.long	0
	.align 16
.Llgammal_C72:
	.long	1273711209
	.long	-696312698
	.long	16381
	.long	0
	.hidden	__velc_lgammal_cos
	.hidden	__velc_lgammal_sin
