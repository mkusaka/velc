	.text
	.section	.text..Lvelc_bessel1f_common,"ax",@progbits
	.type	.Lvelc_bessel1f_common, @function
.Lvelc_bessel1f_common:
	push	r12
	mov	r12d, edi
	push	rbp
	mov	ebp, edx
	push	rbx
	mov	ebx, esi
	sub	rsp, 32
	movss	DWORD PTR 4[rsp], xmm0
	call	sinf@PLT
	pxor	xmm7, xmm7
	xor	ecx, ecx
	mov	edx, ebp
	cvtss2sd	xmm7, xmm0
	mov	esi, ebx
	movq	rdi, xmm7
	call	{sign}
	movss	xmm0, DWORD PTR 4[rsp]
	mov	QWORD PTR 8[rsp], rax
	call	cosf@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	pxor	xmm2, xmm2
	cvtss2sd	xmm2, xmm0
	subsd	xmm1, xmm2
	cmp	r12d, 2130706431
	jbe	.Lvelc_bessel1f_18
.Lvelc_bessel1f_2:
	mov	edx, ebp
	mov	esi, ebx
	movq	rdi, xmm1
	mov	ecx, 2
	call	{sign}
	movss	xmm0, DWORD PTR 4[rsp]
	movq	xmm1, rax
	mulsd	xmm1, QWORD PTR .Lvelc_bessel1f_C95[rip]
	movsd	QWORD PTR 8[rsp], xmm1
	call	sqrtf@PLT
	movsd	xmm1, QWORD PTR 8[rsp]
	add	rsp, 32
	cvtss2sd	xmm0, xmm0
	pop	rbx
	pop	rbp
	divsd	xmm1, xmm0
	pxor	xmm0, xmm0
	pop	r12
	cvtsd2ss	xmm0, xmm1
	ret
.Lvelc_bessel1f_18:
	movss	xmm5, DWORD PTR 4[rsp]
	movsd	QWORD PTR 24[rsp], xmm2
	movsd	QWORD PTR 16[rsp], xmm1
	movaps	xmm0, xmm5
	addss	xmm0, xmm5
	call	cosf@PLT
	movsd	xmm5, QWORD PTR 8[rsp]
	pxor	xmm3, xmm3
	movsd	xmm2, QWORD PTR 24[rsp]
	movsd	xmm1, QWORD PTR 16[rsp]
	cvtss2sd	xmm0, xmm0
	movapd	xmm4, xmm5
	mulsd	xmm4, xmm2
	comisd	xmm4, xmm3
	jbe	.Lvelc_bessel1f_15
	xorpd	xmm5, XMMWORD PTR .Lvelc_bessel1f_C92[rip]
	movapd	xmm1, xmm0
	movapd	xmm3, xmm5
	subsd	xmm3, xmm2
	divsd	xmm1, xmm3
.Lvelc_bessel1f_5:
	cmp	r12d, 1484783615
	ja	.Lvelc_bessel1f_2
	movq	rdi, xmm3
	mov	ecx, 1
	mov	edx, ebp
	mov	esi, ebx
	movsd	QWORD PTR 16[rsp], xmm1
	call	{sign}
	mov	r12d, DWORD PTR 4[rsp]
	mov	QWORD PTR 8[rsp], rax
	and	r12d, 2147483647
	mov	edi, r12d
	call	{band}
	movsd	xmm1, QWORD PTR 16[rsp]
	cmp	eax, 3
	je	.Lvelc_bessel1f_8
	cmp	eax, 2
	je	.Lvelc_bessel1f_9
	cmp	eax, 1
	je	.Lvelc_bessel1f_10
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C22[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C23[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C26[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C27[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C28[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C24[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C25[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C29[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C30[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C31[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C32[rip]
	jmp	.Lvelc_bessel1f_6
.Lvelc_bessel1f_15:
	movapd	xmm3, xmm0
	divsd	xmm3, xmm1
	jmp	.Lvelc_bessel1f_5
.Lvelc_bessel1f_8:
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C0[rip]
	pxor	xmm12, xmm12
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C1[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C4[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C5[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C6[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C2[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C3[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C7[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C8[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C9[rip]
.Lvelc_bessel1f_6:
	movss	xmm6, DWORD PTR 4[rsp]
	movss	xmm7, DWORD PTR .Lvelc_bessel1f_C93[rip]
	mov	edi, r12d
	movaps	xmm3, xmm6
	mulss	xmm3, xmm6
	movaps	xmm6, xmm7
	divss	xmm6, xmm3
	mulss	xmm5, xmm6
	movss	DWORD PTR 24[rsp], xmm6
	addss	xmm4, xmm5
	mulss	xmm4, xmm6
	addss	xmm4, xmm2
	movaps	xmm3, xmm4
	mulss	xmm3, xmm6
	addss	xmm3, xmm13
	movaps	xmm2, xmm3
	mulss	xmm2, xmm6
	addss	xmm0, xmm2
	movaps	xmm2, xmm14
	mulss	xmm2, xmm6
	mulss	xmm0, xmm6
	addss	xmm2, xmm11
	addss	xmm0, xmm12
	mulss	xmm2, xmm6
	addss	xmm2, xmm10
	mulss	xmm2, xmm6
	addss	xmm2, xmm9
	mulss	xmm2, xmm6
	addss	xmm2, xmm8
	mulss	xmm2, xmm6
	addss	xmm2, xmm7
	divss	xmm0, xmm2
	addss	xmm0, xmm7
	cvtss2sd	xmm0, xmm0
	mulsd	xmm1, xmm0
	movsd	QWORD PTR 16[rsp], xmm1
	call	{band}
	movsd	xmm1, QWORD PTR 16[rsp]
	movss	xmm7, DWORD PTR .Lvelc_bessel1f_C93[rip]
	cmp	eax, 3
	movss	xmm6, DWORD PTR 24[rsp]
	je	.Lvelc_bessel1f_11
	cmp	eax, 2
	je	.Lvelc_bessel1f_12
	cmp	eax, 1
	je	.Lvelc_bessel1f_13
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C67[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C68[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C72[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C73[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel1f_C74[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C75[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C69[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C76[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C70[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C71[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C77[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C78[rip]
	jmp	.Lvelc_bessel1f_7
.Lvelc_bessel1f_9:
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C11[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C12[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C15[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C16[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C17[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C13[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C14[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C18[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C19[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C20[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C21[rip]
	jmp	.Lvelc_bessel1f_6
.Lvelc_bessel1f_10:
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C33[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C34[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C37[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C38[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C39[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C35[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C36[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C40[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C41[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C42[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C43[rip]
	jmp	.Lvelc_bessel1f_6
.Lvelc_bessel1f_11:
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C44[rip]
	pxor	xmm13, xmm13
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C45[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C49[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C50[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel1f_C51[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C52[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C46[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C53[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C47[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C48[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C54[rip]
.Lvelc_bessel1f_7:
	mulss	xmm5, xmm6
	addss	xmm4, xmm5
	mulss	xmm4, xmm6
	addss	xmm3, xmm4
	mulss	xmm3, xmm6
	addss	xmm2, xmm3
	mulss	xmm2, xmm6
	addss	xmm0, xmm2
	movaps	xmm2, xmm14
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
	addss	xmm2, xmm8
	mulss	xmm2, xmm6
	addss	xmm2, xmm7
	divss	xmm0, xmm2
	addss	xmm0, DWORD PTR .Lvelc_bessel1f_C94[rip]
	divss	xmm0, DWORD PTR 4[rsp]
	cvtss2sd	xmm0, xmm0
	mulsd	xmm0, QWORD PTR 8[rsp]
	subsd	xmm1, xmm0
	jmp	.Lvelc_bessel1f_2
.Lvelc_bessel1f_12:
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C55[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C56[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C60[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C61[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel1f_C62[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C63[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C57[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C64[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C58[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C59[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C65[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C66[rip]
	jmp	.Lvelc_bessel1f_7
.Lvelc_bessel1f_13:
	movss	xmm14, DWORD PTR .Lvelc_bessel1f_C79[rip]
	movss	xmm12, DWORD PTR .Lvelc_bessel1f_C80[rip]
	movss	xmm5, DWORD PTR .Lvelc_bessel1f_C84[rip]
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C85[rip]
	movss	xmm3, DWORD PTR .Lvelc_bessel1f_C86[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C87[rip]
	movss	xmm11, DWORD PTR .Lvelc_bessel1f_C81[rip]
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C88[rip]
	movss	xmm10, DWORD PTR .Lvelc_bessel1f_C82[rip]
	movss	xmm9, DWORD PTR .Lvelc_bessel1f_C83[rip]
	movss	xmm8, DWORD PTR .Lvelc_bessel1f_C89[rip]
	movss	xmm13, DWORD PTR .Lvelc_bessel1f_C90[rip]
	jmp	.Lvelc_bessel1f_7
	.size	.Lvelc_bessel1f_common, .-.Lvelc_bessel1f_common
	.section	.text.j1f,"ax",@progbits
	.globl	j1f
	.type	j1f, @function
j1f:
	push	rbp
	push	rbx
	movd	ebx, xmm0
	mov	ebp, ebx
	and	ebp, 2147483647
	sub	rsp, 8
	cmp	ebp, 2139095039
	ja	.Lvelc_bessel1f_26
	test	ebx, 1073741824
	jne	.Lvelc_bessel1f_27
	movss	xmm3, DWORD PTR .Lvelc_bessel1f_C96[rip]
	cmp	ebp, 956301311
	jbe	.Lvelc_bessel1f_23
	movaps	xmm4, xmm0
	movss	xmm1, DWORD PTR .Lvelc_bessel1f_C101[rip]
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C97[rip]
	mulss	xmm4, xmm0
	mulss	xmm1, xmm4
	addss	xmm1, DWORD PTR .Lvelc_bessel1f_C102[rip]
	mulss	xmm2, xmm4
	subss	xmm2, DWORD PTR .Lvelc_bessel1f_C98[rip]
	mulss	xmm1, xmm4
	addss	xmm1, DWORD PTR .Lvelc_bessel1f_C103[rip]
	mulss	xmm2, xmm4
	addss	xmm2, DWORD PTR .Lvelc_bessel1f_C99[rip]
	mulss	xmm1, xmm4
	addss	xmm1, DWORD PTR .Lvelc_bessel1f_C104[rip]
	mulss	xmm2, xmm4
	subss	xmm2, DWORD PTR .Lvelc_bessel1f_C100[rip]
	mulss	xmm1, xmm4
	addss	xmm1, DWORD PTR .Lvelc_bessel1f_C105[rip]
	mulss	xmm2, xmm4
	mulss	xmm1, xmm4
	addss	xmm1, DWORD PTR .Lvelc_bessel1f_C93[rip]
	divss	xmm2, xmm1
	addss	xmm3, xmm2
.Lvelc_bessel1f_23:
	mulss	xmm3, xmm0
.Lvelc_bessel1f_19:
	add	rsp, 8
	movaps	xmm0, xmm3
	pop	rbx
	pop	rbp
	ret
.Lvelc_bessel1f_26:
	mulss	xmm0, xmm0
	movss	xmm3, DWORD PTR .Lvelc_bessel1f_C93[rip]
	divss	xmm3, xmm0
	jmp	.Lvelc_bessel1f_19
.Lvelc_bessel1f_27:
	call	fabsf@PLT
	mov	edx, ebx
	add	rsp, 8
	mov	edi, ebp
	pop	rbx
	shr	edx, 31
	xor	esi, esi
	pop	rbp
	jmp	.Lvelc_bessel1f_common
	.size	j1f, .-j1f
	.section	.text.y1f,"ax",@progbits
	.globl	y1f
	.type	y1f, @function
y1f:
	movd	edi, xmm0
	test	edi, 2147483647
	je	.Lvelc_bessel1f_38
	test	edi, edi
	js	.Lvelc_bessel1f_39
	movaps	xmm1, xmm0
	cmp	edi, 2139095039
	ja	.Lvelc_bessel1f_40
	cmp	edi, 1073741823
	ja	.Lvelc_bessel1f_41
	cmp	edi, 855638015
	ja	.Lvelc_bessel1f_34
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C107[rip]
	divss	xmm0, xmm1
	ret
.Lvelc_bessel1f_38:
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C106[rip]
	pxor	xmm1, xmm1
	divss	xmm0, xmm1
	ret
.Lvelc_bessel1f_39:
	pxor	xmm0, xmm0
	divss	xmm0, xmm0
	ret
.Lvelc_bessel1f_40:
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C93[rip]
	divss	xmm0, xmm1
	ret
.Lvelc_bessel1f_41:
	xor	edx, edx
	mov	esi, 1
	jmp	.Lvelc_bessel1f_common
.Lvelc_bessel1f_34:
	movaps	xmm3, xmm0
	sub	rsp, 24
	movss	xmm2, DWORD PTR .Lvelc_bessel1f_C108[rip]
	mulss	xmm3, xmm0
	movss	xmm0, DWORD PTR .Lvelc_bessel1f_C113[rip]
	mov	DWORD PTR 12[rsp], edi
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel1f_C114[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel1f_C109[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel1f_C115[rip]
	mulss	xmm2, xmm3
	subss	xmm2, DWORD PTR .Lvelc_bessel1f_C110[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel1f_C116[rip]
	mulss	xmm2, xmm3
	addss	xmm2, DWORD PTR .Lvelc_bessel1f_C111[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel1f_C117[rip]
	mulss	xmm2, xmm3
	subss	xmm2, DWORD PTR .Lvelc_bessel1f_C112[rip]
	mulss	xmm0, xmm3
	addss	xmm0, DWORD PTR .Lvelc_bessel1f_C93[rip]
	divss	xmm2, xmm0
	movaps	xmm0, xmm1
	mulss	xmm2, xmm1
	movss	DWORD PTR 4[rsp], xmm2
	call	j1f@PLT
	movss	xmm1, DWORD PTR 12[rsp]
	movss	DWORD PTR 8[rsp], xmm0
	movaps	xmm0, xmm1
	call	logf@PLT
	movss	xmm4, DWORD PTR .Lvelc_bessel1f_C93[rip]
	movss	xmm1, DWORD PTR 12[rsp]
	mulss	xmm0, DWORD PTR 8[rsp]
	divss	xmm4, xmm1
	subss	xmm0, xmm4
	mulss	xmm0, DWORD PTR .Lvelc_bessel1f_C118[rip]
	addss	xmm0, DWORD PTR 4[rsp]
	add	rsp, 24
	ret
	.size	y1f, .-y1f
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lvelc_bessel1f_C0:
	.long	1190176907
	.align 4
.Lvelc_bessel1f_C1:
	.long	1203675494
	.align 4
.Lvelc_bessel1f_C2:
	.long	1192254517
	.align 4
.Lvelc_bessel1f_C3:
	.long	1164193509
	.align 4
.Lvelc_bessel1f_C4:
	.long	1173836758
	.align 4
.Lvelc_bessel1f_C5:
	.long	1165110253
	.align 4
.Lvelc_bessel1f_C6:
	.long	1137575587
	.align 4
.Lvelc_bessel1f_C7:
	.long	1096013034
	.align 4
.Lvelc_bessel1f_C8:
	.long	1039138816
	.align 4
.Lvelc_bessel1f_C9:
	.long	1122265644
	.align 4
.Lvelc_bessel1f_C11:
	.long	1153171840
	.align 4
.Lvelc_bessel1f_C12:
	.long	1173693830
	.align 4
.Lvelc_bessel1f_C13:
	.long	1168591395
	.align 4
.Lvelc_bessel1f_C14:
	.long	1148705201
	.align 4
.Lvelc_bessel1f_C15:
	.long	1141124550
	.align 4
.Lvelc_bessel1f_C16:
	.long	1140943031
	.align 4
.Lvelc_bessel1f_C17:
	.long	1121492426
	.align 4
.Lvelc_bessel1f_C18:
	.long	1088008227
	.align 4
.Lvelc_bessel1f_C19:
	.long	1039138815
	.align 4
.Lvelc_bessel1f_C20:
	.long	1114447701
	.align 4
.Lvelc_bessel1f_C21:
	.long	761803583
	.align 4
.Lvelc_bessel1f_C22:
	.long	1090901392
	.align 4
.Lvelc_bessel1f_C23:
	.long	1122720727
	.align 4
.Lvelc_bessel1f_C24:
	.long	1130907335
	.align 4
.Lvelc_bessel1f_C25:
	.long	1123718297
	.align 4
.Lvelc_bessel1f_C26:
	.long	1084381773
	.align 4
.Lvelc_bessel1f_C27:
	.long	1099795777
	.align 4
.Lvelc_bessel1f_C28:
	.long	1094967740
	.align 4
.Lvelc_bessel1f_C29:
	.long	1075287488
	.align 4
.Lvelc_bessel1f_C30:
	.long	1039137302
	.align 4
.Lvelc_bessel1f_C31:
	.long	1101757932
	.align 4
.Lvelc_bessel1f_C32:
	.long	870796968
	.align 4
.Lvelc_bessel1f_C33:
	.long	1120899948
	.align 4
.Lvelc_bessel1f_C34:
	.long	1147057133
	.align 4
.Lvelc_bessel1f_C35:
	.long	1149426659
	.align 4
.Lvelc_bessel1f_C36:
	.long	1135108504
	.align 4
.Lvelc_bessel1f_C37:
	.long	1111637116
	.align 4
.Lvelc_bessel1f_C38:
	.long	1119231018
	.align 4
.Lvelc_bessel1f_C39:
	.long	1108113989
	.align 4
.Lvelc_bessel1f_C40:
	.long	1081849319
	.align 4
.Lvelc_bessel1f_C41:
	.long	1039138731
	.align 4
.Lvelc_bessel1f_C42:
	.long	1108027981
	.align 4
.Lvelc_bessel1f_C43:
	.long	827318541
	.align 4
.Lvelc_bessel1f_C44:
	.long	-930100408
	.align 4
.Lvelc_bessel1f_C45:
	.long	1227013780
	.align 4
.Lvelc_bessel1f_C46:
	.long	1227862684
	.align 4
.Lvelc_bessel1f_C47:
	.long	1208138966
	.align 4
.Lvelc_bessel1f_C48:
	.long	1173654295
	.align 4
.Lvelc_bessel1f_C49:
	.long	-952289661
	.align 4
.Lvelc_bessel1f_C50:
	.long	-969332934
	.align 4
.Lvelc_bessel1f_C51:
	.long	-1002576253
	.align 4
.Lvelc_bessel1f_C52:
	.long	-1048433523
	.align 4
.Lvelc_bessel1f_C53:
	.long	-1110310912
	.align 4
.Lvelc_bessel1f_C54:
	.long	1126262071
	.align 4
.Lvelc_bessel1f_C55:
	.long	-980190856
	.align 4
.Lvelc_bessel1f_C56:
	.long	1188714534
	.align 4
.Lvelc_bessel1f_C57:
	.long	1195555693
	.align 4
.Lvelc_bessel1f_C58:
	.long	1183348984
	.align 4
.Lvelc_bessel1f_C59:
	.long	1157167503
	.align 4
.Lvelc_bessel1f_C60:
	.long	-987543780
	.align 4
.Lvelc_bessel1f_C61:
	.long	-995383757
	.align 4
.Lvelc_bessel1f_C62:
	.long	-1019761813
	.align 4
.Lvelc_bessel1f_C63:
	.long	-1056905418
	.align 4
.Lvelc_bessel1f_C64:
	.long	-1110310914
	.align 4
.Lvelc_bessel1f_C65:
	.long	1117949336
	.align 4
.Lvelc_bessel1f_C66:
	.long	-1380462055
	.align 4
.Lvelc_bessel1f_C67:
	.long	-1063341001
	.align 4
.Lvelc_bessel1f_C68:
	.long	1125905138
	.align 4
.Lvelc_bessel1f_C69:
	.long	1144576298
	.align 4
.Lvelc_bessel1f_C70:
	.long	1144873006
	.align 4
.Lvelc_bessel1f_C71:
	.long	1132264263
	.align 4
.Lvelc_bessel1f_C72:
	.long	-1045759566
	.align 4
.Lvelc_bessel1f_C73:
	.long	-1037480673
	.align 4
.Lvelc_bessel1f_C74:
	.long	-1046655210
	.align 4
.Lvelc_bessel1f_C75:
	.long	-1070586845
	.align 4
.Lvelc_bessel1f_C76:
	.long	-1110313867
	.align 4
.Lvelc_bessel1f_C77:
	.long	1106003028
	.align 4
.Lvelc_bessel1f_C78:
	.long	-1270904526
	.align 4
.Lvelc_bessel1f_C79:
	.long	-1022938239
	.align 4
.Lvelc_bessel1f_C80:
	.long	1156441040
	.align 4
.Lvelc_bessel1f_C81:
	.long	1168989653
	.align 4
.Lvelc_bessel1f_C82:
	.long	1163084402
	.align 4
.Lvelc_bessel1f_C83:
	.long	1143502686
	.align 4
.Lvelc_bessel1f_C84:
	.long	-1017432629
	.align 4
.Lvelc_bessel1f_C85:
	.long	-1016840550
	.align 4
.Lvelc_bessel1f_C86:
	.long	-1033411698
	.align 4
.Lvelc_bessel1f_C87:
	.long	-1064073710
	.align 4
.Lvelc_bessel1f_C88:
	.long	-1110311077
	.align 4
.Lvelc_bessel1f_C89:
	.long	1111402782
	.align 4
.Lvelc_bessel1f_C90:
	.long	-1313964721
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_bessel1f_C92:
	.long	0
	.long	-2147483648
	.long	0
	.long	0
	.section	.rodata.cst4
	.align 4
.Lvelc_bessel1f_C93:
	.long	1065353216
	.align 4
.Lvelc_bessel1f_C94:
	.long	1052770304
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Lvelc_bessel1f_C95:
	.long	1610612736
	.long	1071779287
	.section	.rodata.cst4
	.align 4
.Lvelc_bessel1f_C96:
	.long	1056964608
	.align 4
.Lvelc_bessel1f_C97:
	.long	861231058
	.align 4
.Lvelc_bessel1f_C98:
	.long	931540534
	.align 4
.Lvelc_bessel1f_C99:
	.long	985165053
	.align 4
.Lvelc_bessel1f_C100:
	.long	1031798784
	.align 4
.Lvelc_bessel1f_C101:
	.long	760829566
	.align 4
.Lvelc_bessel1f_C102:
	.long	833446982
	.align 4
.Lvelc_bessel1f_C103:
	.long	899547074
	.align 4
.Lvelc_bessel1f_C104:
	.long	960690870
	.align 4
.Lvelc_bessel1f_C105:
	.long	1016916057
	.align 4
.Lvelc_bessel1f_C106:
	.long	-1082130432
	.align 4
.Lvelc_bessel1f_C107:
	.long	-1088226941
	.align 4
.Lvelc_bessel1f_C108:
	.long	-1278910461
	.align 4
.Lvelc_bessel1f_C109:
	.long	935680028
	.align 4
.Lvelc_bessel1f_C110:
	.long	989507370
	.align 4
.Lvelc_bessel1f_C111:
	.long	1028562492
	.align 4
.Lvelc_bessel1f_C112:
	.long	1044955953
	.align 4
.Lvelc_bessel1f_C113:
	.long	764576207
	.align 4
.Lvelc_bessel1f_C114:
	.long	836106475
	.align 4
.Lvelc_bessel1f_C115:
	.long	901120724
	.align 4
.Lvelc_bessel1f_C116:
	.long	961832011
	.align 4
.Lvelc_bessel1f_C117:
	.long	1017325674
	.align 4
.Lvelc_bessel1f_C118:
	.long	1059256707
