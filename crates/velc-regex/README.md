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

Verus checks the functions in `bounds` and `capture`:

- the capacity arithmetic of every buffer, and the windows into index ranges;
- the width of a decoded character stays inside the pattern;
- repeat counts, the length of an error message, the heap indices of the sort;
- negating a sorted range list: each step yields exactly the gap;
- the tag order that chooses between two paths is the lexicographic one;
- published submatches lie in the text that was read, in order, and without
  back references on character boundaries of UTF-8.

One external body, `capture::write`, stores one entry in the caller's array.

Not proved: the parser, the construction of the automaton, both matchers, the
unsafe code in `buffer`, `chars` and `standalone`, termination, and equality
with musl. A submatch that ends before it begins, which musl can report for a
repeated group, is stored after the checked publication and is outside the
proof. The rest of the evidence is differential: `tests/aarch64/regex/run.py`
runs a table, generated patterns and large patterns against musl and makes
every allocation fail; `negative.sh` checks that Verus refuses wrong helpers.
