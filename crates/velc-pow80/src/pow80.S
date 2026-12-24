	.text
	.section	.text.powl,"ax",@progbits
	.globl	powl
	.type	powl, @function
powl:
	push	r14
	fldz
	push	r12
	push	rbp
	push	rbx
	sub	rsp, 136
	fstp	TBYTE PTR 112[rsp]
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	__fpclassifyl@PLT
	pop	r14
	pop	rdx
	test	eax, eax
	jne	.Lpow80_powl_2
	push	QWORD PTR 200[rsp]
	push	QWORD PTR 200[rsp]
	call	__fpclassifyl@PLT
	pop	rbp
	pop	r12
	test	eax, eax
	je	.Lpow80_powl_3
	fld	TBYTE PTR 192[rsp]
	mov	edx, 0
	fldz
	fucomip	st, st(1)
	fstp	st(0)
	setnp	al
	cmovne	eax, edx
	test	al, al
	jne	.Lpow80_powl_6
.Lpow80_powl_3:
	fld	TBYTE PTR 176[rsp]
	jmp	.Lpow80_powl_152
.Lpow80_powl_2:
	push	QWORD PTR 200[rsp]
	push	QWORD PTR 200[rsp]
	call	__fpclassifyl@PLT
	pop	r11
	pop	rbx
	fld1
	test	eax, eax
	jne	.Lpow80_powl_5
	fld	TBYTE PTR 176[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_95
	jne	.Lpow80_powl_95
	jmp	.Lpow80_powl_6
.Lpow80_powl_163:
	fstp	st(0)
	jmp	.Lpow80_powl_6
.Lpow80_powl_164:
	fstp	st(0)
	fstp	st(0)
.Lpow80_powl_6:
	fld1
	jmp	.Lpow80_powl_152
.Lpow80_powl_171:
	fstp	st(0)
	fstp	st(0)
.Lpow80_powl_152:
	add	rsp, 136
	pop	rbx
	pop	rbp
	pop	r12
	pop	r14
	ret
.Lpow80_powl_95:
	fld	TBYTE PTR 192[rsp]
	jmp	.Lpow80_powl_152
.Lpow80_powl_5:
	fld	TBYTE PTR 176[rsp]
	mov	edx, 0
	fucomip	st, st(1)
	setnp	al
	cmovne	eax, edx
	test	al, al
	jne	.Lpow80_powl_163
	fld	TBYTE PTR 192[rsp]
	fldz
	fucomip	st, st(1)
	setnp	dl
	cmove	eax, edx
	test	al, al
	jne	.Lpow80_powl_164
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_96
	je	.Lpow80_powl_3
.Lpow80_powl_96:
	push	QWORD PTR 200[rsp]
	push	QWORD PTR 200[rsp]
	call	fabsl@PLT
	pop	r9
	pop	r10
	fld	DWORD PTR .Lpow80_powl_C6[rip]
	fxch	st(1)
	fcomip	st, st(1)
	fstp	st(0)
	jbe	.Lpow80_powl_142
	fld1
	fchs
	fld	TBYTE PTR 176[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_98
	je	.Lpow80_powl_6
.Lpow80_powl_98:
	movss	xmm3, DWORD PTR .Lpow80_powl_C4[rip]
	movss	DWORD PTR [rsp], xmm3
	fld	DWORD PTR [rsp]
	fld	TBYTE PTR 192[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_12
	jne	.Lpow80_powl_12
	fld1
	fld	TBYTE PTR 176[rsp]
	fcomip	st, st(1)
	fstp	st(0)
	ja	.Lpow80_powl_16
	fld1
	fchs
	fld	TBYTE PTR 176[rsp]
	fxch	st(1)
	fcomip	st, st(1)
	fstp	st(0)
	ja	.Lpow80_powl_16
	jmp	.Lpow80_powl_19
.Lpow80_powl_165:
	fstp	st(0)
.Lpow80_powl_19:
	fldz
	jmp	.Lpow80_powl_152
.Lpow80_powl_12:
	fld	DWORD PTR .Lpow80_powl_C8[rip]
	fld	TBYTE PTR 192[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_17
	jne	.Lpow80_powl_17
	fld1
	fld	TBYTE PTR 176[rsp]
	fcomi	st, st(1)
	fstp	st(1)
	ja	.Lpow80_powl_165
	fld1
	fchs
	fcomip	st, st(1)
	fstp	st(0)
	jbe	.Lpow80_powl_16
	jmp	.Lpow80_powl_19
.Lpow80_powl_17:
	fld1
	mov	eax, 1
	fld	TBYTE PTR 176[rsp]
	fcomi	st, st(1)
	fstp	st(1)
	jbe	.Lpow80_powl_156
	fstp	st(0)
.Lpow80_powl_20:
	fldz
	fld	TBYTE PTR 192[rsp]
	fcomip	st, st(1)
	fstp	st(0)
	seta	dl
	cmp	dl, al
	je	.Lpow80_powl_77
	jmp	.Lpow80_powl_154
.Lpow80_powl_177:
	fstp	st(0)
	fstp	st(0)
	fstp	st(0)
.Lpow80_powl_154:
	fld	TBYTE PTR twom10000[rip]
	fld	TBYTE PTR twom10000[rip]
	fmulp	st(1), st
	jmp	.Lpow80_powl_152
.Lpow80_powl_156:
	fld1
	fchs
	fcomip	st, st(1)
	fstp	st(0)
	seta	al
	jmp	.Lpow80_powl_20
.Lpow80_powl_176:
	fstp	st(0)
	fstp	st(0)
.Lpow80_powl_77:
	fld	TBYTE PTR .Lpow80_powl_C9[rip]
	fmul	st, st(0)
	jmp	.Lpow80_powl_152
.Lpow80_powl_142:
	movss	xmm2, DWORD PTR .Lpow80_powl_C4[rip]
	movss	DWORD PTR [rsp], xmm2
	fld	DWORD PTR [rsp]
	fld	TBYTE PTR 176[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_22
	jne	.Lpow80_powl_22
	fldz
	fld	TBYTE PTR 192[rsp]
	fcomip	st, st(1)
	fstp	st(0)
	jbe	.Lpow80_powl_19
	jmp	.Lpow80_powl_16
.Lpow80_powl_167:
	fstp	st(0)
	fstp	st(0)
	jmp	.Lpow80_powl_16
.Lpow80_powl_168:
	fstp	st(0)
	fstp	st(0)
.Lpow80_powl_16:
	fld	DWORD PTR [rsp]
	jmp	.Lpow80_powl_152
.Lpow80_powl_22:
	push	QWORD PTR 200[rsp]
	push	QWORD PTR 200[rsp]
	call	floorl@PLT
	pop	rdi
	pop	r8
	fld	TBYTE PTR 192[rsp]
	fucomip	st, st(1)
	jp	.Lpow80_powl_166
	je	.Lpow80_powl_24
	fstp	st(0)
	jmp	.Lpow80_powl_102
.Lpow80_powl_166:
	fstp	st(0)
.Lpow80_powl_102:
	fld	DWORD PTR .Lpow80_powl_C8[rip]
	fld	TBYTE PTR 176[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	fldz
	jp	.Lpow80_powl_26
	jne	.Lpow80_powl_26
	fld	TBYTE PTR 192[rsp]
	fcomi	st, st(1)
	ja	.Lpow80_powl_167
	fxch	st(1)
	fcomip	st, st(1)
	fstp	st(0)
	ja	.Lpow80_powl_19
.Lpow80_powl_28:
	fld	TBYTE PTR 176[rsp]
	fsub	st, st(0)
	fdiv	st, st(0)
	jmp	.Lpow80_powl_152
.Lpow80_powl_24:
	fstp	TBYTE PTR 64[rsp]
	push	QWORD PTR 200[rsp]
	push	QWORD PTR 200[rsp]
	call	fabsl@PLT
	movss	xmm4, DWORD PTR .Lpow80_powl_C10[rip]
	sub	rsp, 16
	movss	DWORD PTR 48[rsp], xmm4
	fld	DWORD PTR 48[rsp]
	fld	st(0)
	fstp	TBYTE PTR 80[rsp]
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	floorl@PLT
	fstp	TBYTE PTR 64[rsp]
	pop	rax
	pop	rdx
	fld	TBYTE PTR 80[rsp]
	fstp	TBYTE PTR [rsp]
	call	fabsl@PLT
	fld	TBYTE PTR 64[rsp]
	pop	rcx
	pop	rsi
	fmulp	st(1), st
	fld	TBYTE PTR 32[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	fld	DWORD PTR .Lpow80_powl_C8[rip]
	jp	.Lpow80_powl_104
	jne	.Lpow80_powl_104
	fld	TBYTE PTR 176[rsp]
	fucomip	st, st(1)
	fstp	st(0)
	fldz
	jp	.Lpow80_powl_39
	jne	.Lpow80_powl_39
	fld	TBYTE PTR 192[rsp]
	fcomi	st, st(1)
	ja	.Lpow80_powl_168
	fxch	st(1)
	fcomip	st, st(1)
	fstp	st(0)
	ja	.Lpow80_powl_19
.Lpow80_powl_110:
	xor	ebx, ebx
.Lpow80_powl_33:
	fld	TBYTE PTR 176[rsp]
	fchs
	fstp	TBYTE PTR 176[rsp]
	jmp	.Lpow80_powl_35
.Lpow80_powl_104:
	fld	TBYTE PTR 176[rsp]
	fucomi	st, st(1)
	fstp	st(1)
	jp	.Lpow80_powl_169
	jne	.Lpow80_powl_170
	fldz
	fld	TBYTE PTR 192[rsp]
	fcomi	st, st(1)
	ja	.Lpow80_powl_171
	fstp	st(2)
	fcomip	st, st(1)
	fstp	st(0)
	ja	.Lpow80_powl_50
	jmp	.Lpow80_powl_144
.Lpow80_powl_173:
	fstp	st(0)
	jmp	.Lpow80_powl_144
.Lpow80_powl_174:
	fstp	st(0)
.Lpow80_powl_144:
	mov	ebx, 1
	jmp	.Lpow80_powl_33
.Lpow80_powl_169:
	fstp	st(0)
	jmp	.Lpow80_powl_31
.Lpow80_powl_170:
	fstp	st(0)
.Lpow80_powl_31:
	fld	TBYTE PTR 176[rsp]
	fldz
	fcomi	st, st(1)
	jnb	.Lpow80_powl_157
	fstp	st(0)
	fstp	st(0)
	jmp	.Lpow80_powl_146
.Lpow80_powl_175:
	fstp	st(0)
	fstp	st(0)
.Lpow80_powl_146:
	xor	ebx, ebx
.Lpow80_powl_35:
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	floorl@PLT
	pop	r10
	pop	r11
	fld	TBYTE PTR 176[rsp]
	fxch	st(1)
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_44
	jne	.Lpow80_powl_44
	push	QWORD PTR 200[rsp]
	push	QWORD PTR 200[rsp]
	call	fabsl@PLT
	fld	DWORD PTR .Lpow80_powl_C14[rip]
	pop	r8
	pop	r9
	fcomip	st, st(1)
	fstp	st(0)
	jbe	.Lpow80_powl_44
	fnstcw	WORD PTR 94[rsp]
	fld	TBYTE PTR 192[rsp]
	movzx	eax, WORD PTR 94[rsp]
	or	ah, 12
	mov	WORD PTR 92[rsp], ax
	fldcw	WORD PTR 92[rsp]
	fistp	DWORD PTR [rsp]
	fldcw	WORD PTR 94[rsp]
	mov	eax, DWORD PTR [rsp]
	mov	r14d, eax
	test	eax, eax
	je	.Lpow80_powl_90
	js	.Lpow80_powl_158
	mov	ebp, eax
	mov	r12d, 1
.Lpow80_powl_55:
	lea	rdi, 108[rsp]
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	frexpl@PLT
	mov	edx, DWORD PTR 124[rsp]
	pop	rsi
	pop	rdi
	lea	eax, -1[rdx]
	imul	eax, ebp
	lea	ecx, 64[rax]
	cmp	ecx, 128
	ja	.Lpow80_powl_115
	test	eax, eax
	jne	.Lpow80_powl_56
.Lpow80_powl_115:
	fld	TBYTE PTR .Lpow80_powl_C15[rip]
	mov	DWORD PTR [rsp], edx
	fld	st(1)
	fsub	st, st(1)
	fxch	st(2)
	faddp	st(1), st
	fdivp	st(1), st
	fld	TBYTE PTR .Lpow80_powl_C16[rip]
	fmulp	st(1), st
	fsub	DWORD PTR 16[rsp]
	fild	DWORD PTR [rsp]
	mov	DWORD PTR [rsp], r14d
	faddp	st(1), st
	fild	DWORD PTR [rsp]
	fmulp	st(1), st
	fld	TBYTE PTR .Lpow80_powl_C17[rip]
	fmulp	st(1), st
.Lpow80_powl_58:
	fld	TBYTE PTR .Lpow80_powl_C18[rip]
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	ja	.Lpow80_powl_159
	fld	TBYTE PTR .Lpow80_powl_C19[rip]
	fcomip	st, st(1)
	ja	.Lpow80_powl_160
	fld	TBYTE PTR .Lpow80_powl_C20[rip]
	fcomip	st, st(1)
	fstp	st(0)
	jbe	.Lpow80_powl_63
	fld1
	neg	r12d
	fld	TBYTE PTR 176[rsp]
	fdivp	st(1), st
	fstp	TBYTE PTR 176[rsp]
.Lpow80_powl_63:
	test	bpl, 1
	je	.Lpow80_powl_92
	fld	TBYTE PTR 176[rsp]
	jmp	.Lpow80_powl_67
.Lpow80_powl_172:
	fstp	st(0)
.Lpow80_powl_67:
	sar	ebp
	test	ebp, ebp
	je	.Lpow80_powl_161
	fld	TBYTE PTR 176[rsp]
	fmul	st, st(0)
	fld	st(0)
	fstp	TBYTE PTR 176[rsp]
	test	bpl, 1
	je	.Lpow80_powl_172
	fmulp	st(1), st
	jmp	.Lpow80_powl_67
.Lpow80_powl_157:
	fxch	st(1)
	fucomip	st, st(1)
	jp	.Lpow80_powl_173
	jne	.Lpow80_powl_174
	fld	TBYTE PTR 192[rsp]
	fxch	st(1)
	fcomip	st, st(1)
	fstp	st(0)
	jbe	.Lpow80_powl_148
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	__signbitl@PLT
	pop	r12
	pop	r14
	test	eax, eax
	je	.Lpow80_powl_49
	movsd	xmm1, QWORD PTR .Lpow80_powl_C11[rip]
	pxor	xmm0, xmm0
	divsd	xmm1, xmm0
	movsd	QWORD PTR [rsp], xmm1
	fld	QWORD PTR [rsp]
	jmp	.Lpow80_powl_152
.Lpow80_powl_39:
	fld	TBYTE PTR 176[rsp]
	fxch	st(1)
	fcomi	st, st(1)
	jb	.Lpow80_powl_175
	fxch	st(1)
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_110
	je	.Lpow80_powl_42
	jmp	.Lpow80_powl_110
.Lpow80_powl_26:
	fld	TBYTE PTR 176[rsp]
	fxch	st(1)
	fcomi	st, st(1)
	jnb	.Lpow80_powl_162
	fstp	st(0)
	fstp	st(0)
	movss	xmm5, DWORD PTR .Lpow80_powl_C10[rip]
	xor	ebx, ebx
	movss	DWORD PTR 16[rsp], xmm5
.Lpow80_powl_44:
	lea	rdi, 108[rsp]
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	frexpl@PLT
	fld	TBYTE PTR .Lpow80_powl_C21[rip]
	mov	r12d, DWORD PTR 124[rsp]
	pop	r11
	pop	rbp
	fcomip	st, st(1)
	jnb	.Lpow80_powl_93
	fld	TBYTE PTR .Lpow80_powl_C1[rip]
	mov	ecx, 1
	mov	edx, 9
	mov	eax, 1
.Lpow80_powl_69:
	fcomip	st, st(1)
	jnb	.Lpow80_powl_70
	mov	DWORD PTR 108[rsp], ecx
.Lpow80_powl_71:
	lea	ecx, 4[rax]
	lea	rbp, A[rip]
	movsxd	rdx, ecx
	sal	rdx, 4
	fld	TBYTE PTR 0[rbp+rdx]
	fcomip	st, st(1)
	jb	.Lpow80_powl_72
	mov	DWORD PTR 108[rsp], ecx
	mov	eax, ecx
.Lpow80_powl_72:
	add	eax, 2
	movsxd	rdx, eax
	sal	rdx, 4
	fld	TBYTE PTR 0[rbp+rdx]
	fcomip	st, st(1)
	jb	.Lpow80_powl_74
	mov	DWORD PTR 108[rsp], eax
.Lpow80_powl_74:
	fld	TBYTE PTR .Lpow80_powl_C22[rip]
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	jnb	.Lpow80_powl_94
	mov	eax, DWORD PTR 108[rsp]
	lea	rcx, B[rip]
	add	eax, 1
	movsxd	rdx, eax
	sal	rdx, 4
	fld	TBYTE PTR 0[rbp+rdx]
	mov	edx, eax
	shr	edx, 31
	add	edx, eax
	sar	edx
	movsxd	rdx, edx
	sal	rdx, 4
	fld	TBYTE PTR [rcx+rdx]
.Lpow80_powl_76:
	fxch	st(2)
	mov	DWORD PTR 108[rsp], eax
	sub	rsp, 16
	mov	esi, 3
	fsub	st, st(1)
	lea	rdi, P[rip]
	fsubrp	st(2), st
	fdivp	st(1), st
	fld	st(0)
	fmul	st, st(1)
	fstp	TBYTE PTR 128[rsp]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 16[rsp]
	call	.Lpow80__polevll
	fld	TBYTE PTR 128[rsp]
	sub	rsp, 16
	mov	esi, 3
	lea	rdi, Q[rip]
	fmulp	st(1), st
	fstp	TBYTE PTR 64[rsp]
	fld	TBYTE PTR 32[rsp]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 32[rsp]
	call	.Lpow80__p1evll
	fld	TBYTE PTR 64[rsp]
	mov	eax, DWORD PTR 140[rsp]
	neg	eax
	fdivrp	st(1), st
	fld	TBYTE PTR 32[rsp]
	mov	DWORD PTR 32[rsp], eax
	fmul	st(1), st
	fld	TBYTE PTR 144[rsp]
	fmul	DWORD PTR 48[rsp]
	fsubp	st(2), st
	fld	TBYTE PTR .Lpow80_powl_C23[rip]
	fld	st(2)
	fmul	st, st(1)
	fstp	TBYTE PTR 144[rsp]
	fld	TBYTE PTR 144[rsp]
	faddp	st(3), st
	fxch	st(2)
	fstp	TBYTE PTR 144[rsp]
	fld	TBYTE PTR 144[rsp]
	fxch	st(2)
	fmul	st, st(1)
	faddp	st(2), st
	fxch	st(1)
	fstp	TBYTE PTR 144[rsp]
	fld	TBYTE PTR 144[rsp]
	faddp	st(1), st
	fstp	TBYTE PTR 144[rsp]
	fild	DWORD PTR 32[rsp]
	fld	TBYTE PTR .Lpow80_powl_C29[rip]
	mov	DWORD PTR 32[rsp], r12d
	fmulp	st(1), st
	fild	DWORD PTR 32[rsp]
	faddp	st(1), st
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 224[rsp]
	pop	rdi
	pop	r8
	fld	TBYTE PTR .Lpow80_powl_C30[rip]
	fmulp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	floorl@PLT
	fld	TBYTE PTR .Lpow80_powl_C29[rip]
	sub	rsp, 16
	fmulp	st(1), st
	fld	TBYTE PTR 144[rsp]
	fld	TBYTE PTR 224[rsp]
	fsub	st, st(2)
	fxch	st(2)
	fstp	TBYTE PTR 64[rsp]
	fld	TBYTE PTR 32[rsp]
	fmulp	st(2), st
	fld	TBYTE PTR 224[rsp]
	fmulp	st(1), st
	faddp	st(1), st
	fld	TBYTE PTR .Lpow80_powl_C30[rip]
	fmul	st, st(1)
	fxch	st(1)
	fstp	TBYTE PTR 48[rsp]
	fstp	TBYTE PTR [rsp]
	call	floorl@PLT
	fld	TBYTE PTR .Lpow80_powl_C29[rip]
	fmulp	st(1), st
	fld	TBYTE PTR 48[rsp]
	fsub	st, st(1)
	fstp	TBYTE PTR 48[rsp]
	fld	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 64[rsp]
	fmulp	st(1), st
	faddp	st(1), st
	fld	TBYTE PTR .Lpow80_powl_C30[rip]
	fmul	st, st(1)
	fxch	st(1)
	fstp	TBYTE PTR 32[rsp]
	pop	r9
	pop	r10
	fstp	TBYTE PTR [rsp]
	call	floorl@PLT
	fld	TBYTE PTR .Lpow80_powl_C29[rip]
	sub	rsp, 16
	fmulp	st(1), st
	fld	TBYTE PTR 32[rsp]
	fsub	st, st(1)
	fxch	st(1)
	fstp	TBYTE PTR 32[rsp]
	fld	TBYTE PTR 48[rsp]
	faddp	st(1), st
	fld	TBYTE PTR .Lpow80_powl_C30[rip]
	fmul	st, st(1)
	fxch	st(1)
	fstp	TBYTE PTR 48[rsp]
	fstp	TBYTE PTR [rsp]
	call	floorl@PLT
	fld	TBYTE PTR .Lpow80_powl_C29[rip]
	fmulp	st(1), st
	fld	TBYTE PTR 32[rsp]
	add	rsp, 32
	fadd	st, st(1)
	fld	TBYTE PTR .Lpow80_powl_C30[rip]
	fmulp	st(1), st
	fld	DWORD PTR .Lpow80_powl_C26[rip]
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	ja	.Lpow80_powl_176
	fld	DWORD PTR .Lpow80_powl_C27[rip]
	fcomip	st, st(1)
	fld	TBYTE PTR 16[rsp]
	ja	.Lpow80_powl_177
	fxch	st(1)
	fnstcw	WORD PTR 94[rsp]
	movzx	eax, WORD PTR 94[rsp]
	or	ah, 12
	mov	WORD PTR 92[rsp], ax
	fldcw	WORD PTR 92[rsp]
	fistp	QWORD PTR [rsp]
	fldcw	WORD PTR 94[rsp]
	mov	r12, QWORD PTR [rsp]
	fsubrp	st(1), st
	fldz
	fxch	st(1)
	fcomi	st, st(1)
	fstp	st(1)
	jbe	.Lpow80_powl_80
	fld	TBYTE PTR .Lpow80_powl_C29[rip]
	add	r12, 1
	fsubp	st(1), st
.Lpow80_powl_80:
	sub	rsp, 16
	mov	esi, 6
	lea	rdi, R[rip]
	fld	st(0)
	fstp	TBYTE PTR [rsp]
	fstp	TBYTE PTR 16[rsp]
	call	.Lpow80__polevll
	fld	TBYTE PTR 16[rsp]
	mov	rdi, r12
	fmulp	st(1), st
	fstp	TBYTE PTR 128[rsp]
	call	{split}
	sub	rsp, 16
	mov	DWORD PTR 140[rsp], eax
	mov	edi, eax
	mov	rax, rdx
	sal	rax, 4
	fld	TBYTE PTR 0[rbp+rax]
	fld	TBYTE PTR 144[rsp]
	fmul	st, st(1)
	fstp	TBYTE PTR 144[rsp]
	fld	TBYTE PTR 144[rsp]
	faddp	st(1), st
	fstp	TBYTE PTR 144[rsp]
	fld	TBYTE PTR 144[rsp]
	fstp	TBYTE PTR [rsp]
	call	scalbnl@PLT
	fstp	TBYTE PTR 144[rsp]
	add	rsp, 32
	test	ebx, ebx
	je	.Lpow80_powl_82
	fld	TBYTE PTR 112[rsp]
	fchs
	fstp	TBYTE PTR 112[rsp]
.Lpow80_powl_82:
	fld	TBYTE PTR 112[rsp]
	jmp	.Lpow80_powl_152
.Lpow80_powl_162:
	fxch	st(1)
	fucomip	st, st(1)
	fstp	st(0)
	jp	.Lpow80_powl_28
	jne	.Lpow80_powl_28
.Lpow80_powl_42:
	fld	TBYTE PTR 192[rsp]
	fldz
	fcomip	st, st(1)
	fstp	st(0)
	ja	.Lpow80_powl_83
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	__signbitl@PLT
	pop	rax
	pop	rdx
	jmp	.Lpow80_powl_19
.Lpow80_powl_148:
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	__signbitl@PLT
	pop	rbx
	pop	rbp
	test	eax, eax
	je	.Lpow80_powl_19
.Lpow80_powl_50:
	fldz
	fchs
	jmp	.Lpow80_powl_152
.Lpow80_powl_158:
	neg	eax
	or	r12d, -1
	mov	ebp, eax
	jmp	.Lpow80_powl_55
.Lpow80_powl_56:
	fstp	st(0)
	mov	DWORD PTR [rsp], eax
	fild	DWORD PTR [rsp]
	fld	TBYTE PTR .Lpow80_powl_C17[rip]
	fmulp	st(1), st
	jmp	.Lpow80_powl_58
.Lpow80_powl_159:
	fstp	st(0)
	fld	TBYTE PTR .Lpow80_powl_C9[rip]
	fmul	st, st(0)
	jmp	.Lpow80_powl_54
.Lpow80_powl_160:
	fstp	st(0)
	fld	TBYTE PTR twom10000[rip]
	fld	TBYTE PTR twom10000[rip]
	fmulp	st(1), st
	jmp	.Lpow80_powl_54
.Lpow80_powl_92:
	fld1
	jmp	.Lpow80_powl_67
.Lpow80_powl_161:
	add	r12d, 1
	jne	.Lpow80_powl_54
	fld1
	fdivrp	st(1), st
	jmp	.Lpow80_powl_54
.Lpow80_powl_90:
	fld1
.Lpow80_powl_54:
	test	ebx, ebx
	je	.Lpow80_powl_152
	fchs
	jmp	.Lpow80_powl_152
.Lpow80_powl_93:
	fld	TBYTE PTR .Lpow80_powl_C2[rip]
	mov	ecx, 17
	mov	edx, 25
	mov	eax, 17
	jmp	.Lpow80_powl_69
.Lpow80_powl_70:
	mov	DWORD PTR 108[rsp], edx
	mov	eax, edx
	jmp	.Lpow80_powl_71
.Lpow80_powl_94:
	fld1
	fldz
	xor	eax, eax
	jmp	.Lpow80_powl_76
.Lpow80_powl_83:
	push	QWORD PTR 184[rsp]
	push	QWORD PTR 184[rsp]
	call	__signbitl@PLT
	pop	rcx
	pop	rsi
.Lpow80_powl_49:
	movsd	xmm1, QWORD PTR .Lpow80_powl_C13[rip]
	pxor	xmm0, xmm0
	divsd	xmm1, xmm0
	movsd	QWORD PTR [rsp], xmm1
	fld	QWORD PTR [rsp]
	jmp	.Lpow80_powl_152
	.size	powl, .-powl
	.section	.rodata.twom10000,"a"
	.align 16
	.type	twom10000, @object
	.size	twom10000, 16
twom10000:
	.long	0
	.long	-2147483648
	.long	6383
	.long	0
	.section	.rodata.R,"a"
	.align 32
	.type	R, @object
	.size	R, 112
R:
	.long	1393469083
	.long	-47518179
	.long	16366
	.long	0
	.long	-1904294074
	.long	-1585292960
	.long	16370
	.long	0
	.long	-1378196554
	.long	-1362887318
	.long	16373
	.long	0
	.long	-40255228
	.long	-1651156100
	.long	16376
	.long	0
	.long	614326366
	.long	-480753992
	.long	16378
	.long	0
	.long	372006173
	.long	-167907332
	.long	16380
	.long	0
	.long	-774932054
	.long	-1317922825
	.long	16382
	.long	0
	.section	.rodata.B,"a"
	.align 32
	.type	B, @object
	.size	B, 272
B:
	.long	0
	.long	0
	.long	0
	.long	0
	.long	-617603193
	.long	-147187467
	.long	16317
	.long	0
	.long	1044818965
	.long	-1085658830
	.long	49084
	.long	0
	.long	-1167689404
	.long	-887971695
	.long	16313
	.long	0
	.long	1085603704
	.long	-426103066
	.long	16316
	.long	0
	.long	1349109909
	.long	-296492157
	.long	49083
	.long	0
	.long	-1820951330
	.long	-122993883
	.long	16316
	.long	0
	.long	635478284
	.long	-1359101805
	.long	49085
	.long	0
	.long	-359301826
	.long	-1292168346
	.long	16317
	.long	0
	.long	-348889719
	.long	-1828630127
	.long	16317
	.long	0
	.long	-1199341351
	.long	-437519600
	.long	16315
	.long	0
	.long	680264797
	.long	-1092763156
	.long	49085
	.long	0
	.long	1552281069
	.long	-1923463632
	.long	16317
	.long	0
	.long	-441672318
	.long	-43151862
	.long	16314
	.long	0
	.long	-346526211
	.long	-2089570540
	.long	49081
	.long	0
	.long	2058156344
	.long	-388329009
	.long	49084
	.long	0
	.long	0
	.long	0
	.long	0
	.long	0
	.section	.rodata.A,"a"
	.align 32
	.type	A, @object
	.size	A, 528
A:
	.long	0
	.long	-2147483648
	.long	16383
	.long	0
	.long	1915355962
	.long	-92032293
	.long	16382
	.long	0
	.long	612813868
	.long	-182092523
	.long	16382
	.long	0
	.long	-589630005
	.long	-270222949
	.long	16382
	.long	0
	.long	-584828625
	.long	-356464921
	.long	16382
	.long	0
	.long	2088978600
	.long	-440858905
	.long	16382
	.long	0
	.long	714400017
	.long	-523444500
	.long	16382
	.long	0
	.long	-621660331
	.long	-604260457
	.long	16382
	.long	0
	.long	-694326540
	.long	-683344694
	.long	16382
	.long	0
	.long	-248847270
	.long	-760734319
	.long	16382
	.long	0
	.long	528777444
	.long	-836465643
	.long	16382
	.long	0
	.long	1848584099
	.long	-910574202
	.long	16382
	.long	0
	.long	1426512605
	.long	-983094767
	.long	16382
	.long	0
	.long	1718654038
	.long	-1054061366
	.long	16382
	.long	0
	.long	1477195455
	.long	-1123507297
	.long	16382
	.long	0
	.long	1660657385
	.long	-1191465145
	.long	16382
	.long	0
	.long	-102865788
	.long	-1257966797
	.long	16382
	.long	0
	.long	-760470128
	.long	-1323043455
	.long	16382
	.long	0
	.long	1117866694
	.long	-1386725654
	.long	16382
	.long	0
	.long	-360968456
	.long	-1449043276
	.long	16382
	.long	0
	.long	-1320077078
	.long	-1510025559
	.long	16382
	.long	0
	.long	206137369
	.long	-1569701117
	.long	16382
	.long	0
	.long	-1851715154
	.long	-1628097952
	.long	16382
	.long	0
	.long	-716286663
	.long	-1685243463
	.long	16382
	.long	0
	.long	-1917277841
	.long	-1741164463
	.long	16382
	.long	0
	.long	-17364639
	.long	-1795887192
	.long	16382
	.long	0
	.long	-1424899274
	.long	-1849437325
	.long	16382
	.long	0
	.long	1171084224
	.long	-1901839989
	.long	16382
	.long	0
	.long	-359934233
	.long	-1953119773
	.long	16382
	.long	0
	.long	-1831172825
	.long	-2003300736
	.long	16382
	.long	0
	.long	-867665131
	.long	-2052406425
	.long	16382
	.long	0
	.long	-1406426665
	.long	-2100459880
	.long	16382
	.long	0
	.long	0
	.long	-2147483648
	.long	16382
	.long	0
	.section	.rodata.Q,"a"
	.align 32
	.type	Q, @object
	.size	Q, 48
Q:
	.long	-1536597241
	.long	-1476379853
	.long	16385
	.long	0
	.long	1658322626
	.long	-2040093412
	.long	16386
	.long	0
	.long	-797779406
	.long	-2040093225
	.long	16385
	.long	0
	.section	.rodata.P,"a"
	.align 32
	.type	P, @object
	.size	P, 64
P:
	.long	-1464354812
	.long	-630536460
	.long	16372
	.long	0
	.long	-821920279
	.long	-85894976
	.long	16381
	.long	0
	.long	924991578
	.long	-536844343
	.long	16383
	.long	0
	.long	1799605657
	.long	-1288468534
	.long	16383
	.long	0
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lpow80_powl_C1:
	.long	-248847270
	.long	-760734319
	.long	16382
	.long	0
	.align 16
.Lpow80_powl_C2:
	.long	-17364639
	.long	-1795887192
	.long	16382
	.long	0
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lpow80_powl_C4:
	.long	2139095040
	.align 4
.Lpow80_powl_C6:
	.long	1719696384
	.align 4
.Lpow80_powl_C8:
	.long	-8388608
	.section	.rodata.cst16
	.align 16
.Lpow80_powl_C9:
	.long	0
	.long	-2147483648
	.long	26383
	.long	0
	.section	.rodata.cst4
	.align 4
.Lpow80_powl_C10:
	.long	1056964608
	.section	.rodata.cst8,"aM",@progbits,8
	.align 8
.Lpow80_powl_C11:
	.long	0
	.long	-1074790400
	.align 8
.Lpow80_powl_C13:
	.long	0
	.long	1072693248
	.section	.rodata.cst4
	.align 4
.Lpow80_powl_C14:
	.long	1191182336
	.section	.rodata.cst16
	.align 16
.Lpow80_powl_C15:
	.long	-102865869
	.long	-1257966797
	.long	16382
	.long	0
	.align 16
.Lpow80_powl_C16:
	.long	-51433119
	.long	-1165854311
	.long	16384
	.long	0
	.align 16
.Lpow80_powl_C17:
	.long	-774932052
	.long	-1317922825
	.long	16382
	.long	0
	.align 16
.Lpow80_powl_C18:
	.long	-774932052
	.long	-1317922825
	.long	16396
	.long	0
	.align 16
.Lpow80_powl_C19:
	.long	165853866
	.long	-1306657153
	.long	49164
	.long	0
	.align 16
.Lpow80_powl_C20:
	.long	-774932052
	.long	-1318447113
	.long	49164
	.long	0
	.align 16
.Lpow80_powl_C21:
	.long	-760470128
	.long	-1323043455
	.long	16382
	.long	0
	.align 16
.Lpow80_powl_C22:
	.long	1915355962
	.long	-92032293
	.long	16382
	.long	0
	.align 16
.Lpow80_powl_C23:
	.long	1885324015
	.long	-492245851
	.long	16381
	.long	0
	.section	.rodata.cst4
	.align 4
.Lpow80_powl_C26:
	.long	1224736768
	.align 4
.Lpow80_powl_C27:
	.long	-922714112
	.section	.rodata.cst16
	.align 16
.Lpow80_powl_C29:
	.long	0
	.long	-2147483648
	.long	16378
	.long	0
	.align 16
.Lpow80_powl_C30:
	.long	0
	.long	-2147483648
	.long	16388
	.long	0
	.hidden	.Lpow80__p1evll
	.hidden	.Lpow80__polevll
	.text
	.section	.text..Lpow80__polevll,"ax",@progbits

	.hidden	.Lpow80__polevll
	.type	.Lpow80__polevll, @function
.Lpow80__polevll:
	lea	edx, -1[rsi]
	fld	TBYTE PTR 8[rsp]
	lea	rax, 16[rdi]
	add	rdx, 2
	fld	TBYTE PTR [rdi]
	sal	rdx, 4
	add	rdi, rdx
	.p2align 4
.Lpow80_polevll_2:
	add	rax, 16
	fmul	st, st(1)
	fld	TBYTE PTR -16[rax]
	faddp	st(1), st
	cmp	rax, rdi
	jne	.Lpow80_polevll_2
	fstp	st(1)
	ret
	.size	.Lpow80__polevll, .-.Lpow80__polevll
	.section	.text..Lpow80__p1evll,"ax",@progbits

	.hidden	.Lpow80__p1evll
	.type	.Lpow80__p1evll, @function
.Lpow80__p1evll:
	fld	TBYTE PTR 8[rsp]
	lea	edx, -2[rsi]
	lea	rax, 16[rdi]
	add	rdx, 2
	fld	TBYTE PTR [rdi]
	sal	rdx, 4
	add	rdi, rdx
	fadd	st, st(1)
	.p2align 4
.Lpow80_polevll_6:
	add	rax, 16
	fmul	st, st(1)
	fld	TBYTE PTR -16[rax]
	faddp	st(1), st
	cmp	rax, rdi
	jne	.Lpow80_polevll_6
	fstp	st(1)
	ret
	.size	.Lpow80__p1evll, .-.Lpow80__p1evll
