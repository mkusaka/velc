# 0206: Keep the binary80 tangent scale in a register

**2027-01-01 · Adopted**

On Linux x86-64, keep the already rounded fourth power under the active
Horner accumulator instead of spilling it and loading it for thirteen
multiplications. Preserve both polynomial chains' operation order, the
complement cutoff, and the compensated reciprocal. The temporary is
removed before the remaining rounded arithmetic. No new trusted code;
the existing binary80 assembly and x87 hardware assumptions still apply.

For all three supported x87 precisions the spacing around ToInt is at
least one. Adding and subtracting it yields an integer and the medium
bound limits the quotient to a signed 32-bit value. Hence the existing
fistp converts exactly without setting the control word to round toward
zero immediately before the conversion and restoring it after. The
shared medium reducer still uses the caller's precision and rounding for
all floating-point arithmetic, including the correction and fine splits.

The control-word-only trial (53202287001) improved the survey links but
not the focused unpadded tangent link; raw, C1 and unnormal fixtures
passed (53202290730). The combined trial (53202829769) improved medium,
direct and large tangent in both layouts and took the survey row from
269/272 to 140/139 ns (musl 86/87). Focused linked text fell 96 bytes;
the survey link fell 80 bytes. Data and bss were unchanged. This reduces,
but does not close, the tangent gap. Native raw/status comparison and a
wrong multiplier protect the register change without claiming x87 trap
or unsupported-encoding parity beyond the existing scope.
