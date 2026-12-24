	.text
	.section	.text.jn,"ax",@progbits
	.globl	jn
	.type	jn, @function
jn:
	push	r14
	push	r13
	push	r12
	movq	r12, xmm0
	push	rbp
	mov	eax, r12d
	push	rbx
	mov	rbx, r12
	neg	eax
	shr	rbx, 32
	or	eax, r12d
	mov	r13d, ebx
	shr	eax, 31
	and	r13d, 2147483647
	sub	rsp, 48
	or	eax, r13d
	cmp	eax, 2146435072
	ja	.Lvelc_besseln_1
	mov	ebp, edi
	test	edi, edi
	je	.Lvelc_besseln_49
	movsd	QWORD PTR 8[rsp], xmm0
	shr	ebx, 31
	call	{nm1}
	test	ebp, ebp
	movsd	xmm0, QWORD PTR 8[rsp]
	mov	r14d, eax
	js	.Lvelc_besseln_50
.Lvelc_besseln_5:
	test	r14d, r14d
	je	.Lvelc_besseln_51
	call	fabs@PLT
	and	ebx, ebp
	or	r12d, r13d
	movapd	xmm3, xmm0
	je	.Lvelc_besseln_33
	cmp	r13d, 2146435072
	jne	.Lvelc_besseln_52
.Lvelc_besseln_33:
	pxor	xmm0, xmm0
.Lvelc_besseln_7:
	test	ebx, ebx
	je	.Lvelc_besseln_1
	xorpd	xmm0, XMMWORD PTR .Lvelc_besseln_C2[rip]
.Lvelc_besseln_1:
	add	rsp, 48
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	pop	r14
	ret
.Lvelc_besseln_49:
	add	rsp, 48
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	pop	r14
	jmp	j0@PLT
.Lvelc_besseln_50:
	xorpd	xmm0, XMMWORD PTR .Lvelc_besseln_C2[rip]
	xor	ebx, 1
	jmp	.Lvelc_besseln_5
.Lvelc_besseln_51:
	add	rsp, 48
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	pop	r14
	jmp	j1@PLT
.Lvelc_besseln_52:
	pxor	xmm6, xmm6
	cvtsi2sd	xmm6, r14d
	comisd	xmm0, xmm6
	jbe	.Lvelc_besseln_44
	cmp	r13d, 1389363199
	jbe	.Lvelc_besseln_10
	mov	edi, r14d
	movsd	QWORD PTR 8[rsp], xmm0
	call	{phase}
	movsd	xmm3, QWORD PTR 8[rsp]
	cmp	eax, 1
	movapd	xmm0, xmm3
	je	.Lvelc_besseln_11
	cmp	eax, 2
	je	.Lvelc_besseln_12
	test	eax, eax
	jne	.Lvelc_besseln_13
	call	sin@PLT
	movsd	xmm3, QWORD PTR 8[rsp]
	movsd	QWORD PTR 16[rsp], xmm0
	movapd	xmm0, xmm3
	call	cos@PLT
	movsd	xmm1, QWORD PTR 16[rsp]
	movsd	xmm3, QWORD PTR 8[rsp]
	subsd	xmm1, xmm0
.Lvelc_besseln_14:
	mulsd	xmm1, QWORD PTR .Lvelc_besseln_C3[rip]
	movapd	xmm0, xmm3
	movsd	QWORD PTR 8[rsp], xmm1
	call	sqrt@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	divsd	xmm1, xmm0
	movapd	xmm0, xmm1
	jmp	.Lvelc_besseln_7
.Lvelc_besseln_11:
	movsd	QWORD PTR 8[rsp], xmm3
	call	cos@PLT
	movsd	xmm3, QWORD PTR 8[rsp]
	movsd	QWORD PTR 16[rsp], xmm0
	movapd	xmm0, xmm3
	call	sin@PLT
	movsd	xmm1, QWORD PTR 16[rsp]
	xorpd	xmm1, XMMWORD PTR .Lvelc_besseln_C2[rip]
	movsd	xmm3, QWORD PTR 8[rsp]
	subsd	xmm1, xmm0
	jmp	.Lvelc_besseln_14
.Lvelc_besseln_12:
	movsd	QWORD PTR 8[rsp], xmm3
	call	cos@PLT
	movsd	xmm3, QWORD PTR 8[rsp]
	movsd	QWORD PTR 16[rsp], xmm0
	movapd	xmm0, xmm3
	call	sin@PLT
	movsd	xmm1, QWORD PTR 16[rsp]
	movsd	xmm3, QWORD PTR 8[rsp]
	subsd	xmm1, xmm0
	jmp	.Lvelc_besseln_14
.Lvelc_besseln_13:
	movsd	QWORD PTR 16[rsp], xmm3
	call	cos@PLT
	movsd	xmm3, QWORD PTR 16[rsp]
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm3
	call	sin@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm3, QWORD PTR 16[rsp]
	addsd	xmm1, xmm0
	jmp	.Lvelc_besseln_14
.Lvelc_besseln_10:
	movsd	QWORD PTR 8[rsp], xmm0
	call	j0@PLT
	movsd	xmm3, QWORD PTR 8[rsp]
	movsd	QWORD PTR 16[rsp], xmm0
	movapd	xmm0, xmm3
	call	j1@PLT
	movsd	xmm3, QWORD PTR 8[rsp]
	movsd	xmm2, QWORD PTR 16[rsp]
	xor	eax, eax
	jmp	.Lvelc_besseln_15
	.p2align 6
.Lvelc_besseln_16:
	add	eax, 1
	pxor	xmm1, xmm1
	cvtsi2sd	xmm1, eax
	addsd	xmm1, xmm1
	divsd	xmm1, xmm3
	mulsd	xmm1, xmm0
	subsd	xmm1, xmm2
	movapd	xmm2, xmm0
	movapd	xmm0, xmm1
.Lvelc_besseln_15:
	cmp	eax, r14d
	jl	.Lvelc_besseln_16
	jmp	.Lvelc_besseln_7
.Lvelc_besseln_44:
	cmp	r13d, 1041235967
	ja	.Lvelc_besseln_17
	pxor	xmm0, xmm0
	cmp	r14d, 32
	jg	.Lvelc_besseln_7
	mulsd	xmm3, QWORD PTR .Lvelc_besseln_C4[rip]
	add	r14d, 1
	mov	eax, 2
	movsd	xmm1, QWORD PTR .Lvelc_besseln_C0[rip]
	movapd	xmm0, xmm3
	jmp	.Lvelc_besseln_18
	.p2align 5
.Lvelc_besseln_19:
	mulsd	xmm0, xmm3
	pxor	xmm2, xmm2
	cvtsi2sd	xmm2, eax
	add	eax, 1
	mulsd	xmm1, xmm2
.Lvelc_besseln_18:
	cmp	eax, r14d
	jle	.Lvelc_besseln_19
	divsd	xmm0, xmm1
	jmp	.Lvelc_besseln_7
.Lvelc_besseln_17:
	movsd	xmm5, QWORD PTR .Lvelc_besseln_C0[rip]
	mov	eax, 1
	movsd	xmm8, QWORD PTR .Lvelc_besseln_C5[rip]
	movsd	xmm9, QWORD PTR .Lvelc_besseln_C6[rip]
	addsd	xmm6, xmm5
	divsd	xmm8, xmm0
	movapd	xmm7, xmm6
	addsd	xmm7, xmm6
	divsd	xmm7, xmm0
	movapd	xmm4, xmm7
	movapd	xmm1, xmm7
	movapd	xmm0, xmm7
	addsd	xmm4, xmm8
	mulsd	xmm1, xmm4
	subsd	xmm1, xmm5
	jmp	.Lvelc_besseln_20
	.p2align 6
.Lvelc_besseln_21:
	addsd	xmm4, xmm8
	movapd	xmm2, xmm1
	add	eax, 1
	mulsd	xmm2, xmm4
	subsd	xmm2, xmm0
	movapd	xmm0, xmm1
	movapd	xmm1, xmm2
.Lvelc_besseln_20:
	comisd	xmm9, xmm1
	ja	.Lvelc_besseln_21
	pxor	xmm1, xmm1
	.p2align 6
.Lvelc_besseln_22:
	pxor	xmm2, xmm2
	cvtsi2sd	xmm2, eax
	addsd	xmm2, xmm6
	addsd	xmm2, xmm2
	divsd	xmm2, xmm3
	subsd	xmm2, xmm1
	movapd	xmm1, xmm5
	divsd	xmm1, xmm2
	sub	eax, 1
	jnb	.Lvelc_besseln_22
	movapd	xmm0, xmm7
	movsd	QWORD PTR 24[rsp], xmm6
	movsd	QWORD PTR 16[rsp], xmm3
	movsd	QWORD PTR 8[rsp], xmm1
	call	fabs@PLT
	call	log@PLT
	movsd	xmm6, QWORD PTR 24[rsp]
	movsd	xmm2, QWORD PTR .Lvelc_besseln_C7[rip]
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm5, QWORD PTR .Lvelc_besseln_C0[rip]
	mulsd	xmm0, xmm6
	movsd	xmm3, QWORD PTR 16[rsp]
	movsd	xmm6, QWORD PTR .Lvelc_besseln_C8[rip]
	movapd	xmm4, xmm5
	comisd	xmm2, xmm0
	movapd	xmm2, xmm1
	jbe	.Lvelc_besseln_24
	jmp	.Lvelc_besseln_23
	.p2align 6
.Lvelc_besseln_25:
	pxor	xmm0, xmm0
	cvtsi2sd	xmm0, r14d
	sub	r14d, 1
	addsd	xmm0, xmm0
	mulsd	xmm0, xmm4
	divsd	xmm0, xmm3
	subsd	xmm0, xmm2
	movapd	xmm2, xmm4
	movapd	xmm4, xmm0
.Lvelc_besseln_23:
	test	r14d, r14d
	jg	.Lvelc_besseln_25
.Lvelc_besseln_26:
	movapd	xmm0, xmm3
	movsd	QWORD PTR 32[rsp], xmm1
	movsd	QWORD PTR 24[rsp], xmm2
	movsd	QWORD PTR 40[rsp], xmm4
	movsd	QWORD PTR 16[rsp], xmm3
	call	j0@PLT
	movsd	xmm3, QWORD PTR 16[rsp]
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm3
	call	j1@PLT
	movsd	QWORD PTR 16[rsp], xmm0
	movsd	xmm0, QWORD PTR 8[rsp]
	call	fabs@PLT
	movq	rbp, xmm0
	movsd	xmm0, QWORD PTR 16[rsp]
	call	fabs@PLT
	movq	xmm7, rbp
	movsd	xmm2, QWORD PTR 24[rsp]
	movsd	xmm1, QWORD PTR 32[rsp]
	comisd	xmm7, xmm0
	jb	.Lvelc_besseln_46
	movsd	xmm0, QWORD PTR 8[rsp]
	movsd	xmm4, QWORD PTR 40[rsp]
	mulsd	xmm0, xmm1
	divsd	xmm0, xmm4
	jmp	.Lvelc_besseln_7
	.p2align 6
.Lvelc_besseln_27:
	sub	r14d, 1
	movapd	xmm4, xmm0
.Lvelc_besseln_24:
	test	r14d, r14d
	jle	.Lvelc_besseln_26
	pxor	xmm0, xmm0
	cvtsi2sd	xmm0, r14d
	addsd	xmm0, xmm0
	mulsd	xmm0, xmm4
	divsd	xmm0, xmm3
	subsd	xmm0, xmm2
	movapd	xmm2, xmm4
	comisd	xmm0, xmm6
	jbe	.Lvelc_besseln_27
	divsd	xmm4, xmm0
	divsd	xmm1, xmm0
	movapd	xmm0, xmm5
	movapd	xmm2, xmm4
	jmp	.Lvelc_besseln_27
.Lvelc_besseln_46:
	movsd	xmm0, QWORD PTR 16[rsp]
	mulsd	xmm0, xmm1
	divsd	xmm0, xmm2
	jmp	.Lvelc_besseln_7
	.size	jn, .-jn
	.section	.text.yn,"ax",@progbits
	.globl	yn
	.type	yn, @function
yn:
	movq	rdx, xmm0
	push	r12
	movapd	xmm2, xmm0
	mov	rcx, rdx
	mov	eax, edx
	push	rbp
	shr	rcx, 32
	neg	eax
	push	rbx
	mov	ebp, ecx
	or	eax, edx
	and	ebp, 2147483647
	shr	eax, 31
	or	eax, ebp
	sub	rsp, 16
	cmp	eax, 2146435072
	ja	.Lvelc_besseln_53
	shr	rcx, 31
	mov	ebx, edi
	je	.Lvelc_besseln_55
	or	edx, ebp
	je	.Lvelc_besseln_56
	pxor	xmm0, xmm0
	divsd	xmm0, xmm0
.Lvelc_besseln_53:
	add	rsp, 16
	pop	rbx
	pop	rbp
	pop	r12
	ret
.Lvelc_besseln_55:
	cmp	ebp, 2146435072
	je	.Lvelc_besseln_71
.Lvelc_besseln_56:
	test	ebx, ebx
	je	.Lvelc_besseln_88
	mov	edi, ebx
	movsd	QWORD PTR [rsp], xmm2
	call	{nm1}
	test	ebx, ebx
	movsd	xmm2, QWORD PTR [rsp]
	mov	r12d, eax
	js	.Lvelc_besseln_58
	xor	ebx, ebx
	test	eax, eax
	je	.Lvelc_besseln_59
.Lvelc_besseln_60:
	cmp	ebp, 1389363199
	jbe	.Lvelc_besseln_61
	mov	edi, r12d
	movsd	QWORD PTR [rsp], xmm2
	call	{phase}
	movsd	xmm2, QWORD PTR [rsp]
	cmp	eax, 1
	movapd	xmm0, xmm2
	je	.Lvelc_besseln_62
	cmp	eax, 2
	je	.Lvelc_besseln_63
	test	eax, eax
	jne	.Lvelc_besseln_64
	call	sin@PLT
	movsd	xmm2, QWORD PTR [rsp]
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm2
	call	cos@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm2, QWORD PTR [rsp]
	xorpd	xmm1, XMMWORD PTR .Lvelc_besseln_C2[rip]
	subsd	xmm1, xmm0
.Lvelc_besseln_65:
	mulsd	xmm1, QWORD PTR .Lvelc_besseln_C3[rip]
	movapd	xmm0, xmm2
	movsd	QWORD PTR [rsp], xmm1
	call	sqrt@PLT
	movsd	xmm1, QWORD PTR [rsp]
	divsd	xmm1, xmm0
	movapd	xmm0, xmm1
.Lvelc_besseln_66:
	test	ebx, ebx
	je	.Lvelc_besseln_53
	xorpd	xmm0, XMMWORD PTR .Lvelc_besseln_C2[rip]
	jmp	.Lvelc_besseln_53
.Lvelc_besseln_88:
	add	rsp, 16
	movapd	xmm0, xmm2
	pop	rbx
	pop	rbp
	pop	r12
	jmp	y0@PLT
.Lvelc_besseln_58:
	and	ebx, 1
	test	eax, eax
	jne	.Lvelc_besseln_60
	test	ebx, ebx
	je	.Lvelc_besseln_59
	movapd	xmm0, xmm2
	call	y1@PLT
	xorpd	xmm0, XMMWORD PTR .Lvelc_besseln_C2[rip]
	jmp	.Lvelc_besseln_53
.Lvelc_besseln_59:
	add	rsp, 16
	movapd	xmm0, xmm2
	pop	rbx
	pop	rbp
	pop	r12
	jmp	y1@PLT
.Lvelc_besseln_62:
	movsd	QWORD PTR [rsp], xmm2
	call	cos@PLT
	movsd	xmm2, QWORD PTR [rsp]
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm2
	call	sin@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm2, QWORD PTR [rsp]
	subsd	xmm1, xmm0
	jmp	.Lvelc_besseln_65
.Lvelc_besseln_63:
	movsd	QWORD PTR 8[rsp], xmm2
	call	sin@PLT
	movsd	xmm2, QWORD PTR 8[rsp]
	movsd	QWORD PTR [rsp], xmm0
	movapd	xmm0, xmm2
	call	cos@PLT
	movsd	xmm1, QWORD PTR [rsp]
	movsd	xmm2, QWORD PTR 8[rsp]
	addsd	xmm1, xmm0
	jmp	.Lvelc_besseln_65
.Lvelc_besseln_64:
	movsd	QWORD PTR [rsp], xmm2
	call	sin@PLT
	movsd	xmm2, QWORD PTR [rsp]
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm2
	call	cos@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm2, QWORD PTR [rsp]
	subsd	xmm1, xmm0
	jmp	.Lvelc_besseln_65
.Lvelc_besseln_61:
	movapd	xmm0, xmm2
	movsd	QWORD PTR [rsp], xmm2
	call	y0@PLT
	movsd	xmm2, QWORD PTR [rsp]
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm2
	call	y1@PLT
	movsd	xmm2, QWORD PTR [rsp]
	movsd	xmm3, QWORD PTR 8[rsp]
	xor	edx, edx
	movdqa	xmm6, xmm0
	shufps	xmm6, xmm6, 85
	movdqa	xmm4, xmm6
	jmp	.Lvelc_besseln_67
	.p2align 6
.Lvelc_besseln_68:
	add	edx, 1
	pxor	xmm1, xmm1
	cvtsi2sd	xmm1, edx
	addsd	xmm1, xmm1
	divsd	xmm1, xmm2
	mulsd	xmm1, xmm0
	subsd	xmm1, xmm3
	movapd	xmm3, xmm0
	movdqa	xmm5, xmm1
	movapd	xmm0, xmm1
	shufps	xmm5, xmm5, 85
	movdqa	xmm4, xmm5
.Lvelc_besseln_67:
	cmp	edx, r12d
	jge	.Lvelc_besseln_66
	movd	eax, xmm4
	cmp	eax, -1048576
	jne	.Lvelc_besseln_68
	jmp	.Lvelc_besseln_66
.Lvelc_besseln_71:
	pxor	xmm0, xmm0
	jmp	.Lvelc_besseln_53
	.size	yn, .-yn
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Lvelc_besseln_C0:
	.long	0
	.long	1072693248
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_besseln_C2:
	.long	0
	.long	-2147483648
	.long	0
	.long	0
	.section	.rodata.cst8
	.align 8
.Lvelc_besseln_C3:
	.long	1346542445
	.long	1071779287
	.align 8
.Lvelc_besseln_C4:
	.long	0
	.long	1071644672
	.align 8
.Lvelc_besseln_C5:
	.long	0
	.long	1073741824
	.align 8
.Lvelc_besseln_C6:
	.long	0
	.long	1104006501
	.align 8
.Lvelc_besseln_C7:
	.long	-17155601
	.long	1082535490
	.align 8
.Lvelc_besseln_C8:
	.long	0
	.long	1596981248
