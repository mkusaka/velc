/* Normal user-provided .init/.fini subsection fragments. The linked
 * reference crti/crtn supply the ABI prologue and return. */
.section .init,"ax",@progbits
call fixture_init
.section .fini,"ax",@progbits
call fixture_fini
.section .note.GNU-stack,"",@progbits
