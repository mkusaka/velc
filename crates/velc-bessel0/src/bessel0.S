	.text
	.section	.text.common,"ax",@progbits
	.type	common, @function
common:
	push	rbp
	mov	ebp, esi
	push	rbx
	mov	ebx, edi
	sub	rsp, 40
	movsd	QWORD PTR [rsp], xmm0
	call	sin@PLT
	movsd	QWORD PTR 8[rsp], xmm0
	movsd	xmm0, QWORD PTR [rsp]
	call	cos@PLT
	movapd	xmm2, xmm0
	test	ebp, ebp
	je	.Lvelc_bessel0_2
	xorpd	xmm2, XMMWORD PTR .Lvelc_bessel0_C91[rip]
.Lvelc_bessel0_2:
	movsd	xmm1, QWORD PTR 8[rsp]
	addsd	xmm1, xmm2
	cmp	ebx, 2145386495
	jbe	.Lvelc_bessel0_26
.Lvelc_bessel0_3:
	mulsd	xmm1, QWORD PTR .Lvelc_bessel0_C94[rip]
	movsd	xmm0, QWORD PTR [rsp]
	movsd	QWORD PTR 8[rsp], xmm1
	call	sqrt@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	add	rsp, 40
	pop	rbx
	pop	rbp
	divsd	xmm1, xmm0
	movapd	xmm0, xmm1
	ret
.Lvelc_bessel0_26:
	movsd	xmm7, QWORD PTR [rsp]
	movsd	QWORD PTR 24[rsp], xmm1
	movsd	QWORD PTR 16[rsp], xmm2
	movapd	xmm0, xmm7
	addsd	xmm0, xmm7
	call	cos@PLT
	movsd	xmm7, QWORD PTR 8[rsp]
	movsd	xmm2, QWORD PTR 16[rsp]
	pxor	xmm5, xmm5
	movq	xmm3, QWORD PTR .Lvelc_bessel0_C91[rip]
	movsd	xmm1, QWORD PTR 24[rsp]
	movapd	xmm4, xmm7
	mulsd	xmm4, xmm2
	xorpd	xmm0, xmm3
	comisd	xmm5, xmm4
	ja	.Lvelc_bessel0_27
	movapd	xmm7, xmm0
	divsd	xmm7, xmm1
.Lvelc_bessel0_6:
	cmp	ebx, 1207959551
	ja	.Lvelc_bessel0_3
	test	ebp, ebp
	je	.Lvelc_bessel0_7
	xorpd	xmm7, xmm3
.Lvelc_bessel0_7:
	mov	rbx, QWORD PTR [rsp]
	movsd	QWORD PTR 16[rsp], xmm1
	movsd	QWORD PTR 8[rsp], xmm7
	shr	rbx, 32
	and	ebx, 2147483647
	mov	edi, ebx
	call	{band}
	movsd	xmm7, QWORD PTR 8[rsp]
	movsd	xmm1, QWORD PTR 16[rsp]
	cmp	eax, 3
	je	.Lvelc_bessel0_10
	cmp	eax, 2
	je	.Lvelc_bessel0_11
	cmp	eax, 1
	je	.Lvelc_bessel0_12
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C22[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C23[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C26[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C27[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C28[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C29[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C24[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C25[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C30[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C31[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C32[rip]
	jmp	.Lvelc_bessel0_8
.Lvelc_bessel0_27:
	subsd	xmm7, xmm2
	movapd	xmm1, xmm0
	divsd	xmm1, xmm7
	jmp	.Lvelc_bessel0_6
.Lvelc_bessel0_10:
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C0[rip]
	pxor	xmm13, xmm13
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C1[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C4[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C5[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C6[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C7[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C2[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C3[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C8[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C9[rip]
.Lvelc_bessel0_8:
	movsd	xmm6, QWORD PTR [rsp]
	mov	edi, ebx
	movsd	QWORD PTR 24[rsp], xmm7
	movapd	xmm4, xmm6
	mulsd	xmm4, xmm6
	movsd	xmm6, QWORD PTR .Lvelc_bessel0_C92[rip]
	divsd	xmm6, xmm4
	mulsd	xmm5, xmm6
	movsd	QWORD PTR 16[rsp], xmm6
	addsd	xmm5, xmm2
	movapd	xmm4, xmm5
	mulsd	xmm4, xmm6
	addsd	xmm3, xmm4
	mulsd	xmm3, xmm6
	addsd	xmm3, xmm0
	movapd	xmm2, xmm3
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm14
	movapd	xmm0, xmm2
	movapd	xmm2, xmm15
	mulsd	xmm2, xmm6
	mulsd	xmm0, xmm6
	addsd	xmm2, xmm12
	addsd	xmm0, xmm13
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm11
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm10
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm9
	mulsd	xmm2, xmm6
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C92[rip]
	divsd	xmm0, xmm2
	addsd	xmm0, QWORD PTR .Lvelc_bessel0_C92[rip]
	mulsd	xmm1, xmm0
	movsd	QWORD PTR 8[rsp], xmm1
	call	{band}
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm6, QWORD PTR 16[rsp]
	cmp	eax, 3
	movsd	xmm7, QWORD PTR 24[rsp]
	je	.Lvelc_bessel0_13
	cmp	eax, 2
	je	.Lvelc_bessel0_14
	cmp	eax, 1
	je	.Lvelc_bessel0_15
	movsd	xmm8, QWORD PTR .Lvelc_bessel0_C67[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C68[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C72[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C73[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C74[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C75[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C69[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C70[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C71[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C76[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C77[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C78[rip]
	jmp	.Lvelc_bessel0_9
.Lvelc_bessel0_11:
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C11[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C12[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C15[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C16[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C17[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C18[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C13[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C14[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C19[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C20[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C21[rip]
	jmp	.Lvelc_bessel0_8
.Lvelc_bessel0_12:
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C33[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C34[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C37[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C38[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C39[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C40[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C35[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C36[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C41[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C42[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C43[rip]
	jmp	.Lvelc_bessel0_8
.Lvelc_bessel0_13:
	movsd	xmm8, QWORD PTR .Lvelc_bessel0_C44[rip]
	pxor	xmm14, xmm14
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C45[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C49[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C50[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C51[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C52[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C46[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C47[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C48[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C53[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C54[rip]
.Lvelc_bessel0_9:
	mulsd	xmm5, xmm6
	addsd	xmm5, xmm3
	movapd	xmm4, xmm5
	mulsd	xmm4, xmm6
	movapd	xmm3, xmm4
	addsd	xmm3, xmm2
	mulsd	xmm3, xmm6
	addsd	xmm3, xmm0
	movapd	xmm2, xmm3
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm15
	movapd	xmm0, xmm2
	movapd	xmm2, xmm8
	mulsd	xmm2, xmm6
	mulsd	xmm0, xmm6
	addsd	xmm2, xmm13
	addsd	xmm0, xmm14
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm12
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm11
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm10
	mulsd	xmm2, xmm6
	addsd	xmm2, xmm9
	mulsd	xmm2, xmm6
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C92[rip]
	divsd	xmm0, xmm2
	subsd	xmm0, QWORD PTR .Lvelc_bessel0_C93[rip]
	divsd	xmm0, QWORD PTR [rsp]
	mulsd	xmm0, xmm7
	subsd	xmm1, xmm0
	jmp	.Lvelc_bessel0_3
.Lvelc_bessel0_14:
	movsd	xmm8, QWORD PTR .Lvelc_bessel0_C55[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C56[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C60[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C61[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C62[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C63[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C57[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C58[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C59[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C64[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C65[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C66[rip]
	jmp	.Lvelc_bessel0_9
.Lvelc_bessel0_15:
	movsd	xmm8, QWORD PTR .Lvelc_bessel0_C79[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel0_C80[rip]
	movsd	xmm5, QWORD PTR .Lvelc_bessel0_C84[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel0_C85[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C86[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C87[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel0_C81[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel0_C82[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel0_C83[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel0_C88[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel0_C89[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel0_C90[rip]
	jmp	.Lvelc_bessel0_9
	.size	common, .-common
	.section	.text.j0,"ax",@progbits
	.globl	j0
	.type	j0, @function
j0:
	push	rbp
	movq	rbp, xmm0
	push	rbx
	shr	rbp, 32
	mov	ebx, ebp
	and	ebx, 2147483647
	sub	rsp, 8
	cmp	ebx, 2146435071
	jbe	.Lvelc_bessel0_29
	mulsd	xmm0, xmm0
	movsd	xmm1, QWORD PTR .Lvelc_bessel0_C92[rip]
	divsd	xmm1, xmm0
.Lvelc_bessel0_28:
	add	rsp, 8
	movapd	xmm0, xmm1
	pop	rbx
	pop	rbp
	ret
.Lvelc_bessel0_29:
	call	fabs@PLT
	test	ebp, 1073741824
	jne	.Lvelc_bessel0_35
	cmp	ebx, 1059061759
	ja	.Lvelc_bessel0_36
	cmp	ebx, 939524095
	jbe	.Lvelc_bessel0_33
	movsd	xmm1, QWORD PTR .Lvelc_bessel0_C104[rip]
	mulsd	xmm1, xmm0
	mulsd	xmm0, xmm1
.Lvelc_bessel0_33:
	movsd	xmm1, QWORD PTR .Lvelc_bessel0_C92[rip]
	subsd	xmm1, xmm0
	jmp	.Lvelc_bessel0_28
.Lvelc_bessel0_35:
	add	rsp, 8
	mov	edi, ebx
	xor	esi, esi
	pop	rbx
	pop	rbp
	jmp	common
.Lvelc_bessel0_36:
	movapd	xmm3, xmm0
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C100[rip]
	movsd	xmm1, QWORD PTR .Lvelc_bessel0_C96[rip]
	mulsd	xmm3, xmm0
	movsd	xmm4, QWORD PTR .Lvelc_bessel0_C92[rip]
	mulsd	xmm0, QWORD PTR .Lvelc_bessel0_C95[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C101[rip]
	mulsd	xmm1, xmm3
	addsd	xmm1, QWORD PTR .Lvelc_bessel0_C97[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C102[rip]
	mulsd	xmm1, xmm3
	subsd	xmm1, QWORD PTR .Lvelc_bessel0_C98[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C103[rip]
	mulsd	xmm1, xmm3
	addsd	xmm1, QWORD PTR .Lvelc_bessel0_C99[rip]
	mulsd	xmm2, xmm3
	mulsd	xmm1, xmm3
	addsd	xmm2, xmm4
	divsd	xmm1, xmm2
	movapd	xmm2, xmm0
	addsd	xmm2, xmm4
	subsd	xmm4, xmm0
	mulsd	xmm2, xmm4
	mulsd	xmm1, xmm3
	addsd	xmm1, xmm2
	jmp	.Lvelc_bessel0_28
	.size	j0, .-j0
	.section	.text.y0,"ax",@progbits
	.globl	y0
	.type	y0, @function
y0:
	movq	rdx, xmm0
	mov	rax, rdx
	shr	rax, 32
	lea	ecx, [rax+rax]
	or	ecx, edx
	je	.Lvelc_bessel0_47
	test	eax, eax
	js	.Lvelc_bessel0_48
	movapd	xmm1, xmm0
	cmp	rax, 2146435071
	ja	.Lvelc_bessel0_49
	cmp	rax, 1073741823
	ja	.Lvelc_bessel0_50
	sub	rsp, 40
	cmp	rax, 1044381695
	ja	.Lvelc_bessel0_51
	call	log@PLT
	mulsd	xmm0, QWORD PTR .Lvelc_bessel0_C117[rip]
	subsd	xmm0, QWORD PTR .Lvelc_bessel0_C112[rip]
.Lvelc_bessel0_37:
	add	rsp, 40
	ret
.Lvelc_bessel0_47:
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C105[rip]
	pxor	xmm1, xmm1
	divsd	xmm0, xmm1
	ret
.Lvelc_bessel0_48:
	pxor	xmm0, xmm0
	divsd	xmm0, xmm0
	ret
.Lvelc_bessel0_49:
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C92[rip]
	divsd	xmm0, xmm1
	ret
.Lvelc_bessel0_50:
	mov	edi, eax
	mov	esi, 1
	jmp	common
.Lvelc_bessel0_51:
	movapd	xmm3, xmm0
	movsd	xmm2, QWORD PTR .Lvelc_bessel0_C113[rip]
	mov	QWORD PTR 24[rsp], rdx
	mulsd	xmm3, xmm0
	movsd	xmm0, QWORD PTR .Lvelc_bessel0_C106[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel0_C107[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C114[rip]
	mulsd	xmm0, xmm3
	subsd	xmm0, QWORD PTR .Lvelc_bessel0_C108[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C115[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel0_C109[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C116[rip]
	mulsd	xmm0, xmm3
	subsd	xmm0, QWORD PTR .Lvelc_bessel0_C110[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel0_C92[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel0_C111[rip]
	mulsd	xmm0, xmm3
	subsd	xmm0, QWORD PTR .Lvelc_bessel0_C112[rip]
	divsd	xmm0, xmm2
	movsd	QWORD PTR 8[rsp], xmm0
	movapd	xmm0, xmm1
	call	j0@PLT
	movsd	xmm1, QWORD PTR 24[rsp]
	movsd	QWORD PTR 16[rsp], xmm0
	movapd	xmm0, xmm1
	call	log@PLT
	mulsd	xmm0, QWORD PTR 16[rsp]
	mulsd	xmm0, QWORD PTR .Lvelc_bessel0_C117[rip]
	addsd	xmm0, QWORD PTR 8[rsp]
	jmp	.Lvelc_bessel0_37
	.size	y0, .-y0
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Lvelc_bessel0_C0:
	.long	1328302556
	.long	1088897399
	.align 8
.Lvelc_bessel0_C1:
	.long	-1885361731
	.long	1090289935
	.align 8
.Lvelc_bessel0_C2:
	.long	1857466463
	.long	1088672443
	.align 8
.Lvelc_bessel0_C3:
	.long	1348036920
	.long	1085141885
	.align 8
.Lvelc_bessel0_C4:
	.long	919364669
	.long	-1061911285
	.align 8
.Lvelc_bessel0_C5:
	.long	-850539780
	.long	-1063032210
	.align 8
.Lvelc_bessel0_C6:
	.long	2065295459
	.long	-1066397438
	.align 8
.Lvelc_bessel0_C7:
	.long	-1269848199
	.long	-1071633968
	.align 8
.Lvelc_bessel0_C8:
	.long	-718
	.long	-1078853633
	.align 8
.Lvelc_bessel0_C9:
	.long	128542545
	.long	1079845427
	.align 8
.Lvelc_bessel0_C11:
	.long	-955520924
	.long	1084410909
	.align 8
.Lvelc_bessel0_C12:
	.long	-92865992
	.long	1086508216
	.align 8
.Lvelc_bessel0_C13:
	.long	-1883366048
	.long	1085758200
	.align 8
.Lvelc_bessel0_C14:
	.long	1551771748
	.long	1083206914
	.align 8
.Lvelc_bessel0_C15:
	.long	681806807
	.long	-1066031377
	.align 8
.Lvelc_bessel0_C16:
	.long	1732430947
	.long	-1066093645
	.align 8
.Lvelc_bessel0_C17:
	.long	1518147459
	.long	-1068438737
	.align 8
.Lvelc_bessel0_C18:
	.long	-116626497
	.long	-1072651408
	.align 8
.Lvelc_bessel0_C19:
	.long	-426050618
	.long	-1078853633
	.align 8
.Lvelc_bessel0_C20:
	.long	211338718
	.long	1078878337
	.align 8
.Lvelc_bessel0_C21:
	.long	1206162892
	.long	-1112991567
	.align 8
.Lvelc_bessel0_C22:
	.long	1144592393
	.long	1076711603
	.align 8
.Lvelc_bessel0_C23:
	.long	985070335
	.long	1080245251
	.align 8
.Lvelc_bessel0_C24:
	.long	1122633627
	.long	1081141126
	.align 8
.Lvelc_bessel0_C25:
	.long	250120079
	.long	1080100510
	.align 8
.Lvelc_bessel0_C26:
	.long	-1349523697
	.long	-1073095039
	.align 8
.Lvelc_bessel0_C27:
	.long	-987471101
	.long	-1071226138
	.align 8
.Lvelc_bessel0_C28:
	.long	-307255309
	.long	-1071740173
	.align 8
.Lvelc_bessel0_C29:
	.long	-1977309117
	.long	-1074317767
	.align 8
.Lvelc_bessel0_C30:
	.long	1230904898
	.long	-1078853790
	.align 8
.Lvelc_bessel0_C31:
	.long	-1869915815
	.long	1077295205
	.align 8
.Lvelc_bessel0_C32:
	.long	-383319443
	.long	-1099443434
	.align 8
.Lvelc_bessel0_C33:
	.long	-63467391
	.long	1080406678
	.align 8
.Lvelc_bessel0_C34:
	.long	-1195140226
	.long	1083285500
	.align 8
.Lvelc_bessel0_C35:
	.long	1829790166
	.long	1083352686
	.align 8
.Lvelc_bessel0_C36:
	.long	1179286542
	.long	1081514041
	.align 8
.Lvelc_bessel0_C37:
	.long	-1466771441
	.long	-1069583700
	.align 8
.Lvelc_bessel0_C38:
	.long	1107958341
	.long	-1068692958
	.align 8
.Lvelc_bessel0_C39:
	.long	1287212564
	.long	-1070205110
	.align 8
.Lvelc_bessel0_C40:
	.long	-1364950924
	.long	-1073527374
	.align 8
.Lvelc_bessel0_C41:
	.long	-138354101
	.long	-1078853642
	.align 8
.Lvelc_bessel0_C42:
	.long	-2079883821
	.long	1078062482
	.align 8
.Lvelc_bessel0_C43:
	.long	1877060230
	.long	-1104813821
	.align 8
.Lvelc_bessel0_C44:
	.long	747974853
	.long	-1055589011
	.align 8
.Lvelc_bessel0_C45:
	.long	685640509
	.long	1093248619
	.align 8
.Lvelc_bessel0_C46:
	.long	-2086327485
	.long	1093174234
	.align 8
.Lvelc_bessel0_C47:
	.long	1423150143
	.long	1090610770
	.align 8
.Lvelc_bessel0_C48:
	.long	1315636579
	.long	1086300760
	.align 8
.Lvelc_bessel0_C49:
	.long	244323686
	.long	1088557780
	.align 8
.Lvelc_bessel0_C50:
	.long	1041822829
	.long	1086410137
	.align 8
.Lvelc_bessel0_C51:
	.long	355473445
	.long	1082223971
	.align 8
.Lvelc_bessel0_C52:
	.long	1538471126
	.long	1076332882
	.align 8
.Lvelc_bessel0_C53:
	.long	-468
	.long	1068679167
	.align 8
.Lvelc_bessel0_C54:
	.long	911948220
	.long	1080326357
	.align 8
.Lvelc_bessel0_C55:
	.long	-1092893175
	.long	-1061885353
	.align 8
.Lvelc_bessel0_C56:
	.long	528110752
	.long	1088524568
	.align 8
.Lvelc_bessel0_C57:
	.long	-1746918542
	.long	1089189347
	.align 8
.Lvelc_bessel0_C58:
	.long	2069438061
	.long	1087530962
	.align 8
.Lvelc_bessel0_C59:
	.long	-635322162
	.long	1084242848
	.align 8
.Lvelc_bessel0_C60:
	.long	1405543334
	.long	1084168169
	.align 8
.Lvelc_bessel0_C61:
	.long	-1647786879
	.long	1083182329
	.align 8
.Lvelc_bessel0_C62:
	.long	176654569
	.long	1080091538
	.align 8
.Lvelc_bessel0_C63:
	.long	-1181401645
	.long	1075271600
	.align 8
.Lvelc_bessel0_C64:
	.long	-781012916
	.long	1068679167
	.align 8
.Lvelc_bessel0_C65:
	.long	-77720253
	.long	1079292339
	.align 8
.Lvelc_bessel0_C66:
	.long	701271257
	.long	1035222415
	.align 8
.Lvelc_bessel0_C67:
	.long	-122476239
	.long	-1072349590
	.align 8
.Lvelc_bessel0_C68:
	.long	234885989
	.long	1080726867
	.align 8
.Lvelc_bessel0_C69:
	.long	-1671642604
	.long	1082890108
	.align 8
.Lvelc_bessel0_C70:
	.long	582205218
	.long	1082811973
	.align 8
.Lvelc_bessel0_C71:
	.long	-456045760
	.long	1081136529
	.align 8
.Lvelc_bessel0_C72:
	.long	1904298932
	.long	1076904113
	.align 8
.Lvelc_bessel0_C73:
	.long	704371786
	.long	1077914254
	.align 8
.Lvelc_bessel0_C74:
	.long	-1426493467
	.long	1076690367
	.align 8
.Lvelc_bessel0_C75:
	.long	-416843876
	.long	1073739927
	.align 8
.Lvelc_bessel0_C76:
	.long	1049116212
	.long	1068678853
	.align 8
.Lvelc_bessel0_C77:
	.long	-138380563
	.long	1077829014
	.align 8
.Lvelc_bessel0_C78:
	.long	1425501147
	.long	1048850747
	.align 8
.Lvelc_bessel0_C79:
	.long	538768399
	.long	-1067276309
	.align 8
.Lvelc_bessel0_C80:
	.long	-649088576
	.long	1084467370
	.align 8
.Lvelc_bessel0_C81:
	.long	-674797016
	.long	1085881452
	.align 8
.Lvelc_bessel0_C82:
	.long	-464651165
	.long	1085075531
	.align 8
.Lvelc_bessel0_C83:
	.long	-2041295181
	.long	1082535299
	.align 8
.Lvelc_bessel0_C84:
	.long	-2114313760
	.long	1080350588
	.align 8
.Lvelc_bessel0_C85:
	.long	-497091297
	.long	1080383963
	.align 8
.Lvelc_bessel0_C86:
	.long	-1775391011
	.long	1078284184
	.align 8
.Lvelc_bessel0_C87:
	.long	1628740853
	.long	1074446588
	.align 8
.Lvelc_bessel0_C88:
	.long	244123714
	.long	1068679150
	.align 8
.Lvelc_bessel0_C89:
	.long	-1075625050
	.long	1078485282
	.align 8
.Lvelc_bessel0_C90:
	.long	1792985986
	.long	1043516675
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_bessel0_C91:
	.long	0
	.long	-2147483648
	.long	0
	.long	0
	.section	.rodata.cst8
	.align 8
.Lvelc_bessel0_C92:
	.long	0
	.long	1072693248
	.align 8
.Lvelc_bessel0_C93:
	.long	0
	.long	1069547520
	.align 8
.Lvelc_bessel0_C94:
	.long	1346542445
	.long	1071779287
	.align 8
.Lvelc_bessel0_C95:
	.long	0
	.long	1071644672
	.align 8
.Lvelc_bessel0_C96:
	.long	1943420878
	.long	-1103899161
	.align 8
.Lvelc_bessel0_C97:
	.long	206584089
	.long	1052684753
	.align 8
.Lvelc_bessel0_C98:
	.long	-1239759127
	.long	1059645093
	.align 8
.Lvelc_bessel0_C99:
	.long	-3
	.long	1066401791
	.align 8
.Lvelc_bessel0_C100:
	.long	-193700465
	.long	1041500348
	.align 8
.Lvelc_bessel0_C101:
	.long	-830155351
	.long	1050753876
	.align 8
.Lvelc_bessel0_C102:
	.long	-581444620
	.long	1058973394
	.align 8
.Lvelc_bessel0_C103:
	.long	-2100772188
	.long	1066401000
	.align 8
.Lvelc_bessel0_C104:
	.long	0
	.long	1070596096
	.align 8
.Lvelc_bessel0_C105:
	.long	0
	.long	-1074790400
	.align 8
.Lvelc_bessel0_C106:
	.long	1765782472
	.long	-1111104451
	.align 8
.Lvelc_bessel0_C107:
	.long	995011540
	.long	1045758039
	.align 8
.Lvelc_bessel0_C108:
	.long	1943166125
	.long	1053818535
	.align 8
.Lvelc_bessel0_C109:
	.long	548576107
	.long	1060554061
	.align 8
.Lvelc_bessel0_C110:
	.long	-1318258025
	.long	1066159336
	.align 8
.Lvelc_bessel0_C111:
	.long	-1645616132
	.long	1069980929
	.align 8
.Lvelc_bessel0_C112:
	.long	-1714696161
	.long	1068688598
	.align 8
.Lvelc_bessel0_C113:
	.long	1003936239
	.long	1040076824
	.align 8
.Lvelc_bessel0_C114:
	.long	2146566909
	.long	1049715757
	.align 8
.Lvelc_bessel0_C115:
	.long	-176634175
	.long	1058270395
	.align 8
.Lvelc_bessel0_C116:
	.long	-1849047270
	.long	1066013296
	.align 8
.Lvelc_bessel0_C117:
	.long	1841940611
	.long	1071931184
