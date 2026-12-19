	.text
	.section	.text.catanl,"ax",@progbits
	.globl	catanl
	.type	catanl, @function
catanl:
	sub	rsp, 72
	fld	TBYTE PTR 80[rsp]
	fld	TBYTE PTR 96[rsp]
	fld	st(1)
	fmul	st, st(2)
	fld1
	fsub	st, st(1)
	fxch	st(1)
	fstp	TBYTE PTR 32[rsp]
	fld	st(1)
	fmulp	st(2), st
	fsubrp	st(1), st
	fstp	TBYTE PTR 16[rsp]
	fadd	st, st(0)
	fstp	TBYTE PTR [rsp]
	call	atan2l@PLT
	fld	TBYTE PTR 96[rsp]
	fld	st(0)
	fld1
	fsub	st(1), st
	fxch	st(1)
	fmul	st, st(0)
	fld	TBYTE PTR 32[rsp]
	fadd	st(1), st
	fxch	st(3)
	faddp	st(2), st
	fxch	st(3)
	fmul	DWORD PTR .Lvelc_catanl_C1[rip]
	fstp	DWORD PTR 32[rsp]
	pop	rax
	pop	rdx
	fmul	st, st(0)
	faddp	st(1), st
	fdivrp	st(1), st
	fstp	TBYTE PTR [rsp]
	call	logl@PLT
	fmul	DWORD PTR .Lvelc_catanl_C2[rip]
	fstp	DWORD PTR 44[rsp]
	fld	DWORD PTR 44[rsp]
	fld	DWORD PTR 16[rsp]
	add	rsp, 56
	ret
	.size	catanl, .-catanl
	.section	.rodata.cst4,"aM",@progbits,4
	.align 4
.Lvelc_catanl_C1:
	.long	1056964608
	.align 4
.Lvelc_catanl_C2:
	.long	1048576000
	.text
	.section	.text.catanhl,"ax",@progbits
	.globl	catanhl
	.type	catanhl, @function
catanhl:
	sub	rsp, 8
	fld	TBYTE PTR 32[rsp]
	push	QWORD PTR 24[rsp]
	push	QWORD PTR 24[rsp]
	fchs
	sub	rsp, 16
	fstp	TBYTE PTR [rsp]
	call	catanl@PLT
	add	rsp, 40
	fchs
	fxch	st(1)
	ret
	.size	catanhl, .-catanhl
.section .note.GNU-stack,"",@progbits
