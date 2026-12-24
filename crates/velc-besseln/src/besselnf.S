	.text
	.section	.text.jnf,"ax",@progbits
	.globl	jnf
	.type	jnf, @function
jnf:
	push	r13
	movd	esi, xmm0
	push	r12
	mov	r13d, esi
	push	rbp
	and	r13d, 2147483647
	push	rbx
	sub	rsp, 40
	cmp	r13d, 2139095040
	ja	.Lvelc_besselnf_1
	mov	ebx, edi
	test	edi, edi
	je	.Lvelc_besselnf_43
	shr	esi, 31
	movss	DWORD PTR 12[rsp], xmm0
	mov	r12d, esi
	call	{nm1}
	test	ebx, ebx
	movss	xmm0, DWORD PTR 12[rsp]
	mov	ebp, eax
	js	.Lvelc_besselnf_44
.Lvelc_besselnf_5:
	test	ebp, ebp
	je	.Lvelc_besselnf_45
	mov	edi, ebx
	mov	esi, r12d
	movss	DWORD PTR 12[rsp], xmm0
	call	{sign}
	movss	xmm0, DWORD PTR 12[rsp]
	mov	ebx, eax
	call	fabsf@PLT
	movaps	xmm3, xmm0
	test	r13d, r13d
	je	.Lvelc_besselnf_28
	cmp	r13d, 2139095040
	je	.Lvelc_besselnf_28
	pxor	xmm6, xmm6
	cvtsi2ss	xmm6, ebp
	comiss	xmm0, xmm6
	ja	.Lvelc_besselnf_46
	cmp	r13d, 897581055
	jbe	.Lvelc_besselnf_47
	movss	xmm5, DWORD PTR .Lvelc_besselnf_C0[rip]
	mov	eax, 1
	movss	xmm8, DWORD PTR .Lvelc_besselnf_C4[rip]
	movss	xmm9, DWORD PTR .Lvelc_besselnf_C5[rip]
	addss	xmm6, xmm5
	divss	xmm8, xmm0
	movaps	xmm7, xmm6
	addss	xmm7, xmm6
	divss	xmm7, xmm0
	movaps	xmm4, xmm7
	movaps	xmm1, xmm7
	movaps	xmm0, xmm7
	addss	xmm4, xmm8
	mulss	xmm1, xmm4
	subss	xmm1, xmm5
	jmp	.Lvelc_besselnf_15
.Lvelc_besselnf_43:
	add	rsp, 40
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	jmp	j0f@PLT
.Lvelc_besselnf_44:
	xorps	xmm0, XMMWORD PTR .Lvelc_besselnf_C2[rip]
	xor	r12d, 1
	jmp	.Lvelc_besselnf_5
.Lvelc_besselnf_45:
	add	rsp, 40
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	jmp	j1f@PLT
.Lvelc_besselnf_46:
	movss	DWORD PTR 12[rsp], xmm0
	call	j0f@PLT
	movss	xmm3, DWORD PTR 12[rsp]
	movss	DWORD PTR 16[rsp], xmm0
	movaps	xmm0, xmm3
	call	j1f@PLT
	movss	xmm3, DWORD PTR 12[rsp]
	movss	xmm2, DWORD PTR 16[rsp]
	xor	eax, eax
	jmp	.Lvelc_besselnf_10
	.p2align 6
.Lvelc_besselnf_11:
	add	eax, 1
	pxor	xmm1, xmm1
	cvtsi2ss	xmm1, eax
	addss	xmm1, xmm1
	divss	xmm1, xmm3
	mulss	xmm1, xmm0
	subss	xmm1, xmm2
	movaps	xmm2, xmm0
	movaps	xmm0, xmm1
.Lvelc_besselnf_10:
	cmp	eax, ebp
	jl	.Lvelc_besselnf_11
	jmp	.Lvelc_besselnf_7
.Lvelc_besselnf_47:
	mov	edi, ebp
	movss	DWORD PTR 12[rsp], xmm0
	call	{tiny}
	movss	xmm3, DWORD PTR 12[rsp]
	mov	edx, 2
	movss	xmm1, DWORD PTR .Lvelc_besselnf_C0[rip]
	mulss	xmm3, DWORD PTR .Lvelc_besselnf_C3[rip]
	add	eax, 1
	movaps	xmm0, xmm3
	jmp	.Lvelc_besselnf_13
	.p2align 5
.Lvelc_besselnf_14:
	mulss	xmm0, xmm3
	pxor	xmm2, xmm2
	cvtsi2ss	xmm2, edx
	add	edx, 1
	mulss	xmm1, xmm2
.Lvelc_besselnf_13:
	cmp	edx, eax
	jle	.Lvelc_besselnf_14
	divss	xmm0, xmm1
	jmp	.Lvelc_besselnf_7
	.p2align 5
.Lvelc_besselnf_16:
	addss	xmm4, xmm8
	movaps	xmm2, xmm1
	add	eax, 1
	mulss	xmm2, xmm4
	subss	xmm2, xmm0
	movaps	xmm0, xmm1
	movaps	xmm1, xmm2
.Lvelc_besselnf_15:
	comiss	xmm9, xmm1
	ja	.Lvelc_besselnf_16
	pxor	xmm1, xmm1
	.p2align 6
.Lvelc_besselnf_17:
	pxor	xmm2, xmm2
	cvtsi2ss	xmm2, eax
	addss	xmm2, xmm6
	addss	xmm2, xmm2
	divss	xmm2, xmm3
	subss	xmm2, xmm1
	movaps	xmm1, xmm5
	divss	xmm1, xmm2
	sub	eax, 1
	jnb	.Lvelc_besselnf_17
	movaps	xmm0, xmm7
	movss	DWORD PTR 20[rsp], xmm6
	movss	DWORD PTR 16[rsp], xmm3
	movss	DWORD PTR 12[rsp], xmm1
	call	fabsf@PLT
	call	logf@PLT
	movss	xmm6, DWORD PTR 20[rsp]
	movss	xmm2, DWORD PTR .Lvelc_besselnf_C6[rip]
	movss	xmm1, DWORD PTR 12[rsp]
	movss	xmm5, DWORD PTR .Lvelc_besselnf_C0[rip]
	mulss	xmm0, xmm6
	movss	xmm3, DWORD PTR 16[rsp]
	movaps	xmm4, xmm5
	comiss	xmm2, xmm0
	movaps	xmm2, xmm1
	ja	.Lvelc_besselnf_18
	jmp	.Lvelc_besselnf_19
	.p2align 6
.Lvelc_besselnf_20:
	pxor	xmm0, xmm0
	cvtsi2ss	xmm0, ebp
	sub	ebp, 1
	addss	xmm0, xmm0
	mulss	xmm0, xmm4
	divss	xmm0, xmm3
	subss	xmm0, xmm2
	movaps	xmm2, xmm4
	movaps	xmm4, xmm0
.Lvelc_besselnf_18:
	test	ebp, ebp
	jg	.Lvelc_besselnf_20
.Lvelc_besselnf_21:
	movaps	xmm0, xmm3
	movss	DWORD PTR 24[rsp], xmm1
	movss	DWORD PTR 20[rsp], xmm2
	movss	DWORD PTR 28[rsp], xmm4
	movss	DWORD PTR 16[rsp], xmm3
	call	j0f@PLT
	movss	xmm3, DWORD PTR 16[rsp]
	movss	DWORD PTR 12[rsp], xmm0
	movaps	xmm0, xmm3
	call	j1f@PLT
	movss	DWORD PTR 16[rsp], xmm0
	movss	xmm0, DWORD PTR 12[rsp]
	call	fabsf@PLT
	movd	ebp, xmm0
	movss	xmm0, DWORD PTR 16[rsp]
	call	fabsf@PLT
	movd	xmm7, ebp
	movss	xmm2, DWORD PTR 20[rsp]
	movss	xmm1, DWORD PTR 24[rsp]
	comiss	xmm7, xmm0
	jb	.Lvelc_besselnf_40
	movss	xmm0, DWORD PTR 12[rsp]
	movss	xmm4, DWORD PTR 28[rsp]
	mulss	xmm0, xmm1
	divss	xmm0, xmm4
	jmp	.Lvelc_besselnf_7
	.p2align 6
.Lvelc_besselnf_22:
	sub	ebp, 1
	movaps	xmm4, xmm0
.Lvelc_besselnf_19:
	test	ebp, ebp
	jle	.Lvelc_besselnf_21
	pxor	xmm0, xmm0
	cvtsi2ss	xmm0, ebp
	addss	xmm0, xmm0
	mulss	xmm0, xmm4
	divss	xmm0, xmm3
	subss	xmm0, xmm2
	comiss	xmm0, DWORD PTR .Lvelc_besselnf_C7[rip]
	movaps	xmm2, xmm4
	jbe	.Lvelc_besselnf_22
	divss	xmm4, xmm0
	divss	xmm1, xmm0
	movaps	xmm0, xmm5
	movaps	xmm2, xmm4
	jmp	.Lvelc_besselnf_22
.Lvelc_besselnf_40:
	movss	xmm0, DWORD PTR 16[rsp]
	mulss	xmm0, xmm1
	divss	xmm0, xmm2
	jmp	.Lvelc_besselnf_7
.Lvelc_besselnf_28:
	pxor	xmm0, xmm0
.Lvelc_besselnf_7:
	test	ebx, ebx
	je	.Lvelc_besselnf_1
	xorps	xmm0, XMMWORD PTR .Lvelc_besselnf_C2[rip]
.Lvelc_besselnf_1:
	add	rsp, 40
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	ret
	.size	jnf, .-jnf
	.section	.text.ynf,"ax",@progbits
	.globl	ynf
	.type	ynf, @function
ynf:
	movd	edx, xmm0
	movaps	xmm2, xmm0
	mov	eax, edx
	and	eax, 2147483647
	cmp	eax, 2139095040
	ja	.Lvelc_besselnf_57
	push	rbp
	push	rbx
	mov	ebx, edi
	sub	rsp, 24
	test	edx, edx
	jns	.Lvelc_besselnf_50
	test	eax, eax
	je	.Lvelc_besselnf_50
	pxor	xmm0, xmm0
	divss	xmm0, xmm0
.Lvelc_besselnf_48:
	add	rsp, 24
	pop	rbx
	pop	rbp
	ret
.Lvelc_besselnf_50:
	cmp	eax, 2139095040
	je	.Lvelc_besselnf_58
	test	ebx, ebx
	je	.Lvelc_besselnf_76
	mov	edi, ebx
	movss	DWORD PTR 8[rsp], xmm2
	call	{nm1}
	mov	esi, ebx
	mov	edi, ebx
	shr	esi, 31
	mov	ebp, eax
	call	{sign}
	movss	xmm2, DWORD PTR 8[rsp]
	test	ebp, ebp
	mov	ebx, eax
	movaps	xmm0, xmm2
	jne	.Lvelc_besselnf_52
	test	eax, eax
	je	.Lvelc_besselnf_53
	call	y1f@PLT
	xorps	xmm0, XMMWORD PTR .Lvelc_besselnf_C2[rip]
	jmp	.Lvelc_besselnf_48
.Lvelc_besselnf_76:
	add	rsp, 24
	movaps	xmm0, xmm2
	pop	rbx
	pop	rbp
	jmp	y0f@PLT
.Lvelc_besselnf_53:
	add	rsp, 24
	pop	rbx
	pop	rbp
	jmp	y1f@PLT
.Lvelc_besselnf_52:
	movss	DWORD PTR 8[rsp], xmm2
	call	y0f@PLT
	movss	xmm2, DWORD PTR 8[rsp]
	movss	DWORD PTR 12[rsp], xmm0
	movaps	xmm0, xmm2
	call	y1f@PLT
	movss	xmm2, DWORD PTR 8[rsp]
	movss	xmm3, DWORD PTR 12[rsp]
	xor	edx, edx
	movd	ecx, xmm0
	jmp	.Lvelc_besselnf_54
	.p2align 6
.Lvelc_besselnf_55:
	add	edx, 1
	pxor	xmm1, xmm1
	cvtsi2ss	xmm1, edx
	addss	xmm1, xmm1
	divss	xmm1, xmm2
	mulss	xmm1, xmm0
	subss	xmm1, xmm3
	movaps	xmm3, xmm0
	movd	ecx, xmm1
	movaps	xmm0, xmm1
.Lvelc_besselnf_54:
	cmp	edx, ebp
	jge	.Lvelc_besselnf_59
	cmp	ecx, -8388608
	jne	.Lvelc_besselnf_55
.Lvelc_besselnf_59:
	test	ebx, ebx
	je	.Lvelc_besselnf_48
	xorps	xmm0, XMMWORD PTR .Lvelc_besselnf_C2[rip]
	jmp	.Lvelc_besselnf_48
.Lvelc_besselnf_57:
	ret
.Lvelc_besselnf_58:
	pxor	xmm0, xmm0
	jmp	.Lvelc_besselnf_48
	.size	ynf, .-ynf
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lvelc_besselnf_C0:
	.long	1065353216
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_besselnf_C2:
	.long	-2147483648
	.long	0
	.long	0
	.long	0
	.section	.rodata.cst4
	.align 4
.Lvelc_besselnf_C3:
	.long	1056964608
	.align 4
.Lvelc_besselnf_C4:
	.long	1073741824
	.align 4
.Lvelc_besselnf_C5:
	.long	1176256512
	.align 4
.Lvelc_besselnf_C6:
	.long	1118925184
	.align 4
.Lvelc_besselnf_C7:
	.long	1568669696
