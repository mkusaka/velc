Pinned native binary32/64 complex arcsine/arccosine and hyperbolic
forms. Owned csqrt/clog for arcsine with the configured SSE operand
order; casinf intentionally uses actual binary64 intermediate
multiplication for -2*x*y followed by one F32 conversion, as pinned.
Hyperbolic rotations reuse checked sign-only bit logic. The real
signed-zero cut selector checks the original imaginary lane's sign.

720,000 raw same-object records in each of four native
configurations, including IEEE payload and masked exception state.
Independent 360-digit samples expose large numerical errors and
nonfinite disagreement with the ideal formula for extreme finite
inputs. Directed cut/sign behavior and the large-input nonfinite
witness are pinned separately. No full-accuracy or hardware-ABI
proof claim.
