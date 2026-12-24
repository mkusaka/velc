# C11/C17 atomic support in the native SDK

Use <stdatomic.h> with the selected SDK C compiler. The wrapper includes
only that compiler's private intrinsic header by absolute filename (normally
GCC or Clang); the rest of the header search remains SDK-only (-nostdinc).
It does not copy the compiler's header, export a new libc ABI symbol, or
link GCC's libatomic.

The supported Linux x86-64 baseline uses naturally aligned, lock-free atomic
objects of 1, 2, 4 and 8 bytes: arithmetic, exchange, comparison, fences,
pointer load/store/exchange, flags and ordinary C typedefs from the compiler
header. The compiler defines lowering and alignment; C operations needing
out-of-line atomic helpers are unsupported, such as baseline 16-byte load
and store. The SDK's atomic_is_lock_free is conservative above 8 bytes
and checks the compile-time lock-free widths, not runtime CPU dispatch.
It evaluates its argument once, with no out-of-line probe. Explicit compiler
extensions, underalignment, separately taking addresses of compiler-macro
generic operations, and non-lock-free atomics have no runtime support.

C++17/20 do not get C atomic macros/types from this C header. C++23
compatibility needs a separately supplied C++ standard library; the default
C-only SDK fails this include explicitly instead of borrowing host headers.
The test covers GCC C11/C17 and C++17/C++23 visibility where supported; a
compiler without such an intrinsic header gets an explicit diagnostic.
