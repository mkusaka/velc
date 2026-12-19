# Plain lgamma shared state and alias semantics
Pinned musl v1.2.6 lgamma/lgammaf call the same owned reentrant bodies with
a pointer to the zero-initialized shared int __signgam. The strong
__signgam and weak signgam publicly denote the same four-byte object.
The test checks both names' observed addresses/initial state/mutability,
a plain call updating shared state in each precision, and local-pointer
reentrant calls leaving the shared state unchanged.

One regular static C object, the actual SDK's dynamic PIC with both
GLOB_DAT records, and normal compiler-generated PIE COPY (with no SDK
copy-relocation opt-out) are exercised. Each PIE is identical across
interpreters. The COPY paths exercise ordinary products linked to each
provider and sources using each alias alone. This only covers the current
owned interpreter and these Linux x86-64 linking cases. Neither extra
loader support nor thread safety is claimed. Plain wrappers, mutable data
and ABI are native-tested, not machine-proved. Numerical limits of the
reentrant bodies also apply here.

Both stock plain drivers exit 0 in all four configurations, with one exact
pinned numeric diagnostic each; neither is a silent stock pass. The
binary64 case is lgamma(-2.5), where the fixture reports about -10.465 ULP;
the binary32 case is lgammaf(-0x1.0c34b4p+3), about -1.621 ULP. Both return
the expected negative sign.
