	.text
	.section	.text.cacosl,"ax",@progbits
	.globl	cacosl
	.type	cacosl, @function
cacosl:
	sub	rsp, 8
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	call	casinl@PLT
	fld	TBYTE PTR .Lvelc_cacosl_C0[rip]
	add	rsp, 40
	fsubrp	st(1), st
	fxch	st(1)
	fchs
	fxch	st(1)
	ret
	.size	cacosl, .-cacosl
	.section	.rodata.cst16,"aM",@progbits,16
	.align 16
.Lvelc_cacosl_C0:
	.long	560513589
	.long	-921707870
	.long	16383
	.long	0
	.text
	.section	.text.cacoshl,"ax",@progbits
	.globl	cacoshl
	.type	cacoshl, @function
cacoshl:
	push	rbx
	push	QWORD PTR 40[rsp]
	push	QWORD PTR 40[rsp]
	call	__signbitl@PLT
	push	QWORD PTR 56[rsp]
	push	QWORD PTR 56[rsp]
	mov	ebx, eax
	push	QWORD PTR 56[rsp]
	push	QWORD PTR 56[rsp]
	call	cacosl@PLT
	add	rsp, 48
	fld	st(0)
	test	ebx, ebx
	je	.Lvelc_cacoshl_2
	fstp	st(1)
	fchs
.Lvelc_cacoshl_1:
	pop	rbx
	fxch	st(1)
	ret
.Lvelc_cacoshl_2:
	fstp	st(0)
	fxch	st(1)
	fchs
	fxch	st(1)
	jmp	.Lvelc_cacoshl_1
	.size	cacoshl, .-cacoshl
.section .note.GNU-stack,"",@progbits
