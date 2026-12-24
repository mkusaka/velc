# Third-party notices

Stock bzip2 1.0.8 (Copyright © 1996–2019 Julian R Seward) is used
only by an independent application compatibility gate. Source is
[fetched, not vendored](tests/bzip2/README.md), and retains the official
archive LICENSE.

The official SQLite 3.50.4 amalgamation and header are fetched, not vendored,
for the isolated application compatibility gate. SQLite is in the public domain;
see the original [SQLite notice](https://www.sqlite.org/copyright.html) and
[test source and digest policy](tests/sqlite/README.md).

The generated ISO-8859 iconv maps reproduce x86-64 musl v1.2.6
behavior and are covered by the musl notice below. Their generator
is test-only and no provider runtime is linked.

The non-cryptographic POSIX random state format and compatibility behavior
follow musl v1.2.6 and are covered by the musl notice below.

Decimal floating-point output in `crates/velc-stdio` follows the limb
algorithm of `fmt_fp` in musl v1.2.6 (`src/stdio/vfprintf.c`) and is covered by
the musl notice below.

The native SysV IPC public data layouts and flags follow musl v1.2.6
and are covered by the musl notice below.

The native search implementation follows the behavior and quadratic probing
strategy of musl v1.2.6, covered by the musl notice below.

The public headers in `abi/musl/include/` and `abi/musl/aarch64/include/`
declare the interface of musl v1.2.6. Their macro definitions, including those
of `tgmath.h`, come from the public headers of musl and use the musl notice
below. See also `abi/musl/COMPAT-SDK-NOTICE`.

The generated wide-character interval table also records x86-64 musl
v1.2.6 behavior and is covered by the musl notice below. See the generator
and pinned oracle digest in the velc-wctype component.

The C-locale message text in `crates/velc-string/src/error_text.rs` records
responses from an x86-64 musl v1.2.6 C program for compatibility. Neither
musl nor another libc is linked into velc. The notice for the text follows.
This is not a license grant for the rest of the project.

```text
Copyright © 2005-2020 Rich Felker, et al.

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
```

## Test-only timezone data

The seven non-executable TZif files in `tests/tzif/fixtures/` were copied
from the build environment's public-domain IANA time zone data, version
2026c (`/usr/share/zoneinfo/tzdata.zi`, posix_only, backzone zone.tab).
The paths are America/New_York, Asia/Kathmandu, Asia/Tokyo,
Australia/Lord_Howe, Etc/UTC, Europe/Berlin and Pacific/Apia.
The adjacent SHA256SUMS file pins the compiled fixture bytes.
They are not embedded in any library, and no host localtime file is shipped.

## Binary64 pow

Arm Limited's strategy and tables from musl v1.2.6 were ported to Rust.

Copyright (c) 2018, Arm Limited.

Permission is hereby granted, free of charge, to any person obtaining a
copy of this software and associated documentation files (the "Software"),
to deal in the Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, sublicense,
and/or sell copies of the Software, and to permit persons to whom the
Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS
OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL
THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.

The AVL tsearch-family adapts musl v1.2.6 search algorithms (Rich Felker et al., MIT). See crates/velc-avl/LICENSE-MIT and UPSTREAM-SHA256.

The pathname expansion behavior in `crates/velc-glob` follows musl v1.2.6
`src/regex/glob.c` (SHA-256 ceb34d24986c6eb39b8ee4f85c5f942559bdb6e0dcd1bcf3e6cff0bc57815fe9)
and the public glob.h ABI, under the musl MIT notice above. The independent
Rust traversal uses an explicit heap-backed stack rather than C recursion.

- Legacy crypt compatibility (private static ABI only): notices in `crates/velc-cryptmd5/NOTICE.md`, `crates/velc-cryptsha256/NOTICE`, and `crates/velc-cryptsha512/NOTICE`.

## Regular expressions

`crates/velc-regex` is a Rust port of the TRE regular expression engine as
modified in musl v1.2.6 (`src/regex/regcomp.c`, `regexec.c`, `tre-mem.c` and
`tre.h`). musl's own changes are under the musl MIT notice above, TRE under
this one, which is also in `crates/velc-regex/LICENSE-TRE`:

```text
Copyright (c) 2001-2009 Ville Laurikari <vl@iki.fi>
All rights reserved.

Redistribution and use in source and binary forms, with or without
modification, are permitted provided that the following conditions
are met:

  1. Redistributions of source code must retain the above copyright
     notice, this list of conditions and the following disclaimer.

  2. Redistributions in binary form must reproduce the above copyright
     notice, this list of conditions and the following disclaimer in the
     documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDER AND CONTRIBUTORS
``AS IS'' AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT
LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR
A PARTICULAR PURPOSE ARE DISCLAIMED.  IN NO EVENT SHALL THE COPYRIGHT
HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL,
SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT
LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE,
DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY
THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT
(INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
```
