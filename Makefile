SHELL := /bin/bash
.SHELLFLAGS := -euo pipefail -c
.DEFAULT_GOAL := build
.PHONY: bootstrap refs glibc build fallback lint test standalone differential negatives audit full-abi check bench clean

bootstrap:
	./tools/bootstrap.sh
refs:
	./tools/reference.sh
glibc:
	./tools/get-glibc.sh
# All ISA-specific test targets share one freshly verified common build.
BUILD_MODE := $(if $(filter check fallback standalone differential static-tests thread-tests upstream,$(MAKECMDGOALS)),matrix,default)
build:
	./tools/build.sh $(BUILD_MODE)
fallback: build
lint:
	source tools/env.sh; cargo fmt --all -- --check
	source tools/env.sh; cargo clippy --all-targets --locked --offline -- -D warnings
test:
	source tools/env.sh; cargo nextest run --locked --offline --release --all-targets
# Delimiter policy is independent of ISA. Never change the default user's build.
.PHONY: getdelim-musl126 stdio-musl126
stdio-musl126:
	./tools/build.sh stdio-musl126
getdelim-musl126:
	./tools/build.sh getdelim-musl126
standalone: build fallback
	python3 tests/stdio-alias-policy/full-profile.py target/velc target/getdelim-musl126 target/stdio-musl126
	source tools/env.sh; bash tests/stdio-alias-policy/check.sh target/velc "$$MUSL_PREFIX" standard; bash tests/stdio-alias-policy/check.sh target/getdelim-musl126 "$$MUSL_PREFIX" standard; bash tests/stdio-alias-policy/check.sh target/stdio-musl126 "$$MUSL_PREFIX" aliases
	source tools/env.sh; bash tests/fgetln/legacy-check.sh target/stdio-musl126 "$$MUSL_PREFIX"
	python3 tests/sdk-package/check.py target/stdio-musl126
	python3 tests/fgetln/profile-pair.py target/velc target/getdelim-musl126
	source tools/env.sh; bash tests/fgetln/legacy-check.sh target/getdelim-musl126 "$$MUSL_PREFIX"
	python3 tests/sdk-package/check.py target/getdelim-musl126
	python3 tests/sdk-package/check.py target/velc
	python3 tests/release-replay/symbol_origins.py target/velc
	bash tests/open-arguments/check.sh target/velc
	bash tests/syncfs/check.sh target/velc
	bash tests/syncfs/sdk.sh
	bash tests/s92r-linux/check.sh target/velc
	bash tests/s92r-timex/check.sh target/velc
	bash tests/adjtime-next/check.sh target/velc
	bash tests/adjtime-next/query-pie.sh target/velc
	bash tests/stdio-wide-cache/check.sh target/velc
	bash tests/stdio-fgetws-step/check.sh target/velc
	bash tests/stdio-fputws-chunk/check.sh target/velc
	bash tests/stdio-named-reopen/check.sh target/velc
	bash tests/stdio-named-reopen/controls.sh target/velc
	source tools/env.sh; bash tests/s92r-cookie/check.sh target/velc "$$MUSL_PREFIX"
	bash tests/s92r-unmap/check.sh target/velc
	bash tests/crypt-legacy/check.sh target/velc
	./tests/freestanding.sh
	./tests/freestanding.sh target/sse2
	./tests/freestanding.sh target/avx2
differential: build fallback
	for m in velc sse2 avx2; do bash tests/two-way-budget/check.sh "target/$$m" || exit 1; done
	for m in velc sse2 avx2; do bash tests/mem-copy-through/check.sh "target/$$m" || exit 1; done
	for m in velc sse2 avx2; do bash tests/pointer-return/check.sh "target/$$m" || exit 1; done
	for m in velc sse2 avx2; do bash tests/mem-mask-index/check.sh "target/$$m" || exit 1; done
	source tools/env.sh; tests/diff/run.sh "$$MUSL_SO" target/velc/libvelc.so target/tests/diff
	source tools/env.sh; tests/diff/run.sh "$$MUSL_SO" target/sse2/libvelc.so target/tests/diff-sse2
	source tools/env.sh; tests/diff/run.sh "$$MUSL_SO" target/avx2/libvelc.so target/tests/diff-avx2
negatives:
	bash tests/s92r-linux/negative.sh
	bash tests/s92r-timex/negative.sh
	bash tests/adjtime-next/negative.sh
	bash tests/s92r-cookie/pending-negative.sh
	bash tests/stdio-wide-cache/negative.sh
	bash tests/stdio-fgetws-step/negative.sh
	bash tests/stdio-fputws-chunk/negative.sh
	bash tests/stdio-named-reopen/negative.sh
	bash tests/crypt-legacy/sha256-negative.sh
	bash tests/crypt-legacy/md5-sha512-negative.sh
	bash tests/strtod/lexical-origin-ordinal-negative.sh
	bash tests/open-arguments/negative.sh
	bash tests/syncfs/negative.sh
	bash tests/two-way-budget/negative.sh
	bash tests/selflegacy/negative.sh
	bash tests/mem-copy-through/negative.sh
	bash tests/pointer-return/negative.sh
	bash tests/paths/image-negative.sh
	bash tests/pwritev-fallback/negative.sh
	bash tests/isastream/negative.sh
	bash tests/pthread-reference-disposition/negative.sh
	bash tests/mem-mask-index/negative.sh
	bash tests/integer/scalar-negative.sh
	bash tests/wcsstr-single/negative.sh
	bash tests/usershell/negative.sh
	bash tests/byteorder/negative.sh
	bash tests/printf-errno/negative.sh
	bash tests/syslog-private/negative.sh
	bash tests/ctermid/negative.sh
	bash tests/getresid/negative.sh
	bash tests/musl-crt/negative.sh
	bash tests/relro-main-page-tail/negative.sh
	bash tests/regex-bytes/negative.sh
	bash tests/fgetln/legacy-negative.sh
	bash tests/signal/xsi-negative.sh
	bash tests/cancel-lease/check.sh target/velc
	bash tests/cancel-lease/negative.sh
	bash tests/fgetln/negative.sh
	bash tests/fgets-batch/negative.sh
	bash tests/tls-main-ie/proof-negative.sh
	python3 tests/release-replay/mutation_receipts.py
	./verification/negative.sh
	./tests/chain/negative.sh
	source tools/env.sh; tests/diff/negatives.sh "$$MUSL_SO" target/tests/negative
	./abi/tools/test_fixture.sh
	./benches/verify-harness.sh
audit: build
	./tools/audit.sh
full-abi: build
	REQUIRE_FULL_ABI=1 ./tools/audit.sh
.PHONY: runtime strings
runtime: build
	bash tests/ctermid/check.sh target/velc
	bash tests/musl-crt/check.sh target/velc
	bash tests/musl-crt/weak-hooks.sh target/velc
	bash tests/regex-bytes/check.sh target/velc
	bash tests/env/environ-alias.sh target/velc
	source tools/env.sh; VELC_OUT="$$ROOT/target/velc" MUSL_CC="$$MUSL_PREFIX/bin/musl-gcc" ./crates/velc-rt/src/check.sh
strings: build
	source tools/env.sh; mkdir -p target/tests; "$$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin tests/strings/differential.c -o target/tests/strings; "$$MUSL_SO" target/tests/strings "$$ROOT/target/velc/libvelc.so" "$$MUSL_SO"
	source tools/env.sh; "$$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin tests/strings/differential_ext.c -o target/tests/strings-ext; "$$MUSL_SO" target/tests/strings-ext "$$ROOT/target/velc/libvelc.so" "$$MUSL_SO"
	source tools/env.sh; "$$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin tests/strings/differential_compat.c -o target/tests/strings-compat; "$$MUSL_SO" target/tests/strings-compat "$$ROOT/target/velc/libvelc.so" "$$MUSL_SO"
	source tools/env.sh; "$$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin tests/diff/extra.c -o target/tests/memory-extra; "$$MUSL_SO" target/tests/memory-extra "$$ROOT/target/velc/libvelc.so" "$$MUSL_SO"
	source tools/env.sh; "$$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin tests/strings/errors.c -o target/tests/errors; "$$MUSL_SO" target/tests/errors "$$ROOT/target/velc/libvelc.so" "$$MUSL_SO"
.PHONY: static-tests leaves sdk pie interpreter
interpreter: build fallback
	source tools/env.sh; for p in velc sse2 avx2; do bash tests/relro-main-page-tail/check.sh target/$$p "$$MUSL_PREFIX"; done
	for p in velc sse2 avx2; do bash tests/tls-main-ie/check.sh target/$$p; done
	./tests/loader/check.sh target/velc
	bash tests/loader/name-probe-negative.sh
	bash tests/loader/name-hash-negative.sh
	bash tests/loader/symbol-image-negative.sh
	bash tests/loader/copy-extent-negative.sh
	bash tests/loader/startup-filter-negative.sh
	bash tests/loader/startup-filter.sh target/velc
	./tests/loader/check.sh target/sse2
	./tests/loader/check.sh target/avx2
	./tests/chain/check.sh target/velc
	./tests/chain/check.sh target/sse2
	./tests/chain/check.sh target/avx2
	for d in velc sse2 avx2; do bash tests/chain/linear.sh target/$$d; done
pie: build
	./tests/pie/check.sh target/velc
sdk: build
	./tests/sdk/check.sh
leaves: build
	./tests/leaves.sh
static-tests: build fallback libc-test-source
	bash tests/integer/scalar.sh target/velc
	bash tests/wcsstr-single/check.sh target/velc
	bash tests/byteorder/check.sh target/velc
	bash tests/printf-errno/check.sh target/velc
	bash tests/syslog-private/check.sh target/velc
	bash tests/hex-tiny/check.sh target/velc
	bash tests/xstat/check.sh target/velc
	bash tests/xstat/negative.sh
	bash tests/scan-count/negative.sh
	bash tests/cvt/check.sh target/velc
	bash tests/cvt/negative.sh
	bash tests/renameat2/check.sh target/velc
	bash tests/renameat2/negative.sh
	source tools/env.sh; python3 tests/fmtmsg/gate.py --core target/velc --musl "$$MUSL_PREFIX" --libc-test "$$VELC_REFS/libc-test"
	bash tests/fmtmsg/proof-negative.sh
	bash tests/wire-records/check.sh target/velc
	bash tests/wire-records/negative.sh
	python3 tests/release-replay/smoke.py
	python3 tests/release-replay/runner.py
	bash tests/cancel-tcb/checkpoint-check.sh target/velc
	bash tests/cancel-tcb/checkpoint-negative.sh
	bash tests/cancel-tcb/modes-check.sh target/velc
	bash tests/cancel-public/check.sh target/velc
	bash tests/cancel-wait-entry/check.sh target/velc
	bash tests/cancel-wait-entry/negative.sh target/velc
	bash tests/cookie/mode-negative.sh
	bash tests/cookie/exit-check.sh target/velc
	bash tests/cookie/exit-negative.sh
	bash tests/procfdname/check.sh target/velc
	bash tests/procfdname/negative.sh
	bash tests/wordfree/check.sh target/velc
	bash tests/wordfree/negative.sh
	bash tests/capget/check.sh target/velc
	bash tests/capget/negative.sh
	bash tests/cancel-join/check.sh target/velc
	bash tests/pthread-reference-disposition/check.sh target/velc
	bash tests/paths/image-check.sh target/velc
	bash tests/pwritev-fallback/check.sh target/velc
	bash tests/res-state/check.sh target/velc
	bash tests/sched-reference/check.sh target/velc
	bash tests/sched-affinity-set/check.sh target/velc
	bash tests/sched-affinity-set/sdk.sh
	bash tests/sched-affinity-set/negative.sh
	bash tests/pthread-sched-set/check.sh target/velc
	bash tests/pthread-sched-set/negative.sh
	bash tests/pthread-sched-query/check.sh target/velc
	bash tests/pthread-sched-query/negative.sh target/velc
	bash tests/pthread-affinity-query/check.sh target/velc
	bash tests/pthread-affinity-query/negative.sh target/velc
	bash tests/killpg/check.sh target/velc
	bash tests/killpg/sdk.sh
	bash tests/killpg/negative.sh
	bash tests/isastream/check.sh target/velc
	bash tests/cancel-tcb/modes-negative.sh
	bash tests/sort-search/floyd-negative.sh .
	bash tests/sort-search/floyd-budget-negative.sh
	bash tests/sort-search/heap-build-negative.sh
	bash tests/sort-search/total-calls-negative.sh
	bash tests/sort-search/address-negative.sh
	bash tests/sort-search/floyd-budget-check.sh target/velc
	bash tests/sort-search/total-calls.sh target/velc
	bash tests/civil/proof-negative.sh
	bash tests/legacy-civil/check.sh target/velc
	bash tests/legacy-civil/negative.sh
	bash tests/printable-long/check.sh target/velc
	bash tests/printable-long/negative.sh
	bash tests/cancel-tcb/check.sh target/velc
	bash tests/cancel-tcb/proof-negative.sh
	bash tests/nan/check.sh target/velc
	bash tests/nan/negative.sh
	bash tests/record-lock/check.sh target/velc
	bash tests/record-lock/proof-negative.sh
	bash tests/wide-scan-alloc/negative.sh
	bash tests/getdate-ftime/check.sh target/velc
	bash tests/getdate-ftime/negative.sh
	bash tests/current-dir-name/check.sh target/velc
	bash tests/current-dir-name/negative.sh
	bash tests/strftime-l/check.sh target/velc
	bash tests/strftime-l/negative.sh
	bash tests/intparse/theorem-negative.sh
	bash tests/sort-search/halving-negative.sh
	bash tests/scan-alloc/negative.sh
	bash tests/scan-wide-alloc/negative.sh
	bash tests/scandir/state-negative.sh
	bash tests/random/negative.sh
	bash tests/lcg48/check.sh target/velc
	bash tests/lcg48/negative.sh
	bash tests/binary80-proof-controls/check.sh
	bash tests/sysinfo-native/check.sh target/velc
	bash tests/threadclock-sigqueue/check.sh target/velc
	bash tests/pattr-lenses/check.sh target/velc
	bash tests/sysconf-capacity/check.sh target/velc
	bash tests/service/check.sh target/velc
	bash tests/signalfd/check.sh target/velc
	bash tests/protocol/check.sh target/velc
	source tools/env.sh; bash tests/netdb/reverse-local.sh target/velc "$$MUSL_PREFIX/lib"
	bash tests/netdb/reverse-local-negative.sh
	source tools/env.sh; bash tests/netdb/reverse-services.sh target/velc "$$MUSL_PREFIX/lib"
	bash tests/netdb/reverse-services-negative.sh
	bash tests/statx/check.sh target/velc
	bash tests/sched-native/check.sh target/velc
	bash tests/exec-list/check.sh target/velc
	bash tests/exec-list/negative.sh
	bash tests/atfork/check.sh target/velc
	bash tests/perror/check.sh target/velc
	bash tests/uchar/check.sh target/velc
	bash tests/alloc/burst.sh target/velc
	bash tests/sort-adaptive/check.sh target/velc
	bash tests/shared-wait/check.sh target/velc
	bash tests/shared-wait/negative.sh
	bash tests/robust/check.sh target/velc
	bash tests/robust/negative.sh
	bash tests/pi-mutex/check.sh target/velc
	bash tests/pi-mutex/negative.sh
	bash tests/sort-adaptive/negative.sh
	bash tests/alloc-fork/check.sh target/velc
	bash tests/alloc-surge/check.sh target/velc
	bash tests/alloc-surge/negative.sh
	bash tests/allocator-map-reuse/negative.sh
	bash tests/mem-mask/negative.sh
	bash tests/ether/check.sh target/velc
	bash tests/fmodeflags/check.sh target/velc
	bash tests/fmodeflags/negative.sh
	bash tests/utmp/check.sh target/velc
	bash tests/selflegacy/check.sh target/velc
	bash tests/selflegacy/sdk.sh
	bash tests/caller-shadow/check.sh target/velc
	bash tests/caller-shadow/negative.sh
	bash tests/caller-shadow/decimal-negative.sh
	bash tests/reference-spent/check.sh target/velc
	bash tests/reference-spent/sdk.sh
	bash tests/ether/reference-empty.sh target/velc
	bash tests/ether/proof-negative.sh
	bash tests/math-scale32/negative.sh
	bash tests/alloc-contention/negative.sh
	bash tests/alloc-align/check.sh target/velc
	bash tests/realloc-pages/check.sh target/velc
	bash tests/realloc-pages/negative.sh
	bash tests/ftw/paired.sh target/velc
	bash tests/start-needed/check.sh target/velc
	bash tests/start-needed/lifecycle-boundary.sh target/velc
	bash tests/start-needed/runtime-ambiguous.sh target/velc/libc.so
	bash tests/start-needed/tls.sh target/velc
	bash tests/start-needed/tls-negative.sh
	bash tests/start-chain/check.sh target/velc
	bash tests/start-chain/negative.sh
	bash tests/start-chain-tls/check.sh target/velc
	bash tests/start-public-tls/check.sh target/velc
	bash tests/start-public-tls/negative.sh
	bash tests/start-chain-tls/negative.sh
	bash tests/start-dag/check.sh target/velc
	bash tests/start-dag/negative.sh
	bash tests/start-forest/check.sh target/velc
	source tools/env.sh; python3 tests/runtime-forest/graph.py "$$MUSL_PREFIX/bin/musl-gcc" "$$MUSL_SO" target/velc/libc.so
	bash tests/runtime-forest/negative.sh
	bash tests/protected-functions/gabi-test.sh target/velc
	bash tests/protected-functions/negative.sh
	bash tests/start-forest/negative.sh
	bash tests/start-forest/stack.sh target/velc
	bash tests/pthread-paired/check.sh target/velc
	bash tests/postimer/check.sh target/velc
	bash tests/confquery/check.sh target/velc
	bash tests/cat/check.sh target/velc
	bash tests/filexfer/check.sh target/velc
	bash tests/pipexfer/check.sh target/velc
	bash tests/mntent/check.sh target/velc
	bash tests/memadvice/check.sh target/velc
	bash tests/vmlock-all/check.sh target/velc
	bash tests/vmlock-all/sdk.sh
	bash tests/vmlock-all/negative.sh
	bash tests/remap-file-pages/check.sh target/velc
	bash tests/remap-file-pages/negative.sh
	bash tests/inotify/check.sh target/velc
	bash tests/posixmq/check.sh target/velc
	bash tests/posixshm/check.sh target/velc
	bash tests/exit-registry/check.sh target/velc
	bash tests/exit-registry/negative.sh
	bash tests/cpuclock/check.sh target/velc
	bash tests/glob/check.sh target/velc
	bash tests/scandir/check.sh target/velc
	./tests/pie/check.sh target/velc
	./tests/pie/check.sh target/sse2
	./tests/pie/check.sh target/avx2
	./tests/static.sh target/velc pool
	./tests/static.sh target/sse2 direct
	bash tests/allocator-map-reuse/check.sh target/avx2 pool
	bash tests/allocator-map-reuse/policy-negative.sh
	./tests/tzif/check.sh target/velc
	./tests/tzif/check.sh target/sse2
.PHONY: strtod-parity
strtod-parity: build
	bash tests/strtod/divfive-check.sh target/velc
	bash tests/strtod/divfive-negative.sh
	bash tests/strtod/sub-negative.sh
	bash tests/strtod/compare-negative.sh
	bash tests/strtod/shift-negative.sh
	bash tests/strtod/quotient-negative.sh
	bash tests/strtod/quotient-loop-negative.sh
	bash tests/strtod/alignment-negative.sh
	bash tests/strtod/bitlength-negative.sh
	bash tests/strtod/ratio-stage-negative.sh
	bash tests/strtod/compact-denominator-negative.sh
	bash tests/strtod/compact-numerator-negative.sh
	bash tests/strtod/compact-plan-negative.sh
	bash tests/strtod/compact-plan-check.sh target/velc
	bash tests/strtod/x87-plan-negative.sh
	bash tests/strtod/reduced-pc-negative.sh
	VELC_X87_REQUIRE_ALL_PC=1 bash tests/strtod/x87-plan-check.sh target/velc
	bash tests/strtod/reduced-pc-heldout.sh target/velc
	bash tests/strtod/bounded-pc.sh target/velc
	bash tests/strtod/bounded-pc-negative.sh
	bash tests/strtod/early-dec80-overflow.sh target/velc
	bash tests/strtod/early-dec80-overflow-negative.sh
	bash tests/strtod/early-dec80-underflow.sh target/velc
	bash tests/strtod/early-dec80-underflow-negative.sh
	bash tests/strtod/early-dec80-pc64.sh target/velc
	bash tests/strtod/early-hex80.sh target/velc
	bash tests/strtod/early-hex80-negative.sh
	bash tests/strtod/lexer-fraction-negative.sh
	bash tests/strtod/lexer-significant-negative.sh
	bash tests/strtod/normal-dec80-overflow.sh target/velc
	bash tests/strtod/near-min-dec80.sh target/velc
	bash tests/strtod/near-min-dec80-negative.sh
	bash tests/strtod/deeper-min-dec80.sh target/velc
	bash tests/strtod/deeper-min-dec80-negative.sh
	bash tests/strtod/full-divisor.sh target/velc
	bash tests/strtod/full-divisor-edges.sh target/velc
	bash tests/strtod/s64-divisor.sh target/velc
	bash tests/strtod/s64-divisor-negative.sh
	bash tests/strtod/s65-floor.sh target/velc
	bash tests/strtod/s65-floor-negative.sh
	bash tests/strtod/normal-dec80-overflow-negative.sh
	bash tests/strtod/width-check.sh target/velc
	bash tests/strtod/append-negative.sh
	bash tests/strtod/cut-check.sh target/velc
	bash tests/strtod/cut-negative.sh
	VELC_FP_IN_ARCHIVE=1 VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/strtod" bash tests/strtod/portable-check.sh
	VELC_FP_IN_ARCHIVE=1 VELC_ROOT="$(CURDIR)" VELC_INPUT_SEED=850224339 VELC_EDGE_SEED=72094411 VELC_TEST_OUT="$(CURDIR)/target/tests/strtod-holdout" bash tests/strtod/portable-check.sh
	bash tests/strtod/negative.sh
	VELC_FP_IN_ARCHIVE=1 VELC_ROOT="$(CURDIR)" bash tests/strtod/check-fast.sh
.PHONY: scanf-float-parity
scanf-float-parity: build
	bash tools/get-libc-test.sh
	VELC_SCAN_IN_ARCHIVE=1 VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/scan-float" bash tests/scan-float/portable-check.sh
	bash tests/scan-float/negative.sh
.PHONY: math-adjacent80-parity
math-adjacent80-parity: build
	bash tests/math-adjacent80/parity.sh target/velc
.PHONY: math-logbase-parity
math-logbase-parity: build
	bash tests/math-logbase/parity.sh target/velc
.PHONY: math-lua-trig-parity
math-lua-trig-parity: build
	bash tests/math-lua-trig/parity.sh target/velc
.PHONY: math-remquo-parity
math-remquo-parity: build
	bash tests/math-remquo/parity.sh target/velc
.PHONY: math-selection-parity
math-selection-parity: build
	bash tests/math-selection/parity.sh target/velc
.PHONY: math-atan32-parity
math-atan32-parity: build
	bash tests/math-atan32/parity.sh target/velc
.PHONY: math-inverse32-parity
math-inverse32-parity: build
	bash tests/math-inverse32/parity.sh target/velc
.PHONY: math-tanf-parity
math-tanf-parity: build
	bash tests/math-tanf/parity.sh target/velc
	python3 verification/real-math/powf-real.py crates/velc-float32/src/powf.rs
	python3 verification/real-math/tanf-real.py crates/velc-trig32/src/tanf.rs
.PHONY: math-powf-parity
math-powf-parity: build
	bash tests/math-powf/parity.sh target/velc
.PHONY: math-hyper-parity
math-hyper-parity: build
	bash tests/math-hyper/parity.sh target/velc
.PHONY: math-invhyper-parity
math-invhyper-parity: build
	bash tests/math-invhyper/parity.sh target/velc
.PHONY: math-near-parity
math-near-parity: build
	bash tests/math-near/parity.sh target/velc
.PHONY: math-cbrt-parity
math-cbrt-parity: build
	bash tests/math-cbrt/parity.sh target/velc
.PHONY: math-hypot-parity
math-hypot-parity: build
	bash tests/math-hypot/parity.sh target/velc
.PHONY: math-toward-parity
math-toward-parity: build
	bash tests/math-toward/parity.sh target/velc
.PHONY: math-int-parity
math-int-parity: build
	bash tests/math-int/parity.sh target/velc
.PHONY: math-upstream
math-upstream: build libc-test-source
	source tools/env.sh; python3 tests/math-upstream/validate.py --source "$$VELC_REFS/libc-test" --abi abi/musl/static.txt --reference tests/math-upstream/reference.json
	source tools/env.sh; parent=target/tests/math-upstream; mkdir -p "$$parent"; out=$$(mktemp -d "$$parent/screen-XXXXXXXX"); rmdir "$$out"; python3 tests/math-upstream/screen.py --source "$$VELC_REFS/libc-test" --musl "$$MUSL_PREFIX" --core target/velc --abi abi/musl/static.txt --out "$$out"; cp "$$out/report.json" "$$parent/report.json"; python3 tests/math-upstream/validate.py --source "$$VELC_REFS/libc-test" --abi abi/musl/static.txt --reference tests/math-upstream/reference.json --core target/velc --report "$$parent/report.json"
.PHONY: wcstol-parity
wcstol-parity: build
	bash tests/intparse/address.sh target/velc
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wintparse" bash tests/wintparse/portable-check.sh
	bash tests/wintparse/negative.sh

pow-state-gate: build
	bash tests/pow/strict.sh target/velc
.PHONY: pow-state-gate

.PHONY: strtold-parity
strtold-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/strtold" bash tests/strtold/portable-check.sh
	FP80_SEED=51405219 FP80_STRESS=1 VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/strtold-holdout" bash tests/strtold/portable-check.sh
	bash tests/strtold/negative.sh

.PHONY: scanf80-parity
scanf80-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/scan80" bash tests/scan80/portable.sh
	bash tests/scan80/negative.sh

.PHONY: strptime-native-parity
strptime-native-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/strptime" bash tests/strptime/portable.sh
	bash tests/strptime/negative.sh

.PHONY: printf80-hex-parity
printf80-hex-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/printf80" bash tests/printf80/gate.sh

.PHONY: printf80-decimal-parity
printf80-decimal-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/printf80-decimal" bash tests/printf80/decimal-gate.sh
	bash tests/printf80/decimal-negative.sh

.PHONY: positional-printf-parity
positional-printf-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/pos-printf" bash tests/pos-printf/gate.sh
	bash tests/pos-printf/negative.sh

.PHONY: narrow-wide-format-parity
narrow-wide-format-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/printf-lc" bash tests/printf-lc/gate.sh
	bash tests/printf-lc/negative.sh

.PHONY: scan-wide-bytes-parity
scan-wide-bytes-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/scan-wide-bytes" bash tests/scan-wide-bytes/gate.sh
	bash tests/scan-wide-bytes/negative.sh

.PHONY: wcstof-parity
wcstof-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wcstof" bash tests/wcstof/gate.sh
	bash tests/wcstof/negative.sh

.PHONY: mremap-parity sqlite-application
mremap-parity: build
	source tools/env.sh; bash tests/mremap/check.sh target/velc "$$MUSL_PREFIX"

sqlite-application: build
	bash tools/get-sqlite.sh
	source tools/env.sh; bash tests/sqlite/check.sh target/velc "$$MUSL_PREFIX" "$$VELC_REFS/sqlite-amalgamation-3500400"
applications: sqlite-application sqlite-cli

.PHONY: sqlite-cli
sqlite-cli: build
	bash tools/get-sqlite.sh
	source tools/env.sh; bash tests/sqlite-cli/check.sh target/velc "$$MUSL_PREFIX" "$$VELC_REFS/sqlite-amalgamation-3500400"

.PHONY: widecoll-parity
widecoll-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/widecoll" bash tests/widecoll/gate.sh
	bash tests/widecoll/negative.sh

.PHONY: wideops-parity
wideops-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wideops" bash tests/wideops/gate.sh
	bash tests/wideops/negative.sh

.PHONY: width-parity
width-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/width" bash tests/width/gate.sh
	bash tests/width/negative.sh

.PHONY: atof-parity busybox-atof
atof-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/atof" bash tests/atof/gate.sh
busybox-atof: build busybox-source
	source tools/env.sh; d=$$(mktemp -d "$(CURDIR)/target/busybox-atof.XXXXXX"); python3 tests/atof/sort.py --repo "$(CURDIR)" --checkout "$$VELC_REFS/busybox-1.37.0" --out "$$d/run" --core "$(CURDIR)/target/velc" --musl "$$MUSL_PREFIX"

.PHONY: resolver-integers-parity
resolver-integers-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wire-int" bash tests/wire/int-gate.sh

.PHONY: resolver-names-parity
resolver-names-parity: build
	bash tests/round-abi/check.sh target/velc
	bash tests/round-abi/negative.sh
	bash tests/collation-entry/check.sh target/velc
	bash tests/collation-entry/negative.sh
	bash tests/hostent-local/check.sh target/velc
	bash tests/hostent-local/negative.sh
	source tools/env.sh; bash tests/s93r-reverse-hostent/check.sh target/velc "$$MUSL_PREFIX/lib"
	bash tests/s93r-reverse-hostent/negative.sh
	bash tests/s93r-reverse-miss/check.sh target/velc
	bash tests/s93r-reverse-miss/negative.sh
	bash tests/netdb/addrinfo-slot-negative.sh
	bash tests/s93r-forward-hostent/check.sh target/velc
	bash tests/s93r-numeric-pie/check.sh target/velc
	bash tests/s93r-forward-hostent/sdk.sh
	bash tests/s93r-forward-hostent/negative.sh
	bash tests/netdb-reference-empty/check.sh target/velc
	bash tests/ulimit-own/check.sh target/velc
	bash tests/ulimit-own/negative.sh
	REQUIRE_REAL=1 bash tests/sockmark/check.sh target/velc
	bash tests/sockmark/negative.sh
	bash tests/query-image/check.sh target/velc
	bash tests/query-image/negative.sh
	bash tests/nice-self/check.sh target/velc
	bash tests/nice-self/negative.sh
	bash tests/wire-comp/check.sh target/velc
	bash tests/wire-comp/negative.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wire-names" bash tests/wire/names-gate.sh
	bash tests/wire/names-negative.sh

.PHONY: wcsftime-parity
wcsftime-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wcsftime" bash tests/wcsftime/gate.sh

.PHONY: strfmon-parity
strfmon-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/strfmon" bash tests/strfmon/gate.sh

.PHONY: fnlocale-parity
fnlocale-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/fnlocale" bash tests/fnlocale/gate.sh

.PHONY: gettext-parity
gettext-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/gettext" bash tests/gettext/gate.sh
	bash tests/gettext-legacy/check.sh target/velc
	bash tests/gettext-legacy/negative.sh

.PHONY: localedata-parity
localedata-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/localedata" bash tests/localedata/gate.sh
	bash tests/localedata/negative.sh

.PHONY: regutf-parity busybox-regutf
regutf-parity: build
	bash tools/get-libc-test.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/regutf" bash tests/regutf/gate.sh
	bash tests/regutf/negative.sh
busybox-regutf: build busybox-source
	source tools/env.sh; d=$$(mktemp -d "$(CURDIR)/target/busybox-regutf.XXXXXX"); python3 tests/regutf/grep.py --repo "$(CURDIR)" --checkout "$$VELC_REFS/busybox-1.37.0" --out "$$d/run" --core "$(CURDIR)/target/velc" --musl "$$MUSL_PREFIX"

.PHONY: ctypeloc-parity
ctypeloc-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/ctypeloc" bash tests/ctypeloc/gate.sh
	bash tests/ctypeloc/negative.sh

.PHONY: dictionary-parity
dictionary-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/wctype-names" bash tests/dictionary/wctype-gate.sh
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/iconv-names" bash tests/dictionary/iconv-gate.sh
	bash tests/dictionary/negative.sh

.PHONY: regspan-parity
regspan-parity: build
	VELC_ROOT="$(CURDIR)" VELC_TEST_OUT="$(CURDIR)/target/tests/regspan" bash tests/regspan/gate.sh
	bash tests/regspan/negative.sh

check: complex80-acos-parity complex80-asin-parity complex80-atan-parity math-besselnf-parity math-besseln-parity math-bessel1f-parity math-bessel0f-parity math-bessel1-parity math-bessel0-parity math-lgammal-parity math-plainlgamma-parity math-lgammar-parity math-gamma80-parity math-gamma-parity complex80-tan-parity math-casin-parity math-cpowl-parity math-exp10l-parity math-pow80-parity math-catan-parity math-ctanh-parity math-fma80-parity complex80-trig-parity math-erf80-parity math-ccosh-parity math-tan80-parity math-trig80-parity math-invtrig80-parity math-csinh-parity math-cpow-parity math-clogl-parity math-hyper80-parity math-invhyper80-parity complex80-compat-parity math-significand-parity floorceil-denormal-parity nearby-daz-parity rint-daz-parity math-scalb-parity math-exp10-parity math-atan80-parity math-cexp-parity math-select80-parity math-cbrt80-parity math-rem80-parity math-fma64-parity math-logb80-parity math-clog-parity math-fmaf-parity math-scale32-parity regspan-parity math-csqrt-parity dictionary-parity math-exp2-parity ctypeloc-parity regutf-parity math-sincos-parity math-hypot80-parity localedata-parity math-exp80-parity gettext-parity math-log80-parity math-erf-parity fnlocale-parity math-round80-parity math-complex-parity math-decomp80-parity strfmon-parity wcsftime-parity math-x87round-parity resolver-names-parity resolver-integers-parity math-atan32-parity math-inverse32-parity math-tanf-parity atof-parity width-parity math-powf-parity math-remquo-parity wideops-parity widecoll-parity mremap-parity wcstof-parity scan-wide-bytes-parity narrow-wide-format-parity positional-printf-parity printf80-decimal-parity printf80-hex-parity strptime-native-parity strtold-parity scanf80-parity pow-state-gate wcstol-parity math-int-parity math-toward-parity math-adjacent80-parity math-hypot-parity math-cbrt-parity math-near-parity math-hyper-parity math-invhyper-parity math-selection-parity math-logbase-parity math-upstream math-lua-trig-parity lint test standalone differential negatives audit runtime strings static-tests leaves sdk interpreter thread-tests upstream strtod-parity scanf-float-parity
bench: build
	source tools/env.sh; benches/run.py --musl-source "$$MUSL_SRC" --musl-prefix "$$MUSL_PREFIX" --candidate target/velc/libvelc.so --samples "${SAMPLES}" --cache "${CACHE}" --output "${OUTPUT}"
SAMPLES ?= 7
CACHE ?= hot
OUTPUT ?= target/bench-$(CACHE)-$(shell date -u +%Y%m%dT%H%M%SZ)
clean:
	source tools/env.sh; cargo clean


.PHONY: evidence
evidence:
	mkdir -p target
	$(MAKE) check applications 2>&1 | tee target/checked.log
	source tools/env.sh; python3 tools/checkpoint.py target/checked.log

.PHONY: busybox-source busybox-echo busybox-basic busybox-utilities
busybox-source:
	./tools/get-busybox.sh
busybox-echo: busybox-source build
	./tests/apps/busybox.sh echo
busybox-basic: busybox-source build
	./tests/apps/busybox.sh basic

.PHONY: busybox-field
busybox-field: busybox-source build
	./tests/apps/busybox.sh field

busybox-utilities: busybox-source build
	./tests/apps/busybox.sh utilities

.PHONY: applications rust-std-target rust-std
rust-std-target:
	source tools/env.sh; test "$$RUSTUP_HOME" = "$$VELC_TOOLS/rustup"; rustup target add x86_64-unknown-linux-musl --toolchain 1.100.1
rust-std: rust-std-target build
	./tests/apps/rust-std.sh
.PHONY: busybox-dynamic
busybox-dynamic: busybox-source build
	./tests/apps/busybox-dynamic.sh basic
	./tests/apps/busybox-dynamic.sh field
	./tests/apps/busybox-dynamic.sh field-gnu
	./tests/apps/busybox-dynamic.sh wide

applications: busybox-echo busybox-basic busybox-utilities busybox-field busybox-dynamic rust-std

.PHONY: thread-tests upstream libc-test-source
libc-test-source:
	./tools/get-libc-test.sh
thread-tests: build
	./tests/thread/check.sh target/velc
	./tests/thread/check.sh target/sse2
	./tests/thread/check.sh target/avx2
upstream: build libc-test-source
	python3 tests/upstream/check.py --self-test
	source tools/env.sh; for mode in velc sse2 avx2; do 	  out="target/tests/upstream-$$mode"; mkdir -p "$$out"; 	  for suite in core expanded functions regression-values runtime-edge isolated-abi; do 	    dir=$$(mktemp -d "$$out/$$suite.XXXXXXXX"); rmdir "$$dir"; 	    python3 tests/upstream/check.py --suite "$$suite" --src "$$VELC_REFS/libc-test" --musl "$$MUSL_PREFIX" --candidate "target/$$mode" --out "$$dir"; 	    printf '%s\n' "$$dir/report.json" > "$$out/$$suite.latest"; 	    echo "PASS upstream strict $$suite $$mode"; 	  done; 	done
	source tools/env.sh; for mode in velc sse2 avx2; do \
	  out="target/tests/upstream-$$mode"; dir=$$(mktemp -d "$$out/pleval-static.XXXXXXXX"); rmdir "$$dir"; \
	  python3 tests/pleval-static/canonical.py --profile "$$mode" --candidate "target/$$mode" --src "$$VELC_REFS/libc-test" --musl "$$MUSL_PREFIX" --out "$$dir"; \
	  printf '%s\n' "$$dir/report.json" > "$$out/pleval-static.latest"; \
	done

.PHONY: busybox-wide-report busybox-wide-strict
# Diagnostic is intentionally not a claim that 115 applets can run.
busybox-wide-report: busybox-source build
	source tools/env.sh; parent=target/tests/busybox-wide; mkdir -p "$$parent"; dir=$$(mktemp -d "$$parent/replay-XXXXXXXX"); rmdir "$$dir"; python3 tests/apps/busybox_wide.py --checkout "$$VELC_REFS/busybox-1.37.0" --musl "$$MUSL_PREFIX" --core target/velc --profile tests/apps/busybox-wide-profile.json --out "$$dir"; cp "$$dir/report.json" "$$parent/report.json"
busybox-wide-strict: busybox-wide-report
	python3 -c 'import json,sys;sys.exit(json.load(open("target/tests/busybox-wide/report.json"))["candidate"]["status"])'
.PHONY: busybox-wide-runtime
busybox-wide-runtime: busybox-source build
	source tools/env.sh; parent=target/tests/busybox-wide-runtime; mkdir -p "$$parent"; dir=$$(mktemp -d "$$parent/replay-XXXXXXXX"); rmdir "$$dir"; python3 tests/apps/busybox_runtime_wide.py --checkout "$$VELC_REFS/busybox-1.37.0" --musl "$$MUSL_PREFIX" --core target/velc --profile tests/apps/busybox-wide-profile.json --out "$$dir"; cp "$$dir/runtime-report.json" "$$parent/report.json"

applications: busybox-wide-report busybox-wide-runtime

.PHONY: upstream-functional-screen
# Unlike ordinary check, this fails if any row in the broader population fails.
upstream-functional-screen: build libc-test-source
	source tools/env.sh; mkdir -p target/tests/functional-screen; dir=$$(mktemp -d target/tests/functional-screen/replay-XXXXXXXX); rmdir "$$dir"; echo "report: $$dir/report.json"; python3 tests/upstream/check.py --suite screen --src "$$VELC_REFS/libc-test" --musl "$$MUSL_PREFIX" --candidate target/velc --out "$$dir"

.PHONY: cxx-application
cxx-application: build
	bash tests/apps/cxx-bounded.sh target/velc
applications: cxx-application

.PHONY: ipc-private-tests
ipc-private-tests:
	bash tests/sysvipc/check.sh target/velc

.PHONY: named-sem-private-tests
named-sem-private-tests:
	bash tests/namedsem/check.sh target/velc

.PHONY: zlib-application
zlib-application: build
	bash tests/zlib/check.sh target/velc target/tests/zlib.json
applications: zlib-application bzip2-application

.PHONY: bzip2-application
bzip2-application: build
	bash tools/get-bzip2.sh
	source tools/env.sh; bash tests/bzip2/check.sh target/velc "$$MUSL_PREFIX" "$$VELC_REFS/bzip2-1.0.8"

.PHONY: lua-application
lua-application: build
	bash tests/lua/check.sh target/velc target/tests/lua.json
applications: lua-application

.PHONY: cpuclock
cpuclock: build
	bash tests/cpuclock/check.sh target/velc

.PHONY: lua-cli
lua-cli: build
	bash tests/lua-cli/check.sh target/velc target/tests/lua-cli.json
applications: lua-cli

.PHONY: postimer
postimer: build
	bash tests/postimer/check.sh target/velc

.PHONY: confquery
confquery: build
	bash tests/confquery/check.sh target/velc

.PHONY: cat
cat: build
	bash tests/cat/check.sh target/velc

.PHONY: filexfer
filexfer: build
	bash tests/filexfer/check.sh target/velc

.PHONY: mntent
mntent: build
	bash tests/mntent/check.sh target/velc

.PHONY: memadvice
memadvice: build
	bash tests/memadvice/check.sh target/velc

.PHONY: inotify
inotify: build
	bash tests/inotify/check.sh target/velc

.PHONY: pwiter
pwiter: build
	bash tests/pwiter/check.sh target/velc

.PHONY: subopt
subopt: build
	bash tests/subopt/check.sh target/velc

.PHONY: shared-sqlite-zlib
shared-sqlite-zlib: build
	bash tools/get-zlib.sh
	bash tools/get-sqlite.sh
	bash tests/start-forest/application.sh target/velc
applications: shared-sqlite-zlib gnu-make

.PHONY: math-x87round-parity
math-x87round-parity: build
	bash tests/math-x87round/parity.sh target/velc

.PHONY: gnu-make
gnu-make: build
	bash tools/get-gnu-make.sh
	bash tests/gnu-make/check.sh target/velc

.PHONY: math-decomp80-parity
math-decomp80-parity: build
	bash tests/math-decomp80/parity.sh target/velc

.PHONY: math-complex-parity
math-complex-parity: build
	bash tests/math-complex/parity.sh target/velc

.PHONY: math-round80-parity
math-round80-parity: build
	bash tests/math-round80/parity.sh target/velc

.PHONY: posixshm
posixshm: build
	bash tests/posixshm/check.sh target/velc

.PHONY: math-erf-parity
math-erf-parity: build
	bash tests/math-erf/parity.sh target/velc

.PHONY: math-log80-parity
math-log80-parity: build
	bash tests/math-log80/parity.sh target/velc

.PHONY: posixmq
posixmq: build
	bash tests/posixmq/check.sh target/velc

.PHONY: pipexfer
pipexfer: build
	bash tests/pipexfer/check.sh target/velc

.PHONY: math-exp80-parity
math-exp80-parity: build
	bash tests/math-exp80/parity.sh target/velc

.PHONY: math-hypot80-parity
math-hypot80-parity: build
	bash tests/math-hypot80/parity.sh target/velc

.PHONY: bbdiff-application statx
# Replay uses prepopulated pinned BusyBox sources; no runtime fetch.
bbdiff-application: build
	source tools/env.sh; python3 tests/bbdiff/check.py --core target/velc --checkout "$$VELC_REFS/busybox-1.37.0" --musl "$$MUSL_PREFIX"
applications: bbdiff-application busybox-regutf

statx: build
	bash tests/statx/check.sh target/velc

.PHONY: sched-native
sched-native: build
	bash tests/sched-native/check.sh target/velc

.PHONY: math-sincos-parity
math-sincos-parity: build
	bash tests/math-sincos/parity.sh target/velc

.PHONY: protocol
protocol: build
	bash tests/protocol/check.sh target/velc

.PHONY: service
service: build
	bash tests/service/check.sh target/velc

.PHONY: math-exp2-parity
math-exp2-parity: build
	bash tests/math-exp2/parity.sh target/velc

.PHONY: signalfd
signalfd: build
	bash tests/signalfd/check.sh target/velc

.PHONY: shared-wait
shared-wait: build
	bash tests/shared-wait/check.sh target/velc
	bash tests/shared-wait/negative.sh

.PHONY: pattr-lenses
pattr-lenses: build
	bash tests/pattr-lenses/check.sh target/velc

.PHONY: sysconf-capacity
sysconf-capacity: build
	bash tests/sysconf-capacity/check.sh target/velc

.PHONY: robust-wait
robust-wait: build
	bash tests/robust/check.sh target/velc
	bash tests/robust/negative.sh

.PHONY: math-csqrt-parity
math-csqrt-parity: build
	bash tests/math-csqrt/parity.sh target/velc

.PHONY: pi-mutex
pi-mutex: build
	bash tests/pi-mutex/check.sh target/velc
	bash tests/pi-mutex/negative.sh

.PHONY: threadclock-sigqueue
threadclock-sigqueue: build
	bash tests/threadclock-sigqueue/check.sh target/velc

.PHONY: busybox-synthetic-identity
applications: busybox-synthetic-identity
busybox-synthetic-identity: build
	source tools/env.sh; mkdir -p target/tests; python3 tests/identity-applets/check.py --checkout "$$VELC_REFS/busybox-1.37.0" --profile tests/apps/busybox-wide-profile.json --musl "$$MUSL_PREFIX" --core target/velc > target/tests/busybox-identity.json

.PHONY: realloc-pages
realloc-pages: build
	bash tests/realloc-pages/check.sh target/velc
	bash tests/realloc-pages/negative.sh

.PHONY: sysinfo-native
sysinfo-native: build
	bash tests/sysinfo-native/check.sh target/velc

.PHONY: busybox-nproc-synthetic
applications: busybox-nproc-synthetic
busybox-nproc-synthetic: build busybox-source
	source tools/env.sh; mkdir -p target/tests; for profile in ordinary long-options; do args=(); [[ $$profile = ordinary ]] || args=(--long-options); python3 tests/nproc-applet/check.py "$${args[@]}" --checkout "$$VELC_REFS/busybox-1.37.0" --profile tests/apps/busybox-wide-profile.json --musl "$$MUSL_PREFIX" --core target/velc > target/tests/busybox-nproc-$$profile.json || exit 1; done

.PHONY: busybox-timeout-contained
applications: busybox-timeout-contained
busybox-timeout-contained: build busybox-source
	source tools/env.sh; mkdir -p target/tests; python3 tests/timeout-applet/check.py --checkout "$$VELC_REFS/busybox-1.37.0" --profile tests/apps/busybox-wide-profile.json --musl "$$MUSL_PREFIX" --core target/velc > target/tests/busybox-timeout.jsonl

.PHONY: busybox-watch-contained
applications: busybox-watch-contained
busybox-watch-contained: build busybox-source
	source tools/env.sh; mkdir -p target/tests; python3 tests/watch-applet/check.py --checkout "$$VELC_REFS/busybox-1.37.0" --profile tests/apps/busybox-wide-profile.json --musl "$$MUSL_PREFIX" --core target/velc > target/tests/busybox-watch.jsonl

.PHONY: math-scale32-parity
math-scale32-parity: build
	bash tests/math-scale32/parity.sh target/velc

.PHONY: math-fmaf-parity
math-fmaf-parity: build
	bash tests/math-fmaf/parity.sh target/velc
	bash tests/math-fmaf/negative.sh

.PHONY: abi-roadmap
abi-roadmap: audit
	source tools/env.sh; p=$$(cat target/velc/latest-audit); python3 abi/tools/missing_by_reference_family.py "$$p/gaps.json" "$$MUSL_PREFIX/lib/libc.a" "$$VELC_REFS/musl-build/obj" target/velc/libvelc.a > "$$p/missing-by-reference-family.json"

.PHONY: math-clog-parity
math-clog-parity: build
	bash tests/math-clog/parity.sh target/velc

.PHONY: math-logb80-parity
math-logb80-parity: build
	bash tests/math-logb80/parity.sh target/velc
	bash tests/math-logb80/negative.sh

# Quick triage before the full three-ISA and independent-source runs. This
# command neither writes full release evidence nor substitutes for make check.
.PHONY: quick-check
quick-check: lint test build
	bash tests/alloc/burst.sh target/velc
	bash tests/start-needed/tls.sh target/velc
	bash tests/start-needed/tls-negative.sh
	bash tests/start-public-tls/check.sh target/velc
	bash tests/cancel-tcb/check.sh target/velc
	bash tests/cancel-tcb/proof-negative.sh
	bash tests/exit-registry/negative.sh
	@echo 'PASS quick-check: default allocator/TLS/TCB smoke only; not a full release.'

.PHONY: math-fma64-parity
math-fma64-parity: build
	bash tests/math-fma64/parity.sh target/velc
	bash tests/math-fma64/negative.sh

.PHONY: math-rem80-parity
math-rem80-parity: build
	bash tests/math-rem80/parity.sh target/velc
	bash tests/math-rem80/negative.sh

.PHONY: math-cbrt80-parity
math-cbrt80-parity: build
	bash tests/math-cbrt80/parity.sh target/velc
	bash tests/math-cbrt80/negative.sh

.PHONY: math-select80-parity
math-select80-parity: build
	bash tests/math-select80/parity.sh target/velc
	bash tests/math-select80/negative.sh

.PHONY: math-cexp-parity
math-cexp-parity: build
	bash tests/math-cexp/parity.sh target/velc
	bash tests/math-cexp/negative.sh

.PHONY: sdk-package-check
sdk-package-check: build
	python3 tests/sdk-package/check.py target/velc

.PHONY: math-atan80-parity
math-atan80-parity: build
	bash tests/math-atan80/parity.sh target/velc

.PHONY: math-exp10-parity
math-exp10-parity: build
	bash tests/math-exp10/parity.sh target/velc
	bash tests/math-exp10/negative.sh

.PHONY: math-scalb-parity
math-scalb-parity: build
	bash tests/math-scalb/parity.sh target/velc
	bash tests/math-scalb/negative.sh

.PHONY: rint-daz-parity
rint-daz-parity: build
	bash tests/rint-daz/parity.sh target/velc
	bash tests/rint-daz/negative.sh

.PHONY: nearby-daz-parity
nearby-daz-parity: build
	bash tests/nearby-daz/parity.sh target/velc

.PHONY: floorceil-denormal-parity
floorceil-denormal-parity: build
	bash tests/floorceil-denormal/parity.sh target/velc
	bash tests/floorceil-denormal/predicate-negative.sh .
	bash tests/floorceil-denormal/raw-negative.sh . target/velc

.PHONY: math-significand-parity
math-significand-parity: build
	bash tests/math-significand/parity.sh target/velc
	bash tests/math-significand/negative.sh

.PHONY: complex80-compat-parity
complex80-compat-parity: build
	bash tests/complex80-compat/parity.sh target/velc

.PHONY: math-invhyper80-parity
math-invhyper80-parity: build
	bash tests/math-invhyper80/parity.sh target/velc
	bash tests/math-invhyper80/negative.sh

.PHONY: math-hyper80-parity
math-hyper80-parity: build
	bash tests/math-hyper80/parity.sh target/velc
	bash tests/math-hyper80/negative.sh

.PHONY: math-clogl-parity
math-clogl-parity: build
	bash tests/math-clogl/parity.sh target/velc

.PHONY: math-cpow-parity
math-cpow-parity: build
	bash tests/math-cpow/parity.sh target/velc
	bash tests/math-cpow/negative.sh

.PHONY: math-csinh-parity
math-csinh-parity: build
	bash tests/math-csinh/parity.sh target/velc
	bash tests/math-csinh/negative.sh

.PHONY: busybox-netnumber-fallback
applications: busybox-netnumber-fallback
busybox-netnumber-fallback: build busybox-source
	source tools/env.sh; bash tests/netdb-busybox/check.sh "$$VELC_REFS/busybox-1.37.0" "$$MUSL_PREFIX" target/velc

.PHONY: math-invtrig80-parity
math-invtrig80-parity: build
	bash tests/math-invtrig80/parity.sh target/velc
	bash tests/math-invtrig80/negative.sh target/velc

.PHONY: math-trig80-parity
math-trig80-parity: build
	bash tests/math-trig80/parity.sh target/velc
	bash tests/math-trig80/negative.sh
	bash tests/math-trig80/immediate-status.sh target/velc

.PHONY: math-tan80-parity
math-tan80-parity: build
	bash tests/math-tan80/parity.sh target/velc
	bash tests/math-tan80/negative.sh

.PHONY: math-ccosh-parity
math-ccosh-parity: build
	bash tests/math-ccosh/parity.sh target/velc

.PHONY: math-erf80-parity
math-erf80-parity: build
	bash tests/math-erf80/parity.sh target/velc

.PHONY: complex80-trig-parity
complex80-trig-parity: build
	bash tests/complex80-trig/parity.sh target/velc

.PHONY: math-fma80-parity
math-fma80-parity: build
	bash tests/math-fma80/parity.sh target/velc
	bash tests/math-fma80/negative.sh

.PHONY: math-ctanh-parity
math-ctanh-parity: build
	bash tests/math-ctanh/parity.sh target/velc
	bash tests/math-ctanh/negative.sh

.PHONY: math-catan-parity
math-catan-parity: build
	bash tests/math-catan/parity.sh target/velc
	bash tests/math-catan/negative.sh

.PHONY: math-pow80-parity
math-pow80-parity: build
	bash tests/math-pow80/parity.sh target/velc
	bash tests/math-pow80/negative.sh

.PHONY: math-exp10l-parity
math-exp10l-parity: build
	bash tests/math-exp10l/parity.sh target/velc
	bash tests/math-exp10l/negative.sh

.PHONY: math-cpowl-parity
math-cpowl-parity: build
	bash tests/math-cpowl/parity.sh target/velc
	bash tests/math-cpowl/negative.sh target/velc

.PHONY: math-casin-parity
math-casin-parity: build
	bash tests/math-casin/parity.sh target/velc
	bash tests/math-casin/negative.sh

.PHONY: complex80-tan-parity
complex80-tan-parity: build
	bash tests/complex80-tan/parity.sh target/velc
	bash tests/complex80-tan/negative.sh target/velc

.PHONY: math-gamma-parity
math-gamma-parity: build
	bash tests/math-gamma/parity.sh target/velc
	bash tests/math-gamma/negative.sh

.PHONY: math-gamma80-parity
math-gamma80-parity: build
	bash tests/math-gamma80/parity.sh target/velc
	bash tests/math-gamma80/negative.sh

.PHONY: math-lgammar-parity
math-lgammar-parity: build
	bash tests/math-lgammar/parity.sh target/velc
	bash tests/math-lgammar/negative.sh

.PHONY: math-plainlgamma-parity
math-plainlgamma-parity: build
	bash tests/math-plainlgamma/parity.sh target/velc

.PHONY: math-lgammal-parity
math-lgammal-parity: build
	bash tests/math-lgammal/parity.sh target/velc
	bash tests/math-lgammal/negative.sh

.PHONY: math-bessel0-parity
math-bessel0-parity: build
	bash tests/math-bessel0/parity.sh target/velc
	bash tests/math-bessel0/negative.sh

.PHONY: math-bessel1-parity
math-bessel1-parity: build
	bash tests/math-bessel1/parity.sh target/velc
	bash tests/math-bessel1/negative.sh

.PHONY: math-bessel0f-parity
math-bessel0f-parity: build
	bash tests/math-bessel0f/parity.sh target/velc
	bash tests/math-bessel0f/negative.sh

.PHONY: math-bessel1f-parity
math-bessel1f-parity: build
	bash tests/math-bessel1f/parity.sh target/velc
	bash tests/math-bessel1f/negative.sh

.PHONY: math-besseln-parity
math-besseln-parity: build
	bash tests/math-besseln/parity.sh target/velc
	bash tests/math-besseln/negative.sh

.PHONY: math-besselnf-parity
math-besselnf-parity: build
	bash tests/math-besselnf/parity.sh target/velc
	bash tests/math-besselnf/negative.sh

.PHONY: complex80-atan-parity
complex80-atan-parity: build
	bash tests/complex80-atan/parity.sh target/velc
	bash tests/complex80-atan/native-negative.sh target/velc

.PHONY: complex80-asin-parity
complex80-asin-parity: build
	bash tests/complex80-asin/parity.sh target/velc
	bash tests/complex80-asin/native-negative.sh target/velc

.PHONY: complex80-acos-parity
complex80-acos-parity: build
	bash tests/complex80-acos/parity.sh target/velc
	bash tests/complex80-acos/native-negative.sh target/velc
