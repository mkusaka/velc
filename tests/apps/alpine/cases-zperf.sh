
== perf-perl-queue
perl -Mthreads -Mthreads::shared -MThread::Queue -e 'my $q=Thread::Queue->new; my $n :shared=0; my @t=map{threads->create(sub{while(defined(my $x=$q->dequeue)){lock $n;$n+=$x}})}1..6; $q->enqueue(1..5000); $q->end; $_->join for @t; print "$n\n"'

== perf-perl-append
perl -e 'my %h; for my $r (1..10) { %h=(); $h{$_%5003}.=chr(65+$_%26) for 1..300000 } print length join("",values %h), "\n"'

== perf-perl-fork
perl -e 'for(1..500){my $p=fork//die; exit 0 unless $p; waitpid $p,0} print "ok\n"'

== perf-perl-sum
perl -MList::Util=sum -MDigest::SHA=sha256_hex -e 'print sha256_hex("x" x 10000000), sum(1..10000000), "\n"'

== perf-perl-sort
perl -e 'my $s=0; for(1..200){ my @a = sort { $a <=> $b } map { $_*7919%1000 } 1..2000; $s+=$a[0] } print "$s\n"'

== perf-perl-start
for i in $(seq 200); do perl -MPOSIX -Mthreads -e 1; done
