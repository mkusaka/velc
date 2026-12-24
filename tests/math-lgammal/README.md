# x87 log-gamma: lgammal, lgammal_r, __lgammal_r
Native pinned musl v1.2.6 x86-64 binary80, not a conversion to double.
The exact configured algorithm calls only owned floorl, logl and the
existing narrow-range binary80 sine/cosine kernels. The public plain
wrapper updates the existing __signgam storage; reentrant calls update
only the caller-provided location when it is a separate valid object.
Both reentrant names denote one body: __lgammal_r is strong and publicly
visible in dynsym (unlike other widths), and lgammal_r is weak. The
independent ABI fixture checks the real pinned and candidate ELF bindings.

lgammal_tag proves reconstruction of the sign/exponent word, retained
significand prefix and its actual exponent-all-ones threshold; it is called
in the executable binary80 branch. The negative mutates the live shift
and must fail before object creation. Floating arithmetic, memory effects,
the x87 ABI, and the polynomial accuracy are not machine-proved.
Regenerate using python3 crates/velc-lgammal/regenerate.py MUSL_SRC CONFIGURED_BUILD.

Same C object static and identical PIE behind each interpreter: 480,024 raw
rows per route. Values, sign output, shared storage, x87 control/status,
MXCSR and errno cover 3 precisions, 4 rounding modes, varied SSE state,
noncanonical encodings, signed zero, infinities and NaNs. FP traps
are masked. Both stock named drivers are silent and exit zero in all
four routes. The mpmath 1.3.0 180-digit independent diagnostic covers
804 canonical finite nonpole inputs with 2^-12 <= |x| <= 2^20 at PC64.
All signs agree; maximum raw encoding distances by RC 0/1/2/3 are
2/5/4/22. No correctly-rounded guarantee or global bound.
