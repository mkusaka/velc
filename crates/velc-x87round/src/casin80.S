	.text
	.section	.text.casinl,"ax",@progbits
	.globl	casinl
	.type	casinl, @function
casinl:
	sub	rsp, 40
	fld	TBYTE PTR 48[rsp]
	fld	TBYTE PTR 64[rsp]
	fld	st(1)
	fsub	st, st(1)
	fld	st(2)
	fadd	st, st(2)
	fmulp	st(1), st
	fld1
	fsubrp	st(1), st
	fxch	st(2)
	fmul	DWORD PTR .Lvelc_casinl_C1[rip]
	fmulp	st(1), st
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	csqrtl@PLT
	fld	TBYTE PTR 64[rsp]
	fsubp	st(1), st
	fld	TBYTE PTR 48[rsp]
	faddp	st(2), st
	fxch	st(1)
	fstp	TBYTE PTR 16[rsp]
	fstp	TBYTE PTR [rsp]
	call	clogl@PLT
	add	rsp, 40
	fchs
	fxch	st(1)
	ret
	.size	casinl, .-casinl
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lvelc_casinl_C1:
	.long	-1073741824
	.text
	.section	.text.casinhl,"ax",@progbits
	.globl	casinhl
	.type	casinhl, @function
casinhl:
	sub	rsp, 8
	fld	TBYTE PTR 32[rsp]
	push	QWORD PTR 24[rsp]
	push	QWORD PTR 24[rsp]
	fchs
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	call	casinl@PLT
	add	rsp, 40
	fchs
	fxch	st(1)
	ret
	.size	casinhl, .-casinhl
.section .note.GNU-stack,"",@progbits
