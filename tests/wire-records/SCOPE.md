# Ordinary memory-only DNS record access
The parser consumes a caller-owned immutable packet and exposes its
ordinary question and resource-record fields. Lengths are measured within
one live allocation. A successful ns_initparse initializes the mutable
cursor; callers do not hand-edit it. The output record is distinct, and
the packet remains live while any returned RDATA pointer is used. Legacy
name syntax and spelling use the existing native decompressor. There is
no DNS lookup, network transport, record-specific RDATA interpretation or
claim of validating arbitrary caller pointers or manually altered handles.

The executable record regions, signed index admission, flag table and
repeated skip bound are checked. Every read of the packet goes through a
slice of it in proved code; forming that slice and writing caller memory have
explicit documented prerequisites. GNU_RELRO preserves
the flag table's immutable behavior in the interpreter while admitting
ordinary compiler-generated GOT and COPY relocations through the existing
loader. No dynamic loader implementation is changed.
