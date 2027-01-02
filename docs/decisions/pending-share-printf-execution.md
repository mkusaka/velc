# Try one narrow printf execution loop

**2027-01-02 · Trial in progress**

Keep positional preflight, ascending argument capture and positional
width/precision error ordering. Use the same literal loop and typed
conversion emission for sequential and positional directives. Keep the
positional argument cache off the sequential stack frame.

LAND 129 attribution measured the old positional renderer at 2,749 B on
x86-64 and 2,444 B on AArch64. Compare allocated file-backed link sizes,
not the removed symbol in isolation. Check the ordinary and positional
calls against pinned musl; distinguish a failed oracle from an unchecked
case. No new trusted body or public C symbol is intended.

The first compile (53260421427) rejected borrowing the specification after
it moved into the result tuple. Read its argument before moving it; do not
widen the specification's ownership interface just to construct the tuple.
