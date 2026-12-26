# Regular expressions

`regcomp`, `regexec`, `regerror` and `regfree` with the observable behaviour of
musl 1.2.6: the same syntax and extensions, error codes, limits and submatch
offsets. The engine is a Rust port of TRE as musl has it (see
[LICENSE-TRE](LICENSE-TRE)); neither library is linked.

| Module | Content |
| --- | --- |
| `parse`, `bracket`, `ast` | BRE and ERE syntax, and the syntax tree |
| `tags` | which offsets a path records for the submatches, and their priority |
| `expand` | bounded repeats become copies |
| `positions`, `tnfa` | the tagged automaton |
| `parallel` | matcher without back references, linear in the subject |
| `backtrack` | matcher with back references, exponential at worst |
| `matching`, `chars` | assertions, submatch offsets, locale-dependent characters |
| `buffer` | growable arrays whose allocation can fail |
| `block` | the memory of such an array, and the right to use and free it |
| `bounds`, `capture` | verified helpers |

A compiled expression is only read by `regexec`, so threads can share it. All
working memory belongs to one call; when an allocation fails, the call frees
what it has and returns `REG_ESPACE`.

## Differences from musl

- With back references musl counts offsets wrongly when characters of different
  widths follow each other. The same offsets are reported here, except that one
  beyond the end of the subject becomes the end, because a caller would read
  outside its string.
- TRE's code for non-greedy repeats is left out: musl has no syntax for them.
- The syntax tree is walked without recursion, so the stack use of `regcomp`
  does not grow with the pattern.
- `regfree` clears the pointer, and a failed `regcomp` always does.

## What is proved

Verus checks the memory of every buffer (`buffer` and `block`), for any element
type, length and order of calls, and for an allocator that fails at any time.
Each buffer owns the vstd permissions for its elements and the right to free
its block, and a type invariant ties them to the pointer, length and capacity:

- a new buffer, growth, `push`, `extend`, `pop`, `truncate` and the release use
  only memory that the buffer owns, and read only elements with a value;
- the size of a block does not wrap, and every element is aligned;
- growth keeps the elements, and a failed one changes nothing;
- a block is freed once, whole, and never used afterwards;
- the results are those of a sequence, and a work stack never takes back more
  items than it counted;
- what `Deref` needs to make a slice (`Buf::is_a_slice`).

It also checks the functions in `bounds` and `capture`:

- the capacity arithmetic of every buffer, and the windows into index ranges;
- the width of a decoded character stays inside the pattern;
- repeat counts, the length of an error message, the heap indices of the sort;
- negating a sorted range list: each step yields exactly the gap;
- the tag order that chooses between two paths is the lexicographic one;
- published submatches lie in the text that was read, in order, and without
  back references on character boundaries of UTF-8.

Three external bodies are trusted. `block::resize` and `block::release` are C
`realloc` and `free` with the promises of the allocator: a failed `realloc`
keeps the old block, a successful one keeps the contents, and blocks are aligned
to 16 bytes. `tests/aarch64/regex/blocks.c` tests that of the allocator, and
`memory.c` there makes each allocation fail and finds lost, overrun and twice
freed blocks. `capture::write` stores one entry in the
caller's array.

`Deref` and `DerefMut` of a buffer are ordinary unsafe Rust that relies on
`is_a_slice`: vstd at the pinned commit has no permission for a slice
(`PointsTo<T>` needs a sized `T`) and no contract for `slice::from_raw_parts`
and `slice::from_raw_parts_mut`. Code that writes through such a slice is not
verified, so the proof relies on elements having a value, never on which.

Not proved: the parser, the construction of the automaton, both matchers, the
unsafe code in `chars` and `standalone`, which allocates the compiled
expression, termination, and equality with musl. A submatch that ends before it begins, which musl can report for a
repeated group, is stored after the checked publication and is outside the
proof. The rest of the evidence is differential: `tests/aarch64/regex/run.py`
runs a table, generated patterns and large patterns against musl and makes
every allocation fail; `negative.sh` checks that Verus refuses wrong helpers.
