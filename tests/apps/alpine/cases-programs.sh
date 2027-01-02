# Programs with threads, sockets, locales, dlopen and much allocation.
# The output must not depend on time, process numbers or addresses.

== prog-c 300s
cat >so.c <<'EOF'
#include <stdio.h>
__thread int counter = 5;
__attribute__((constructor)) static void up(void) { puts("ctor"); }
__attribute__((destructor)) static void down(void) { puts("dtor"); }
int bump(int by) { return counter += by; }
EOF
cat >a.c <<'EOF'
#define _GNU_SOURCE
#include <arpa/inet.h>
#include <dirent.h>
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <fnmatch.h>
#include <ftw.h>
#include <glob.h>
#include <grp.h>
#include <iconv.h>
#include <langinfo.h>
#include <libgen.h>
#include <link.h>
#include <locale.h>
#include <malloc.h>
#include <math.h>
#include <netdb.h>
#include <netinet/in.h>
#include <poll.h>
#include <pthread.h>
#include <pwd.h>
#include <regex.h>
#include <search.h>
#include <semaphore.h>
#include <setjmp.h>
#include <signal.h>
#include <spawn.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/stat.h>
#include <sys/un.h>
#include <sys/wait.h>
#include <threads.h>
#include <time.h>
#include <unistd.h>
#include <wchar.h>
#include <wctype.h>
#include <wordexp.h>
extern char **environ;
#define P(...) (printf(__VA_ARGS__), putchar('\n'))
static pthread_mutex_t mu = PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t cv = PTHREAD_COND_INITIALIZER;
static pthread_rwlock_t rw = PTHREAD_RWLOCK_INITIALIZER;
static pthread_barrier_t bar;
static pthread_once_t once = PTHREAD_ONCE_INIT;
static pthread_key_t key;
static atomic_long total;
static __thread long mine;
static long queue, done, onces, keyed;
static void init(void) { onces++; }
static void gone(void *p) { atomic_fetch_add(&total, (long)p); }
static void *work(void *arg) {
    long n = (long)arg;
    pthread_once(&once, init);
    pthread_setspecific(key, (void *)(n * 1000000));
    pthread_barrier_wait(&bar);
    for (int i = 0; i < 20000; i++) {
        void *p = malloc((i * 37 + n) % 3000 + 1), *q = calloc(1, i % 200 + 1);
        memset(p, (int)n, (i * 37 + n) % 3000 + 1);
        p = realloc(p, i % 5000 + 1);
        free(q); free(p);
        pthread_mutex_lock(&mu); queue++; pthread_mutex_unlock(&mu);
        pthread_rwlock_rdlock(&rw); pthread_rwlock_unlock(&rw);
        mine++;
    }
    pthread_mutex_lock(&mu); done++; pthread_cond_broadcast(&cv); pthread_mutex_unlock(&mu);
    atomic_fetch_add(&total, mine);
    return arg;
}
static void cleanup(void *p) { puts(p); }
static void *sleeper(void *p) { pthread_cleanup_push(cleanup, "cancelled"); for (;;) sleep(1); pthread_cleanup_pop(0); return p; }
static int tsum(void *p) { return *(int *)p * 2; }
static int cmp(const void *a, const void *b) { return strcmp(a, b); }
static int cmpr(const void *a, const void *b, void *r) { return *(int *)r * (*(const int *)a - *(const int *)b); }
static void walk(const void *n, VISIT v, int d) { if (v == postorder || v == leaf) printf("%s ", *(char *const *)n); (void)d; }
static int entry(const char *p, const struct stat *s, int t, struct FTW *f) { P("ftw %s %d %d %d", p, t, f->level, S_ISDIR(s->st_mode) != 0); return 0; }
static int phdr(struct dl_phdr_info *i, size_t n, void *c) { ++*(int *)c; (void)i; (void)n; return 0; }
static sigjmp_buf env;
static void onsig(int s) { siglongjmp(env, s); }
int main(void) {
    setvbuf(stdout, 0, _IONBF, 0);
    pthread_t t[16]; pthread_key_create(&key, gone); pthread_barrier_init(&bar, 0, 16);
    pthread_attr_t at; pthread_attr_init(&at); pthread_attr_setstacksize(&at, 1 << 20);
    for (long i = 0; i < 16; i++) pthread_create(&t[i], &at, work, (void *)i);
    pthread_mutex_lock(&mu); while (done < 16) pthread_cond_wait(&cv, &mu); pthread_mutex_unlock(&mu);
    for (int i = 0; i < 16; i++) { void *r; pthread_join(t[i], &r); keyed += (long)r; }
    P("threads %ld %ld %ld %ld %ld", queue, done, onces, keyed, atomic_load(&total));
    pthread_t s; void *r; pthread_create(&s, 0, sleeper, 0); usleep(20000); pthread_cancel(s); pthread_join(s, &r); P("canceled %d", r == PTHREAD_CANCELED);
    thrd_t th; int in = 21, out; thrd_create(&th, tsum, &in); thrd_join(th, &out); P("c11 %d", out);
    struct timespec ts; clock_gettime(CLOCK_REALTIME, &ts); ts.tv_nsec += 1000000; if (ts.tv_nsec > 999999999) ts.tv_nsec -= 1000000000, ts.tv_sec++;
    pthread_mutex_lock(&mu); int e; while (!(e = pthread_cond_timedwait(&cv, &mu, &ts))); pthread_mutex_unlock(&mu); P("timedwait %s", strerror(e));
    pthread_mutexattr_t ma; pthread_mutexattr_init(&ma); pthread_mutexattr_settype(&ma, PTHREAD_MUTEX_ERRORCHECK); pthread_mutex_t m2; pthread_mutex_init(&m2, &ma);
    pthread_mutex_lock(&m2); e = pthread_mutex_lock(&m2); P("errorcheck %s", strerror(e)); pthread_mutex_unlock(&m2);
    for (int i = -2; i < 140; i++) P("errno %d %s", i, strerror(i));
    for (int i = 0; i < 70; i++) P("signal %d %s", i, strsignal(i));
    void *so = dlopen("./so.so", RTLD_NOW | RTLD_LOCAL); if (!so) return puts(dlerror()), 1;
    int (*bump)(int) = (int (*)(int))dlsym(so, "bump"); int b1 = bump(1); P("tls %d %d", b1, bump(2));
    Dl_info di; dladdr((void *)bump, &di); P("dladdr %s %s", di.dli_sname, basename((char *)di.dli_fname));
    P("missing %d", dlsym(so, "nothing") == 0); P("%s", dlerror()); P("open %d", dlopen("./none.so", RTLD_NOW) == 0); P("%s", dlerror());
    int objects = 0; dl_iterate_phdr(phdr, &objects); P("objects %d", objects); dlclose(so);
    double v[] = {0, -0.0, 1.0 / 3, 1e300 * 10, -NAN, 4.9e-324, 2.2250738585072014e-308, 123456789.125, 1e21, 0.5, 2.5};
    for (unsigned i = 0; i < sizeof v / sizeof *v; i++) P("%g %.17e %a %.0f %#.3g %10.5f|%-+8.3La", v[i], v[i], v[i], v[i], v[i], v[i], (long double)v[i] / 7);
    char *end; const char *nums[] = {"1e400", "-0x1.fp-3xyz", "nan(12)", "infinityX", "  +12.5e-1", "4.9e-325", "0x", "1.18973149535723176502e4932"};
    for (int i = 0; i < 8; i++) { errno = 0; double d = strtod(nums[i], &end); int er = errno; P("strtod %a %td %s", d, end - nums[i], strerror(er)); errno = 0; long double l = strtold(nums[i], &end); er = errno; P("strtold %La %s", l, strerror(er)); P("strtof %a", strtof(nums[i], 0)); }
    const char *ints[] = {"99999999999999999999", "-9223372036854775809", "0b11", "077", " -0x1fz", "z"};
    for (int i = 0; i < 6; i++) { errno = 0; long a = strtol(ints[i], &end, 0); int er = errno; P("strtol %ld %td %s", a, end - ints[i], strerror(er)); P("strtoul %lu", strtoul(ints[i], 0, 0)); }
    int si; char w1[8], set[8]; double sd; int n = sscanf("  -42 hello abba 3.5e2", "%d %7s %7[ab] %lf", &si, w1, set, &sd); P("scanf %d %d %s %s %g", n, si, w1, set, sd);
    P("math %a %a %a %a %a %a", sin(1e10), exp(100.5), pow(2, 0.5), lgamma(-2.5), tgamma(11.5), fmod(1e30, 7));
    P("locale %s", setlocale(LC_ALL, "")); P("codeset %s %s", nl_langinfo(CODESET), nl_langinfo(DAY_3)); P("mbmax %zu", MB_CUR_MAX);
    wchar_t wc[32]; size_t len = mbstowcs(wc, "Grüße Ωμέγα 漢字", 32); P("wide %zu %d", len, wcswidth(wc, len));
    for (size_t i = 0; i < len; i++) wc[i] = towupper(wc[i]); P("upper %ls %d %d", wc, iswalpha(0x3a9), iswpunct(0x20ac));
    P("coll %d %d", strcoll("a", "B") > 0, wcscoll(L"a", L"b") < 0);
    char mon[64]; struct tm tm = {.tm_year = 124, .tm_mon = 1, .tm_mday = 29, .tm_hour = 25}; time_t when = mktime(&tm); strftime(mon, sizeof mon, "%c|%x|%X|%j|%U|%G|%s", &tm); P("time %lld %s", (long long)when, mon);
    setenv("TZ", "Europe/Paris,nonsense", 1); tzset(); P("tz %s %ld", tzname[0], timezone);
    setenv("TZ", "AEST-10AEDT,M10.1.0,M4.1.0/3", 1); tzset(); time_t z = 1700000000; P("local %s", ctime(&z));
    P("strptime %d", strptime("2024-03-04 05:06:07", "%Y-%m-%d %H:%M:%S", &tm) != 0); P("%s", asctime(&tm));
    iconv_t cd = iconv_open("UTF-16BE", "UTF-8"); char src[] = "Aé€", dst[32], *sp = src, *dp = dst; size_t sl = strlen(src), dl = sizeof dst; iconv(cd, &sp, &sl, &dp, &dl); P("iconv %zu %d %d", sizeof dst - dl, dst[1], dst[3]);
    regex_t re; regmatch_t rm[3]; regcomp(&re, "([[:alpha:]]+)-([0-9]{2,})", REG_EXTENDED); if (!regexec(&re, "id: abc-1234.", 3, rm, 0)) P("regex %d %d %d %d", (int)rm[1].rm_so, (int)rm[1].rm_eo, (int)rm[2].rm_so, (int)rm[2].rm_eo);
    char msg[64]; regerror(regcomp(&re, "a[", 0), &re, msg, sizeof msg); P("regerror %s", msg);
    P("fnmatch %d %d %d", fnmatch("a*/?[!x]", "ab/cd", FNM_PATHNAME), fnmatch("*", ".a", FNM_PERIOD), fnmatch("A*", "abc", FNM_CASEFOLD));
    mkdir("d", 0700); mkdir("d/e", 0700); close(open("d/b.txt", O_CREAT | O_WRONLY, 0600)); close(open("d/a.txt", O_CREAT | O_WRONLY, 0600));
    glob_t g; glob("d/*", GLOB_MARK, 0, &g); for (size_t i = 0; i < g.gl_pathc; i++) P("glob %s", g.gl_pathv[i]); globfree(&g);
    struct dirent **names; int c = scandir("d", &names, 0, alphasort); for (int i = 0; i < c; i++) P("scandir %s", names[i]->d_name);
    nftw("d/e", entry, 8, FTW_PHYS);
    wordexp_t we; if (!wordexp("one \"two three\" $((2+3)) d/*.txt", &we, 0)) { for (size_t i = 0; i < we.we_wordc; i++) P("word %s", we.we_wordv[i]); wordfree(&we); }
    P("realpath %s", realpath("d/./e/../a.txt", 0));
    static char words[5][8] = {"pear", "apple", "fig", "date", "kiwi"}; void *tree = 0; for (int i = 0; i < 5; i++) tsearch(words[i], &tree, cmp); twalk(tree, walk); puts("");
    hcreate(16); for (int i = 0; i < 5; i++) hsearch((ENTRY){words[i], (void *)(long)i}, ENTER); P("hash %ld", (long)hsearch((ENTRY){"fig", 0}, FIND)->data);
    int arr[1000], down = -1; for (int i = 0; i < 1000; i++) arr[i] = i * 7919 % 1000; qsort_r(arr, 1000, sizeof *arr, cmpr, &down); P("qsort %d %d", arr[0], arr[999]);
    srand(3); srandom(4); srand48(5); int r1 = rand(); long r2 = random(); double r3 = drand48(); P("random %d %ld %a %ld", r1, r2, r3, mrand48());
    char *mem; size_t msize; FILE *f = open_memstream(&mem, &msize); fprintf(f, "%0300d", 7); fclose(f); P("memstream %zu", msize);
    f = fmemopen("line one\nline two\n", 18, "r"); char *line = 0; size_t cap = 0; while (getline(&line, &cap, f) > 0) printf("got %s", line); fseek(f, -4, SEEK_END); long at1 = ftell(f); P("tell %ld %c", at1, fgetc(f)); fclose(f);
    f = tmpfile(); for (int i = 0; i < 5000; i++) fprintf(f, "%d\n", i); rewind(f); long sum = 0, x; while (fscanf(f, "%ld", &x) == 1) sum += x; P("tmpfile %ld", sum); fclose(f);
    char *map = mmap(0, 1 << 22, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0); map[12345] = 1; map = mremap(map, 1 << 22, 1 << 23, MREMAP_MAYMOVE); P("mremap %d", map[12345]);
    stack_t ss = {.ss_sp = malloc(1 << 16), .ss_size = 1 << 16}; sigaltstack(&ss, 0); struct sigaction sa = {.sa_handler = onsig, .sa_flags = SA_ONSTACK}; sigaction(SIGSEGV, &sa, 0); sigaction(SIGUSR1, &sa, 0);
    volatile char *bad = (char *)8; int got = sigsetjmp(env, 1); if (!got) *bad = 1; P("caught %d", got); if (got == SIGSEGV) raise(SIGUSR1);
    sem_t *sem = sem_open("/velc-case", O_CREAT, 0600, 2); sem_wait(sem); int sv; sem_getvalue(sem, &sv); P("sem %d", sv); sem_unlink("/velc-case");
    int shm = shm_open("/velc-shm", O_CREAT | O_RDWR, 0600); P("shm %d %d", shm >= 0, ftruncate(shm, 4096)); shm_unlink("/velc-shm");
    int fd[2]; pipe(fd); pid_t pid = fork(); if (!pid) { dup2(fd[1], 1); execlp("seq", "seq", "3", (char *)0); _exit(127); }
    close(fd[1]); char buf[64] = {0}; for (int have = 0, k; (k = read(fd[0], buf + have, 63 - have)) > 0; have += k); int st; waitpid(pid, &st, 0); P("exec %s %d", buf, st);
    posix_spawn_file_actions_t fa; posix_spawn_file_actions_init(&fa); posix_spawn_file_actions_addopen(&fa, 1, "sp", O_CREAT | O_WRONLY, 0600);
    char *av[] = {"echo", "spawned", 0}; P("spawn %d", posix_spawnp(&pid, "echo", &fa, 0, av, environ)); waitpid(pid, &st, 0); system("cat sp");
    FILE *p = popen("tr a-z A-Z <sp", "r"); fgets(buf, sizeof buf, p); int pc = pclose(p); P("popen %s %d", buf, pc);
    struct addrinfo hint = {.ai_socktype = SOCK_STREAM, .ai_flags = AI_PASSIVE}, *ai; P("gai %d", getaddrinfo("localhost", "http", &hint, &ai)); for (struct addrinfo *a = ai; a; a = a->ai_next) { char h[64], sv2[32]; getnameinfo(a->ai_addr, a->ai_addrlen, h, sizeof h, sv2, sizeof sv2, NI_NUMERICHOST); P("addr %s %s", h, sv2); }
    P("gaierr %s", gai_strerror(getaddrinfo("no.such.invalid", 0, 0, &ai)));
    int ls = socket(AF_INET, SOCK_STREAM, 0); struct sockaddr_in sin = {.sin_family = AF_INET, .sin_addr.s_addr = inet_addr("127.0.0.1")}; bind(ls, (void *)&sin, sizeof sin); listen(ls, 1); socklen_t al = sizeof sin; getsockname(ls, (void *)&sin, &al);
    int cs = socket(AF_INET, SOCK_STREAM, 0); connect(cs, (void *)&sin, sizeof sin); int as = accept4(ls, 0, 0, SOCK_CLOEXEC); send(cs, "ping", 5, 0); struct pollfd pf = {as, POLLIN}; P("poll %d", poll(&pf, 1, 1000)); recv(as, buf, 5, MSG_WAITALL); P("net %s", buf);
    int sp2[2]; socketpair(AF_UNIX, SOCK_STREAM, 0, sp2); char cbuf[CMSG_SPACE(sizeof(int))] = {0}; struct iovec io = {"x", 1}; struct msghdr mh = {.msg_iov = &io, .msg_iovlen = 1, .msg_control = cbuf, .msg_controllen = sizeof cbuf};
    struct cmsghdr *cm = CMSG_FIRSTHDR(&mh); cm->cmsg_level = SOL_SOCKET; cm->cmsg_type = SCM_RIGHTS; cm->cmsg_len = CMSG_LEN(sizeof(int)); memcpy(CMSG_DATA(cm), &as, sizeof(int)); P("sendmsg %zd", sendmsg(sp2[0], &mh, 0));
    char one; io.iov_base = &one; ssize_t got2 = recvmsg(sp2[1], &mh, 0); P("recvmsg %zd %zu", got2, (size_t)mh.msg_controllen);
    struct passwd *pw = getpwuid(0); struct group *gr = getgrnam("root"); P("pw %s %s %s %u", pw->pw_name, pw->pw_dir, gr->gr_name, gr->gr_gid);
    P("sysconf %ld %ld %ld", sysconf(_SC_PAGESIZE), sysconf(_SC_NPROCESSORS_ONLN), sysconf(_SC_OPEN_MAX));
    P("usable %d", malloc_usable_size(malloc(100)) >= 100); void *al2; posix_memalign(&al2, 4096, 10000); P("aligned %lu %lu", (unsigned long)al2 % 4096, (unsigned long)aligned_alloc(256, 512) % 256);
    errno = 0; void *huge = malloc((size_t)-1 / 2); int er = errno; P("huge %d %s", huge == 0, strerror(er));
    return 0;
}
EOF
gcc -O2 -shared -fPIC so.c -o so.so && gcc -O2 -pthread a.c -o a -lm -lcrypt && ./a; s=$?; echo status $s; exit $s

== prog-cxx 300s
cat >a.cc <<'EOF'
#include <algorithm>
#include <charconv>
#include <chrono>
#include <condition_variable>
#include <filesystem>
#include <fstream>
#include <future>
#include <iomanip>
#include <iostream>
#include <locale>
#include <map>
#include <mutex>
#include <random>
#include <regex>
#include <shared_mutex>
#include <sstream>
#include <thread>
#include <vector>
struct D { ~D() { std::cout << "thread_local gone\n"; } void use() {} };
thread_local D d;
int deep(int n) { std::string s(100, 'x'); if (!n) throw std::runtime_error("bottom"); return deep(n - 1) + s.size(); }
int main() {
    std::mutex m; std::shared_mutex sm; std::condition_variable cv; std::once_flag once; int sum = 0, ready = 0;
    std::vector<std::jthread> t;
    for (int i = 0; i < 12; i++) t.emplace_back([&] { std::call_once(once, [] { std::cout << "once\n"; });
        for (int j = 0; j < 2000; j++) { try { deep(5); } catch (const std::exception &e) { std::lock_guard g(m); sum++; } std::shared_lock r(sm); }
        std::lock_guard g(m); ready++; cv.notify_all(); });
    { std::unique_lock l(m); cv.wait(l, [&] { return ready == 12; }); }
    t.clear(); std::cout << sum << '\n';
    std::thread([] { d.use(); }).join();
    auto f = std::async(std::launch::async, [] { std::map<int, std::string> mm; for (int i = 0; i < 100000; i++) mm[i * 7 % 100000] = std::to_string(i); return mm[7]; });
    std::cout << f.get() << '\n';
    std::ostringstream o; o << std::fixed << std::setprecision(3) << 3.14159 << ' ' << std::hexfloat << 1.5 << ' ' << std::defaultfloat << std::setprecision(17) << 0.1 << ' ' << std::scientific << 1e-300; std::cout << o.str() << '\n';
    std::istringstream in("12.5e2 -7 abc"); double x; int y; std::string z; in >> x >> y >> z; std::cout << x << y << z << '\n';
    try { std::locale l(""); std::cout.imbue(l); std::cout << l.name() << ' ' << 1234567.5 << '\n'; } catch (const std::exception &e) { std::cout << e.what() << '\n'; }
    std::wcout << std::wstring(L"wide") << std::endl;
    std::regex re("(\\w+)@(\\w+)"); std::smatch sm2; std::string s = "to: bob@example now"; if (std::regex_search(s, sm2, re)) std::cout << sm2[2] << '\n';
    namespace fs = std::filesystem; fs::create_directories("p/q"); std::ofstream("p/q/f") << "data"; std::cout << fs::file_size("p/q/f") << ' ' << fs::canonical("p/q/../q/f").filename() << '\n'; fs::copy("p", "r", fs::copy_options::recursive); std::cout << fs::remove_all("r") << '\n';
    std::mt19937 g(1); std::vector<int> v(100000); for (auto &e : v) e = g() % 1000; std::stable_sort(v.begin(), v.end()); std::cout << v[0] << v.back() << '\n';
    char b[64]; auto r = std::to_chars(b, b + 64, 2.5e-7); double back; std::from_chars(b, r.ptr, back); std::cout << std::string(b, r.ptr) << ' ' << (back == 2.5e-7) << '\n';
    auto a = std::chrono::steady_clock::now(); std::this_thread::sleep_for(std::chrono::milliseconds(20)); std::cout << (std::chrono::steady_clock::now() - a >= std::chrono::milliseconds(20)) << '\n';
    std::promise<int> pr; auto fu = pr.get_future(); std::thread th([&] { pr.set_exception(std::make_exception_ptr(std::logic_error("passed on"))); }); try { fu.get(); } catch (const std::exception &e) { std::cout << e.what() << '\n'; } th.join();
}
EOF
g++ -O2 -std=c++20 -pthread a.cc -o a && ./a; s=$?; echo status $s; exit $s

== prog-perl 300s
cat >a.pl <<'EOF'
use strict; use warnings; use POSIX qw(floor strtod strtol setlocale strftime errno_h :sys_wait_h); use Socket; use IO::Socket::INET; use threads; use threads::shared; use Thread::Queue; use Fcntl qw(:flock);
$| = 1;
use Time::HiRes (); my $mark = Time::HiRes::time(); sub t { my $now = Time::HiRes::time(); printf "info step %d %.2f s\n", $_[0], $now - $mark; $mark = $now }
printf "%.17g %e %a %s %d\n", 1/3, 12345.678, 1.5, 2**64, -7/2;
t(1);
print join(",", (sort { $a <=> $b } map { $_ * 7919 % 1000 } 1..2000)[0..5]), "\n";
t(2);
my $q = Thread::Queue->new; my $n :shared = 0;
t(3);
my @t = map { threads->create(sub { while (defined(my $x = $q->dequeue)) { lock $n; $n += $x } }) } 1..6; $q->enqueue(1..5000); $q->end; $_->join for @t; print "threads $n\n";
t(4);
for (1..50) { my $p = fork // die; exit($_ % 3) unless $p; waitpid $p, 0 } print "forks ", $? >> 8, "\n";
t(5);
open my $h, "-|", "seq", "5" or die; print "pipe ", join("+", map { chomp; $_ } <$h>), "\n";
t(6);
my $s = IO::Socket::INET->new(Listen => 1, LocalAddr => "127.0.0.1") or die; my $p = fork; if (!$p) { my $c = IO::Socket::INET->new(PeerAddr => "127.0.0.1:" . $s->sockport) or die; print $c "hello\n"; exit } my $c = $s->accept; print "net ", scalar(<$c>); waitpid $p, 0;
t(7);
print "dns ", inet_ntoa(inet_aton("localhost")), "\n";
t(8);
print join(" ", strtod("1.5e3xx")), " | ", join(" ", strtol("0x1fzz", 0)), "\n";
t(9);
print setlocale(POSIX::LC_ALL, ""), "\n", strftime("%A %d %B %Y %Z %j", gmtime 1700000000), "\n", scalar localtime(0), "\n";
t(10);
{ local $! = ENOENT; print "$!\n" } $! = 11; print "$!\n";
t(11);
print join(" ", (getpwnam "root")[0, 2, 7]), "\n"; print scalar getgrgid 0, "\n";
t(12);
my %h; $h{$_ % 5003} .= chr(65 + $_ % 26) for 1..300000; print length join("", values %h), " ", scalar keys %h, "\n";
t(13);
print unpack("H*", pack("d< N w Z*", -2.5, 7, 300, "z")), "\n";
t(14);
open my $f, "+>", "lk" or die; flock($f, LOCK_EX) or die; print $f "x" x 100000; seek $f, 0, 0; print "read ", sysread($f, my $buf, 200000), "\n";
t(15);
$SIG{ALRM} = sub { die "alarm\n" }; eval { alarm 1; select(undef, undef, undef, 3) }; print $@;
t(16);
use List::Util qw(sum); use Digest::SHA qw(sha256_hex); use Data::Dumper; use Time::HiRes qw(usleep); usleep 1000; print sha256_hex("x" x 1000000), "\n", sum(1..1000000), "\n";
t(17);
print qx(echo back-tick), system("exit 3") >> 8, "\n"; print "π" =~ /\p{Greek}/ ? "greek\n" : "no\n";
t(18);
EOF
perl a.pl; s=$?; echo status $s; exit $s

== prog-ruby 300s
cat >a.rb <<'EOF'
require "socket"; require "etc"; require "digest"; require "time"; require "json"; require "zlib"; require "tempfile"
$stdout.sync = true
puts 1.0/3, 2**100, sprintf("%a %e %.20g", 0.1, 1e-7, 2.0/3), Float("1.5e300"), "12abc".to_f
q = Queue.new; m = Mutex.new; n = 0
t = 8.times.map { Thread.new { while x = q.pop; m.synchronize { n += x }; Array.new(100) { "s" * (x % 300) }; end } }
(1..20000).each { q << _1 }; 8.times { q << nil }; t.each(&:join); puts n
r, w = IO.pipe; pid = fork { r.close; w.write "child"; exit! 7 }; w.close; puts r.read; _, st = Process.wait2(pid); puts st.exitstatus
s = TCPServer.new("127.0.0.1", 0); c = Thread.new { k = TCPSocket.new("localhost", s.addr[1]); k.puts "hi"; k.close }; a = s.accept; puts a.gets; c.join
u = UNIXServer.new("u.sock"); c = Thread.new { UNIXSocket.open("u.sock") { _1.write "unix" } }; puts u.accept.read; c.join
puts Addrinfo.tcp("localhost", 80).ip_address, Time.at(1700000000).utc.strftime("%A %e %B %Y %%"), Time.parse("2024-05-06 07:08:09 UTC").to_i, Time.mktime(2024, 2, 29).yday
puts Etc.getpwnam("root").dir, Etc.getgrgid(0).name, Etc.nprocessors
f = Fiber.new { |x| loop { x = Fiber.yield(x * 2) } }; puts 10000.times.sum { f.resume(_1) }
100.times { Array.new(10000) { |i| {i => "v#{i}" * (i % 17)} } }; GC.start; puts GC.count > 0
d = Marshal.load(Marshal.dump([1, "two", {three: 3.5}])); puts d.inspect, JSON.generate(d), Digest::SHA256.hexdigest("x" * 10**6), Zlib.crc32("abc"), Zlib.inflate(Zlib.deflate("ab" * 10**6)).size
puts IO.popen(["seq", "3"]).read, IO.popen("echo back").read, Process.wait2(Process.spawn("true"))[1].success?
trap("USR1") { puts "usr1" }; Process.kill("USR1", Process.pid); sleep 0.1
puts "Grüße".upcase, "ǅ".downcase, [3, 1, 2].sort.inspect, "a,b,,c".split(",").inspect, "x" =~ /\p{Alpha}/
def deep(n) = deep(n + 1); begin; deep(0); rescue SystemStackError; puts "stack"; end
Tempfile.create { _1.write("z" * 100000); _1.flush; puts File.size(_1.path), _1.flock(File::LOCK_EX) }
puts Dir.glob("*.{rb,sock}").sort.inspect, File.basename(File.realpath(".")), Dir.mkdir("dd"), ENV.fetch("TZ")
EOF
ruby a.rb; s=$?; echo status $s; exit $s

== prog-redis 300s
redis-server --port 7777 --daemonize yes --dir $PWD --save '' --logfile $PWD/r.log --enable-debug-command yes
for i in $(seq 100); do redis-cli -p 7777 ping >/dev/null 2>&1 && break; sleep 0.1; done
redis-cli -p 7777 ping || exit 1
c() { redis-cli -p 7777 "$@"; }
c set k v; c get k; seq 1 20000 | sed 's/.*/set k& &/' | c --pipe | tail -1; c dbsize; c eval "local s=0 for i=1,100000 do s=s+i end return {s, string.format('%.14g', s/7), tostring(1/3)}" 0
c zadd z 1.5 a 2.25 b -inf c; c zrange z 0 -1 withscores; c incrbyfloat f 0.1; c incrbyfloat f 1e20; c lpush l 3 1 2; c sort l; c sort l alpha desc
redis-benchmark -p 7777 -q -n 20000 -c 20 -P 4 -t set,get,lpush 2>&1 | tr '\r' '\n' | grep -c 'requests per second'
c bgsave; for i in $(seq 100); do c info persistence | grep -q 'rdb_bgsave_in_progress:0' && break; sleep 0.1; done; c info persistence | grep -o 'rdb_last_bgsave_status:ok'
c debug reload; c dbsize; c get k19999; c config set appendonly yes; sleep 1; c bgrewriteaof; sleep 1; c shutdown nosave; sleep 0.3
grep -ciE 'crash|assert|bug report' r.log; true

== prog-nginx 300s user
mkdir -p html logs tmp; seq 1 200000 >html/big; echo '<p>hello</p>' >html/index.html; mkdir html/dir; touch -d '2020-01-01' html/dir/a html/dir/b html/index.html html/big
openssl req -x509 -newkey rsa:2048 -nodes -keyout key.pem -out cert.pem -days 30 -subj /CN=localhost -addext subjectAltName=DNS:localhost 2>/dev/null; echo $?
cat >n.conf <<EOF
daemon on; worker_processes 4; error_log $PWD/logs/error.log; pid $PWD/nginx.pid; events { worker_connections 256; }
http { access_log $PWD/logs/access.log; types { text/html html; } default_type text/plain; etag off; sendfile on; aio threads;
 client_body_temp_path $PWD/tmp/b; proxy_temp_path $PWD/tmp/p; fastcgi_temp_path $PWD/tmp/f; uwsgi_temp_path $PWD/tmp/u; scgi_temp_path $PWD/tmp/s;
 server { listen 127.0.0.1:8080; listen 127.0.0.1:8443 ssl; ssl_certificate $PWD/cert.pem; ssl_certificate_key $PWD/key.pem; root $PWD/html; gzip on; gzip_min_length 10; gzip_types text/plain; client_max_body_size 10m;
  location /dir/ { autoindex on; } location /proxy/ { proxy_pass http://127.0.0.1:8080/; } location ~ ^/re/(\d+)$ { return 200 "num \$1\n"; } } }
EOF
nginx -e $PWD/logs/error.log -c $PWD/n.conf || exit 1; sleep 0.3; curl -sSf -o /dev/null http://127.0.0.1:8080/ || exit 1
for u in / /big /dir/ /proxy/big /nothing /re/42; do echo "== $u"; curl -sS -D h http://127.0.0.1:8080$u | sha256sum; grep -vE '^(Date|Last-Modified|Server):' h; done 2>&1
curl -sS --compressed http://localhost:8080/big | sha256sum; curl -sS -r 100-200 http://localhost:8080/big | sha256sum; curl -sSk https://localhost:8443/big | sha256sum; curl -sS --cacert cert.pem https://localhost:8443/
curl -sS -Z --parallel-max 20 -o 'out#1' 'http://127.0.0.1:8080/big?[1-200]' 2>&1; cat out* | sha256sum
curl -sS -d @html/big -o /dev/null -w '%{http_code} %{size_upload}\n' http://127.0.0.1:8080/re/1
openssl s_time -connect 127.0.0.1:8443 -new -time 2 2>/dev/null | grep -c 'connections in'
nginx -e $PWD/logs/error.log -c $PWD/n.conf -s reload; sleep 0.5; curl -sS http://127.0.0.1:8080/; nginx -e $PWD/logs/error.log -c $PWD/n.conf -s quit; sleep 0.5
grep -E '\[(alert|crit|emerg)\]' logs/error.log | sed 's/.*\[/[/; s/[0-9]\+/N/g' | sort | uniq

== prog-openssl 300s
head -c 20000000 /dev/zero >z; openssl dgst -sha256 z; openssl enc -aes-256-cbc -pbkdf2 -k secret -S 0102030405060708 -in z | openssl dgst -sha256
openssl speed -seconds 1 -bytes 1024 -multi 4 sha256 >log 2>&1; echo $?; grep -c '^sha256' log
openssl genrsa -out k 2048 2>/dev/null; echo hi >m; openssl dgst -sha256 -sign k -out s m; openssl pkey -in k -pubout >p; openssl dgst -sha256 -verify p -signature s m || exit 1

== prog-git 300s
export GIT_AUTHOR_NAME=a GIT_AUTHOR_EMAIL=a@example.invalid GIT_COMMITTER_NAME=a GIT_COMMITTER_EMAIL=a@example.invalid GIT_AUTHOR_DATE='1700000000 +0000' GIT_COMMITTER_DATE='1700000000 +0000'
git init -q -b main r || exit 1; cd r; for i in $(seq 1 60); do seq 1 $((i*50)) >f$((i%9)); echo "line $i é" >>log.txt; git add -A; git commit -qm "commit $i"; done
git checkout -qb side HEAD~10; echo side >s; git add s; git commit -qm side; git checkout -q main; git merge -q --no-edit side; git log --format='%H %ad %s' --date=iso | head -5; git rev-list --count HEAD
git grep -n -E 'line [0-9]*7 ' | head -3; git blame -s log.txt | tail -2; git diff --stat HEAD~5 | tail -1; git -c pack.threads=4 gc -q; git fsck --full 2>&1; git count-objects -v | grep -v size
git clone -q . ../c1; git -C ../c1 rev-parse HEAD; git clone -q --no-local file://$PWD ../c2; git -C ../c2 log --oneline | wc -l; git archive --format=tar HEAD | sha256sum; echo x >>log.txt; git stash -q; git stash pop -q; git status --short; git checkout -q log.txt
git -c core.pager=cat log --grep='COMMIT 5' -i --format=%s | head -3; git bisect start HEAD HEAD~40 >/dev/null; git bisect run sh -c '! grep -q "line 33 " log.txt' 2>&1 | grep 'first bad' || exit 1

== prog-postgresql 600s user
initdb -D d -U postgres --locale=C.UTF-8 -E UTF8 >init.log 2>&1; echo $?; pg_ctl -D d -w -l pg.log -o "-k $PWD -c listen_addresses=127.0.0.1 -p 5555 -c max_parallel_workers_per_gather=4 -c log_timezone=UTC -c timezone=UTC" start >/dev/null || exit 1
q() { psql -h 127.0.0.1 -p 5555 -U postgres -XAtq -v ON_ERROR_STOP=0 -c "$1" 2>&1; }
q "create table t as select g id, md5(g::text) h, (g%97)::numeric/7 n from generate_series(1,300000) g"; q "create index on t(h)"; q "analyze t"
q "select count(*), sum(n)::numeric(20,6), min(h), max(h) from t"; q "set min_parallel_table_scan_size=0; set parallel_setup_cost=0; select count(*) from t where h like 'ab%'"
q "select 'Grüße' ~* 'GRÜ', upper('éàü'), to_char(timestamp '2024-02-29 13:05','Day DD Month YYYY HH12:MI AM'), 0.1::float8+0.2, sqrt(2::numeric), power(2,0.5), '1e-310'::float8"
q "select timestamptz '2024-06-01 00:00+00' at time zone 'America/New_York', date_trunc('week', date '2024-03-01'), age(date '2024-03-01', date '2000-01-01')"
q "select s from unnest(array['b','A','a','B','é']) s order by s"; q "select 1/0"; q "do \$\$ begin raise notice 'plpgsql %', (select count(*) from pg_class where relkind='r'); end \$\$"
q "begin; update t set n=n+1 where id%10=0; rollback"; q "vacuum full t"; q "copy (select * from t where id<5) to stdout"; q "copy (select id from t where id<4) to program 'wc -l >$PWD/wc'"; cat wc
pgbench -h 127.0.0.1 -p 5555 -U postgres -i -s 2 postgres >/dev/null 2>&1; echo $?; pgbench -h 127.0.0.1 -p 5555 -U postgres -c 8 -j 4 -t 300 postgres 2>/dev/null | grep -E 'processed|failed'
pg_dump -h 127.0.0.1 -p 5555 -U postgres -t t postgres | grep -vc restrict; pg_ctl -D d -w stop >/dev/null; echo $?; grep -cE 'PANIC|terminated by signal|TRAP' pg.log; true

== prog-sqlite 300s
sqlite3 db "pragma journal_mode=wal; create table t(a integer primary key, b text, c real); with recursive g(x) as (select 1 union all select x+1 from g where x<400000) insert into t select x, printf('%08x', x*2654435761 % 4294967296), x/7.0 from g; create index i on t(b); select count(*), sum(c), min(b), max(b) from t; select round(2.5), 1e300*1e10, date('2024-01-31','+1 month'), strftime('%j %W %s','2024-03-01'), upper('abc é'), quote(0.1), printf('%.20g', 1.0/3); pragma integrity_check; vacuum;"; sqlite3 db .dump | sha256sum; [ -s db ]

== prog-node 300s
cat >a.js <<'EOF'
const fs = require('fs'), crypto = require('crypto'), zlib = require('zlib'), cp = require('child_process'), dns = require('dns'), os = require('os'), http = require('http'), {Worker} = require('worker_threads');
(async () => {
  console.log(0.1 + 0.2, 2 ** 0.5, Math.sin(1e10), (1234567.891).toLocaleString('de-DE'), new Intl.DateTimeFormat('fr-FR', {dateStyle: 'full', timeZone: 'Asia/Tokyo'}).format(0), new Date(1700000000000).toString(), parseFloat('1e-320'));
  console.log(crypto.createHash('sha256').update(Buffer.alloc(1e6, 7)).digest('hex'), zlib.gunzipSync(zlib.gzipSync(Buffer.alloc(5e6, 'ab'))).length, crypto.pbkdf2Sync('p', 's', 1000, 16, 'sha1').toString('hex'));
  await Promise.all(Array.from({length: 200}, (_, i) => fs.promises.writeFile('f' + i, 'x'.repeat(i)))); console.log(fs.readdirSync('.').length, fs.statSync('f99').size, fs.realpathSync('f1').endsWith('/f1'));
  const src = "const {parentPort, workerData} = require('worker_threads'); let a = []; for (let i = 0; i < 2e5; i++) a.push({i, s: 's' + i}); parentPort.postMessage(a.reduce((x, y) => x + y.i, workerData))";
  const sums = await Promise.all(Array.from({length: 8}, (_, i) => new Promise((res, rej) => new Worker(src, {eval: true, workerData: i}).on('message', res).on('error', rej)))); console.log(sums.join());
  console.log(cp.execSync('seq 3').toString(), cp.spawnSync('sh', ['-c', 'exit 4']).status, (await new Promise(r => dns.lookup('localhost', {all: true}, (e, a) => r(a)))).map(a => a.address).sort());
  const srv = http.createServer((q, s) => s.end(q.url.repeat(1000))); await new Promise(r => srv.listen(0, '127.0.0.1', r));
  const bodies = await Promise.all(Array.from({length: 100}, (_, i) => fetch('http://127.0.0.1:' + srv.address().port + '/' + i).then(x => x.text()))); console.log(bodies.join('').length); srv.close(); srv.closeAllConnections();
  console.log(os.userInfo().username, os.platform(), os.cpus().length > 0, os.totalmem() > 0, WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0])));
  process.on('SIGUSR2', () => { console.log('usr2'); process.exit(3); }); process.kill(process.pid, 'SIGUSR2'); setTimeout(() => {}, 1000);
})();
EOF
node a.js; s=$?; echo status $s; [ $s = 3 ]  # the script ends with exit(3)
