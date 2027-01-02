# Servers under load for some minutes. The "info" lines give memory (KiB) and work done.
# rss NAME: the resident size of all processes of that name, now.
rss() { for p in /proc/[0-9]*; do [ "$(cat $p/comm 2>/dev/null)" = "$1" ] && awk '/^VmRSS/{print $2}' $p/status; done | awk '{s+=$1} END {print s+0}'; }

== soak-redis 900s
redis-server --port 7777 --daemonize yes --dir $PWD --save '' --logfile $PWD/r.log
for i in $(seq 100); do redis-cli -p 7777 ping >/dev/null 2>&1 && break; sleep 0.1; done
redis-cli -p 7777 ping || exit 1
start=$(date +%s); n=0; echo "info start rss $(rss redis-server)"
while [ $(($(date +%s)-start)) -lt 240 ]; do
    for size in 16 700 5000; do redis-benchmark -p 7777 -q -n 20000 -c 50 -r 20000 -d $size -t set,get,lpush,lpop,sadd,hset,spop,zadd,zpopmin >/dev/null 2>&1 || { echo bench failed; exit 1; }; done
    redis-cli -p 7777 flushall >/dev/null; redis-cli -p 7777 bgsave >/dev/null; n=$((n+1))
    [ $((n%5)) = 0 ] && echo "info round $n at $(($(date +%s)-start)) s rss $(rss redis-server)"
done
echo "info end rounds $n rss $(rss redis-server) $(redis-cli -p 7777 info memory | grep -E '^used_memory(_rss|_peak)?:' | tr -d '\r' | tr '\n' ' ')"
redis-cli -p 7777 ping; redis-cli -p 7777 shutdown nosave; sleep 0.3; grep -ciE 'crash|assert|bug report' r.log; true

== soak-nginx 900s user
mkdir -p html logs tmp; seq 1 100000 >html/big; echo hi >html/small
cat >n.conf <<EOF
daemon on; worker_processes 4; error_log $PWD/logs/error.log; pid $PWD/nginx.pid; events { worker_connections 512; }
http { access_log off; sendfile on; client_body_temp_path $PWD/tmp/b; proxy_temp_path $PWD/tmp/p; fastcgi_temp_path $PWD/tmp/f; uwsgi_temp_path $PWD/tmp/u; scgi_temp_path $PWD/tmp/s;
 server { listen 127.0.0.1:8080; root $PWD/html; gzip on; gzip_types text/plain application/octet-stream; location /proxy/ { proxy_pass http://127.0.0.1:8080/; } } }
EOF
nginx -e $PWD/logs/error.log -c $PWD/n.conf || exit 1; sleep 0.3
start=$(date +%s); n=0; echo "info start rss $(rss nginx)"
while [ $(($(date +%s)-start)) -lt 240 ]; do
    curl -sS --compressed -Z --parallel-max 50 -o /dev/null 'http://127.0.0.1:8080/small?[1-2000]' -o /dev/null 'http://127.0.0.1:8080/proxy/big?[1-200]' || exit 1
    n=$((n+1)); [ $((n%50)) = 0 ] && echo "info round $n at $(($(date +%s)-start)) s rss $(rss nginx)"
done
echo "info end rounds $n rss $(rss nginx)"
curl -sS http://127.0.0.1:8080/small; nginx -e $PWD/logs/error.log -c $PWD/n.conf -s quit; sleep 0.5; grep -cE '\[(alert|crit|emerg)\]|signal [0-9]+' logs/error.log; true

== soak-threads 900s
cat >a.c <<'EOF'
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
/* Threads allocate, hand blocks to each other and free them; some threads end and are replaced. */
#define SLOTS 4096
static void *_Atomic slot[SLOTS];
static _Atomic long ops;
static time_t end;
static void *work(void *arg) {
    unsigned s = (unsigned)(long)arg;
    for (int i = 0; i < 200000; i++) {
        s = s * 1103515245 + 12345;
        size_t n = (s >> 8) % ((s & 31) ? 600 : (s & 1023) ? 20000 : 300000) + 1;
        char *p = malloc(n);
        if (!p) abort();
        p[0] = p[n - 1] = 1;
        free(__atomic_exchange_n((void **)&slot[(s >> 16) % SLOTS], p, __ATOMIC_SEQ_CST));
    }
    ops += 200000;
    return 0;
}
static long status(const char *key) {
    char line[200]; long v = 0; FILE *f = fopen("/proc/self/status", "r");
    while (fgets(line, sizeof line, f)) if (!strncmp(line, key, strlen(key))) v = atol(line + strlen(key));
    fclose(f); return v;
}
int main(void) {
    end = time(0) + 120; int round = 0;
    while (time(0) < end) {
        pthread_t t[8];
        for (long i = 0; i < 8; i++) if (pthread_create(&t[i], 0, work, (void *)(i + round * 8 + 1))) abort();
        for (int i = 0; i < 8; i++) pthread_join(t[i], 0);
        if (++round % 20 == 0) printf("info round %d rss %ld virtual %ld\n", round, status("VmRSS:"), status("VmSize:"));
    }
    for (int i = 0; i < SLOTS; i++) free(slot[i]);
    printf("info end ops %ld rss %ld peak %ld virtual %ld after freeing all\n", (long)ops, status("VmRSS:"), status("VmHWM:"), status("VmSize:"));
    puts("done");
}
EOF
gcc -O2 -pthread a.c -o a && ./a
