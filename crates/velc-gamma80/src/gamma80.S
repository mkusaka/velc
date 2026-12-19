	.text
	.section	.text..Lgamma80stirf,"ax",@progbits
	.type	.Lgamma80stirf, @function
.Lgamma80stirf:
	sub	rsp, 40
	fld	TBYTE PTR 48[rsp]
	fld1
	fld	st(0)
	fdiv	st, st(2)
	fld	DWORD PTR .Lgamma80_tgammal_C1[rip]
	fxch	st(3)
	fcomi	st, st(3)
	fstp	st(3)
	jbe	.Lgamma80_tgammal_6
	fld	TBYTE PTR .Lgamma80_tgammal_C2[rip]
	sub	rsp, 16
	fmul	st, st(1)
	fld	TBYTE PTR .Lgamma80_tgammal_C3[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lgamma80_tgammal_C4[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lgamma80_tgammal_C5[rip]
	fsubp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lgamma80_tgammal_C6[rip]
	faddp	st(1), st
	fmul	st, st(1)
	fld	TBYTE PTR .Lgamma80_tgammal_C7[rip]
	faddp	st(1), st
	fmulp	st(1), st
	faddp	st(1), st
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	expl@PLT
	sub	rsp, 32
	fstp	TBYTE PTR 64[rsp]
	fld	TBYTE PTR 96[rsp]
	fld	st(0)
	fmul	DWORD PTR .Lgamma80_tgammal_C8[rip]
	fsub	DWORD PTR .Lgamma80_tgammal_C9[rip]
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	powl@PLT
	fld	st(0)
	fld	TBYTE PTR 64[rsp]
	add	rsp, 48
	fdivp	st(2), st
	fmulp	st(1), st
.Lgamma80_tgammal_4:
	fld	TBYTE PTR .Lgamma80_tgammal_C10[rip]
	fmulp	st(1), st
	fld	TBYTE PTR [rsp]
	add	rsp, 40
	fmulp	st(1), st
	ret
.Lgamma80_tgammal_6:
	fstp	st(1)
	fxch	st(1)
	fstp	TBYTE PTR 48[rsp]
	mov	edi, 4
	fstp	TBYTE PTR [rsp]
	call	{degree}
	fld	TBYTE PTR [rsp]
	sub	rsp, 16
	lea	rdi, STIR[rip]
	mov	esi, eax
	fstp	TBYTE PTR [rsp]
	call	.Lgamma80__polevll
	fld	TBYTE PTR 16[rsp]
	sub	rsp, 16
	fmulp	st(1), st
	fld1
	faddp	st(1), st
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 80[rsp]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 80[rsp]
	call	expl@PLT
	fstp	TBYTE PTR 48[rsp]
	fld	TBYTE PTR 80[rsp]
	fld	st(0)
	fsub	DWORD PTR .Lgamma80_tgammal_C8[rip]
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	powl@PLT
	fld	TBYTE PTR 48[rsp]
	add	rsp, 32
	fdivp	st(1), st
	jmp	.Lgamma80_tgammal_4
	.size	.Lgamma80stirf, .-.Lgamma80stirf
	.section	.text.tgammal,"ax",@progbits
	.globl	tgammal
	.type	tgammal, @function
tgammal:
	sub	rsp, 88
	fld	TBYTE PTR 96[rsp]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 16[rsp]
	call	__fpclassifyl@PLT
	pop	rcx
	pop	rsi
	fld	TBYTE PTR [rsp]
	cmp	eax, 1
	jle	.Lgamma80_tgammal_56
	sub	rsp, 16
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 16[rsp]
	call	fabsl@PLT
	pop	rax
	pop	rdx
	fld	DWORD PTR .Lgamma80_tgammal_C16[rip]
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	fld	TBYTE PTR [rsp]
	jbe	.Lgamma80_tgammal_50
	fldz
	fcomip	st, st(1)
	ja	.Lgamma80_tgammal_57
	fstp	st(1)
	fld	TBYTE PTR .Lgamma80_tgammal_C17[rip]
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	jbe	.Lgamma80_tgammal_52
	fld	TBYTE PTR .Lgamma80_tgammal_C19[rip]
	fmulp	st(1), st
	jmp	.Lgamma80_tgammal_9
.Lgamma80_tgammal_56:
	fadd	DWORD PTR .Lgamma80_tgammal_C15[rip]
	jmp	.Lgamma80_tgammal_9
.Lgamma80_tgammal_62:
	fstp	st(0)
	fstp	st(1)
.Lgamma80_tgammal_9:
	add	rsp, 72
	ret
.Lgamma80_tgammal_57:
	fstp	st(0)
	sub	rsp, 16
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 16[rsp]
	call	floorl@PLT
	fld	TBYTE PTR 16[rsp]
	pop	r11
	pop	rax
	fld	st(0)
	fsub	st, st(2)
	fldz
	fxch	st(1)
	fucomi	st, st(1)
	jp	.Lgamma80_tgammal_59
	jne	.Lgamma80_tgammal_60
	fstp	st(2)
	fstp	st(2)
	fdivp	st(1), st
	jmp	.Lgamma80_tgammal_9
.Lgamma80_tgammal_59:
	fstp	st(1)
	jmp	.Lgamma80_tgammal_16
.Lgamma80_tgammal_60:
	fstp	st(1)
.Lgamma80_tgammal_16:
	fld	TBYTE PTR .Lgamma80_tgammal_C17[rip]
	fxch	st(2)
	fcomi	st, st(2)
	fstp	st(2)
	ja	.Lgamma80_tgammal_37
	fld	DWORD PTR .Lgamma80_tgammal_C8[rip]
	fld	st(0)
	fxch	st(2)
	fcomi	st, st(2)
	fstp	st(2)
	jbe	.Lgamma80_tgammal_19
	fstp	st(1)
	fld1
	faddp	st(3), st
	fld	st(1)
	fsub	st, st(3)
	fxch	st(1)
.Lgamma80_tgammal_19:
	fstp	DWORD PTR 60[rsp]
	fxch	st(1)
	sub	rsp, 16
	fstp	TBYTE PTR 16[rsp]
	fxch	st(1)
	fstp	TBYTE PTR 48[rsp]
	fld	TBYTE PTR .Lgamma80_tgammal_C18[rip]
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	sinl@PLT
	fld	TBYTE PTR 16[rsp]
	sub	rsp, 16
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	fabsl@PLT
	fstp	TBYTE PTR 48[rsp]
	pop	rdi
	pop	r8
	fld	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	.Lgamma80stirf
	fld	TBYTE PTR 32[rsp]
	pop	r9
	pop	r10
	fmulp	st(1), st
	fld	TBYTE PTR .Lgamma80_tgammal_C18[rip]
	fdivrp	st(1), st
	fld	TBYTE PTR [rsp]
	fld	TBYTE PTR 32[rsp]
	fld	DWORD PTR 60[rsp]
	fxch	st(3)
.Lgamma80_tgammal_18:
	fstp	TBYTE PTR 16[rsp]
	sub	rsp, 16
	fmul	st, st(2)
	fstp	TBYTE PTR 16[rsp]
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	floorl@PLT
	pop	rcx
	pop	rsi
	fld	TBYTE PTR [rsp]
	fucomip	st, st(1)
	fstp	st(0)
	fld	TBYTE PTR 16[rsp]
	jp	.Lgamma80_tgammal_9
	jne	.Lgamma80_tgammal_9
	fchs
	jmp	.Lgamma80_tgammal_9
.Lgamma80_tgammal_37:
	fstp	st(0)
	fldz
	fld	DWORD PTR .Lgamma80_tgammal_C8[rip]
	fxch	st(3)
	fxch	st(1)
	jmp	.Lgamma80_tgammal_18
.Lgamma80_tgammal_52:
	fstp	TBYTE PTR 80[rsp]
	add	rsp, 72
	jmp	.Lgamma80stirf
	.p2align 5
.Lgamma80_tgammal_24:
	fsub	st(3), st
	fxch	st(2)
	fmul	st, st(3)
	fxch	st(2)
.Lgamma80_tgammal_12:
	fld	st(1)
	fxch	st(4)
	fcomi	st, st(4)
	fstp	st(4)
	jnb	.Lgamma80_tgammal_24
	fstp	st(0)
	fstp	st(0)
	fld	DWORD PTR .Lgamma80_tgammal_C21[rip]
	fld1
	jmp	.Lgamma80_tgammal_25
.Lgamma80_tgammal_50:
	fstp	st(1)
	fld1
	fld	DWORD PTR .Lgamma80_tgammal_C20[rip]
	fld	st(1)
	jmp	.Lgamma80_tgammal_12
	.p2align 5
.Lgamma80_tgammal_26:
	fxch	st(2)
	fdiv	st, st(3)
	fxch	st(3)
	fadd	st, st(2)
	fxch	st(3)
	fxch	st(2)
.Lgamma80_tgammal_25:
	fld	st(1)
	fcomip	st, st(4)
	ja	.Lgamma80_tgammal_26
	fstp	st(0)
	fstp	st(0)
	fld	DWORD PTR .Lgamma80_tgammal_C22[rip]
	fcomip	st, st(2)
	jnb	.Lgamma80_tgammal_44
	fld	DWORD PTR .Lgamma80_tgammal_C23[rip]
	fld1
	jmp	.Lgamma80_tgammal_27
.Lgamma80_tgammal_44:
	fldz
	mov	edx, 0
	fucomip	st, st(2)
	setnp	al
	cmovne	eax, edx
	test	al, al
	je	.Lgamma80_tgammal_31
	fld1
	mov	edx, 1
	fucomip	st, st(1)
	setp	al
	cmovne	eax, edx
	test	al, al
	je	.Lgamma80_tgammal_31
	fstp	st(0)
	fld	st(0)
	fdivrp	st(1), st
	jmp	.Lgamma80_tgammal_9
	.p2align 5
.Lgamma80_tgammal_32:
	fstp	st(0)
	fxch	st(2)
	fdiv	st, st(3)
	fxch	st(3)
	fadd	st, st(2)
	fxch	st(3)
	fxch	st(2)
.Lgamma80_tgammal_27:
	fld	st(1)
	fcomi	st, st(4)
	ja	.Lgamma80_tgammal_32
	fstp	st(1)
	fxch	st(3)
	fucomi	st, st(3)
	fstp	st(3)
	jp	.Lgamma80_tgammal_61
	je	.Lgamma80_tgammal_62
	fxch	st(1)
	jmp	.Lgamma80_tgammal_45
.Lgamma80_tgammal_61:
	fxch	st(1)
.Lgamma80_tgammal_45:
	fstp	TBYTE PTR 32[rsp]
	xor	edi, edi
	fsubp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	{degree}
	lea	rdi, P[rip]
	push	QWORD PTR 8[rsp]
	mov	esi, eax
	push	QWORD PTR 8[rsp]
	call	.Lgamma80__polevll
	mov	edi, 1
	fstp	TBYTE PTR 32[rsp]
	call	{degree}
	lea	rdi, Q[rip]
	push	QWORD PTR 24[rsp]
	mov	esi, eax
	push	QWORD PTR 24[rsp]
	call	.Lgamma80__polevll
	fld	TBYTE PTR 48[rsp]
	fld	TBYTE PTR 64[rsp]
	add	rsp, 32
	fmulp	st(1), st
	fdivrp	st(1), st
	jmp	.Lgamma80_tgammal_9
.Lgamma80_tgammal_31:
	fldz
	fcomip	st, st(2)
	ja	.Lgamma80_tgammal_58
	fxch	st(1)
	fstp	TBYTE PTR [rsp]
	mov	edi, 2
	fstp	TBYTE PTR 16[rsp]
	call	{degree}
	fld	TBYTE PTR [rsp]
	sub	rsp, 16
	lea	rdi, S[rip]
	mov	esi, eax
	fstp	TBYTE PTR [rsp]
.Lgamma80_tgammal_55:
	call	.Lgamma80__polevll
	fld	TBYTE PTR 16[rsp]
	fmulp	st(1), st
	fld	TBYTE PTR 32[rsp]
	pop	rax
	pop	rdx
	fdivrp	st(1), st
	jmp	.Lgamma80_tgammal_9
.Lgamma80_tgammal_58:
	fstp	TBYTE PTR 16[rsp]
	mov	edi, 3
	fchs
	fstp	TBYTE PTR [rsp]
	call	{degree}
	lea	rdi, SN[rip]
	push	QWORD PTR 8[rsp]
	mov	esi, eax
	push	QWORD PTR 8[rsp]
	jmp	.Lgamma80_tgammal_55
	.size	tgammal, .-tgammal
	.section	.rodata.SN,"a"
	.align 32
	.type	SN, @object
	.size	SN, 144
SN:
	.long	48127441
	.long	-1802651145
	.long	16373
	.long	0
	.long	-580347749
	.long	-325270031
	.long	16375
	.long	0
	.long	418393249
	.long	-1650116497
	.long	16376
	.long	0
	.long	1105033279
	.long	-1395161135
	.long	49146
	.long	0
	.long	-680691109
	.long	-1433855739
	.long	49148
	.long	0
	.long	305430372
	.long	-1408568195
	.long	49146
	.long	0
	.long	1473338918
	.long	-1477992429
	.long	16382
	.long	0
	.long	2108737450
	.long	-1815844893
	.long	16382
	.long	0
	.long	0
	.long	-2147483648
	.long	49151
	.long	0
	.section	.rodata.S,"a"
	.align 32
	.type	S, @object
	.size	S, 144
S:
	.long	-690767125
	.long	-1669454363
	.long	49141
	.long	0
	.long	-826999142
	.long	-325400754
	.long	16375
	.long	0
	.long	-537947611
	.long	-1650085655
	.long	49144
	.long	0
	.long	-334032720
	.long	-1395161124
	.long	49146
	.long	0
	.long	1964338061
	.long	-1433855739
	.long	16380
	.long	0
	.long	309064067
	.long	-1408568195
	.long	49146
	.long	0
	.long	1473346550
	.long	-1477992429
	.long	49150
	.long	0
	.long	2108737449
	.long	-1815844893
	.long	16382
	.long	0
	.long	0
	.long	-2147483648
	.long	16383
	.long	0
	.section	.rodata.STIR,"a"
	.align 32
	.type	STIR, @object
	.size	STIR, 144
STIR:
	.long	1777823454
	.long	-1151511325
	.long	16372
	.long	0
	.long	43369365
	.long	-968145853
	.long	49135
	.long	0
	.long	2086255215
	.long	-1678025145
	.long	49140
	.long	0
	.long	439965444
	.long	-1835814627
	.long	16369
	.long	0
	.long	438382775
	.long	-846751566
	.long	16372
	.long	0
	.long	1881390835
	.long	-258053624
	.long	49138
	.long	0
	.long	1523071516
	.long	-1346816904
	.long	49142
	.long	0
	.long	-1871789111
	.long	-477218589
	.long	16374
	.long	0
	.long	-1431658027
	.long	-1431655766
	.long	16379
	.long	0
	.section	.rodata.Q,"a"
	.align 32
	.type	Q, @object
	.size	Q, 144
Q:
	.long	770200691
	.long	-362343832
	.long	49134
	.long	0
	.long	-1024445621
	.long	-166812963
	.long	16370
	.long	0
	.long	408141549
	.long	-1573017967
	.long	49141
	.long	0
	.long	2091985262
	.long	-795910659
	.long	49140
	.long	0
	.long	2039022615
	.long	-482814020
	.long	16377
	.long	0
	.long	915944085
	.long	-1110583936
	.long	49146
	.long	0
	.long	985101807
	.long	-440644909
	.long	49148
	.long	0
	.long	784852056
	.long	-730006185
	.long	16381
	.long	0
	.long	0
	.long	-2147483648
	.long	16383
	.long	0
	.section	.rodata.P,"a"
	.align 32
	.type	P, @object
	.size	P, 128
P:
	.long	1059210058
	.long	-1330500646
	.long	16368
	.long	0
	.long	-399510102
	.long	-298962085
	.long	16371
	.long	0
	.long	928497260
	.long	-2044999913
	.long	16375
	.long	0
	.long	1368817475
	.long	-1016549018
	.long	16377
	.long	0
	.long	-1900702391
	.long	-470512582
	.long	16379
	.long	0
	.long	598707573
	.long	-1177237276
	.long	16381
	.long	0
	.long	431172047
	.long	-696641848
	.long	16382
	.long	0
	.long	0
	.long	-2147483648
	.long	16383
	.long	0
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lgamma80_tgammal_C1:
	.long	1149239296
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lgamma80_tgammal_C2:
	.long	-838745102
	.long	-1841626559
	.long	16369
	.long	0
	.align 16
.Lgamma80_tgammal_C3:
	.long	-1483333404
	.long	-846726333
	.long	16372
	.long	0
	.align 16
.Lgamma80_tgammal_C4:
	.long	-45954383
	.long	-258051534
	.long	16370
	.long	0
	.align 16
.Lgamma80_tgammal_C5:
	.long	-710525454
	.long	-1346816906
	.long	16374
	.long	0
	.align 16
.Lgamma80_tgammal_C6:
	.long	-1908874354
	.long	-477218589
	.long	16374
	.long	0
	.align 16
.Lgamma80_tgammal_C7:
	.long	-1431655765
	.long	-1431655766
	.long	16379
	.long	0
	.section	.rodata.cst4
	.align 4
.Lgamma80_tgammal_C8:
	.long	1056964608
	.align 4
.Lgamma80_tgammal_C9:
	.long	1048576000
	.section	.rodata.cst16
	.align 16
.Lgamma80_tgammal_C10:
	.long	-1321718605
	.long	-1603495681
	.long	16384
	.long	0
	.section	.rodata.cst4
	.align 4
.Lgamma80_tgammal_C15:
	.long	2139095040
	.align 4
.Lgamma80_tgammal_C16:
	.long	1095761920
	.section	.rodata.cst16
	.align 16
.Lgamma80_tgammal_C17:
	.long	687194767
	.long	-613511332
	.long	16393
	.long	0
	.align 16
.Lgamma80_tgammal_C18:
	.long	560513589
	.long	-921707870
	.long	16384
	.long	0
	.align 16
.Lgamma80_tgammal_C19:
	.long	0
	.long	-2147483648
	.long	32766
	.long	0
	.section	.rodata.cst4
	.align 4
.Lgamma80_tgammal_C20:
	.long	1077936128
	.align 4
.Lgamma80_tgammal_C21:
	.long	-1124073472
	.align 4
.Lgamma80_tgammal_C22:
	.long	1023410176
	.align 4
.Lgamma80_tgammal_C23:
	.long	1073741824
	.hidden	.Lgamma80__polevll
	.text
	.section	.text..Lgamma80__polevll,"ax",@progbits

	.hidden	.Lgamma80__polevll
	.type	.Lgamma80__polevll, @function
.Lgamma80__polevll:
	lea	edx, -1[rsi]
	fld	TBYTE PTR 8[rsp]
	lea	rax, 16[rdi]
	add	rdx, 2
	fld	TBYTE PTR [rdi]
	sal	rdx, 4
	add	rdi, rdx
	.p2align 4
.Lgamma80_polevll_2:
	add	rax, 16
	fmul	st, st(1)
	fld	TBYTE PTR -16[rax]
	faddp	st(1), st
	cmp	rax, rdi
	jne	.Lgamma80_polevll_2
	fstp	st(1)
	ret
	.size	.Lgamma80__polevll, .-.Lgamma80__polevll
