	.text
	.section	.text..Lvelc_bessel1_common,"ax",@progbits
	.type	.Lvelc_bessel1_common, @function
.Lvelc_bessel1_common:
	push	r12
	mov	r12d, esi
	push	rbp
	mov	ebp, edi
	push	rbx
	mov	ebx, edx
	sub	rsp, 32
	movsd	QWORD PTR [rsp], xmm0
	call	sin@PLT
	movapd	xmm1, xmm0
	test	r12d, r12d
	je	.Lvelc_bessel1_2
	xorpd	xmm1, XMMWORD PTR .Lvelc_bessel1_C91[rip]
.Lvelc_bessel1_2:
	movsd	xmm0, QWORD PTR [rsp]
	movsd	QWORD PTR 8[rsp], xmm1
	call	cos@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	movapd	xmm2, xmm1
	subsd	xmm2, xmm0
	cmp	ebp, 2145386495
	jbe	.Lvelc_bessel1_26
.Lvelc_bessel1_3:
	mov	esi, ebx
	movq	rdi, xmm2
	call	{sign}
	movsd	xmm0, QWORD PTR [rsp]
	movq	xmm1, rax
	mulsd	xmm1, QWORD PTR .Lvelc_bessel1_C94[rip]
	movsd	QWORD PTR 8[rsp], xmm1
	call	sqrt@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	add	rsp, 32
	pop	rbx
	pop	rbp
	divsd	xmm1, xmm0
	pop	r12
	movapd	xmm0, xmm1
	ret
.Lvelc_bessel1_26:
	movsd	xmm6, QWORD PTR [rsp]
	movsd	QWORD PTR 24[rsp], xmm0
	movsd	QWORD PTR 16[rsp], xmm2
	movapd	xmm0, xmm6
	addsd	xmm0, xmm6
	call	cos@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	pxor	xmm4, xmm4
	movsd	xmm3, QWORD PTR 24[rsp]
	movsd	xmm2, QWORD PTR 16[rsp]
	movapd	xmm5, xmm1
	mulsd	xmm5, xmm3
	comisd	xmm5, xmm4
	jbe	.Lvelc_bessel1_23
	xorpd	xmm1, XMMWORD PTR .Lvelc_bessel1_C91[rip]
	movapd	xmm2, xmm0
	subsd	xmm1, xmm3
	divsd	xmm2, xmm1
.Lvelc_bessel1_6:
	cmp	ebp, 1207959551
	ja	.Lvelc_bessel1_3
	test	r12d, r12d
	je	.Lvelc_bessel1_7
	xorpd	xmm1, XMMWORD PTR .Lvelc_bessel1_C91[rip]
.Lvelc_bessel1_7:
	mov	rbp, QWORD PTR [rsp]
	movsd	QWORD PTR 16[rsp], xmm2
	movsd	QWORD PTR 8[rsp], xmm1
	shr	rbp, 32
	and	ebp, 2147483647
	mov	edi, ebp
	call	{band}
	movsd	xmm1, QWORD PTR 8[rsp]
	movsd	xmm2, QWORD PTR 16[rsp]
	cmp	eax, 3
	je	.Lvelc_bessel1_10
	cmp	eax, 2
	je	.Lvelc_bessel1_11
	cmp	eax, 1
	je	.Lvelc_bessel1_12
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C22[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C23[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C26[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C27[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C28[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C29[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C24[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C25[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C30[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C31[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C32[rip]
	jmp	.Lvelc_bessel1_8
.Lvelc_bessel1_23:
	movapd	xmm1, xmm0
	divsd	xmm1, xmm2
	jmp	.Lvelc_bessel1_6
.Lvelc_bessel1_10:
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C0[rip]
	pxor	xmm13, xmm13
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C1[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C4[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C5[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C6[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C7[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C2[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C3[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C8[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C9[rip]
.Lvelc_bessel1_8:
	movsd	xmm7, QWORD PTR [rsp]
	mov	edi, ebp
	movsd	QWORD PTR 16[rsp], xmm1
	movsd	xmm8, QWORD PTR .Lvelc_bessel1_C92[rip]
	movapd	xmm5, xmm7
	mulsd	xmm5, xmm7
	movapd	xmm7, xmm8
	divsd	xmm7, xmm5
	mulsd	xmm6, xmm7
	movsd	QWORD PTR 8[rsp], xmm7
	addsd	xmm6, xmm3
	movapd	xmm5, xmm6
	mulsd	xmm5, xmm7
	addsd	xmm4, xmm5
	mulsd	xmm4, xmm7
	addsd	xmm4, xmm0
	movapd	xmm3, xmm4
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm14
	movapd	xmm0, xmm3
	movapd	xmm3, xmm15
	mulsd	xmm3, xmm7
	mulsd	xmm0, xmm7
	addsd	xmm3, xmm12
	addsd	xmm0, xmm13
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm11
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm10
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm9
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm8
	divsd	xmm0, xmm3
	addsd	xmm0, xmm8
	mulsd	xmm0, xmm2
	movq	r12, xmm0
	call	{band}
	movsd	xmm7, QWORD PTR 8[rsp]
	movsd	xmm8, QWORD PTR .Lvelc_bessel1_C92[rip]
	cmp	eax, 3
	movsd	xmm1, QWORD PTR 16[rsp]
	je	.Lvelc_bessel1_13
	cmp	eax, 2
	je	.Lvelc_bessel1_14
	cmp	eax, 1
	je	.Lvelc_bessel1_15
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C67[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C68[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C72[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C73[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C74[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel1_C75[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C69[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C70[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C71[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C76[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C77[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C78[rip]
	jmp	.Lvelc_bessel1_9
.Lvelc_bessel1_11:
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C11[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C12[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C15[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C16[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C17[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C18[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C13[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C14[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C19[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C20[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C21[rip]
	jmp	.Lvelc_bessel1_8
.Lvelc_bessel1_12:
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C33[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C34[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C37[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C38[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C39[rip]
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C40[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C35[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C36[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C41[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C42[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C43[rip]
	jmp	.Lvelc_bessel1_8
.Lvelc_bessel1_13:
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C44[rip]
	pxor	xmm14, xmm14
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C45[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C49[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C50[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C51[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel1_C52[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C46[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C47[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C48[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C53[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C54[rip]
.Lvelc_bessel1_9:
	mulsd	xmm6, xmm7
	addsd	xmm6, xmm4
	movapd	xmm5, xmm6
	mulsd	xmm5, xmm7
	movapd	xmm4, xmm5
	addsd	xmm4, xmm3
	mulsd	xmm4, xmm7
	addsd	xmm4, xmm2
	movapd	xmm3, xmm4
	mulsd	xmm3, xmm7
	movapd	xmm2, xmm3
	movapd	xmm3, xmm0
	mulsd	xmm3, xmm7
	addsd	xmm2, xmm15
	mulsd	xmm2, xmm7
	addsd	xmm3, xmm13
	mulsd	xmm3, xmm7
	addsd	xmm2, xmm14
	addsd	xmm3, xmm12
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm11
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm10
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm9
	mulsd	xmm3, xmm7
	addsd	xmm3, xmm8
	divsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C93[rip]
	divsd	xmm2, QWORD PTR [rsp]
	mulsd	xmm1, xmm2
	movq	xmm2, r12
	subsd	xmm2, xmm1
	jmp	.Lvelc_bessel1_3
.Lvelc_bessel1_14:
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C55[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C56[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C60[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C61[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C62[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel1_C63[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C57[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C58[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C59[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C64[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C65[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C66[rip]
	jmp	.Lvelc_bessel1_9
.Lvelc_bessel1_15:
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C79[rip]
	movsd	xmm13, QWORD PTR .Lvelc_bessel1_C80[rip]
	movsd	xmm6, QWORD PTR .Lvelc_bessel1_C84[rip]
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C85[rip]
	movsd	xmm3, QWORD PTR .Lvelc_bessel1_C86[rip]
	movsd	xmm2, QWORD PTR .Lvelc_bessel1_C87[rip]
	movsd	xmm12, QWORD PTR .Lvelc_bessel1_C81[rip]
	movsd	xmm11, QWORD PTR .Lvelc_bessel1_C82[rip]
	movsd	xmm10, QWORD PTR .Lvelc_bessel1_C83[rip]
	movsd	xmm15, QWORD PTR .Lvelc_bessel1_C88[rip]
	movsd	xmm9, QWORD PTR .Lvelc_bessel1_C89[rip]
	movsd	xmm14, QWORD PTR .Lvelc_bessel1_C90[rip]
	jmp	.Lvelc_bessel1_9
	.size	.Lvelc_bessel1_common, .-.Lvelc_bessel1_common
	.section	.text.j1,"ax",@progbits
	.globl	j1
	.type	j1, @function
j1:
	push	rbp
	push	rbx
	movq	rbx, xmm0
	shr	rbx, 32
	mov	ebp, ebx
	and	ebp, 2147483647
	sub	rsp, 8
	cmp	ebp, 2146435071
	ja	.Lvelc_bessel1_34
	test	ebx, 1073741824
	jne	.Lvelc_bessel1_35
	movapd	xmm1, xmm0
	cmp	ebp, 939524095
	jbe	.Lvelc_bessel1_31
	movapd	xmm3, xmm0
	movsd	xmm2, QWORD PTR .Lvelc_bessel1_C99[rip]
	movsd	xmm1, QWORD PTR .Lvelc_bessel1_C95[rip]
	mulsd	xmm3, xmm0
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C100[rip]
	mulsd	xmm1, xmm3
	subsd	xmm1, QWORD PTR .Lvelc_bessel1_C96[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C101[rip]
	mulsd	xmm1, xmm3
	addsd	xmm1, QWORD PTR .Lvelc_bessel1_C97[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C102[rip]
	mulsd	xmm1, xmm3
	subsd	xmm1, QWORD PTR .Lvelc_bessel1_C98[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C103[rip]
	mulsd	xmm1, xmm3
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C92[rip]
	divsd	xmm1, xmm2
.Lvelc_bessel1_31:
	addsd	xmm1, QWORD PTR .Lvelc_bessel1_C104[rip]
	mulsd	xmm0, xmm1
.Lvelc_bessel1_27:
	add	rsp, 8
	pop	rbx
	pop	rbp
	ret
.Lvelc_bessel1_34:
	movapd	xmm1, xmm0
	mulsd	xmm1, xmm0
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C92[rip]
	divsd	xmm0, xmm1
	jmp	.Lvelc_bessel1_27
.Lvelc_bessel1_35:
	call	fabs@PLT
	mov	edx, ebx
	add	rsp, 8
	mov	edi, ebp
	pop	rbx
	shr	edx, 31
	xor	esi, esi
	pop	rbp
	jmp	.Lvelc_bessel1_common
	.size	j1, .-j1
	.section	.text.y1,"ax",@progbits
	.globl	y1
	.type	y1, @function
y1:
	movq	rdx, xmm0
	mov	rax, rdx
	shr	rax, 32
	lea	ecx, [rax+rax]
	or	ecx, edx
	je	.Lvelc_bessel1_46
	test	eax, eax
	js	.Lvelc_bessel1_47
	movapd	xmm1, xmm0
	cmp	rax, 2146435071
	ja	.Lvelc_bessel1_48
	cmp	rax, 1073741823
	ja	.Lvelc_bessel1_49
	cmp	rax, 1016070143
	ja	.Lvelc_bessel1_42
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C106[rip]
	divsd	xmm0, xmm1
	ret
.Lvelc_bessel1_46:
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C105[rip]
	pxor	xmm1, xmm1
	divsd	xmm0, xmm1
	ret
.Lvelc_bessel1_47:
	pxor	xmm0, xmm0
	divsd	xmm0, xmm0
	ret
.Lvelc_bessel1_48:
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C92[rip]
	divsd	xmm0, xmm1
	ret
.Lvelc_bessel1_49:
	mov	edi, eax
	xor	edx, edx
	mov	esi, 1
	jmp	.Lvelc_bessel1_common
.Lvelc_bessel1_42:
	movapd	xmm3, xmm0
	sub	rsp, 40
	movsd	xmm2, QWORD PTR .Lvelc_bessel1_C107[rip]
	mulsd	xmm3, xmm0
	movsd	xmm0, QWORD PTR .Lvelc_bessel1_C112[rip]
	mov	QWORD PTR 24[rsp], rdx
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel1_C113[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C108[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel1_C114[rip]
	mulsd	xmm2, xmm3
	subsd	xmm2, QWORD PTR .Lvelc_bessel1_C109[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel1_C115[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Lvelc_bessel1_C110[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel1_C116[rip]
	mulsd	xmm2, xmm3
	subsd	xmm2, QWORD PTR .Lvelc_bessel1_C111[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Lvelc_bessel1_C92[rip]
	divsd	xmm2, xmm0
	movapd	xmm0, xmm1
	mulsd	xmm2, xmm1
	movsd	QWORD PTR 8[rsp], xmm2
	call	j1@PLT
	movsd	xmm1, QWORD PTR 24[rsp]
	movsd	QWORD PTR 16[rsp], xmm0
	movapd	xmm0, xmm1
	call	log@PLT
	movsd	xmm4, QWORD PTR .Lvelc_bessel1_C92[rip]
	movsd	xmm1, QWORD PTR 24[rsp]
	mulsd	xmm0, QWORD PTR 16[rsp]
	divsd	xmm4, xmm1
	subsd	xmm0, xmm4
	mulsd	xmm0, QWORD PTR .Lvelc_bessel1_C117[rip]
	addsd	xmm0, QWORD PTR 8[rsp]
	add	rsp, 40
	ret
	.size	y1, .-y1
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Lvelc_bessel1_C0:
	.long	1769605933
	.long	1088296209
	.align 8
.Lvelc_bessel1_C1:
	.long	-1299245125
	.long	1089983532
	.align 8
.Lvelc_bessel1_C2:
	.long	-1748649089
	.long	1088555910
	.align 8
.Lvelc_bessel1_C3:
	.long	-1773328561
	.long	1085048284
	.align 8
.Lvelc_bessel1_C4:
	.long	-1020820771
	.long	1086253690
	.align 8
.Lvelc_bessel1_C5:
	.long	-1549454644
	.long	1085162877
	.align 8
.Lvelc_bessel1_C6:
	.long	1697555856
	.long	1081721044
	.align 8
.Lvelc_bessel1_C7:
	.long	897548238
	.long	1076525725
	.align 8
.Lvelc_bessel1_C8:
	.long	-818
	.long	1069416447
	.align 8
.Lvelc_bessel1_C9:
	.long	-1905955668
	.long	1079807301
	.align 8
.Lvelc_bessel1_C11:
	.long	57630289
	.long	1083670576
	.align 8
.Lvelc_bessel1_C12:
	.long	-1197098219
	.long	1086235824
	.align 8
.Lvelc_bessel1_C13:
	.long	1460057851
	.long	1085598020
	.align 8
.Lvelc_bessel1_C14:
	.long	453404417
	.long	1083112246
	.align 8
.Lvelc_bessel1_C15:
	.long	-1149367113
	.long	1082164664
	.align 8
.Lvelc_bessel1_C16:
	.long	-799877559
	.long	1082141974
	.align 8
.Lvelc_bessel1_C17:
	.long	1160119021
	.long	1079710649
	.align 8
.Lvelc_bessel1_C18:
	.long	1851987427
	.long	1075525124
	.align 8
.Lvelc_bessel1_C19:
	.long	-490667965
	.long	1069416447
	.align 8
.Lvelc_bessel1_C20:
	.long	-1464900803
	.long	1078830058
	.align 8
.Lvelc_bessel1_C21:
	.long	-622736771
	.long	1034749543
	.align 8
.Lvelc_bessel1_C22:
	.long	-196193902
	.long	1075886769
	.align 8
.Lvelc_bessel1_C23:
	.long	-635927383
	.long	1079864186
	.align 8
.Lvelc_bessel1_C24:
	.long	-710747175
	.long	1080887512
	.align 8
.Lvelc_bessel1_C25:
	.long	351874261
	.long	1079988883
	.align 8
.Lvelc_bessel1_C26:
	.long	-1519074818
	.long	1075071817
	.align 8
.Lvelc_bessel1_C27:
	.long	394235618
	.long	1076998568
	.align 8
.Lvelc_bessel1_C28:
	.long	2138155364
	.long	1076395063
	.align 8
.Lvelc_bessel1_C29:
	.long	-108024128
	.long	1073935031
	.align 8
.Lvelc_bessel1_C30:
	.long	-1099559549
	.long	1069416258
	.align 8
.Lvelc_bessel1_C31:
	.long	-1965691684
	.long	1077243837
	.align 8
.Lvelc_bessel1_C32:
	.long	-162183948
	.long	1048373716
	.align 8
.Lvelc_bessel1_C33:
	.long	2083450195
	.long	1079636589
	.align 8
.Lvelc_bessel1_C34:
	.long	-1557253655
	.long	1082906237
	.align 8
.Lvelc_bessel1_C35:
	.long	1345836323
	.long	1083202428
	.align 8
.Lvelc_bessel1_C36:
	.long	133277535
	.long	1081412659
	.align 8
.Lvelc_bessel1_C37:
	.long	-1901576475
	.long	1078478735
	.align 8
.Lvelc_bessel1_C38:
	.long	1294735415
	.long	1079427973
	.align 8
.Lvelc_bessel1_C39:
	.long	-1650011863
	.long	1078038344
	.align 8
.Lvelc_bessel1_C40:
	.long	-396448374
	.long	1074755260
	.align 8
.Lvelc_bessel1_C41:
	.long	1528942971
	.long	1069416437
	.align 8
.Lvelc_bessel1_C42:
	.long	-1590425956
	.long	1078027593
	.align 8
.Lvelc_bessel1_C43:
	.long	-1481793827
	.long	1042938913
	.align 8
.Lvelc_bessel1_C44:
	.long	245738008
	.long	-1055786647
	.align 8
.Lvelc_bessel1_C45:
	.long	1998171484
	.long	1092900818
	.align 8
.Lvelc_bessel1_C46:
	.long	1921424409
	.long	1093006931
	.align 8
.Lvelc_bessel1_C47:
	.long	-1330159976
	.long	1090541466
	.align 8
.Lvelc_bessel1_C48:
	.long	-791116775
	.long	1086230882
	.align 8
.Lvelc_bessel1_C49:
	.long	1708170346
	.long	-1058560304
	.align 8
.Lvelc_bessel1_C50:
	.long	1090024469
	.long	-1060690713
	.align 8
.Lvelc_bessel1_C51:
	.long	1407497590
	.long	-1064846128
	.align 8
.Lvelc_bessel1_C52:
	.long	-1570276873
	.long	-1070578287
	.align 8
.Lvelc_bessel1_C53:
	.long	-525
	.long	-1078312961
	.align 8
.Lvelc_bessel1_C54:
	.long	-564408859
	.long	1080306854
	.align 8
.Lvelc_bessel1_C55:
	.long	-50356220
	.long	-1062047954
	.align 8
.Lvelc_bessel1_C56:
	.long	-813943221
	.long	1088113412
	.align 8
.Lvelc_bessel1_C57:
	.long	-1430597225
	.long	1088968557
	.align 8
.Lvelc_bessel1_C58:
	.long	224710185
	.long	1087442719
	.align 8
.Lvelc_bessel1_C59:
	.long	-411305927
	.long	1084170033
	.align 8
.Lvelc_bessel1_C60:
	.long	-1996642403
	.long	-1062967069
	.align 8
.Lvelc_bessel1_C61:
	.long	1764848463
	.long	-1063947066
	.align 8
.Lvelc_bessel1_C62:
	.long	1822931376
	.long	-1066994323
	.align 8
.Lvelc_bessel1_C63:
	.long	-905728693
	.long	-1071637274
	.align 8
.Lvelc_bessel1_C64:
	.long	-883326993
	.long	-1078312961
	.align 8
.Lvelc_bessel1_C65:
	.long	-10874446
	.long	1079267762
	.align 8
.Lvelc_bessel1_C66:
	.long	446800024
	.long	-1112081853
	.align 8
.Lvelc_bessel1_C67:
	.long	-417601429
	.long	-1072441722
	.align 8
.Lvelc_bessel1_C68:
	.long	1010751700
	.long	1080262238
	.align 8
.Lvelc_bessel1_C69:
	.long	1221902377
	.long	1082596133
	.align 8
.Lvelc_bessel1_C70:
	.long	-834035465
	.long	1082633221
	.align 8
.Lvelc_bessel1_C71:
	.long	-612229958
	.long	1081057128
	.align 8
.Lvelc_bessel1_C72:
	.long	969895506
	.long	-1070244042
	.align 8
.Lvelc_bessel1_C73:
	.long	-569357654
	.long	-1069209181
	.align 8
.Lvelc_bessel1_C74:
	.long	-1050111873
	.long	-1070355998
	.align 8
.Lvelc_bessel1_C75:
	.long	1773883098
	.long	-1073347452
	.align 8
.Lvelc_bessel1_C76:
	.long	-1857507312
	.long	-1078313330
	.align 8
.Lvelc_bessel1_C77:
	.long	2024695039
	.long	1077774474
	.align 8
.Lvelc_bessel1_C78:
	.long	1153836754
	.long	-1098387162
	.align 8
.Lvelc_bessel1_C79:
	.long	688533791
	.long	-1067391376
	.align 8
.Lvelc_bessel1_C80:
	.long	232054603
	.long	1084079226
	.align 8
.Lvelc_bessel1_C81:
	.long	-1508027226
	.long	1085647802
	.align 8
.Lvelc_bessel1_C82:
	.long	1150188698
	.long	1084909646
	.align 8
.Lvelc_bessel1_C83:
	.long	-1070469570
	.long	1082461931
	.align 8
.Lvelc_bessel1_C84:
	.long	1599871990
	.long	-1066703175
	.align 8
.Lvelc_bessel1_C85:
	.long	1192809823
	.long	-1066629165
	.align 8
.Lvelc_bessel1_C86:
	.long	-1034086694
	.long	-1068700559
	.align 8
.Lvelc_bessel1_C87:
	.long	855824895
	.long	-1072533310
	.align 8
.Lvelc_bessel1_C88:
	.long	1370418516
	.long	-1078312981
	.align 8
.Lvelc_bessel1_C89:
	.long	-858560540
	.long	1078449443
	.align 8
.Lvelc_bessel1_C90:
	.long	-745551793
	.long	-1103769687
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_bessel1_C91:
	.long	0
	.long	-2147483648
	.long	0
	.long	0
	.section	.rodata.cst8
	.align 8
.Lvelc_bessel1_C92:
	.long	0
	.long	1072693248
	.align 8
.Lvelc_bessel1_C93:
	.long	0
	.long	1071120384
	.align 8
.Lvelc_bessel1_C94:
	.long	1346542445
	.long	1071779287
	.align 8
.Lvelc_bessel1_C95:
	.long	1187646425
	.long	1047177978
	.align 8
.Lvelc_bessel1_C96:
	.long	-1172924824
	.long	1055966662
	.align 8
.Lvelc_bessel1_C97:
	.long	-1740166047
	.long	1062669727
	.align 8
.Lvelc_bessel1_C98:
	.long	0
	.long	1068498944
	.align 8
.Lvelc_bessel1_C99:
	.long	-809926952
	.long	1034627791
	.align 8
.Lvelc_bessel1_C100:
	.long	-914489556
	.long	1043704968
	.align 8
.Lvelc_bessel1_C101:
	.long	859800728
	.long	1051967480
	.align 8
.Lvelc_bessel1_C102:
	.long	-1177684380
	.long	1059610454
	.align 8
.Lvelc_bessel1_C103:
	.long	308510291
	.long	1066638603
	.align 8
.Lvelc_bessel1_C104:
	.long	0
	.long	1071644672
	.align 8
.Lvelc_bessel1_C105:
	.long	0
	.long	-1074790400
	.align 8
.Lvelc_bessel1_C106:
	.long	1841940611
	.long	-1075552464
	.align 8
.Lvelc_bessel1_C107:
	.long	1452344760
	.long	-1099387904
	.align 8
.Lvelc_bessel1_C108:
	.long	-1884899186
	.long	1056484099
	.align 8
.Lvelc_bessel1_C109:
	.long	1212478735
	.long	1063212517
	.align 8
.Lvelc_bessel1_C110:
	.long	1982409937
	.long	1068094407
	.align 8
.Lvelc_bessel1_C111:
	.long	339524746
	.long	1070143590
	.align 8
.Lvelc_bessel1_C112:
	.long	-624265430
	.long	1035096121
	.align 8
.Lvelc_bessel1_C113:
	.long	1537645190
	.long	1044037405
	.align 8
.Lvelc_bessel1_C114:
	.long	-1991340890
	.long	1052164186
	.align 8
.Lvelc_bessel1_C115:
	.long	1814394724
	.long	1059753097
	.align 8
.Lvelc_bessel1_C116:
	.long	1062054384
	.long	1066689805
	.align 8
.Lvelc_bessel1_C117:
	.long	1841940611
	.long	1071931184
