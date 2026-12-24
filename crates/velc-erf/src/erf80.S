/* Pinned musl ld80 instructions generated from licensed erfl.c, with live Rust dispatch key. */
	.text
	.section	.text..Lerf80_tail,"ax",@progbits
	.type	.Lerf80_tail, @function
.Lerf80_tail:
	push	rbx
	sub	rsp, 96
	cmp	edi, 1073717247
	jbe	.Lerf80_9
	push	QWORD PTR 120[rsp]
	mov	ebx, edi
	push	QWORD PTR 120[rsp]
	call	fabsl@PLT
	fld	st(0)
	fstp	TBYTE PTR 16[rsp]
	pop	rax
	pop	rdx
	fld	st(0)
	fmulp	st(1), st
	fld1
	fdivrp	st(1), st
	cmp	ebx, 1073788634
	ja	.Lerf80_4
	fld	TBYTE PTR .Lerf80_C17[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C18[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C19[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C20[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C21[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C22[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C23[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C24[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C25[rip]
	faddp	st(1), st
	fld	TBYTE PTR .Lerf80_C26[rip]
	fsubr	st, st(2)
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C27[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C28[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C29[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C30[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C31[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C32[rip]
	fsubp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C33[rip]
	fsubp	st(1), st
	fmulp	st(2), st
	fld	TBYTE PTR .Lerf80_C34[rip]
	fsubp	st(2), st
	fxch	st(1)
.Lerf80_5:
	fstp	TBYTE PTR 64[rsp]
	mov	rax, QWORD PTR [rsp]
	sub	rsp, 16
	movabs	rdx, -1099511627776
	and	rax, rdx
	fstp	TBYTE PTR 64[rsp]
	fld	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR 96[rsp]
	mov	QWORD PTR 96[rsp], rax
	fld	TBYTE PTR 96[rsp]
	fld	st(0)
	fchs
	fmul	st, st(1)
	fxch	st(1)
	fstp	TBYTE PTR 48[rsp]
	fsub	DWORD PTR .Lerf80_C61[rip]
	fstp	TBYTE PTR [rsp]
	call	expl@PLT
	sub	rsp, 16
	fstp	TBYTE PTR 48[rsp]
	fld	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 64[rsp]
	fsubr	st(1), st
	fld	TBYTE PTR 32[rsp]
	faddp	st(1), st
	fmulp	st(1), st
	fld	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 96[rsp]
	fdivp	st(1), st
	faddp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	expl@PLT
	fld	TBYTE PTR 48[rsp]
	fmulp	st(1), st
	fld	TBYTE PTR 32[rsp]
	add	rsp, 32
	fdivp	st(1), st
.Lerf80_1:
	add	rsp, 96
	pop	rbx
	ret
.Lerf80_9:
	push	QWORD PTR 120[rsp]
	push	QWORD PTR 120[rsp]
	call	fabsl@PLT
	pop	rcx
	pop	rsi
	fld1
	fsubp	st(1), st
	fld	TBYTE PTR .Lerf80_C1[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C2[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C3[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C4[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C5[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C6[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C7[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C8[rip]
	fsubp	st(1), st
	fld	TBYTE PTR .Lerf80_C9[rip]
	fadd	st, st(2)
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C10[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C11[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C12[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C13[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C14[rip]
	faddp	st(1), st
	fmulp	st(2), st
	fld	TBYTE PTR .Lerf80_C15[rip]
	faddp	st(2), st
	fdivrp	st(1), st
	fsubr	DWORD PTR .Lerf80_C16[rip]
	jmp	.Lerf80_1
.Lerf80_4:
	cmp	ebx, 1073861972
	ja	.Lerf80_6
	fld	TBYTE PTR .Lerf80_C35[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C36[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C37[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C38[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C39[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C40[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C41[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C42[rip]
	fsubp	st(1), st
	fld	TBYTE PTR .Lerf80_C43[rip]
	fadd	st, st(2)
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C44[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C45[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C46[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C47[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C48[rip]
	faddp	st(1), st
	fmulp	st(2), st
	fld	TBYTE PTR .Lerf80_C49[rip]
	faddp	st(2), st
	fxch	st(1)
	jmp	.Lerf80_5
.Lerf80_6:
	fld	TBYTE PTR .Lerf80_C50[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C51[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C52[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C53[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C54[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C55[rip]
	fsubp	st(1), st
	fld	TBYTE PTR .Lerf80_C56[rip]
	fadd	st, st(2)
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C57[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C58[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C59[rip]
	faddp	st(1), st
	fmulp	st(2), st
	fld	TBYTE PTR .Lerf80_C60[rip]
	faddp	st(2), st
	fxch	st(1)
	jmp	.Lerf80_5
	.size	.Lerf80_tail, .-.Lerf80_tail
	.section	.text.erfl,"ax",@progbits
	.globl	erfl
	.type	erfl, @function
erfl:
    sub rsp,24
    movzx edi,word ptr [rsp+40]
    mov eax,edi
    shr eax,15
    mov dword ptr [rsp+12],eax
    mov rsi,qword ptr [rsp+32]
    call {key}
    mov edi,eax
    mov eax,dword ptr [rsp+12]
	cmp	edi, 2147418111
	ja	.Lerf80_21
	cmp	edi, 1073666047
	ja	.Lerf80_13
	cmp	edi, 1071546367
	ja	.Lerf80_14
	fld	TBYTE PTR 32[rsp]
	fmul	DWORD PTR .Lerf80_C64[rip]
	fld	TBYTE PTR .Lerf80_C65[rip]
	fld	TBYTE PTR 32[rsp]
	fmulp	st(1), st
	faddp	st(1), st
	fmul	DWORD PTR .Lerf80_C66[rip]
	jmp	.Lerf80_10
.Lerf80_21:
	movzx	eax, ax
	mov	edx, 1
	add	eax, eax
	sub	edx, eax
	mov	DWORD PTR 12[rsp], edx
	fild	DWORD PTR 12[rsp]
	fld1
	fld	TBYTE PTR 32[rsp]
	fdivp	st(1), st
	faddp	st(1), st
.Lerf80_10:
	add	rsp, 24
	ret
.Lerf80_14:
	fld	TBYTE PTR 32[rsp]
	fld	st(0)
	fmul	st, st(0)
	fld	TBYTE PTR .Lerf80_C67[rip]
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C68[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C69[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C70[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C71[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C72[rip]
	faddp	st(1), st
	fld	TBYTE PTR .Lerf80_C73[rip]
	fadd	st, st(2)
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C74[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C75[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C76[rip]
	faddp	st(1), st
	fmul	st, st(2)
	fld	TBYTE PTR .Lerf80_C77[rip]
	faddp	st(1), st
	fmulp	st(2), st
	fld	TBYTE PTR .Lerf80_C78[rip]
	faddp	st(2), st
	fdivrp	st(1), st
	fmul	st, st(1)
	faddp	st(1), st
	jmp	.Lerf80_10
.Lerf80_13:
	cmp	edi, 1073861972
	jbe	.Lerf80_22
	fld1
	fld	TBYTE PTR .Lerf80_C79[rip]
	fsubp	st(1), st
.Lerf80_16:
	test	ax, ax
	je	.Lerf80_10
	fchs
	jmp	.Lerf80_10
.Lerf80_22:
	mov	DWORD PTR 12[rsp], eax
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	call	.Lerf80_tail
	pop	rax
	pop	rdx
	fld1
	mov	eax, DWORD PTR 12[rsp]
	fsubrp	st(1), st
	jmp	.Lerf80_16
	.size	erfl, .-erfl
	.section	.text.erfcl,"ax",@progbits
	.globl	erfcl
	.type	erfcl, @function
erfcl:
	sub	rsp, 40
	fld	TBYTE PTR 48[rsp]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	mov	rax, QWORD PTR 8[rsp]
	mov	rdx, QWORD PTR [rsp]
	mov	edi, eax
	shr	rdx, 48
	sal	edi, 16
	shr	ax, 15
	and	edi, 2147418112
	or	edi, edx
	cmp	edi, 2147418111
	ja	.Lerf80_33
	fstp	st(0)
	cmp	edi, 1073666047
	ja	.Lerf80_26
	cmp	edi, 1069416447
	jbe	.Lerf80_34
	fld	TBYTE PTR .Lerf80_C67[rip]
	fld	TBYTE PTR [rsp]
	fld	st(0)
	fmul	st, st(0)
	fmul	st(2), st
	fld	TBYTE PTR .Lerf80_C68[rip]
	fsubp	st(3), st
	fmul	st(2), st
	fld	TBYTE PTR .Lerf80_C69[rip]
	fsubp	st(3), st
	fmul	st(2), st
	fld	TBYTE PTR .Lerf80_C70[rip]
	fsubp	st(3), st
	fmul	st(2), st
	fld	TBYTE PTR .Lerf80_C71[rip]
	fsubp	st(3), st
	fmul	st(2), st
	fld	TBYTE PTR .Lerf80_C72[rip]
	faddp	st(3), st
	fld	TBYTE PTR .Lerf80_C73[rip]
	fadd	st, st(1)
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C74[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C75[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C76[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lerf80_C77[rip]
	faddp	st(1), st
	fmulp	st(1), st
	fld	TBYTE PTR .Lerf80_C78[rip]
	faddp	st(1), st
	fdivp	st(2), st
	fmul	st(1), st
	cmp	edi, 1073577983
	ja	.Lerf80_28
	faddp	st(1), st
	fld1
	fsubrp	st(1), st
	jmp	.Lerf80_23
.Lerf80_33:
	movzx	eax, ax
	add	eax, eax
	mov	DWORD PTR 28[rsp], eax
	fild	DWORD PTR 28[rsp]
	fld1
	fdivrp	st(2), st
	faddp	st(1), st
.Lerf80_23:
	add	rsp, 40
	ret
.Lerf80_34:
	fld1
	fld	TBYTE PTR [rsp]
	fsubp	st(1), st
	jmp	.Lerf80_23
.Lerf80_28:
	fstp	st(0)
	fld	DWORD PTR .Lerf80_C80[rip]
	fld	TBYTE PTR [rsp]
	fsub	st, st(1)
	faddp	st(2), st
	fsubrp	st(1), st
	jmp	.Lerf80_23
.Lerf80_26:
	cmp	edi, 1074124287
	jbe	.Lerf80_35
	fld	TBYTE PTR .Lerf80_C79[rip]
	test	ax, ax
	je	.Lerf80_31
	fsubr	DWORD PTR .Lerf80_C81[rip]
	jmp	.Lerf80_23
.Lerf80_35:
	test	ax, ax
	je	.Lerf80_30
	push	QWORD PTR 8[rsp]
	push	QWORD PTR 8[rsp]
	call	.Lerf80_tail
	pop	rax
	fsubr	DWORD PTR .Lerf80_C81[rip]
	pop	rdx
	jmp	.Lerf80_23
.Lerf80_30:
	add	rsp, 40
	jmp	.Lerf80_tail
.Lerf80_31:
	fmul	st, st(0)
	jmp	.Lerf80_23
	.size	erfcl, .-erfcl
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lerf80_C1:
	.long	-1758115751
	.long	-1066871785
	.long	16379
	.long	0
	.align 16
.Lerf80_C2:
	.long	505390227
	.long	-317333556
	.long	16383
	.long	0
	.align 16
.Lerf80_C3:
	.long	-1249252236
	.long	-1760682525
	.long	16384
	.long	0
	.align 16
.Lerf80_C4:
	.long	-1412238939
	.long	-2035788305
	.long	16387
	.long	0
	.align 16
.Lerf80_C5:
	.long	1352404112
	.long	-1318078031
	.long	16388
	.long	0
	.align 16
.Lerf80_C6:
	.long	-678876237
	.long	-711921717
	.long	16388
	.long	0
	.align 16
.Lerf80_C7:
	.long	-1484066892
	.long	-1132772530
	.long	16390
	.long	0
	.align 16
.Lerf80_C8:
	.long	-1719481169
	.long	-1982230173
	.long	16383
	.long	0
	.align 16
.Lerf80_C9:
	.long	-1585419104
	.long	-1803203830
	.long	16385
	.long	0
	.align 16
.Lerf80_C10:
	.long	-982618219
	.long	-1504989186
	.long	16387
	.long	0
	.align 16
.Lerf80_C11:
	.long	-1462599380
	.long	-228042139
	.long	16388
	.long	0
	.align 16
.Lerf80_C12:
	.long	64966662
	.long	-1948311487
	.long	16390
	.long	0
	.align 16
.Lerf80_C13:
	.long	1250757164
	.long	-1907509929
	.long	16391
	.long	0
	.align 16
.Lerf80_C14:
	.long	-1682985806
	.long	-1535745264
	.long	16391
	.long	0
	.align 16
.Lerf80_C15:
	.long	2125792576
	.long	-470379683
	.long	16391
	.long	0
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lerf80_C16:
	.long	1042196436
	.section	.rodata.cst16
	.align 16
.Lerf80_C17:
	.long	968920464
	.long	-568887456
	.long	16390
	.long	0
	.align 16
.Lerf80_C18:
	.long	1654480531
	.long	-1791500003
	.long	16394
	.long	0
	.align 16
.Lerf80_C19:
	.long	-1522041178
	.long	-486310675
	.long	16395
	.long	0
	.align 16
.Lerf80_C20:
	.long	1509144298
	.long	-1954479721
	.long	16396
	.long	0
	.align 16
.Lerf80_C21:
	.long	-81785465
	.long	-1627107645
	.long	16395
	.long	0
	.align 16
.Lerf80_C22:
	.long	207773359
	.long	-1334580162
	.long	16393
	.long	0
	.align 16
.Lerf80_C23:
	.long	645943422
	.long	-1170446767
	.long	16390
	.long	0
	.align 16
.Lerf80_C24:
	.long	-287289716
	.long	-1561748982
	.long	16386
	.long	0
	.align 16
.Lerf80_C25:
	.long	591933472
	.long	-1952377729
	.long	16380
	.long	0
	.align 16
.Lerf80_C26:
	.long	-1314188626
	.long	-1942396844
	.long	16390
	.long	0
	.align 16
.Lerf80_C27:
	.long	451250474
	.long	-1280793923
	.long	16394
	.long	0
	.align 16
.Lerf80_C28:
	.long	-72036947
	.long	-492305834
	.long	16396
	.long	0
	.align 16
.Lerf80_C29:
	.long	-980419337
	.long	-519740082
	.long	16397
	.long	0
	.align 16
.Lerf80_C30:
	.long	80294030
	.long	-791308146
	.long	16397
	.long	0
	.align 16
.Lerf80_C31:
	.long	1667980724
	.long	-1027022261
	.long	16396
	.long	0
	.align 16
.Lerf80_C32:
	.long	1298673777
	.long	-1202585743
	.long	16394
	.long	0
	.align 16
.Lerf80_C33:
	.long	712667591
	.long	-1513607850
	.long	16391
	.long	0
	.align 16
.Lerf80_C34:
	.long	653564961
	.long	-584559477
	.long	16386
	.long	0
	.align 16
.Lerf80_C35:
	.long	531584038
	.long	-1285851525
	.long	49151
	.long	0
	.align 16
.Lerf80_C36:
	.long	345153970
	.long	-499711258
	.long	16385
	.long	0
	.align 16
.Lerf80_C37:
	.long	1352846491
	.long	-1921383164
	.long	16386
	.long	0
	.align 16
.Lerf80_C38:
	.long	-707548659
	.long	-2000494742
	.long	16385
	.long	0
	.align 16
.Lerf80_C39:
	.long	136985911
	.long	-292473205
	.long	16382
	.long	0
	.align 16
.Lerf80_C40:
	.long	902232627
	.long	-1053323252
	.long	16379
	.long	0
	.align 16
.Lerf80_C41:
	.long	303399741
	.long	-2079341750
	.long	16375
	.long	0
	.align 16
.Lerf80_C42:
	.long	-1664917295
	.long	-868299833
	.long	16368
	.long	0
	.align 16
.Lerf80_C43:
	.long	1292118506
	.long	-1121900493
	.long	16386
	.long	0
	.align 16
.Lerf80_C44:
	.long	1501313601
	.long	-443250173
	.long	16387
	.long	0
	.align 16
.Lerf80_C45:
	.long	-1129661626
	.long	-897021023
	.long	16387
	.long	0
	.align 16
.Lerf80_C46:
	.long	1585116560
	.long	-1630044361
	.long	16386
	.long	0
	.align 16
.Lerf80_C47:
	.long	-1277248502
	.long	-320730996
	.long	16383
	.long	0
	.align 16
.Lerf80_C48:
	.long	-267668907
	.long	-1574607813
	.long	16380
	.long	0
	.align 16
.Lerf80_C49:
	.long	1509338728
	.long	-1581232431
	.long	16375
	.long	0
	.align 16
.Lerf80_C50:
	.long	-1359083355
	.long	-2084340171
	.long	49151
	.long	0
	.align 16
.Lerf80_C51:
	.long	-2130151782
	.long	-503967322
	.long	16383
	.long	0
	.align 16
.Lerf80_C52:
	.long	428680734
	.long	-1064574733
	.long	16382
	.long	0
	.align 16
.Lerf80_C53:
	.long	103343542
	.long	-372228630
	.long	16379
	.long	0
	.align 16
.Lerf80_C54:
	.long	1769199140
	.long	-862376830
	.long	16375
	.long	0
	.align 16
.Lerf80_C55:
	.long	333618457
	.long	-1374798977
	.long	16369
	.long	0
	.align 16
.Lerf80_C56:
	.long	553016326
	.long	-1607832965
	.long	16385
	.long	0
	.align 16
.Lerf80_C57:
	.long	-410308095
	.long	-1644549172
	.long	16385
	.long	0
	.align 16
.Lerf80_C58:
	.long	-225640833
	.long	-775102137
	.long	16383
	.long	0
	.align 16
.Lerf80_C59:
	.long	2137717972
	.long	-747127886
	.long	16380
	.long	0
	.align 16
.Lerf80_C60:
	.long	489413003
	.long	-1982352295
	.long	16376
	.long	0
	.section	.rodata.cst4
	.align 4
.Lerf80_C61:
	.long	1058013184
	.align 4
.Lerf80_C64:
	.long	1090519040
	.section	.rodata.cst16
	.align 16
.Lerf80_C65:
	.long	-1495579540
	.long	-2089430000
	.long	16383
	.long	0
	.section	.rodata.cst4
	.align 4
.Lerf80_C66:
	.long	1040187392
	.section	.rodata.cst16
	.align 16
.Lerf80_C67:
	.long	-1693036568
	.long	-1517817447
	.long	49158
	.long	0
	.align 16
.Lerf80_C68:
	.long	2011927833
	.long	-1508043449
	.long	16394
	.long	0
	.align 16
.Lerf80_C69:
	.long	-1726114706
	.long	-2050790371
	.long	16399
	.long	0
	.align 16
.Lerf80_C70:
	.long	2110120996
	.long	-1579871864
	.long	16401
	.long	0
	.align 16
.Lerf80_C71:
	.long	1055019513
	.long	-1419029195
	.long	16404
	.long	0
	.align 16
.Lerf80_C72:
	.long	-964637940
	.long	-1995572530
	.long	16403
	.long	0
	.align 16
.Lerf80_C73:
	.long	1177467865
	.long	-1998329269
	.long	16390
	.long	0
	.align 16
.Lerf80_C74:
	.long	1010259806
	.long	-1929597951
	.long	16395
	.long	0
	.align 16
.Lerf80_C75:
	.long	983254633
	.long	-1854102371
	.long	16399
	.long	0
	.align 16
.Lerf80_C76:
	.long	-1789617797
	.long	-1400586739
	.long	16402
	.long	0
	.align 16
.Lerf80_C77:
	.long	633466601
	.long	-459024113
	.long	16404
	.long	0
	.align 16
.Lerf80_C78:
	.long	1056318702
	.long	-2056096673
	.long	16406
	.long	0
	.align 16
.Lerf80_C79:
	.long	0
	.long	-2147483648
	.long	1
	.long	0
	.section	.rodata.cst4
	.align 4
.Lerf80_C80:
	.long	1056964608
	.align 4
.Lerf80_C81:
	.long	1073741824
