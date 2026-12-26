Local getnameinfo service-only lookup accepts the same lines as musl: a name
that ends at the first white space, a number read by strtoul (white space, an
optional sign and decimal digits), and /tcp or /udp right after it, whatever
follows. A name with more than 31 bytes is passed over.

reverse-services.sh NATIVE_CORE MUSL_LIB [S91_PRIOR_CORE] uses an owned
read-only fixture, guarded output, one static C object, wrapped opens and a
network-denying guard. It requires both actual successful returns, empty
stderr and the exact rows of musl, for velc too. A positive
shared-interpreter comparison is not attempted, because these wrappers only
redirect the frozen file in the static links. It does not prove C storage,
kernel I/O or the complete record parser.
