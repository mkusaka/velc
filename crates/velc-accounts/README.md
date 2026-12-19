# Local account database support (Linux x86-64)
Lookups parse local passwd/group streams. Lookup pointers have the native
non-reentrant replacement lifetime. Kernel getgroups and environment-based
getlogin_r have separate paths. No nameservice cache daemon is consulted;
this is not the complete musl backend. Checked arithmetic and bounds are
listed per name in the proof ledger. Synthetic fixtures redirect database
opens and replace the reference cache lookup; they do not read host accounts.

The reentrant _r lookups write to caller-supplied storage, including the
native group member vector alignment. The native fixture covers missing
records, ERANGE, zero/unset results, an intentionally unaligned buffer,
allocation failure followed by recovery, and a lookup key aliasing the
caller buffer. Actual minimum accepted space can depend on getline's
allocated capacity; equality is not claimed for every implementation
allocation-capacity history.
