# Keep the hexadecimal bias on the x87 stack

State: trial pending repeat measurements on the integration base.

The binary80 hexadecimal converter calls `__velc_hex80_stage` with a
signed bias, integer prefix and tail, and a scale. The stage loaded the
bias twice and used an 80-bit stack constant for `2^-37`. Keep the bias
under the sum and multiply by `2^-37` directly from an exact binary64
operand. Addition, subtraction and their operand order, x87 peak stack
depth, the sign choices, and the scaling call remain the same. The
instruction semantics and hardware rounding remain premises, not proof
verdict upgrades.

Native x86-64 verification passed (Actions 52928598136). The first
comparison harness could not link the private stage (52928614787).
Assembling the stage sections separately fixed that harness without
exporting a symbol. Those sections agreed on 24,000 result, exception,
control-word and stack-check cases across signs, bias, scale, rounding
and precision settings (52929678479). Reversing the subtract operands
changed a result. This is a bounded control, not a universal proof.

Against the preceding binary80 source, the three links using the stage
and the object each saved 16 text bytes; standalone `strtod` was
unchanged. Hexadecimal `strtold` took 0.953 times the paired base time.
`sscanf %La` took 0.988 times, within the identical-binary timing spread.
Retain the change only if the integration-base pair and alternate
layout confirm the size saving and no call regression.
