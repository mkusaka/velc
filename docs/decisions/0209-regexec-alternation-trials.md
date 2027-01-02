# 0209: Keep the existing parallel regex matcher

**2027-01-01 · Trial, not adopted**

Step 122's x86-64 `regexec/3` loss is the no-match path for `^(a|aa)+z$`,
with four requested captures. The engine advances parallel paths and
tracks capture tags for each state even when they produce no match.
The focused link and the survey link differ materially; only the survey
link reproduced the base loss against musl.

Larger stack scratch eliminated the 440-byte tag matrix and 320-byte path
allocation for this case (53201262104, wrapped allocation requests), but
barely moved its x86 time. The UTF-8 control regressed 5.7%/6.2% and the
parallel matcher gained 480 bytes of x86 linked text. The first harness
run (53200847421) failed a reference-case assertion before timing; the
rerun uses an existing basic backreference fixture.

Separating the sequential subject read from the lookahead loop verified
(53201770508) but recovered only 59/55 ns on the original survey link
(53201766059). The x86 target remained at 1,265/1,264 ns against musl
1,038/1,032 ns. Neither trial landed. The remaining cost is in steady-state
matching, not explained by the measured heap setup or sequential reads.
