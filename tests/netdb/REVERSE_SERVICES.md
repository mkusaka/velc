Local getnameinfo service-only lookup uses checked C whitespace spans,
including vertical tab, and strict decimal 0…65535 with a single optional
ASCII plus before digits. Whole /tcp and /udp tokens are required. Forward
lookup, leading-padding, NUL and overlong policies are unchanged. Minus
(including -0) and protocol-prefix acceptance remain outside this policy.

reverse-services.sh NATIVE_CORE MUSL_LIB [S91_PRIOR_CORE] uses an owned
read-only fixture, guarded output, one static C object, wrapped opens and a
network-denying guard. It requires both actual successful returns, empty
stderr and exact rows, including controls still intentionally divergent.
A positive shared-interpreter comparison is not attempted, because these
wrappers only redirect the frozen file in the static links. The proof
mutation gate tests the live exact plus admission, accumulation, digit
mapping and name bounds. It does not prove C storage, kernel I/O or the
complete record parser.
