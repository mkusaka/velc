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
| `object` | the `regex_t` and the block with the compiled expression |
| `room` | arrays of the C caller that a call fills |
| `bounds`, `capture` | verified helpers |

A compiled expression is only read by `regexec`, so threads can share it. All
working memory belongs to one call; when an allocation fails, the call frees
what it has and returns `REG_ESPACE`.

## Differences from musl

- With back references musl counts offsets wrongly beside characters of more than
  one byte. So `\(é\)a\1` does not match `éaé`, nor `\(a\)\1` the end of `éaa`, and
  an offset can lie behind the subject. Here offsets are right, and a reference
  matches the same string as its group. Tests judge this by musl's answer to the
  same search with an ASCII character for each other one (`tests/regex-bytes/ascii.h`).
- A back reference never matches over the terminator. musl goes on in the memory
  behind the subject then: `\(a\{1,\}\)\1\+` on `a<éa`.
- musl's search does not end for some expressions with a reference in the group
  that it names, such as `\(a\1\+\)\1\+` on `aa`: the same empty match comes
  again and again. Here a path is given up when it comes to a reference where it was
  before with nothing changed. All other results stay those of musl.
- With back references musl gives up all later starts if the last path that it tried
  stopped at the end of the subject. So `\(.\+\)\1` does not match `abb`. Here every
  start is tried. Tests judge this by musl's answers for the rest of the subject
  (`tests/regex-bytes/later.h`).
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
- published submatches lie in the text that was read, in order, and on character
  boundaries of UTF-8.

The way of a compiled expression through a `regex_t` (`object`), for any type of
the value:

- `regcomp` stores into a new block of the right size and alignment, or, without
  memory, drops the expression and leaves a null pointer;
- what it leaves in the `regex_t` is what `regfree` and `regexec` take for
  granted: null, or a block with a value and the right to free it. Only that the C
  program brings back the same `regex_t` is a promise (R1 to R3 in
  [the assumptions](../../docs/assumptions.md));
- `regfree` frees this block once and leaves a null pointer.

The memory of the C caller (R4):

- the subject is read byte by byte and never behind its terminator (`chars`);
- every store into the array of matches and into the buffer of `regerror` is
  inside of it (`room`), all matches are stored, and the text ends with a zero;
- a class name is given to `wctype` with a terminator.

Trusted are C `malloc`, `realloc`, `free`, `memcpy` and `wctype`, each with what it
promises (`block`, `room`, `chars`), and five functions that turn a promise of the C
caller into the right to use its memory: `fields`, `kept`, `lent`, `string` and
`lend`. In `tests/aarch64/regex`, `blocks.c` tests the allocator, `memory.c` makes
each allocation fail and finds lost, overrun and twice freed blocks, and
`edges.c` puts each object of the caller in front of a page without access.

`Deref` and `DerefMut` of a buffer are ordinary unsafe Rust that relies on
`is_a_slice`: vstd at the pinned commit has no permission for a slice
(`PointsTo<T>` needs a sized `T`) and no contract for `slice::from_raw_parts`
and `slice::from_raw_parts_mut`. Code that writes through such a slice is not
verified, so the proof relies on elements having a value, never on which.

What the pinned Verus cannot prove here:

- the slices of a buffer, as above, and the one of the subject that was read:
  `Subject::is_a_slice` proves what it needs;
- `drop_in_place` in `regfree`, for which vstd has no contract. `Owned::is_a_value`
  proves what it needs. To move the expression out would be proved code, but
  copies 352 bytes;
- that nothing is lost. A right may be dropped in a proof, so a missing `free` is
  no error. That each `Buf` of an expression is dropped once, also when `regcomp`
  fails, is what Rust does with owned values, and `memory.c` tests it;
- that a row of `Cell<isize>` is a row of `isize` (`better` in `parallel`): vstd
  knows no `Cell`. Without `unsafe` the comparison would not be the proven `wins`.

Not proved although it could be: the parser, the construction of the automaton and
both matchers, which are safe Rust; termination, and equality with musl.
A submatch that ends before it begins, which musl can report for a
repeated group, is stored after the checked publication. The proof covers where it
is stored, not what it says. The rest of the evidence is differential: `tests/aarch64/regex/run.py`
runs a table, generated patterns and large patterns against musl and makes
every allocation fail; `negative.sh` checks that Verus refuses wrong helpers.
