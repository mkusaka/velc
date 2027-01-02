
== perf-perl-sha
perl -MDigest::SHA=sha256_hex -e 'my $x = "x" x 100000000; print sha256_hex($x), "\n"'

== perf-perl-loop
perl -MList::Util=sum -e 'print sum(1..30000000), "\n"; my $s = 0; for my $i (1..30000000) { $s += $i & 7 } print "$s\n"'

== perf-perl-fill
perl -e 'for (1..200) { my $x = "x" x 10000000 } print "ok\n"'
