C.UTF-8 native regex support extends the existing bounded BRE/ERE
implementation: ordinary UTF-8 literals, dot, scalar bracket lists and
ranges, standard named wide classes, simple case mapping, groups and
quantifiers. Parsing preserves syntactically ASCII delimiters and all
recorded matches use original byte offsets. Existing C/ASCII processing
continues to use the narrow classes. Unsupported collating/equivalence
symbols and resource limits are unchanged. A BRE backreference matches the
same string as its group also if that has multibyte characters, which
musl gets wrong (M98 of docs/porting/musl-differences.tsv).
The calling locale must stay unchanged between compile and execution.

Verified executable helpers check multibyte byte-cursor transfer and
scalar range membership; subject classification uses the existing native
decoder and wide-class tables. The complete bounded regex evaluator,
locale table provenance, raw C buffer lifetimes and matching-priority
semantics are not fully machine-proved. Valid supported fixtures
compare exact return/capture bytes with pinned musl. Invalid UTF-8
compile rejection is covered by the original escaped-byte regression.
Other malformed encoding and named locales are not a parity claim.

The separate optional BusyBox oracle builds an untouched pinned grep
single applet with locale support enabled and proves its real regex
calls resolve via native velc. Its UTF-8 fixtures use only invented
lines piped to the applet. The C tests use only guarded private input
and the raw comparison streams are removed after strict comparison.
