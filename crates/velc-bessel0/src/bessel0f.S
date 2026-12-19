	.text
	.section	.text..Lvelc_bessel0f_common,"ax",@progbits
	.type	.Lvelc_bessel0f_common, @function
.Lvelc_bessel0f_common:
	push	rbp
	mov	ebp, esi
	push	rbx
	mov	ebx, edi
	sub	rsp, 24
	movss	DWORD PTR [rsp], xmm0
	call	sinf@PLT
	movss	DWORD PTR 4[rsp], xmm0
	movss	xmm0, DWORD PTR [rsp]
	call	cosf@PLT
	movaps	xmm2, xmm0
	test	ebp, ebp
	je	.Lvelc_bessel0f_2
	xorps	xmm2, XMMWORD PTR .Lvelc_bessel0f_C91[rip]
.Lvelc_bessel0f_2:
	movss	xmm1, DWORD PTR 4[rsp]
	addss	xmm1, xmm2
	cmp	ebx, 2130706431
	jbe	.Lvelc_bessel0f_26
.Lvelc_bessel0f_3:
	mulss	xmm1, DWORD PTR .Lvelc_bessel0f_C94[rip]
	movss	xmm0, DWORD PTR [rsp]
	movss	DWORD PTR 4[rsp], xmm1
	call	sqrtf@PLT
	movss	xmm1, DWORD PTR 4[rsp]
	add	rsp, 24
	pop	rbx
	pop	rbp
	divss	xmm1, xmm0
	movaps	xmm0, xmm1
	ret
.Lvelc_bessel0f_26:
	movss	xmm7, DWORD PTR [rsp]
	movss	DWORD PTR 12[rsp], xmm1
	movss	DWORD PTR 8[rsp], xmm2
	movaps	xmm0, xmm7
	addss	xmm0, xmm7
	call	cosf@PLT
	movss	xmm7, DWORD PTR 4[rsp]
	movss	xmm2, DWORD PTR 8[rsp]
	pxor	xmm5, xmm5
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C91[rip]
	movss	xmm1, DWORD PTR 12[rsp]
	movaps	xmm4, xmm7
	xorps	xmm0, xmm3
	mulss	xmm4, xmm2
	comiss	xmm5, xmm4
	ja	.Lvelc_bessel0f_27
	movaps	xmm7, xmm0
	divss	xmm7, xmm1
.Lvelc_bessel0f_6:
	cmp	ebx, 1484783615
	ja	.Lvelc_bessel0f_3
	test	ebp, ebp
	je	.Lvelc_bessel0f_7
	xorps	xmm7, xmm3
.Lvelc_bessel0f_7:
	mov	ebx, DWORD PTR [rsp]
	movss	DWORD PTR 8[rsp], xmm1
	movss	DWORD PTR 4[rsp], xmm7
	and	ebx, 2147483647
	mov	edi, ebx
	call	{band}
	movss	xmm7, DWORD PTR 4[rsp]
	movss	xmm1, DWORD PTR 8[rsp]
	cmp	eax, 3
	je	.Lvelc_bessel0f_10
	cmp	eax, 2
	je	.Lvelc_bessel0f_11
	cmp	eax, 1
	je	.Lvelc_bessel0f_12
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C22[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C23[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C26[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C27[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C28[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C29[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C24[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C25[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C30[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C31[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C32[rip]
	jmp	.Lvelc_bessel0f_8
.Lvelc_bessel0f_27:
	subss	xmm7, xmm2
	movaps	xmm1, xmm0
	divss	xmm1, xmm7
	jmp	.Lvelc_bessel0f_6
.Lvelc_bessel0f_10:
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C0[rip]
	pxor	xmm13, xmm13
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C1[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C4[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C5[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C6[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C7[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C2[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C3[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C8[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C9[rip]
.Lvelc_bessel0f_8:
	movss	xmm6, DWORD PTR [rsp]
	mov	edi, ebx
	movss	DWORD PTR 12[rsp], xmm7
	movaps	xmm4, xmm6
	mulss	xmm4, xmm6
	movss	xmm6, DWORD PTR .Lvelc_bessel0f_C92[rip]
	divss	xmm6, xmm4
	mulss	xmm5, xmm6
	movss	DWORD PTR 8[rsp], xmm6
	addss	xmm5, xmm2
	movaps	xmm4, xmm5
	mulss	xmm4, xmm6
	addss	xmm3, xmm4
	mulss	xmm3, xmm6
	addss	xmm3, xmm0
	movaps	xmm2, xmm3
	mulss	xmm2, xmm6
	addss	xmm2, xmm14
	movaps	xmm0, xmm2
	movaps	xmm2, xmm15
	mulss	xmm2, xmm6
	mulss	xmm0, xmm6
	addss	xmm2, xmm12
	addss	xmm0, xmm13
	mulss	xmm2, xmm6
	addss	xmm2, xmm11
	mulss	xmm2, xmm6
	addss	xmm2, xmm10
	mulss	xmm2, xmm6
	addss	xmm2, xmm9
	mulss	xmm2, xmm6
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C92[rip]
	divss	xmm0, xmm2
	addss	xmm0, DWORD PTR .Lvelc_bessel0f_C92[rip]
	mulss	xmm1, xmm0
	movss	DWORD PTR 4[rsp], xmm1
	call	{band}
	movss	xmm1, DWORD PTR 4[rsp]
	movss	xmm6, DWORD PTR 8[rsp]
	cmp	eax, 3
	movss	xmm7, DWORD PTR 12[rsp]
	je	.Lvelc_bessel0f_13
	cmp	eax, 2
	je	.Lvelc_bessel0f_14
	cmp	eax, 1
	je	.Lvelc_bessel0f_15
	movss	xmm8, DWORD PTR .Lvelc_bessel0f_C67[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C68[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C72[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C73[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C74[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C75[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C69[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C70[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C71[rip]
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C76[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C77[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C78[rip]
	jmp	.Lvelc_bessel0f_9
.Lvelc_bessel0f_11:
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C11[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C12[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C15[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C16[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C17[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C18[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C13[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C14[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C19[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C20[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C21[rip]
	jmp	.Lvelc_bessel0f_8
.Lvelc_bessel0f_12:
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C33[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C34[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C37[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C38[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C39[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C40[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C35[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C36[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C41[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C42[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C43[rip]
	jmp	.Lvelc_bessel0f_8
.Lvelc_bessel0f_13:
	movss	xmm8, DWORD PTR .Lvelc_bessel0f_C44[rip]
	pxor	xmm14, xmm14
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C45[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C49[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C50[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C51[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C52[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C46[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C47[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C48[rip]
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C53[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C54[rip]
.Lvelc_bessel0f_9:
	mulss	xmm5, xmm6
	addss	xmm5, xmm3
	movaps	xmm4, xmm5
	mulss	xmm4, xmm6
	movaps	xmm3, xmm4
	addss	xmm3, xmm2
	mulss	xmm3, xmm6
	addss	xmm3, xmm0
	movaps	xmm2, xmm3
	mulss	xmm2, xmm6
	addss	xmm2, xmm15
	movaps	xmm0, xmm2
	movaps	xmm2, xmm8
	mulss	xmm2, xmm6
	mulss	xmm0, xmm6
	addss	xmm2, xmm13
	addss	xmm0, xmm14
	mulss	xmm2, xmm6
	addss	xmm2, xmm12
	mulss	xmm2, xmm6
	addss	xmm2, xmm11
	mulss	xmm2, xmm6
	addss	xmm2, xmm10
	mulss	xmm2, xmm6
	addss	xmm2, xmm9
	mulss	xmm2, xmm6
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C92[rip]
	divss	xmm0, xmm2
	subss	xmm0, DWORD PTR .Lvelc_bessel0f_C93[rip]
	divss	xmm0, DWORD PTR [rsp]
	mulss	xmm0, xmm7
	subss	xmm1, xmm0
	jmp	.Lvelc_bessel0f_3
.Lvelc_bessel0f_14:
	movss	xmm8, DWORD PTR .Lvelc_bessel0f_C55[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C56[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C60[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C61[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C62[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C63[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C57[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C58[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C59[rip]
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C64[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C65[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C66[rip]
	jmp	.Lvelc_bessel0f_9
.Lvelc_bessel0f_15:
	movss	xmm8, DWORD PTR .Lvelc_bessel0f_C79[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel0f_C80[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel0f_C84[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel0f_C85[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C86[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C87[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel0f_C81[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel0f_C82[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel0f_C83[rip]
	movss	xmm15, DWORD PTR .Lvelc_bessel0f_C88[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel0f_C89[rip]
	movss	xmm14, DWORD PTR .Lvelc_bessel0f_C90[rip]
	jmp	.Lvelc_bessel0f_9
	.size	.Lvelc_bessel0f_common, .-.Lvelc_bessel0f_common
	.section	.text.j0f,"ax",@progbits
	.globl	j0f
	.type	j0f, @function
j0f:
	push	rbp
	movd	ebp, xmm0
	push	rbx
	mov	ebx, ebp
	and	ebx, 2147483647
	sub	rsp, 8
	cmp	ebx, 2139095039
	jbe	.Lvelc_bessel0f_29
	mulss	xmm0, xmm0
	movss	xmm1, DWORD PTR .Lvelc_bessel0f_C92[rip]
	divss	xmm1, xmm0
.Lvelc_bessel0f_28:
	add	rsp, 8
	movaps	xmm0, xmm1
	pop	rbx
	pop	rbp
	ret
.Lvelc_bessel0f_29:
	call	fabsf@PLT
	and	ebp, 1073741824
	jne	.Lvelc_bessel0f_35
	cmp	ebx, 973078527
	ja	.Lvelc_bessel0f_36
	cmp	ebx, 562036735
	jbe	.Lvelc_bessel0f_33
	movss	xmm1, DWORD PTR .Lvelc_bessel0f_C104[rip]
	mulss	xmm1, xmm0
	mulss	xmm0, xmm1
.Lvelc_bessel0f_33:
	movss	xmm1, DWORD PTR .Lvelc_bessel0f_C92[rip]
	subss	xmm1, xmm0
	jmp	.Lvelc_bessel0f_28
.Lvelc_bessel0f_35:
	add	rsp, 8
	mov	edi, ebx
	xor	esi, esi
	pop	rbx
	pop	rbp
	jmp	.Lvelc_bessel0f_common
.Lvelc_bessel0f_36:
	movaps	xmm3, xmm0
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C100[rip]
	movss	xmm1, DWORD PTR .Lvelc_bessel0f_C96[rip]
	mulss	xmm3, xmm0
	movss	xmm4, DWORD PTR .Lvelc_bessel0f_C92[rip]
	mulss	xmm0, DWORD PTR .Lvelc_bessel0f_C95[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C101[rip]
	mulss	xmm1, xmm3
	addss	xmm1, DWORD PTR .Lvelc_bessel0f_C97[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C102[rip]
	mulss	xmm1, xmm3
	subss	xmm1, DWORD PTR .Lvelc_bessel0f_C98[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C103[rip]
	mulss	xmm1, xmm3
	addss	xmm1, DWORD PTR .Lvelc_bessel0f_C99[rip]
	mulss	xmm2, xmm3
	mulss	xmm1, xmm3
	addss	xmm2, xmm4
	divss	xmm1, xmm2
	movaps	xmm2, xmm0
	addss	xmm2, xmm4
	subss	xmm4, xmm0
	mulss	xmm2, xmm4
	mulss	xmm1, xmm3
	addss	xmm1, xmm2
	jmp	.Lvelc_bessel0f_28
	.size	j0f, .-j0f
	.section	.text.y0f,"ax",@progbits
	.globl	y0f
	.type	y0f, @function
y0f:
	movd	edi, xmm0
	test	edi, 2147483647
	je	.Lvelc_bessel0f_47
	test	edi, edi
	js	.Lvelc_bessel0f_48
	movaps	xmm1, xmm0
	cmp	edi, 2139095039
	ja	.Lvelc_bessel0f_49
	cmp	edi, 1073741823
	ja	.Lvelc_bessel0f_50
	sub	rsp, 24
	cmp	edi, 956301311
	ja	.Lvelc_bessel0f_51
	call	logf@PLT
	mulss	xmm0, DWORD PTR .Lvelc_bessel0f_C117[rip]
	subss	xmm0, DWORD PTR .Lvelc_bessel0f_C112[rip]
.Lvelc_bessel0f_37:
	add	rsp, 24
	ret
.Lvelc_bessel0f_47:
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C105[rip]
	pxor	xmm1, xmm1
	divss	xmm0, xmm1
	ret
.Lvelc_bessel0f_48:
	pxor	xmm0, xmm0
	divss	xmm0, xmm0
	ret
.Lvelc_bessel0f_49:
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C92[rip]
	divss	xmm0, xmm1
	ret
.Lvelc_bessel0f_50:
	mov	esi, 1
	jmp	.Lvelc_bessel0f_common
.Lvelc_bessel0f_51:
	movaps	xmm3, xmm0
	movss	xmm2, DWORD PTR .Lvelc_bessel0f_C113[rip]
	mov	DWORD PTR 12[rsp], edi
	mulss	xmm3, xmm0
	movss	xmm0, DWORD PTR .Lvelc_bessel0f_C106[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel0f_C107[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C114[rip]
	mulss	xmm0, xmm3
	subss	xmm0, DWORD PTR .Lvelc_bessel0f_C108[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C115[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel0f_C109[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C116[rip]
	mulss	xmm0, xmm3
	subss	xmm0, DWORD PTR .Lvelc_bessel0f_C110[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel0f_C92[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel0f_C111[rip]
	mulss	xmm0, xmm3
	subss	xmm0, DWORD PTR .Lvelc_bessel0f_C112[rip]
	divss	xmm0, xmm2
	movss	DWORD PTR 4[rsp], xmm0
	movaps	xmm0, xmm1
	call	j0f@PLT
	movss	xmm1, DWORD PTR 12[rsp]
	movss	DWORD PTR 8[rsp], xmm0
	movaps	xmm0, xmm1
	call	logf@PLT
	mulss	xmm0, DWORD PTR 8[rsp]
	mulss	xmm0, DWORD PTR .Lvelc_bessel0f_C117[rip]
	addss	xmm0, DWORD PTR 4[rsp]
	jmp	.Lvelc_bessel0f_37
	.size	y0f, .-y0f
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lvelc_bessel0f_C0:
	.long	1194986426
	.align 4
.Lvelc_bessel0f_C1:
	.long	1206126716
	.align 4
.Lvelc_bessel0f_C2:
	.long	1193186779
	.align 4
.Lvelc_bessel0f_C3:
	.long	1164942315
	.align 4
.Lvelc_bessel0f_C4:
	.long	-979097510
	.align 4
.Lvelc_bessel0f_C5:
	.long	-988064906
	.align 4
.Lvelc_bessel0f_C6:
	.long	-1014986732
	.align 4
.Lvelc_bessel0f_C7:
	.long	-1056878970
	.align 4
.Lvelc_bessel0f_C8:
	.long	-1114636288
	.align 4
.Lvelc_bessel0f_C9:
	.long	1122570648
	.align 4
.Lvelc_bessel0f_C11:
	.long	1159094510
	.align 4
.Lvelc_bessel0f_C12:
	.long	1175872968
	.align 4
.Lvelc_bessel0f_C13:
	.long	1169872836
	.align 4
.Lvelc_bessel0f_C14:
	.long	1149462547
	.align 4
.Lvelc_bessel0f_C15:
	.long	-1012058247
	.align 4
.Lvelc_bessel0f_C16:
	.long	-1012556389
	.align 4
.Lvelc_bessel0f_C17:
	.long	-1031317125
	.align 4
.Lvelc_bessel0f_C18:
	.long	-1065018488
	.align 4
.Lvelc_bessel0f_C19:
	.long	-1114636289
	.align 4
.Lvelc_bessel0f_C20:
	.long	1114833928
	.align 4
.Lvelc_bessel0f_C21:
	.long	-1387739766
	.align 4
.Lvelc_bessel0f_C22:
	.long	1097500058
	.align 4
.Lvelc_bessel0f_C23:
	.long	1125769242
	.align 4
.Lvelc_bessel0f_C24:
	.long	1132936242
	.align 4
.Lvelc_bessel0f_C25:
	.long	1124611312
	.align 4
.Lvelc_bessel0f_C26:
	.long	-1068567539
	.align 4
.Lvelc_bessel0f_C27:
	.long	-1053616330
	.align 4
.Lvelc_bessel0f_C28:
	.long	-1057728609
	.align 4
.Lvelc_bessel0f_C29:
	.long	-1078349364
	.align 4
.Lvelc_bessel0f_C30:
	.long	-1114637550
	.align 4
.Lvelc_bessel0f_C31:
	.long	1102168877
	.align 4
.Lvelc_bessel0f_C32:
	.long	-1279354697
	.align 4
.Lvelc_bessel0f_C33:
	.long	1127060664
	.align 4
.Lvelc_bessel0f_C34:
	.long	1150091238
	.align 4
.Lvelc_bessel0f_C35:
	.long	1150628723
	.align 4
.Lvelc_bessel0f_C36:
	.long	1135919562
	.align 4
.Lvelc_bessel0f_C37:
	.long	-1040476827
	.align 4
.Lvelc_bessel0f_C38:
	.long	-1033350894
	.align 4
.Lvelc_bessel0f_C39:
	.long	-1045448110
	.align 4
.Lvelc_bessel0f_C40:
	.long	-1072026219
	.align 4
.Lvelc_bessel0f_C41:
	.long	-1114636360
	.align 4
.Lvelc_bessel0f_C42:
	.long	1108307092
	.align 4
.Lvelc_bessel0f_C43:
	.long	-1322317797
	.align 4
.Lvelc_bessel0f_C44:
	.long	-928519319
	.align 4
.Lvelc_bessel0f_C45:
	.long	1229796185
	.align 4
.Lvelc_bessel0f_C46:
	.long	1229201108
	.align 4
.Lvelc_bessel0f_C47:
	.long	1208693395
	.align 4
.Lvelc_bessel0f_C48:
	.long	1174213314
	.align 4
.Lvelc_bessel0f_C49:
	.long	1192269472
	.align 4
.Lvelc_bessel0f_C50:
	.long	1175088330
	.align 4
.Lvelc_bessel0f_C51:
	.long	1141599001
	.align 4
.Lvelc_bessel0f_C52:
	.long	1094470291
	.align 4
.Lvelc_bessel0f_C53:
	.long	1033240576
	.align 4
.Lvelc_bessel0f_C54:
	.long	1126418090
	.align 4
.Lvelc_bessel0f_C55:
	.long	-978890050
	.align 4
.Lvelc_bessel0f_C56:
	.long	1192003777
	.align 4
.Lvelc_bessel0f_C57:
	.long	1197322013
	.align 4
.Lvelc_bessel0f_C58:
	.long	1184054932
	.align 4
.Lvelc_bessel0f_C59:
	.long	1157750023
	.align 4
.Lvelc_bessel0f_C60:
	.long	1157152587
	.align 4
.Lvelc_bessel0f_C61:
	.long	1149265869
	.align 4
.Lvelc_bessel0f_C62:
	.long	1124539536
	.align 4
.Lvelc_bessel0f_C63:
	.long	1085980038
	.align 4
.Lvelc_bessel0f_C64:
	.long	1033240575
	.align 4
.Lvelc_bessel0f_C65:
	.long	1118145952
	.align 4
.Lvelc_bessel0f_C66:
	.long	765586553
	.align 4
.Lvelc_bessel0f_C67:
	.long	-1062603944
	.align 4
.Lvelc_bessel0f_C68:
	.long	1129622168
	.align 4
.Lvelc_bessel0f_C69:
	.long	1146928101
	.align 4
.Lvelc_bessel0f_C70:
	.long	1146303017
	.align 4
.Lvelc_bessel0f_C71:
	.long	1132899471
	.align 4
.Lvelc_bessel0f_C72:
	.long	1099040140
	.align 4
.Lvelc_bessel0f_C73:
	.long	1107121265
	.align 4
.Lvelc_bessel0f_C74:
	.long	1097330173
	.align 4
.Lvelc_bessel0f_C75:
	.long	1073726655
	.align 4
.Lvelc_bessel0f_C76:
	.long	1033238058
	.align 4
.Lvelc_bessel0f_C77:
	.long	1106439352
	.align 4
.Lvelc_bessel0f_C78:
	.long	874613211
	.align 4
.Lvelc_bessel0f_C79:
	.long	-1022017703
	.align 4
.Lvelc_bessel0f_C80:
	.long	1159546199
	.align 4
.Lvelc_bessel0f_C81:
	.long	1170858855
	.align 4
.Lvelc_bessel0f_C82:
	.long	1164411487
	.align 4
.Lvelc_bessel0f_C83:
	.long	1144089628
	.align 4
.Lvelc_bessel0f_C84:
	.long	1126611940
	.align 4
.Lvelc_bessel0f_C85:
	.long	1126878943
	.align 4
.Lvelc_bessel0f_C86:
	.long	1110080709
	.align 4
.Lvelc_bessel0f_C87:
	.long	1079379939
	.align 4
.Lvelc_bessel0f_C88:
	.long	1033240432
	.align 4
.Lvelc_bessel0f_C89:
	.long	1111689494
	.align 4
.Lvelc_bessel0f_C90:
	.long	831940635
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_bessel0f_C91:
	.long	-2147483648
	.long	0
	.long	0
	.long	0
	.section	.rodata.cst4
	.align 4
.Lvelc_bessel0f_C92:
	.long	1065353216
	.align 4
.Lvelc_bessel0f_C93:
	.long	1040187392
	.align 4
.Lvelc_bessel0f_C94:
	.long	1058041531
	.align 4
.Lvelc_bessel0f_C95:
	.long	1056964608
	.align 4
.Lvelc_bessel0f_C96:
	.long	-1315000516
	.align 4
.Lvelc_bessel0f_C97:
	.long	905285256
	.align 4
.Lvelc_bessel0f_C98:
	.long	960967982
	.align 4
.Lvelc_bessel0f_C99:
	.long	1015021568
	.align 4
.Lvelc_bessel0f_C100:
	.long	815810024
	.align 4
.Lvelc_bessel0f_C101:
	.long	889838246
	.align 4
.Lvelc_bessel0f_C102:
	.long	955594391
	.align 4
.Lvelc_bessel0f_C103:
	.long	1015015236
	.align 4
.Lvelc_bessel0f_C104:
	.long	1048576000
	.align 4
.Lvelc_bessel0f_C105:
	.long	-1082130432
	.align 4
.Lvelc_bessel0f_C106:
	.long	-1372642837
	.align 4
.Lvelc_bessel0f_C107:
	.long	849871546
	.align 4
.Lvelc_bessel0f_C108:
	.long	914355516
	.align 4
.Lvelc_bessel0f_C109:
	.long	968239721
	.align 4
.Lvelc_bessel0f_C110:
	.long	1013081926
	.align 4
.Lvelc_bessel0f_C111:
	.long	1043654669
	.align 4
.Lvelc_bessel0f_C112:
	.long	1033316021
	.align 4
.Lvelc_bessel0f_C113:
	.long	804421826
	.align 4
.Lvelc_bessel0f_C114:
	.long	881533292
	.align 4
.Lvelc_bessel0f_C115:
	.long	949970400
	.align 4
.Lvelc_bessel0f_C116:
	.long	1011913605
	.align 4
.Lvelc_bessel0f_C117:
	.long	1059256707
