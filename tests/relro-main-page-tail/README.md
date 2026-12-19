# Main executable RELRO page-tail compatibility

An ordinary const message table and puts call can produce a final GNU_RELRO
page whose padding extends beyond the logical writable PT_LOAD range.
GNU ld rounds protection to pages; the fixture checks this property as
actually emitted, rather than supplying prebuilt or modified ELF bytes.

Use the project's normal GCC 14.2.0 and GNU ld 2.44 toolchain:

    bash tests/relro-main-page-tail/check.sh OUT MUSL_PREFIX

Compilation uses one project-SDK C object for the three runs. The two
PIEs additionally use one shared SDK Scrt1.o, identical public linker
options and equal parsed segment geometry, but are relinked normally
with their respective C library and interpreter path. The control uses
pinned musl 1.2.6. The static/PIE program emits exactly one selected line.
There are no external files or processes touched by the C application.

Observed before the compatibility fix: GNU ld emitted a final writable
PT_LOAD ending at 0x3ff8 and GNU_RELRO rounding from 0x3ff8 to 0x4000.
The musl PIE and native velc static executable pass; the original velc
owned PIE rejects the rounded RELRO shape before main. The checked test
requires an unambiguous sub-page same-page tail rather than relying on
these literal addresses. Toolchains with different output layout must
not accidentally pass without exercising the case.
