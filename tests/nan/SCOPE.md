# Canonical Linux x86-64 quiet NaNs

All tag strings are ignored by pinned musl. There is no general parser or
payload/payload-sign promise. The executable Rust constants certify exact
sign, all-ones exponent, the designated quiet bit, and zero remaining
payload; binary80 additionally sets its explicit integer bit. nanl loads
the verified constant's ten bytes directly to ST0, not via binary64.
The machine load, ABI and floating environment are validated in native
tests (including preexisting flags and all four rounding modes), not
proved by the layout functions. The unspecified six x87 padding bytes
are not compared.
