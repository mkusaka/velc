# Cases of compare.py: "== name [shell]", then a script run in an empty directory.
# The output must not depend on time, process numbers or addresses.

== sh-arithmetic-and-parameters
i=0; s=0; while [ $i -lt 2000 ]; do i=$((i+1)); s=$((s+i*i)); done; echo $s
v=/usr/local/lib/libfoo.so.1.2; echo ${v##*/} ${v%.*} ${v#*/} ${#v} ${unset:-default}
printf '%s|%5d|%-5s|%05.1f|%x %o %c\n' a 42 b 3.25 255 8 xyz

== sh-pipes-jobs-traps
seq 1 20000 | sort -rn | head -3
(sleep 0.2; echo late) & echo early; wait; echo $?
trap 'echo got-term' TERM; kill -TERM $$; trap 'echo leaving' EXIT
sh -c 'kill -SEGV $$'; echo $?
false | true; echo $?; cat <<EOF
here $((1+2))
EOF

== sh-fork-loop
i=0; while [ $i -lt 500 ]; do x=$(echo $i); i=$((i+1)); done; echo $x

== busybox-text
seq 1 300 >n
busybox sort -k1.2n -r n | busybox head -5
busybox awk '{s+=$1} END {printf "%d %.17g %s\n", s, s/7, toupper("abc")}' n
busybox sed -n 's/^\(1\)\(.\)$/\2\1/p' n | busybox tr '\n' ' '; echo
busybox grep -c '[05]$' n; busybox cut -c1 n | busybox uniq -c | busybox wc -l
echo hello | busybox od -An -tx1; echo hello | busybox md5sum; echo hello | busybox sha512sum
echo '2^64; scale=20; 22/7' | busybox bc; echo '3 4 + p' | busybox dc
busybox expr 6 \* 7; busybox date -u -d @1700000000 '+%F %T %a %b %Z %j'; busybox printf '%.5f %s\n' 1.5 x

== busybox-files
mkdir -p a/b/c; echo one >a/b/f; ln -s b/f a/l; chmod 640 a/b/f; touch -d '2020-01-02 03:04:05' a/b/f
busybox find a | busybox sort; busybox stat -c '%a %s %Y %n' a/b/f; cat a/l
busybox tar -cf t.tar a && busybox tar -tf t.tar | busybox sort
for z in gzip bzip2; do seq 1 5000 | busybox $z -c >z.$z && busybox $z -dc z.$z | busybox sha256sum; done
seq 1 5000 | xz -c | busybox unxz -c | busybox sha256sum  # this busybox has no xz compressor
echo a/b/f | busybox cpio -o -H newc 2>/dev/null | busybox cpio -t 2>&1; busybox realpath a/l; busybox readlink a/l
busybox xargs -n3 echo <<EOF
1 2 3 4 5 6 7
EOF
busybox diff -u a/b/f /dev/null | busybox tail -n +3

== musl-utils
printf 'h\303\251llo \342\202\254\n' | iconv -f UTF-8 -t UTF-16LE | busybox od -An -tx1
printf 'abc' | iconv -f UTF-8 -t UCS-4BE | iconv -f UCS-4BE -t ASCII; echo
getent hosts localhost; getent passwd root; getent services http tcp; getent protocols tcp
ldd /bin/bash | sed 's/ (0x[0-9a-f]*)//' | sed 's/ => .*//' | sort

== apk-info
apk --version
apk info -v 2>&1 | sort
apk info -L bash | head -20
apk info -R coreutils | sort
apk version -t 1.2-r0 1.10-r1
apk audit 2>&1 | grep -v ' tmp/' | sort | head -20

== apk-verify-and-index
apk verify /pkgs/*.apk 2>&1 | sort
apk index -q -o idx.tar.gz /pkgs/*.apk 2>/dev/null; tar -xzOf idx.tar.gz APKINDEX | grep '^[PVC]:' | sha256sum

== apk-install-into-new-root
apk --root $PWD/r --initdb --no-network --keys-dir /etc/apk/keys --repositories-file /dev/null --no-progress --no-scripts add /pkgs/*.apk >log 2>&1; echo $?
sed 's/[0-9.]* MiB/N MiB/' log | tail -3; apk --root $PWD/r info 2>&1 | sort; find r -type f | wc -l

== coreutils-text
seq 1 100000 >n; sha256sum n; sort -R --random-source=n n | head -3; sort -n --parallel=4 -r n | head -2
printf 'b\nA\na\nB\n\303\251\n' | sort | tr '\n' ' '; echo; shuf -i 1-10 --random-source=n | tr '\n' ' '; echo
wc n; numfmt --to=iec-i 123456789; factor 1234567890123456789 340282366920938463463374607431768211297
seq -s, 0.1 0.1 1; seq -f '%g' 1e18 1e18 3e18; /usr/bin/printf '%a %e %g %.20f\n' 0x1.8p1 12345.678 1e-10 0.1
echo abc | od -c; seq 1 9 | paste -sd+ | tr '\n' ' '; echo; seq 1 5 | tac | nl
echo 'the quick brown fox jumps over the lazy dog' | fmt -w 15 | fold -w 8
echo '1 a' >x; echo '1 b' >y; join x y; comm x y
b2sum n; cksum -a sm3 n; base32 n | tail -1; printf abcd | basenc --z85; expr length abcdef

== coreutils-files
mkdir d; seq 1 1000 >d/f; touch -d '2019-05-06 07:08:09.123456789' d/f d; cp -a d e; ls -ln --time-style=full-iso e
stat -c '%A %h %u %g %s %y %n' e/f; du -b e/f; mv e g; ln g/f h; stat -c %h h; split -l 400 d/f part-; wc -l part-*
dd if=d/f bs=7 skip=3 count=5 status=none; echo; truncate -s 10000 sp; stat -c %s sp; shred -n1 -u sp; ls
readlink -f /bin/sh; realpath --relative-to=g d/f; mkfifo p; (echo through >p &); cat p
date -u -d '2024-02-29 13:00 next month' -R; TZ=EST5EDT,M3.2.0,M11.1.0 date -d @1720000000 '+%c %z'

== coreutils-processes
id; whoami; groups; nproc; uname -m; pwd -P; env -i A=1 env; printenv TZ
timeout 0.3 sleep 5; echo $?; timeout -s KILL 0.3 sleep 5; echo $?; yes | head -3; seq 3 | tee a b | wc -l
nice -n 5 nice; nohup true 2>/dev/null; echo $?; stdbuf -oL printf 'a\nb\n'; chroot / /bin/true; echo $?

== bash-language bash
declare -A m=([a]=1 [b]=2); for k in "${!m[@]}"; do echo $k=${m[$k]}; done | sort
a=(3 1 2); IFS=$'\n' s=($(sort <<<"${a[*]}")); unset IFS; echo "${s[@]}" ${#s[@]}
[[ abc123 =~ ^([a-z]+)([0-9]+)$ ]] && echo ${BASH_REMATCH[2]}-${BASH_REMATCH[1]}
shopt -s extglob nullglob
[[ x.tar.gz == *.@(gz|xz) ]] && echo glob; touch f1 f2 g1; echo f* +(g)1 z*
u=héllo; echo ${#u} ${u^^} ${u:1:3}; printf -v p '%05d' 42; echo $p; printf '%q %s\n' 'a b$c' "$(printf '%(%F)T' 0)"
RANDOM=7; echo $RANDOM $RANDOM $((16#ff)) $((2**62)) $((-7/2)) $((-7%2))
mapfile -t l < <(seq 1 5000); echo ${#l[@]} ${l[-1]}
f() { local n=$1; ((n<2)) && { echo $n; return; }; echo $(( $(f $((n-1))) + $(f $((n-2))) )); }; f 11
read -r x y z <<<'p q r s'; echo "$z"; times >/dev/null; ulimit -n >/dev/null; type -t echo

== bash-processes bash
coproc C { cat; }; echo via-coproc >&"${C[1]}"; read -r r <&"${C[0]}"; echo $r; exec {C[1]}>&-; wait; echo $?
for i in 1 2 3 4 5 6 7 8; do (sleep 0.0$i; echo $i) >o$i & done; wait; cat o*
trap 'echo usr1' USR1; kill -USR1 $$; trap 'echo int' INT; kill -INT $$; echo alive
diff <(seq 3) <(seq 4); echo $?; seq 100000 | { head -1; cat | wc -l; }; set -o pipefail; yes | head -1; echo ${PIPESTATUS[*]}
sleep 5 & kill $!; wait $!; echo $?

== grep
seq 1 200000 >n; printf 'Foo bar\nfoobar\nfoo-bar\n\303\211COLE \303\251cole\n' >t
grep -c '7.*7' n; grep -E '^(1|2){5}$' n | head -3; grep -F -w -e 12345 -e 999 n; grep -o -i 'foo.\?bar' t; grep -w -i foo t
grep -P '(?<=foo)\W\w+' t; grep -i 'école' t; grep -n -A1 -B1 '^100000$' n; grep -x -v '[0-9]*' t | wc -l
grep '\(.\)\1\1\1\1' n | head -3; mkdir r; cp n t r; grep -r -l foo r | sort; grep -z -c . t

== sed
seq 1 100 >n
sed -n '5,8{s/./&&/;p}' n; sed -E 's/([0-9])([0-9])/\2\1/' n | sed -n '$p;20p'; sed -n '1!G;h;$p' n | head -3
echo 'Hello World' | sed 'y/lo/01/;s/\(w\w*\)/\U\1/I'; sed -i.bak '/5/d' n; wc -l n n.bak; sed -n '/9$/{=;p}' n | head -4
echo 'éàü' | sed 's/./[&]/g'; sed 'N;N;s/\n/,/g' n | head -2

== gawk
gawk 'BEGIN { for (i=1;i<=200000;i++) a[i%977]+=i; n=asorti(a,k,"@ind_num_asc"); print n, a[k[1]], a[k[n]]
 printf "%.17g %.17g %.17g %d %d\n", exp(1), atan2(0,-1), 2^0.5, "0x1A"+0, strtonum("0x1A")
 print strftime("%F %T %A", 1700000000, 1), mktime("2024 01 02 03 04 05", 1)
 s="a1b22c333"; gsub(/[0-9]+/, "<&>", s); print s, gensub(/(.)(.)/, "\\2\\1", "g", "abcdef"), match(s,/b/), RSTART
 print length("héllo"), toupper("héllo"), sprintf("%c%c", 233, 8364)
 "seq 3" | getline x; print x; system("echo from-system"); print "b\na" | "sort"; close("sort")
 cmd="cat"; print "co" |& cmd; close(cmd,"to"); cmd |& getline y; print y
 srand(1); print rand(), int(rand()*1000); printf "%5.2s|%-6.3f|%+d|%#x|%010.4f\n", "abc", 3.14159, 5, 255, -2.5 }'

== findutils
for i in $(seq 1 60); do mkdir -p t/d$((i%7)); head -c $i /dev/zero >t/d$((i%7))/f$i; done; chmod 700 t/d1/f1
touch -d 2000-01-01 t/d2/f2
find t -type f -size -10c -printf '%s %M %f %TY\n' | sort -n; find t -newer t/d2/f2 -type f | wc -l; find t -perm 700 -type f
find t -name 'f1*' -exec basename -a {} + | sort | tr '\n' ' '; echo; find t -type f -print0 | xargs -0 -P4 -n5 cat | wc -c
find t -regex '.*/d3/.*' | sort | head -3; find t -empty; find t -maxdepth 1 | sort

== tar
mkdir -p s/sub; seq 1 100000 >s/big; seq 1 10 >s/sub/small; ln s/big s/hard; ln -s sub/small s/sym; truncate -s 3M s/sparse
for z in z J -zstd; do o=--sort=name; tar $o --mtime=@0 -S -c$([ $z = -zstd ] || echo $z) $([ $z = -zstd ] && echo --zstd) -f a s
 rm -rf x; mkdir x; tar -xf a -C x; tar -tvf a | awk '{$2=""; print}'; (cd x; sha256sum s/big s/hard s/sym s/sparse); done
tar --sort=name --mtime=@0 -cf - s | sha256sum

== xz
seq 1 500000 >n; for o in -0 -6 '-9 -T4' '-3 -e -C sha256'; do xz $o -c n >n.xz; sha256sum n.xz; xz -dc n.xz | sha256sum; done
xz -lv --robot n.xz | cut -f1-6; head -c 100 n.xz | xz -dc >/dev/null; echo $?

== zstd
seq 1 500000 >n; for o in -1 '-6 -T4' '-19 -T4' '--long=24 -3'; do zstd -q -f $o n -o n.zst; sha256sum n.zst; zstd -dc n.zst | sha256sum; done
zstd -q --train-fastcover=k=64,d=8 -r /etc -o dict --maxdict=4096 >/dev/null 2>&1; echo $?; zstd -t n.zst 2>&1
