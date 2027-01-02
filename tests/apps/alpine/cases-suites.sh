# The test suites of installed programs, from their release sources in /src.
# gnu NAME: configure and build against the libc of the root, then run its checks.
gnu() {
    cp -a /src/$1 s; cd s
    FORCE_UNSAFE_CONFIGURE=1 timeout 900 ./configure --disable-nls >conf.log 2>&1; echo "configure $?"; grep '^checking' conf.log
    timeout 900 make -j4 >build.log 2>&1; echo "build $?"
    timeout 2400 make -k $2 check >check.log 2>&1; echo "check $?"
}
results() { grep -E '^(PASS|FAIL|XFAIL|XPASS|ERROR|SKIP):|^# ' check.log | LC_ALL=C sort; grep -q '^PASS:' check.log; }

== suite-busybox 1800s
cp -a /src/busybox-1.38.0 b; cd b; make defconfig >/dev/null 2>&1; echo $?; ln -s /bin/busybox busybox; cd testsuite
for t in $( (ls *.tests | sed 's/\.tests$//'; ls -d */ | sed 's:/$::') | LC_ALL=C sort -u); do
    echo "== $t"; timeout 60 ./runtest $t 2>&1 | grep -E '^(PASS|FAIL|UNTESTED|SKIP)'
done | tee ../out; grep -q '^PASS' ../out

== suite-bash bash 2400s
cp -a /src/bash-5.3 b; cd b; ./configure >conf.log 2>&1; echo "configure $?"; grep '^checking' conf.log
make -j4 recho zecho printenv xcase >build.log 2>&1; echo "build $?"
cd tests; export THIS_SH=/bin/bash PATH=$PWD/..:$PATH BUILD_DIR=$PWD/..
for x in run-*; do
    case $x in run-all|run-minimal) continue;; esac
    echo "== $x"; timeout 120 sh $x </dev/null 2>&1; echo "status $?"
done | tee ../out; grep -q '^status 0' ../out

== suite-grep 3600s
gnu grep-3.12 -j4; results

== suite-sed 3600s
gnu sed-4.10 -j4; results

== suite-gawk 3600s
gnu gawk-5.3.2; grep -v '^make' check.log; grep -q 'ALL TESTS PASSED\|TESTS FAILED' check.log

== suite-coreutils 5400s
gnu coreutils-9.11 -j4; results
