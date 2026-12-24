	.text
	.section	.text.exp10l,"ax",@progbits
	.globl	exp10l
	.type	exp10l, @function
exp10l:
	sub	rsp, 72
	lea	rdi, 48[rsp]
	push	QWORD PTR 88[rsp]
	push	QWORD PTR 88[rsp]
	call	modfl@PLT
	mov	edi, DWORD PTR 72[rsp]
	mov	rsi, QWORD PTR 64[rsp]
	pop	rcx
	pop	r8
	mov	rax, rdi
	and	ax, 32767
	cmp	ax, 16386
	ja	.Lexp10l_2
	fldz
	fxch	st(1)
	fucomi	st, st(1)
	fstp	st(1)
	jp	.Lexp10l_3
	jne	.Lexp10l_3
	fstp	st(0)
	fnstcw	WORD PTR 46[rsp]
	mov	QWORD PTR [rsp], rsi
	mov	DWORD PTR 8[rsp], edi
	fld	TBYTE PTR [rsp]
	movzx	eax, WORD PTR 46[rsp]
	or	ah, 12
	mov	WORD PTR 44[rsp], ax
	fldcw	WORD PTR 44[rsp]
	fistp	DWORD PTR [rsp]
	fldcw	WORD PTR 46[rsp]
	mov	edi, DWORD PTR [rsp]
	call	{slot}
	lea	rdx, p10.0[rip]
	cdqe
	sal	rax, 4
	fld	TBYTE PTR [rdx+rax]
.Lexp10l_7:
	add	rsp, 72
	ret
.Lexp10l_3:
	fld	TBYTE PTR .Lexp10l_C1[rip]
	sub	rsp, 16
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	exp2l@PLT
	fnstcw	WORD PTR 62[rsp]
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 64[rsp]
	movzx	eax, WORD PTR 62[rsp]
	or	ah, 12
	mov	WORD PTR 60[rsp], ax
	fldcw	WORD PTR 60[rsp]
	fistp	DWORD PTR 16[rsp]
	fldcw	WORD PTR 62[rsp]
	mov	edi, DWORD PTR 16[rsp]
	call	{slot}
	lea	rdx, p10.0[rip]
	cdqe
	sal	rax, 4
	fld	TBYTE PTR [rdx+rax]
	fld	TBYTE PTR 32[rsp]
	pop	rax
	pop	rdx
	fmulp	st(1), st
	jmp	.Lexp10l_7
.Lexp10l_2:
	fstp	st(0)
	push	QWORD PTR 88[rsp]
	fld	DWORD PTR .Lexp10l_C2[rip]
	push	QWORD PTR 88[rsp]
	fstp	TBYTE PTR 16[rsp]
	push	QWORD PTR 24[rsp]
	push	QWORD PTR 24[rsp]
	call	powl@PLT
	add	rsp, 32
	jmp	.Lexp10l_7
	.size	exp10l, .-exp10l
	.weak	pow10l
	.set	pow10l,exp10l
	.section	.rodata.p10.0,"a"
	.align 32
	.type	p10.0, @object
	.size	p10.0, 496
p10.0:
	.long	984657113
	.long	-1877115657
	.long	16333
	.long	0
	.long	157079567
	.long	-1272652747
	.long	16336
	.long	0
	.long	1270091283
	.long	-517074110
	.long	16339
	.long	0
	.long	1867548876
	.long	-1933784055
	.long	16343
	.long	0
	.long	-886789377
	.long	-1343488245
	.long	16346
	.long	0
	.long	-1108486721
	.long	-605618482
	.long	16349
	.long	0
	.long	917808535
	.long	-1989124287
	.long	16353
	.long	0
	.long	-2073964803
	.long	-1412663535
	.long	16356
	.long	0
	.long	-444972356
	.long	-692087595
	.long	16359
	.long	0
	.long	-1351849546
	.long	-2043167483
	.long	16363
	.long	0
	.long	457671715
	.long	-1480217529
	.long	16366
	.long	0
	.long	-501652180
	.long	-776530088
	.long	16369
	.long	0
	.long	-1924145349
	.long	-2095944041
	.long	16373
	.long	0
	.long	1889785610
	.long	-1546188227
	.long	16376
	.long	0
	.long	-858993459
	.long	-858993460
	.long	16379
	.long	0
	.long	0
	.long	-2147483648
	.long	16383
	.long	0
	.long	0
	.long	-1610612736
	.long	16386
	.long	0
	.long	0
	.long	-939524096
	.long	16389
	.long	0
	.long	0
	.long	-100663296
	.long	16392
	.long	0
	.long	0
	.long	-1673527296
	.long	16396
	.long	0
	.long	0
	.long	-1018167296
	.long	16399
	.long	0
	.long	0
	.long	-198967296
	.long	16402
	.long	0
	.long	0
	.long	-1734967296
	.long	16406
	.long	0
	.long	0
	.long	-1094967296
	.long	16409
	.long	0
	.long	0
	.long	-294967296
	.long	16412
	.long	0
	.long	0
	.long	-1794967296
	.long	16416
	.long	0
	.long	0
	.long	-1169967296
	.long	16419
	.long	0
	.long	0
	.long	-388717296
	.long	16422
	.long	0
	.long	0
	.long	-1853561046
	.long	16426
	.long	0
	.long	-2147483648
	.long	-1243209484
	.long	16429
	.long	0
	.long	-1610612736
	.long	-480270031
	.long	16432
	.long	0
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lexp10l_C1:
	.long	-853832962
	.long	-728074165
	.long	16384
	.long	0
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lexp10l_C2:
	.long	1092616192
