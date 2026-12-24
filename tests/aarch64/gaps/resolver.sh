#!/bin/bash
# Run the resolver test in the current private user, network and mount
# namespaces. usage: resolver.sh EXE DNS.PY WORK
exe=$1 dns=$2 work=$3
export PATH=/usr/sbin:/usr/bin:/sbin:/bin
mount -t tmpfs etc /etc || exit 9
ip link set lo up
ip addr add 10.1.0.200/24 dev lo; ip addr add 2001:db8::200/64 dev lo nodad
echo "root:x:0:0:root:/:/bin/sh" > /etc/passwd
printf '%s\n' '127.0.0.1 localhost' '10.7.0.1 hosts1 hosts1alias # hosts-comment comment' '10.7.0.2	hosts2' '2001:db8:7::6 hosts6' \
  '10.7.0.3 hostsboth first' '2001:db8:7::3 hostsboth' '10.7.0.4 name1 twice' '10.7.0.5 name2 twice' '10.7.0.6 under_score.hosts' '#10.7.0.9 comment' > /etc/hosts
printf '10.0.0.77 reversehost other' >> /etc/hosts
: > "$work/queries"
mkfifo "$work/hold"
python3 -I "$dns" "$work/queries" 127.0.0.1 127.0.0.2 ::1 < "$work/hold" > "$work/ready" &
exec 7> "$work/hold"
for _ in $(seq 100); do grep -q ready "$work/ready" && break; sleep 0.05; done
# Which of several servers answers first, and so gets the TCP query, is a race.
# The questions of a phase are a set: parallel A and AAAA queries race.
phase() { echo "## $1"; shift; : > "$work/queries"; timeout 40 "$exe" "$@"; echo "status $?"
  # Slower servers may still be reading their queues.
  local last=-1 size=0; while [ "$size" != "$last" ]; do last=$size; sleep 0.4; size=$(stat -c %s "$work/queries"); done
  sed -E 's/^[^ ]+ tcp/first tcp/' "$work/queries" | sort | uniq -c | sed 's/^/server: /'; }
printf 'nameserver 127.0.0.1\nsearch dom.test test\noptions timeout:1 attempts:2\n' > /etc/resolv.conf
phase search
phase slow slow
printf 'nameserver ::1\noptions ndots:3 timeout:2 attempts:1\ndomain test\n' > /etc/resolv.conf
phase ipv6-server
rm /etc/resolv.conf
phase no-resolv-conf
printf '# comment\nnameserver 127.0.0.9\nnameserver bogus\nnameserver ::1\nnameserver 127.0.0.2\nnameserver 127.0.0.1\noptions timeout:1 attempts:1 ndots:99\nsearch  dom.test\ttest  \n' > /etc/resolv.conf
phase several-servers
exec 7>&-
wait
