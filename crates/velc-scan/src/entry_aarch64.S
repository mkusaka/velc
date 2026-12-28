// AArch64 variadic scan entries; the entry macro is in velc-base/src/arch.
.text
entry sscanf, vsscanf, 2
entry fscanf, vfscanf, 2
entry scanf, vscanf, 1
.weak __isoc99_sscanf, __isoc99_fscanf, __isoc99_vfscanf, __isoc99_scanf, __isoc99_vscanf
.set __isoc99_sscanf, sscanf
.set __isoc99_fscanf, fscanf
.set __isoc99_vfscanf, vfscanf
.set __isoc99_scanf, scanf
.set __isoc99_vscanf, vscanf
.purgem entry
.section .note.GNU-stack,"",%progbits
