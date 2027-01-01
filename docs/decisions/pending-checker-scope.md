# Keep ambiguous checker evidence instead of guessing the scope

**2027-01-01 · Adopted after refusal of the first identity repair**

- `contracts.py`: use the release unit's target set, not the set left by
  filtering the file with `cfg`. Putting an x86-only inner attribute on the
  C math file is refused; the duplicate-invocation check remains.
- `proof_map.py`: a direct mount can disambiguate a free call only in a
  simple outer caller scope. A nested `wide16` and an outer path-mounted
  `wide16` both stay in the candidate set when the scope is uncertain.
  Target pruning uses lexical offsets and balanced blocks; neither a raw
  string nor tokens inside another macro can supply a conditional.
- `table.py`: pass the enclosing scope of each spec and contract. Keep
  exact direct mounts only with a unique unconditioned definition and no
  competing import. The scanner fixture has a false nested spec and a true
  root-mounted homonym; editing the nested spec changes only its contract's
  digest. The filename-suffix/import shortcut was withdrawn. Its four
  dependency digests revert; none of the check assignments changed.
- `mutants.py`: distinguish a definite local file from a uniquely named
  local module. A test-only mount does not replace the rebuild of an
  imported crate. Two live mounts fall back to the whole unit. The fixture
  checks the changed imports used by the verifier command, not just the
  module name. File and edited line-range checks are unchanged.

The Arm `mbsnrtowcs` attribution fix keeps the vector helpers and discards the
wrong `Text::slice` path, but termination stays partial until the shipped
entry has direct evidence. No loop measure or C contract was added.

An associated constant passed to a function, or an explicit bitcast, does
not call an arithmetic or comparison trait merely by naming its type.
`nanl` reaches the bitcast, not `Q::neg` or `copysign`. Its safety is not
proved, and its loop-free return is by form, not by Verus. The recorded
Arm object has no call or syscall marker. A real negation still has its edge.
An explicit empty method call on a named parameter cannot call a same-named
method requiring ordinary arguments. The positional printf path no longer
reaches scanf's `Input::number` or the new `decimal_guard` through it; a real
`strtod` conversion still does. Unknown operators and other arities are not
inferred. These changes can affect transitive gap text and premise lists; no
new proof or trust is claimed. The generated map belongs to integration.

The refused shortening treated a present member or a matching filename as
proof of identity and guessed structure from raw source text. Keep the old
candidates on unknown receiver or module scopes instead. This is still not a
compiler resolver: re-exports, unresolved imports, macro-generated mounts and
compound predicates outside the supported cases do not justify narrowing.
