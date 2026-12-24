	.text
	.section	.text.__lgamma_r,"ax",@progbits
	.globl	__lgamma_r
	.hidden	__lgamma_r
	.type	__lgamma_r, @function
__lgamma_r:
	push	r15
	movapd	xmm2, xmm0
	push	r14
	push	r13
	movq	r13, xmm0
	mov	r14, r13
	push	r12
	shr	r14, 32
	push	rbp
	push	rbx
	mov	r12d, r14d
	and	r12d, 2147483647
	sub	rsp, 56
	mov	DWORD PTR [rdi], 1
	cmp	r12d, 2146435071
	ja	.Llgamma_r_60
	mov	rbx, r13
	mov	rbp, rdi
	shr	rbx, 63
	cmp	r12d, 999292927
	jbe	.Llgamma_r_61
	test	rbx, rbx
	jne	.Llgamma_r_6
	lea	eax, -1072693248[r12]
	test	eax, -1048577
	jne	.Llgamma_r_7
	pxor	xmm1, xmm1
	test	r13d, r13d
	je	.Llgamma_r_1
	test	r14d, 1073741824
	je	.Llgamma_r_55
	movsd	xmm7, QWORD PTR .Llgamma_r_C3[rip]
	movsd	QWORD PTR 40[rsp], xmm7
.Llgamma_r_8:
	cvttsd2si	eax, xmm2
	pxor	xmm0, xmm0
	movsd	xmm1, QWORD PTR .Llgamma_r_C50[rip]
	movsd	xmm3, QWORD PTR .Llgamma_r_C1[rip]
	cvtsi2sd	xmm0, eax
	sub	eax, 3
	subsd	xmm2, xmm0
	movsd	xmm0, QWORD PTR .Llgamma_r_C56[rip]
	mulsd	xmm1, xmm2
	mulsd	xmm0, xmm2
	addsd	xmm1, QWORD PTR .Llgamma_r_C51[rip]
	addsd	xmm0, QWORD PTR .Llgamma_r_C57[rip]
	mulsd	xmm1, xmm2
	mulsd	xmm0, xmm2
	addsd	xmm1, QWORD PTR .Llgamma_r_C52[rip]
	addsd	xmm0, QWORD PTR .Llgamma_r_C58[rip]
	mulsd	xmm1, xmm2
	mulsd	xmm0, xmm2
	addsd	xmm1, QWORD PTR .Llgamma_r_C53[rip]
	addsd	xmm0, QWORD PTR .Llgamma_r_C59[rip]
	mulsd	xmm1, xmm2
	mulsd	xmm0, xmm2
	addsd	xmm1, QWORD PTR .Llgamma_r_C54[rip]
	addsd	xmm0, QWORD PTR .Llgamma_r_C60[rip]
	mulsd	xmm1, xmm2
	mulsd	xmm0, xmm2
	addsd	xmm1, QWORD PTR .Llgamma_r_C55[rip]
	addsd	xmm0, QWORD PTR .Llgamma_r_C61[rip]
	mulsd	xmm1, xmm2
	mulsd	xmm0, xmm2
	subsd	xmm1, QWORD PTR .Llgamma_r_C15[rip]
	mulsd	xmm1, xmm2
	addsd	xmm0, xmm3
	divsd	xmm1, xmm0
	movsd	xmm0, QWORD PTR 40[rsp]
	mulsd	xmm0, xmm2
	addsd	xmm1, xmm0
	cmp	eax, 4
	ja	.Llgamma_r_30
	lea	rdx, .Llgamma_r_33[rip]
	movsxd	rax, DWORD PTR [rdx+rax*4]
	add	rax, rdx
	jmp	rax
	.section	.rodata.__lgamma_r,"a",@progbits
	.align 4
	.align 4
.Llgamma_r_33:
	.long	.Llgamma_r_37-.Llgamma_r_33
	.long	.Llgamma_r_44-.Llgamma_r_33
	.long	.Llgamma_r_35-.Llgamma_r_33
	.long	.Llgamma_r_46-.Llgamma_r_33
	.long	.Llgamma_r_32-.Llgamma_r_33
	.section	.text.__lgamma_r
.Llgamma_r_60:
	movapd	xmm1, xmm0
	mulsd	xmm1, xmm0
.Llgamma_r_1:
	add	rsp, 56
	movapd	xmm0, xmm1
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	pop	r14
	pop	r15
	ret
.Llgamma_r_61:
	test	rbx, rbx
	jne	.Llgamma_r_54
	movq	xmm7, QWORD PTR .Llgamma_r_C2[rip]
	movaps	XMMWORD PTR [rsp], xmm7
.Llgamma_r_5:
	movapd	xmm0, xmm2
	call	log@PLT
	movapd	xmm6, XMMWORD PTR [rsp]
	xorpd	xmm6, xmm0
	movapd	xmm1, xmm6
	jmp	.Llgamma_r_1
.Llgamma_r_54:
	movq	xmm6, QWORD PTR .Llgamma_r_C2[rip]
	mov	DWORD PTR [rdi], -1
	movaps	XMMWORD PTR [rsp], xmm6
	xorpd	xmm2, xmm6
	jmp	.Llgamma_r_5
.Llgamma_r_55:
	cmp	r12d, 1073460418
	ja	.Llgamma_r_9
.Llgamma_r_10:
	movsd	xmm3, QWORD PTR .Llgamma_r_C1[rip]
	pxor	xmm1, xmm1
	subsd	xmm2, xmm3
.Llgamma_r_27:
	movsd	xmm0, QWORD PTR .Llgamma_r_C39[rip]
	movsd	xmm4, QWORD PTR .Llgamma_r_C44[rip]
	mulsd	xmm0, xmm2
	mulsd	xmm4, xmm2
	addsd	xmm0, QWORD PTR .Llgamma_r_C40[rip]
	addsd	xmm4, QWORD PTR .Llgamma_r_C45[rip]
	mulsd	xmm0, xmm2
	mulsd	xmm4, xmm2
	addsd	xmm0, QWORD PTR .Llgamma_r_C41[rip]
	addsd	xmm4, QWORD PTR .Llgamma_r_C46[rip]
	mulsd	xmm0, xmm2
	mulsd	xmm4, xmm2
	addsd	xmm0, QWORD PTR .Llgamma_r_C42[rip]
	addsd	xmm4, QWORD PTR .Llgamma_r_C47[rip]
	mulsd	xmm0, xmm2
	mulsd	xmm4, xmm2
	addsd	xmm0, QWORD PTR .Llgamma_r_C43[rip]
	addsd	xmm4, QWORD PTR .Llgamma_r_C48[rip]
	mulsd	xmm0, xmm2
	mulsd	xmm4, xmm2
	subsd	xmm0, QWORD PTR .Llgamma_r_C15[rip]
	mulsd	xmm0, xmm2
	mulsd	xmm2, QWORD PTR .Llgamma_r_C49[rip]
	addsd	xmm3, xmm4
	divsd	xmm0, xmm3
	addsd	xmm2, xmm0
	addsd	xmm1, xmm2
	jmp	.Llgamma_r_30
.Llgamma_r_6:
	movq	xmm7, QWORD PTR .Llgamma_r_C2[rip]
	movsd	xmm5, QWORD PTR .Llgamma_r_C3[rip]
	movsd	QWORD PTR 32[rsp], xmm0
	movaps	XMMWORD PTR [rsp], xmm7
	xorpd	xmm7, xmm2
	movapd	xmm1, xmm7
	movsd	QWORD PTR 16[rsp], xmm7
	mulsd	xmm1, xmm5
	movsd	QWORD PTR 40[rsp], xmm5
	movapd	xmm0, xmm1
	movsd	QWORD PTR 24[rsp], xmm1
	call	floor@PLT
	movsd	xmm1, QWORD PTR 24[rsp]
	subsd	xmm1, xmm0
	movapd	xmm0, xmm1
	addsd	xmm0, xmm1
	movapd	xmm1, xmm0
	movsd	QWORD PTR 24[rsp], xmm0
	mulsd	xmm1, QWORD PTR .Llgamma_r_C4[rip]
	cvttsd2si	r15d, xmm1
	mov	edi, r15d
	add	r15d, 1
	call	{quadrant}
	pxor	xmm1, xmm1
	movsd	xmm0, QWORD PTR 24[rsp]
	movsd	xmm2, QWORD PTR 32[rsp]
	mov	edx, eax
	mov	eax, r15d
	shr	eax, 31
	movsd	QWORD PTR 24[rsp], xmm2
	add	eax, r15d
	sar	eax
	cmp	edx, 2
	cvtsi2ss	xmm1, eax
	mulss	xmm1, DWORD PTR .Llgamma_r_C5[rip]
	cvtss2sd	xmm1, xmm1
	subsd	xmm0, xmm1
	mulsd	xmm0, QWORD PTR .Llgamma_r_C6[rip]
	je	.Llgamma_r_11
	cmp	edx, 3
	je	.Llgamma_r_12
	cmp	edx, 1
	je	.Llgamma_r_13
.Llgamma_r_58:
	xor	edi, edi
	pxor	xmm1, xmm1
	call	__velc_gamma_sin
	movsd	xmm2, QWORD PTR 24[rsp]
.Llgamma_r_14:
	pxor	xmm1, xmm1
	comisd	xmm0, xmm1
	jp	.Llgamma_r_20
	je	.Llgamma_r_15
	ja	.Llgamma_r_16
.Llgamma_r_20:
	xorpd	xmm0, XMMWORD PTR [rsp]
	jmp	.Llgamma_r_21
.Llgamma_r_13:
	pxor	xmm1, xmm1
	call	__velc_gamma_cos
	movsd	xmm2, QWORD PTR 24[rsp]
	jmp	.Llgamma_r_14
.Llgamma_r_11:
	xorpd	xmm0, XMMWORD PTR [rsp]
	jmp	.Llgamma_r_58
.Llgamma_r_12:
	pxor	xmm1, xmm1
	call	__velc_gamma_cos
	movsd	xmm2, QWORD PTR 24[rsp]
	xorpd	xmm0, XMMWORD PTR [rsp]
	jmp	.Llgamma_r_14
.Llgamma_r_15:
	subsd	xmm2, xmm2
	movsd	xmm1, QWORD PTR .Llgamma_r_C1[rip]
	divsd	xmm1, xmm2
	jmp	.Llgamma_r_1
.Llgamma_r_16:
	mov	DWORD PTR 0[rbp], -1
.Llgamma_r_21:
	mulsd	xmm0, QWORD PTR 16[rsp]
	movsd	xmm1, QWORD PTR .Llgamma_r_C6[rip]
	divsd	xmm1, xmm0
	movapd	xmm0, xmm1
	call	log@PLT
	lea	eax, -1072693248[r12]
	movq	r15, xmm0
	test	eax, -1048577
	jne	.Llgamma_r_40
	test	r13d, r13d
	je	.Llgamma_r_41
	movsd	xmm2, QWORD PTR 16[rsp]
	test	r14d, 1073741824
	je	.Llgamma_r_10
	jmp	.Llgamma_r_8
.Llgamma_r_40:
	movsd	xmm2, QWORD PTR 16[rsp]
.Llgamma_r_7:
	test	r14d, 1073741824
	jne	.Llgamma_r_23
	cmp	r12d, 1072483532
	jbe	.Llgamma_r_62
	cmp	r12d, 1073460418
	jbe	.Llgamma_r_29
.Llgamma_r_9:
	movsd	xmm3, QWORD PTR .Llgamma_r_C8[rip]
	pxor	xmm1, xmm1
	subsd	xmm3, xmm2
.Llgamma_r_26:
	movapd	xmm4, xmm3
	movsd	xmm0, QWORD PTR .Llgamma_r_C10[rip]
	movsd	xmm2, QWORD PTR .Llgamma_r_C16[rip]
	mulsd	xmm4, xmm3
	mulsd	xmm0, xmm4
	mulsd	xmm2, xmm4
	addsd	xmm0, QWORD PTR .Llgamma_r_C11[rip]
	addsd	xmm2, QWORD PTR .Llgamma_r_C17[rip]
	mulsd	xmm0, xmm4
	mulsd	xmm2, xmm4
	addsd	xmm0, QWORD PTR .Llgamma_r_C12[rip]
	addsd	xmm2, QWORD PTR .Llgamma_r_C18[rip]
	mulsd	xmm0, xmm4
	mulsd	xmm2, xmm4
	addsd	xmm0, QWORD PTR .Llgamma_r_C13[rip]
	addsd	xmm2, QWORD PTR .Llgamma_r_C19[rip]
	mulsd	xmm0, xmm4
	mulsd	xmm2, xmm4
	addsd	xmm0, QWORD PTR .Llgamma_r_C14[rip]
	addsd	xmm2, QWORD PTR .Llgamma_r_C20[rip]
	mulsd	xmm0, xmm4
	mulsd	xmm2, xmm4
	addsd	xmm0, QWORD PTR .Llgamma_r_C15[rip]
	addsd	xmm2, QWORD PTR .Llgamma_r_C21[rip]
	mulsd	xmm0, xmm3
	mulsd	xmm2, xmm4
	mulsd	xmm3, QWORD PTR .Llgamma_r_C3[rip]
	addsd	xmm0, xmm2
	subsd	xmm0, xmm3
	addsd	xmm1, xmm0
.Llgamma_r_30:
	test	rbx, rbx
	je	.Llgamma_r_1
.Llgamma_r_22:
	movq	xmm5, r15
	subsd	xmm5, xmm1
	movapd	xmm1, xmm5
	jmp	.Llgamma_r_1
.Llgamma_r_62:
	movapd	xmm0, xmm2
	movsd	QWORD PTR [rsp], xmm2
	call	log@PLT
	cmp	r12d, 1072130371
	movsd	xmm2, QWORD PTR [rsp]
	movapd	xmm1, xmm0
	xorpd	xmm1, XMMWORD PTR .Llgamma_r_C2[rip]
	jbe	.Llgamma_r_25
	movsd	xmm3, QWORD PTR .Llgamma_r_C1[rip]
	subsd	xmm3, xmm2
	jmp	.Llgamma_r_26
.Llgamma_r_25:
	movsd	xmm3, QWORD PTR .Llgamma_r_C1[rip]
	cmp	r12d, 1070442080
	jbe	.Llgamma_r_27
	movapd	xmm4, xmm2
	subsd	xmm4, QWORD PTR .Llgamma_r_C7[rip]
	jmp	.Llgamma_r_28
.Llgamma_r_29:
	cmp	r12d, 1072936131
	jbe	.Llgamma_r_10
	movapd	xmm4, xmm2
	subsd	xmm4, QWORD PTR .Llgamma_r_C9[rip]
	pxor	xmm1, xmm1
.Llgamma_r_28:
	movapd	xmm2, xmm4
	movsd	xmm0, QWORD PTR .Llgamma_r_C22[rip]
	mulsd	xmm2, xmm4
	movapd	xmm3, xmm2
	mulsd	xmm3, xmm4
	mulsd	xmm0, xmm3
	subsd	xmm0, QWORD PTR .Llgamma_r_C23[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Llgamma_r_C24[rip]
	mulsd	xmm0, xmm3
	subsd	xmm0, QWORD PTR .Llgamma_r_C25[rip]
	mulsd	xmm0, xmm3
	addsd	xmm0, QWORD PTR .Llgamma_r_C26[rip]
	mulsd	xmm0, xmm2
	movsd	xmm2, QWORD PTR .Llgamma_r_C27[rip]
	mulsd	xmm2, xmm3
	subsd	xmm2, QWORD PTR .Llgamma_r_C28[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Llgamma_r_C29[rip]
	mulsd	xmm2, xmm3
	subsd	xmm2, QWORD PTR .Llgamma_r_C30[rip]
	mulsd	xmm2, xmm3
	addsd	xmm2, QWORD PTR .Llgamma_r_C31[rip]
	mulsd	xmm2, xmm4
	movsd	xmm4, QWORD PTR .Llgamma_r_C32[rip]
	mulsd	xmm4, xmm3
	addsd	xmm4, QWORD PTR .Llgamma_r_C33[rip]
	mulsd	xmm4, xmm3
	subsd	xmm4, QWORD PTR .Llgamma_r_C34[rip]
	mulsd	xmm4, xmm3
	addsd	xmm4, QWORD PTR .Llgamma_r_C35[rip]
	mulsd	xmm4, xmm3
	subsd	xmm4, QWORD PTR .Llgamma_r_C36[rip]
	addsd	xmm2, xmm4
	mulsd	xmm2, xmm3
	movsd	xmm3, QWORD PTR .Llgamma_r_C37[rip]
	subsd	xmm3, xmm2
	subsd	xmm0, xmm3
	subsd	xmm0, QWORD PTR .Llgamma_r_C38[rip]
	addsd	xmm1, xmm0
	jmp	.Llgamma_r_30
.Llgamma_r_23:
	cmp	r12d, 1075838975
	jbe	.Llgamma_r_63
	movapd	xmm0, xmm2
	movsd	QWORD PTR [rsp], xmm2
	cmp	r12d, 1133510655
	ja	.Llgamma_r_38
	call	log@PLT
	movsd	xmm4, QWORD PTR .Llgamma_r_C1[rip]
	movsd	xmm2, QWORD PTR [rsp]
	movsd	xmm3, QWORD PTR .Llgamma_r_C65[rip]
	movapd	xmm5, xmm4
	subsd	xmm0, xmm4
	divsd	xmm5, xmm2
	subsd	xmm2, QWORD PTR .Llgamma_r_C3[rip]
	mulsd	xmm2, xmm0
	movapd	xmm1, xmm5
	mulsd	xmm1, xmm5
	mulsd	xmm3, xmm1
	addsd	xmm3, QWORD PTR .Llgamma_r_C66[rip]
	mulsd	xmm3, xmm1
	subsd	xmm3, QWORD PTR .Llgamma_r_C67[rip]
	mulsd	xmm3, xmm1
	addsd	xmm3, QWORD PTR .Llgamma_r_C68[rip]
	mulsd	xmm3, xmm1
	subsd	xmm3, QWORD PTR .Llgamma_r_C69[rip]
	mulsd	xmm1, xmm3
	addsd	xmm1, QWORD PTR .Llgamma_r_C70[rip]
	mulsd	xmm1, xmm5
	addsd	xmm1, QWORD PTR .Llgamma_r_C71[rip]
	addsd	xmm1, xmm2
	jmp	.Llgamma_r_30
.Llgamma_r_63:
	movsd	xmm6, QWORD PTR .Llgamma_r_C3[rip]
	movsd	QWORD PTR 40[rsp], xmm6
	jmp	.Llgamma_r_8
.Llgamma_r_32:
	movsd	xmm0, QWORD PTR .Llgamma_r_C62[rip]
	addsd	xmm0, xmm2
	jmp	.Llgamma_r_34
.Llgamma_r_46:
	movapd	xmm0, xmm3
.Llgamma_r_34:
	movsd	xmm3, QWORD PTR .Llgamma_r_C63[rip]
	addsd	xmm3, xmm2
	mulsd	xmm3, xmm0
.Llgamma_r_35:
	movsd	xmm0, QWORD PTR .Llgamma_r_C4[rip]
	addsd	xmm0, xmm2
	mulsd	xmm0, xmm3
.Llgamma_r_36:
	movsd	xmm3, QWORD PTR .Llgamma_r_C64[rip]
	addsd	xmm3, xmm2
	mulsd	xmm3, xmm0
.Llgamma_r_37:
	addsd	xmm2, QWORD PTR .Llgamma_r_C8[rip]
	movsd	QWORD PTR [rsp], xmm1
	mulsd	xmm2, xmm3
	movapd	xmm0, xmm2
	call	log@PLT
	movsd	xmm1, QWORD PTR [rsp]
	addsd	xmm1, xmm0
	jmp	.Llgamma_r_30
.Llgamma_r_44:
	movapd	xmm0, xmm3
	jmp	.Llgamma_r_36
.Llgamma_r_38:
	call	log@PLT
	movsd	xmm2, QWORD PTR [rsp]
	movapd	xmm1, xmm0
	subsd	xmm1, QWORD PTR .Llgamma_r_C1[rip]
	mulsd	xmm1, xmm2
	jmp	.Llgamma_r_30
.Llgamma_r_41:
	pxor	xmm1, xmm1
	jmp	.Llgamma_r_22
	.size	__lgamma_r, .-__lgamma_r
	.weak	lgamma_r
	.set	lgamma_r,__lgamma_r
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Llgamma_r_C1:
	.long	0
	.long	1072693248
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Llgamma_r_C2:
	.long	0
	.long	-2147483648
	.long	0
	.long	0
	.section	.rodata.cst8
	.align 8
.Llgamma_r_C3:
	.long	0
	.long	1071644672
	.align 8
.Llgamma_r_C4:
	.long	0
	.long	1074790400
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Llgamma_r_C5:
	.long	1056964608
	.section	.rodata.cst8
	.align 8
.Llgamma_r_C6:
	.long	1413754136
	.long	1074340347
	.align 8
.Llgamma_r_C7:
	.long	-1923417860
	.long	1071483745
	.align 8
.Llgamma_r_C8:
	.long	0
	.long	1073741824
	.align 8
.Llgamma_r_C9:
	.long	1666629183
	.long	1073177304
	.align 8
.Llgamma_r_C10:
	.long	1116535378
	.long	1056600180
	.align 8
.Llgamma_r_C11:
	.long	-317659827
	.long	1059910380
	.align 8
.Llgamma_r_C12:
	.long	292503389
	.long	1062439572
	.align 8
.Llgamma_r_C13:
	.long	-1232080920
	.long	1065238607
	.align 8
.Llgamma_r_C14:
	.long	441803431
	.long	1068580352
	.align 8
.Llgamma_r_C15:
	.long	-478302008
	.long	1068745831
	.align 8
.Llgamma_r_C16:
	.long	-1868277705
	.long	1057457550
	.align 8
.Llgamma_r_C17:
	.long	-1736574201
	.long	1058820232
	.align 8
.Llgamma_r_C18:
	.long	-1984324608
	.long	1061205702
	.align 8
.Llgamma_r_C19:
	.long	-860384661
	.long	1063759320
	.align 8
.Llgamma_r_C20:
	.long	-1399696261
	.long	1066734370
	.align 8
.Llgamma_r_C21:
	.long	-995749971
	.long	1070900044
	.align 8
.Llgamma_r_C22:
	.long	1812904951
	.long	1060417389
	.align 8
.Llgamma_r_C23:
	.long	-1087563023
	.long	1062665870
	.align 8
.Llgamma_r_C24:
	.long	-479141052
	.long	1064893664
	.align 8
.Llgamma_r_C25:
	.long	-550127853
	.long	1067501992
	.align 8
.Llgamma_r_C26:
	.long	-923912030
	.long	1071576875
	.align 8
.Llgamma_r_C27:
	.long	-389884940
	.long	1060502846
	.align 8
.Llgamma_r_C28:
	.long	-1670127380
	.long	1061266960
	.align 8
.Llgamma_r_C29:
	.long	773179669
	.long	1063420627
	.align 8
.Llgamma_r_C30:
	.long	-1164841878
	.long	1065688991
	.align 8
.Llgamma_r_C31:
	.long	-1797963365
	.long	1068534594
	.align 8
.Llgamma_r_C32:
	.long	-322728904
	.long	-1087078620
	.align 8
.Llgamma_r_C33:
	.long	-278812439
	.long	1062002444
	.align 8
.Llgamma_r_C34:
	.long	-1276570409
	.long	1064185599
	.align 8
.Llgamma_r_C35:
	.long	-1760888340
	.long	1066559207
	.align 8
.Llgamma_r_C36:
	.long	-1916353271
	.long	1069736999
	.align 8
.Llgamma_r_C37:
	.long	-1534421217
	.long	-1135556662
	.align 8
.Llgamma_r_C38:
	.long	-1128035774
	.long	1069488569
	.align 8
.Llgamma_r_C39:
	.long	-1087657207
	.long	1066100619
	.align 8
.Llgamma_r_C40:
	.long	-167704284
	.long	1070419630
	.align 8
.Llgamma_r_C41:
	.long	1156219984
	.long	1072646518
	.align 8
.Llgamma_r_C42:
	.long	-786842257
	.long	1073170268
	.align 8
.Llgamma_r_C43:
	.long	-1962910209
	.long	1071923230
	.align 8
.Llgamma_r_C44:
	.long	1473302369
	.long	1063934651
	.align 8
.Llgamma_r_C45:
	.long	-699171704
	.long	1069198933
	.align 8
.Llgamma_r_C46:
	.long	-464498513
	.long	1072209403
	.align 8
.Llgamma_r_C47:
	.long	-1540679435
	.long	1073809189
	.align 8
.Llgamma_r_C48:
	.long	-1027776100
	.long	1073980887
	.align 8
.Llgamma_r_C49:
	.long	0
	.long	-1075838976
	.align 8
.Llgamma_r_C50:
	.long	-585635515
	.long	1057013740
	.align 8
.Llgamma_r_C51:
	.long	1936257593
	.long	1063134902
	.align 8
.Llgamma_r_C52:
	.long	2123602273
	.long	1067141148
	.align 8
.Llgamma_r_C53:
	.long	-1092226313
	.long	1069726620
	.align 8
.Llgamma_r_C54:
	.long	1326686041
	.long	1070913935
	.align 8
.Llgamma_r_C55:
	.long	920782968
	.long	1070302347
	.align 8
.Llgamma_r_C56:
	.long	-1514962624
	.long	1054784247
	.align 8
.Llgamma_r_C57:
	.long	-901666469
	.long	1061780954
	.align 8
.Llgamma_r_C58:
	.long	1949226101
	.long	1066604522
	.align 8
.Llgamma_r_C59:
	.long	-855908569
	.long	1069941229
	.align 8
.Llgamma_r_C60:
	.long	-1814831908
	.long	1072110104
	.align 8
.Llgamma_r_C61:
	.long	1657056116
	.long	1073104295
	.align 8
.Llgamma_r_C62:
	.long	0
	.long	1075314688
	.align 8
.Llgamma_r_C63:
	.long	0
	.long	1075052544
	.align 8
.Llgamma_r_C64:
	.long	0
	.long	1074266112
	.align 8
.Llgamma_r_C65:
	.long	194921444
	.long	-1084573539
	.align 8
.Llgamma_r_C66:
	.long	1289410001
	.long	1061906362
	.align 8
.Llgamma_r_C67:
	.long	-1945114815
	.long	1061388491
	.align 8
.Llgamma_r_C68:
	.long	-1731249994
	.long	1061814687
	.align 8
.Llgamma_r_C69:
	.long	380644956
	.long	1063698796
	.align 8
.Llgamma_r_C70:
	.long	1431655739
	.long	1068848469
	.align 8
.Llgamma_r_C71:
	.long	-1865843351
	.long	1071304675
	.hidden	__velc_gamma_cos
	.hidden	__velc_gamma_sin
	.text
	.section	.text.__lgammaf_r,"ax",@progbits
	.globl	__lgammaf_r
	.hidden	__lgammaf_r
	.type	__lgammaf_r, @function
__lgammaf_r:
	push	r14
	movaps	xmm3, xmm0
	push	r13
	movd	r13d, xmm0
	push	r12
	mov	r12d, r13d
	push	rbp
	and	r12d, 2147483647
	push	rbx
	sub	rsp, 32
	mov	DWORD PTR [rdi], 1
	cmp	r12d, 2139095039
	ja	.Llgammaf_r_55
	mov	ebx, r13d
	mov	rbp, rdi
	shr	ebx, 31
	cmp	r12d, 889192447
	jbe	.Llgammaf_r_56
	test	ebx, ebx
	jne	.Llgammaf_r_6
	lea	eax, -1065353216[r12]
	pxor	xmm1, xmm1
	test	eax, -8388609
	je	.Llgammaf_r_1
.Llgammaf_r_7:
	and	r13d, 1073741824
	jne	.Llgammaf_r_20
	cmp	r12d, 1063675494
	jbe	.Llgammaf_r_57
	cmp	r12d, 1071490583
	jbe	.Llgammaf_r_26
	movss	xmm0, DWORD PTR .Llgammaf_r_C9[rip]
	pxor	xmm4, xmm4
	subss	xmm0, xmm3
.Llgammaf_r_23:
	movaps	xmm5, xmm0
	movss	xmm1, DWORD PTR .Llgammaf_r_C11[rip]
	movss	xmm3, DWORD PTR .Llgammaf_r_C17[rip]
	mulss	xmm5, xmm0
	mulss	xmm1, xmm5
	mulss	xmm3, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C12[rip]
	addss	xmm3, DWORD PTR .Llgammaf_r_C18[rip]
	mulss	xmm1, xmm5
	mulss	xmm3, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C13[rip]
	addss	xmm3, DWORD PTR .Llgammaf_r_C19[rip]
	mulss	xmm1, xmm5
	mulss	xmm3, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C14[rip]
	addss	xmm3, DWORD PTR .Llgammaf_r_C20[rip]
	mulss	xmm1, xmm5
	mulss	xmm3, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C15[rip]
	addss	xmm3, DWORD PTR .Llgammaf_r_C21[rip]
	mulss	xmm1, xmm5
	mulss	xmm3, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C16[rip]
	addss	xmm3, DWORD PTR .Llgammaf_r_C22[rip]
	mulss	xmm1, xmm0
	mulss	xmm3, xmm5
	mulss	xmm0, DWORD PTR .Llgammaf_r_C3[rip]
	addss	xmm1, xmm3
	subss	xmm1, xmm0
	addss	xmm1, xmm4
.Llgammaf_r_28:
	test	ebx, ebx
	je	.Llgammaf_r_1
.Llgammaf_r_19:
	subss	xmm2, xmm1
	movaps	xmm1, xmm2
	jmp	.Llgammaf_r_1
.Llgammaf_r_55:
	mulss	xmm3, xmm0
	movaps	xmm1, xmm3
.Llgammaf_r_1:
	add	rsp, 32
	movaps	xmm0, xmm1
	pop	rbx
	pop	rbp
	pop	r12
	pop	r13
	pop	r14
	ret
.Llgammaf_r_56:
	test	ebx, ebx
	jne	.Llgammaf_r_50
	movss	xmm6, DWORD PTR .Llgammaf_r_C2[rip]
	movaps	XMMWORD PTR [rsp], xmm6
.Llgammaf_r_5:
	movaps	xmm0, xmm3
	call	logf@PLT
	movaps	xmm7, XMMWORD PTR [rsp]
	xorps	xmm7, xmm0
	movaps	xmm1, xmm7
	jmp	.Llgammaf_r_1
.Llgammaf_r_50:
	movss	xmm7, DWORD PTR .Llgammaf_r_C2[rip]
	mov	DWORD PTR [rdi], -1
	movaps	XMMWORD PTR [rsp], xmm7
	xorps	xmm3, xmm7
	jmp	.Llgammaf_r_5
.Llgammaf_r_6:
	movss	xmm6, DWORD PTR .Llgammaf_r_C2[rip]
	movss	xmm2, DWORD PTR .Llgammaf_r_C3[rip]
	movss	DWORD PTR 24[rsp], xmm0
	movaps	XMMWORD PTR [rsp], xmm6
	xorps	xmm6, xmm3
	mulss	xmm2, xmm6
	movss	DWORD PTR 28[rsp], xmm6
	movaps	xmm0, xmm2
	movss	DWORD PTR 20[rsp], xmm2
	call	floorf@PLT
	movss	xmm2, DWORD PTR 20[rsp]
	subss	xmm2, xmm0
	movaps	xmm0, xmm2
	addss	xmm0, xmm2
	movaps	xmm1, xmm0
	movss	DWORD PTR 20[rsp], xmm0
	mulss	xmm1, DWORD PTR .Llgammaf_r_C4[rip]
	cvttss2si	r14d, xmm1
	mov	edi, r14d
	add	r14d, 1
	call	{quadrant}
	mov	edx, r14d
	pxor	xmm1, xmm1
	movss	xmm0, DWORD PTR 20[rsp]
	shr	edx, 31
	movss	xmm3, DWORD PTR 24[rsp]
	add	edx, r14d
	sar	edx
	cmp	eax, 2
	movss	DWORD PTR 20[rsp], xmm3
	cvtsi2ss	xmm1, edx
	mulss	xmm1, DWORD PTR .Llgammaf_r_C3[rip]
	subss	xmm0, xmm1
	cvtss2sd	xmm0, xmm0
	mulsd	xmm0, QWORD PTR .Llgammaf_r_C5[rip]
	je	.Llgammaf_r_8
	cmp	eax, 3
	je	.Llgammaf_r_9
	cmp	eax, 1
	je	.Llgammaf_r_10
.Llgammaf_r_53:
	call	__velc_lgamma_sindf
	movss	xmm3, DWORD PTR 20[rsp]
.Llgammaf_r_11:
	pxor	xmm1, xmm1
	comiss	xmm0, xmm1
	jp	.Llgammaf_r_17
	je	.Llgammaf_r_12
	ja	.Llgammaf_r_13
.Llgammaf_r_17:
	xorps	xmm0, XMMWORD PTR [rsp]
	jmp	.Llgammaf_r_18
.Llgammaf_r_10:
	call	__velc_lgamma_cosdf
	movss	xmm3, DWORD PTR 20[rsp]
	jmp	.Llgammaf_r_11
.Llgammaf_r_8:
	xorpd	xmm0, XMMWORD PTR .Llgammaf_r_C6[rip]
	jmp	.Llgammaf_r_53
.Llgammaf_r_9:
	call	__velc_lgamma_cosdf
	movss	xmm3, DWORD PTR 20[rsp]
	xorps	xmm0, XMMWORD PTR [rsp]
	jmp	.Llgammaf_r_11
.Llgammaf_r_12:
	subss	xmm3, xmm3
	movss	xmm1, DWORD PTR .Llgammaf_r_C1[rip]
	divss	xmm1, xmm3
	jmp	.Llgammaf_r_1
.Llgammaf_r_13:
	mov	DWORD PTR 0[rbp], -1
.Llgammaf_r_18:
	mulss	xmm0, DWORD PTR 28[rsp]
	movss	xmm1, DWORD PTR .Llgammaf_r_C7[rip]
	divss	xmm1, xmm0
	movaps	xmm0, xmm1
	call	logf@PLT
	lea	eax, -1065353216[r12]
	movaps	xmm2, xmm0
	test	eax, -8388609
	je	.Llgammaf_r_38
	movss	xmm3, DWORD PTR 28[rsp]
	jmp	.Llgammaf_r_7
.Llgammaf_r_57:
	movaps	xmm0, xmm3
	movss	DWORD PTR 20[rsp], xmm2
	movss	DWORD PTR [rsp], xmm3
	call	logf@PLT
	movss	xmm3, DWORD PTR [rsp]
	cmp	r12d, 1060850207
	movss	xmm2, DWORD PTR 20[rsp]
	movaps	xmm4, xmm0
	xorps	xmm4, XMMWORD PTR .Llgammaf_r_C2[rip]
	jbe	.Llgammaf_r_22
	movss	xmm0, DWORD PTR .Llgammaf_r_C1[rip]
	subss	xmm0, xmm3
	jmp	.Llgammaf_r_23
.Llgammaf_r_22:
	movss	xmm5, DWORD PTR .Llgammaf_r_C1[rip]
	cmp	r12d, 1047343879
	jbe	.Llgammaf_r_24
	subss	xmm3, DWORD PTR .Llgammaf_r_C8[rip]
	jmp	.Llgammaf_r_25
.Llgammaf_r_26:
	cmp	r12d, 1067296287
	jbe	.Llgammaf_r_27
	subss	xmm3, DWORD PTR .Llgammaf_r_C10[rip]
	pxor	xmm4, xmm4
.Llgammaf_r_25:
	movaps	xmm0, xmm3
	movss	xmm1, DWORD PTR .Llgammaf_r_C23[rip]
	mulss	xmm0, xmm3
	movaps	xmm5, xmm0
	mulss	xmm5, xmm3
	mulss	xmm1, xmm5
	subss	xmm1, DWORD PTR .Llgammaf_r_C24[rip]
	mulss	xmm1, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C25[rip]
	mulss	xmm1, xmm5
	subss	xmm1, DWORD PTR .Llgammaf_r_C26[rip]
	mulss	xmm1, xmm5
	addss	xmm1, DWORD PTR .Llgammaf_r_C27[rip]
	mulss	xmm1, xmm0
	movss	xmm0, DWORD PTR .Llgammaf_r_C28[rip]
	mulss	xmm0, xmm5
	subss	xmm0, DWORD PTR .Llgammaf_r_C29[rip]
	mulss	xmm0, xmm5
	addss	xmm0, DWORD PTR .Llgammaf_r_C30[rip]
	mulss	xmm0, xmm5
	subss	xmm0, DWORD PTR .Llgammaf_r_C31[rip]
	mulss	xmm0, xmm5
	addss	xmm0, DWORD PTR .Llgammaf_r_C32[rip]
	mulss	xmm0, xmm3
	movss	xmm3, DWORD PTR .Llgammaf_r_C33[rip]
	mulss	xmm3, xmm5
	addss	xmm3, DWORD PTR .Llgammaf_r_C34[rip]
	mulss	xmm3, xmm5
	subss	xmm3, DWORD PTR .Llgammaf_r_C35[rip]
	mulss	xmm3, xmm5
	addss	xmm3, DWORD PTR .Llgammaf_r_C36[rip]
	mulss	xmm3, xmm5
	subss	xmm3, DWORD PTR .Llgammaf_r_C37[rip]
	addss	xmm0, xmm3
	movss	xmm3, DWORD PTR .Llgammaf_r_C38[rip]
	mulss	xmm0, xmm5
	subss	xmm3, xmm0
	subss	xmm1, xmm3
	subss	xmm1, DWORD PTR .Llgammaf_r_C39[rip]
	addss	xmm1, xmm4
	jmp	.Llgammaf_r_28
.Llgammaf_r_27:
	movss	xmm5, DWORD PTR .Llgammaf_r_C1[rip]
	pxor	xmm4, xmm4
	subss	xmm3, xmm5
.Llgammaf_r_24:
	movss	xmm1, DWORD PTR .Llgammaf_r_C40[rip]
	movss	xmm0, DWORD PTR .Llgammaf_r_C45[rip]
	mulss	xmm1, xmm3
	mulss	xmm0, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C41[rip]
	addss	xmm0, DWORD PTR .Llgammaf_r_C46[rip]
	mulss	xmm1, xmm3
	mulss	xmm0, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C42[rip]
	addss	xmm0, DWORD PTR .Llgammaf_r_C47[rip]
	mulss	xmm1, xmm3
	mulss	xmm0, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C43[rip]
	addss	xmm0, DWORD PTR .Llgammaf_r_C48[rip]
	mulss	xmm1, xmm3
	mulss	xmm0, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C44[rip]
	addss	xmm0, DWORD PTR .Llgammaf_r_C49[rip]
	mulss	xmm1, xmm3
	mulss	xmm0, xmm3
	subss	xmm1, DWORD PTR .Llgammaf_r_C16[rip]
	mulss	xmm1, xmm3
	mulss	xmm3, DWORD PTR .Llgammaf_r_C50[rip]
	addss	xmm0, xmm5
	divss	xmm1, xmm0
	addss	xmm1, xmm3
	addss	xmm1, xmm4
	jmp	.Llgammaf_r_28
.Llgammaf_r_20:
	cmp	r12d, 1090519039
	ja	.Llgammaf_r_29
	cvttss2si	eax, xmm3
	pxor	xmm1, xmm1
	movss	xmm5, DWORD PTR .Llgammaf_r_C1[rip]
	cvtsi2ss	xmm1, eax
	sub	eax, 3
	subss	xmm3, xmm1
	movss	xmm1, DWORD PTR .Llgammaf_r_C51[rip]
	mulss	xmm1, xmm3
	movaps	xmm0, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C52[rip]
	mulss	xmm1, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C53[rip]
	mulss	xmm1, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C54[rip]
	mulss	xmm1, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C55[rip]
	mulss	xmm1, xmm3
	addss	xmm1, DWORD PTR .Llgammaf_r_C56[rip]
	mulss	xmm1, xmm3
	subss	xmm1, DWORD PTR .Llgammaf_r_C16[rip]
	mulss	xmm1, xmm3
	mulss	xmm3, DWORD PTR .Llgammaf_r_C57[rip]
	addss	xmm3, DWORD PTR .Llgammaf_r_C58[rip]
	mulss	xmm3, xmm0
	addss	xmm3, DWORD PTR .Llgammaf_r_C59[rip]
	mulss	xmm3, xmm0
	addss	xmm3, DWORD PTR .Llgammaf_r_C60[rip]
	mulss	xmm3, xmm0
	addss	xmm3, DWORD PTR .Llgammaf_r_C61[rip]
	mulss	xmm3, xmm0
	addss	xmm3, DWORD PTR .Llgammaf_r_C62[rip]
	mulss	xmm3, xmm0
	addss	xmm3, xmm5
	divss	xmm1, xmm3
	movss	xmm3, DWORD PTR .Llgammaf_r_C3[rip]
	mulss	xmm3, xmm0
	addss	xmm1, xmm3
	cmp	eax, 4
	ja	.Llgammaf_r_28
	lea	rdx, .Llgammaf_r_31[rip]
	movsxd	rax, DWORD PTR [rdx+rax*4]
	add	rax, rdx
	jmp	rax
	.section	.rodata.__lgammaf_r,"a",@progbits
	.align 4
	.align 4
.Llgammaf_r_31:
	.long	.Llgammaf_r_35-.Llgammaf_r_31
	.long	.Llgammaf_r_40-.Llgammaf_r_31
	.long	.Llgammaf_r_33-.Llgammaf_r_31
	.long	.Llgammaf_r_42-.Llgammaf_r_31
	.long	.Llgammaf_r_30-.Llgammaf_r_31
	.section	.text.__lgammaf_r
.Llgammaf_r_30:
	movss	xmm3, DWORD PTR .Llgammaf_r_C63[rip]
	addss	xmm3, xmm0
	jmp	.Llgammaf_r_32
.Llgammaf_r_42:
	movaps	xmm3, xmm5
.Llgammaf_r_32:
	movss	xmm5, DWORD PTR .Llgammaf_r_C64[rip]
	addss	xmm5, xmm0
	mulss	xmm5, xmm3
.Llgammaf_r_33:
	movss	xmm3, DWORD PTR .Llgammaf_r_C4[rip]
	addss	xmm3, xmm0
	mulss	xmm3, xmm5
.Llgammaf_r_34:
	movss	xmm5, DWORD PTR .Llgammaf_r_C65[rip]
	addss	xmm5, xmm0
	mulss	xmm5, xmm3
.Llgammaf_r_35:
	addss	xmm0, DWORD PTR .Llgammaf_r_C9[rip]
	movss	DWORD PTR 20[rsp], xmm1
	movss	DWORD PTR [rsp], xmm2
	mulss	xmm0, xmm5
	call	logf@PLT
	movss	xmm1, DWORD PTR 20[rsp]
	movss	xmm2, DWORD PTR [rsp]
	addss	xmm1, xmm0
	jmp	.Llgammaf_r_28
.Llgammaf_r_40:
	movaps	xmm3, xmm5
	jmp	.Llgammaf_r_34
.Llgammaf_r_29:
	movss	DWORD PTR 20[rsp], xmm2
	movaps	xmm0, xmm3
	movss	DWORD PTR [rsp], xmm3
	cmp	r12d, 1551892479
	ja	.Llgammaf_r_36
	call	logf@PLT
	movss	xmm3, DWORD PTR [rsp]
	movss	xmm5, DWORD PTR .Llgammaf_r_C1[rip]
	movaps	xmm6, xmm0
	movss	xmm4, DWORD PTR .Llgammaf_r_C66[rip]
	movss	xmm2, DWORD PTR 20[rsp]
	movaps	xmm0, xmm5
	subss	xmm6, xmm5
	divss	xmm0, xmm3
	subss	xmm3, DWORD PTR .Llgammaf_r_C3[rip]
	movaps	xmm1, xmm0
	mulss	xmm1, xmm0
	mulss	xmm4, xmm1
	addss	xmm4, DWORD PTR .Llgammaf_r_C67[rip]
	mulss	xmm4, xmm1
	subss	xmm4, DWORD PTR .Llgammaf_r_C68[rip]
	mulss	xmm4, xmm1
	addss	xmm4, DWORD PTR .Llgammaf_r_C69[rip]
	mulss	xmm4, xmm1
	subss	xmm4, DWORD PTR .Llgammaf_r_C70[rip]
	mulss	xmm1, xmm4
	addss	xmm1, DWORD PTR .Llgammaf_r_C71[rip]
	mulss	xmm1, xmm0
	movaps	xmm0, xmm3
	mulss	xmm0, xmm6
	addss	xmm1, DWORD PTR .Llgammaf_r_C72[rip]
	addss	xmm1, xmm0
	jmp	.Llgammaf_r_28
.Llgammaf_r_36:
	call	logf@PLT
	movss	xmm3, DWORD PTR [rsp]
	movss	xmm2, DWORD PTR 20[rsp]
	movaps	xmm1, xmm0
	subss	xmm1, DWORD PTR .Llgammaf_r_C1[rip]
	mulss	xmm1, xmm3
	jmp	.Llgammaf_r_28
.Llgammaf_r_38:
	pxor	xmm1, xmm1
	jmp	.Llgammaf_r_19
	.size	__lgammaf_r, .-__lgammaf_r
	.weak	lgammaf_r
	.set	lgammaf_r,__lgammaf_r
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Llgammaf_r_C1:
	.long	1065353216
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Llgammaf_r_C2:
	.long	-2147483648
	.long	0
	.long	0
	.long	0
	.section	.rodata.cst4
	.align 4
.Llgammaf_r_C3:
	.long	1056964608
	.align 4
.Llgammaf_r_C4:
	.long	1082130432
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Llgammaf_r_C5:
	.long	1413754136
	.long	1074340347
	.section	.rodata.cst16
	.align 16
.Llgammaf_r_C6:
	.long	0
	.long	-2147483648
	.long	0
	.long	0
	.section	.rodata.cst4
	.align 4
.Llgammaf_r_C7:
	.long	1078530011
	.align 4
.Llgammaf_r_C8:
	.long	1055677196
	.align 4
.Llgammaf_r_C9:
	.long	1073741824
	.align 4
.Llgammaf_r_C10:
	.long	1069225667
	.align 4
.Llgammaf_r_C11:
	.long	936608674
	.align 4
.Llgammaf_r_C12:
	.long	963090279
	.align 4
.Llgammaf_r_C13:
	.long	983323809
	.align 4
.Llgammaf_r_C14:
	.long	1005716094
	.align 4
.Llgammaf_r_C15:
	.long	1032450049
	.align 4
.Llgammaf_r_C16:
	.long	1033773887
	.align 4
.Llgammaf_r_C17:
	.long	943467637
	.align 4
.Llgammaf_r_C18:
	.long	954369093
	.align 4
.Llgammaf_r_C19:
	.long	973452852
	.align 4
.Llgammaf_r_C20:
	.long	993881798
	.align 4
.Llgammaf_r_C21:
	.long	1017682197
	.align 4
.Llgammaf_r_C22:
	.long	1051007590
	.align 4
.Llgammaf_r_C23:
	.long	967146347
	.align 4
.Llgammaf_r_C24:
	.long	985134198
	.align 4
.Llgammaf_r_C25:
	.long	1002956551
	.align 4
.Llgammaf_r_C26:
	.long	1023823175
	.align 4
.Llgammaf_r_C27:
	.long	1056422238
	.align 4
.Llgammaf_r_C28:
	.long	967830007
	.align 4
.Llgammaf_r_C29:
	.long	973942917
	.align 4
.Llgammaf_r_C30:
	.long	991172249
	.align 4
.Llgammaf_r_C31:
	.long	1009319166
	.align 4
.Llgammaf_r_C32:
	.long	1032083989
	.align 4
.Llgammaf_r_C33:
	.long	-1180436185
	.align 4
.Llgammaf_r_C34:
	.long	979826791
	.align 4
.Llgammaf_r_C35:
	.long	997292030
	.align 4
.Llgammaf_r_C36:
	.long	1016280893
	.align 4
.Llgammaf_r_C37:
	.long	1041703228
	.align 4
.Llgammaf_r_C38:
	.long	837164114
	.align 4
.Llgammaf_r_C39:
	.long	1039715789
	.align 4
.Llgammaf_r_C40:
	.long	1012612190
	.align 4
.Llgammaf_r_C41:
	.long	1047164280
	.align 4
.Llgammaf_r_C42:
	.long	1064979378
	.align 4
.Llgammaf_r_C43:
	.long	1069169383
	.align 4
.Llgammaf_r_C44:
	.long	1059193076
	.align 4
.Llgammaf_r_C45:
	.long	995284443
	.align 4
.Llgammaf_r_C46:
	.long	1037398703
	.align 4
.Llgammaf_r_C47:
	.long	1061482463
	.align 4
.Llgammaf_r_C48:
	.long	1074280749
	.align 4
.Llgammaf_r_C49:
	.long	1075654334
	.align 4
.Llgammaf_r_C50:
	.long	-1090519040
	.align 4
.Llgammaf_r_C51:
	.long	939917159
	.align 4
.Llgammaf_r_C52:
	.long	988886452
	.align 4
.Llgammaf_r_C53:
	.long	1020936420
	.align 4
.Llgammaf_r_C54:
	.long	1041620198
	.align 4
.Llgammaf_r_C55:
	.long	1051118714
	.align 4
.Llgammaf_r_C56:
	.long	1046226010
	.align 4
.Llgammaf_r_C57:
	.long	922081213
	.align 4
.Llgammaf_r_C58:
	.long	978054870
	.align 4
.Llgammaf_r_C59:
	.long	1016643412
	.align 4
.Llgammaf_r_C60:
	.long	1043337070
	.align 4
.Llgammaf_r_C61:
	.long	1060688069
	.align 4
.Llgammaf_r_C62:
	.long	1068641595
	.align 4
.Llgammaf_r_C63:
	.long	1086324736
	.align 4
.Llgammaf_r_C64:
	.long	1084227584
	.align 4
.Llgammaf_r_C65:
	.long	1077936128
	.align 4
.Llgammaf_r_C66:
	.long	-1160395544
	.align 4
.Llgammaf_r_C67:
	.long	979058130
	.align 4
.Llgammaf_r_C68:
	.long	974915164
	.align 4
.Llgammaf_r_C69:
	.long	978324733
	.align 4
.Llgammaf_r_C70:
	.long	993397601
	.align 4
.Llgammaf_r_C71:
	.long	1034594987
	.align 4
.Llgammaf_r_C72:
	.long	1054244637
	.hidden	__velc_lgamma_cosdf
	.hidden	__velc_lgamma_sindf
