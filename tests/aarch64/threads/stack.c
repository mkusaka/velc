/* Functions that musl runs on a stack of 16 KiB. A library that needs more
   crashes, so the names of the calls that returned are the result. With an
   argument the bytes of stack that each call needs are the result instead. */
#define _GNU_SOURCE
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <wchar.h>
#include <locale.h>
#include <time.h>
#include <errno.h>
#include <math.h>
#include <regex.h>
#include <glob.h>
#include <fnmatch.h>
#include <pwd.h>
#include <grp.h>
#include <netdb.h>
#include <arpa/inet.h>
#include <sys/socket.h>
#include <search.h>
#include <wordexp.h>
#include <spawn.h>
#include <sys/wait.h>
#include <dirent.h>
#include <unistd.h>
#include <iconv.h>
#include <monetary.h>
#include <ftw.h>
#include <crypt.h>
#include <syslog.h>
#include <limits.h>
#include <langinfo.h>
#include <dlfcn.h>
#include <semaphore.h>
extern char **environ;
static char deep[20001], zeros[20001]; static wchar_t wdeep[20001];
static char out[70000]; static wchar_t wout[4000];
static int cmpi(const void*a,const void*b){return *(const int*)a-*(const int*)b;}
static int walk(const char*p,const struct stat*s,int t,struct FTW*f){(void)p;(void)s;(void)t;(void)f;return 0;}
#define T(name, ...) static void f_##name(void) { __VA_ARGS__; }
T(nothing, ;)
T(sscanf_d, int x; sscanf("123","%d",&x))
T(sscanf_f, double x; sscanf("1.5e10","%lf",&x))
T(sscanf_f_deep, double x; sscanf(deep,"%lf",&x))
T(sscanf_Lf, long double x; sscanf("1.5e10","%Lf",&x))
T(sscanf_Lf_deep, long double x; sscanf(deep,"%Lf",&x))
T(fscanf_Lf_deep, long double x; FILE*f=fmemopen(deep,20000,"r"); fscanf(f,"%Lf",&x); fclose(f))
T(swscanf_Lf_deep, long double x; swscanf(wdeep,L"%Lf",&x))
T(sscanf_set, char b[4]; char *p; sscanf("abc","%3[a-c]",b); sscanf("abc","%ms",&p); free(p))
T(strtod_s, strtod("1.5e-10",0))
T(strtod_deep, strtod(deep,0))
T(strtold_deep, strtold(deep,0))
T(wcstold_deep, wcstold(wdeep,0))
T(printf_d, snprintf(out,100,"%d %s",3,"x"))
T(printf_f, snprintf(out,1000,"%.17g",0.1))
T(printf_f_max, snprintf(out,1000,"%f",1e308))
T(printf_f_small, snprintf(out,2000,"%.1074f",5e-324))
T(printf_Lf, snprintf(out,6000,"%Lf",0x1p16383L))
T(printf_Lf_small, snprintf(out,20000,"%.16445Lf",0x1p-16445L))
T(printf_a, snprintf(out,2000,"%a %La",0.1,0.1L))
T(printf_pos, snprintf(out,1000,"%2$d %1$s","x",3))
T(printf_file, FILE*f=fopen("/dev/null","w"); fprintf(f,"%d %f",3,1.5); fclose(f))
T(stderr_printf, FILE*f=fopen("/dev/null","w"); setvbuf(f,0,_IONBF,0); fprintf(f,"%d",3); fclose(f))
T(wprintf_f, swprintf(wout,1000,L"%f %ls",1.5,L"x"))
T(wprintf_Lf, swprintf(wout,4000,L"%.3000Lf",0x1p-16445L))
T(cvt, char *p=ecvt(1.5,10,&(int){0},&(int){0}); (void)p; fcvt(1.5,10,&(int){0},&(int){0}); gcvt(1.5,10,out))
T(strfmon_, strfmon(out,100,"%n",1.5))
T(fopen_, FILE*f=fopen("/etc/passwd","r"); fgets(out,100,f); fclose(f))
T(getline_, FILE*f=fopen("/etc/passwd","r"); char*l=0; size_t n=0; getline(&l,&n,f); free(l); fclose(f))
T(popen_, FILE*f=popen("true","r"); pclose(f))
T(system_, system("true"))
T(tmpfile_, FILE*f=tmpfile(); fclose(f))
T(tmpnam_, char b[L_tmpnam]; tmpnam(b))
T(memstream, char*p; size_t n; FILE*f=open_memstream(&p,&n); fputs("x",f); fclose(f); free(p))
T(qsort_, int a[50]; for(int i=0;i<50;i++)a[i]=(i*7)%50; qsort(a,50,sizeof*a,cmpi))
T(malloc_, free(malloc(100)); free(malloc(1000000)))
T(strftime_, time_t t=0; struct tm m; localtime_r(&t,&m); strftime(out,100,"%c %Z %+",&m))
T(mktime_, struct tm m={.tm_year=100}; mktime(&m))
T(strptime_, struct tm m; strptime("2020-01-01","%F",&m))
T(getdate_, getdate("1/1/20"))
T(regcomp_, regex_t r; regcomp(&r,"(a|b)*c+[[:alpha:]]{2,5}",REG_EXTENDED); regmatch_t m[3]; regexec(&r,"ababccxyz",3,m,0); regfree(&r))
T(regbref, regex_t r; regcomp(&r,"\\(a*\\)b\\1",0); regmatch_t m[3]; regexec(&r,"aabaa",3,m,0); regfree(&r))
T(glob_, glob_t g; glob("/etc/p*",0,0,&g); globfree(&g))
T(fnmatch_, fnmatch("*a[b-d]?","xxabc",0))
T(realpath_, realpath("/usr/bin/../lib",out))
T(getcwd_, char*p=getcwd(0,0); free(p))
T(getpwnam_, getpwnam("root"))
T(getpwnam_miss, getpwnam("nosuch"))
T(getgrnam_, getgrnam("root"))
T(getgrouplist_, gid_t g[32]; int n=32; getgrouplist("root",0,g,&n))
T(inet, struct in6_addr a; inet_pton(AF_INET6,"1::2",&a); inet_ntop(AF_INET6,&a,out,100))
T(gai_num, struct addrinfo*r; if(!getaddrinfo("127.0.0.1","80",0,&r)) freeaddrinfo(r))
T(gai_local, struct addrinfo*r; if(!getaddrinfo("localhost","http",0,&r)) freeaddrinfo(r))
T(gni, struct sockaddr_in s={.sin_family=AF_INET}; s.sin_addr.s_addr=htonl(0x7f000001); getnameinfo((void*)&s,sizeof s,out,100,out+100,100,0))
T(ghbn, gethostbyname("localhost"))
T(getservbyname_, getservbyname("http","tcp"))
T(wordexp_, wordexp_t w; if(!wordexp("a b $HOME",&w,0)) wordfree(&w))
T(spawn_, pid_t p; char*a[]={"true",0}; posix_spawnp(&p,"true",0,0,a,environ); waitpid(p,0,0))
T(execvp_, char*a[]={"nosuch",0}; execvp("nosuch-cmd",a))
T(scandir_, struct dirent**l; int n=scandir("/etc/default",&l,0,alphasort); while(n>0)free(l[--n]); free(l))
T(nftw_, nftw("/etc/default",walk,5,0))
T(iconv_, iconv_t c=iconv_open("UTF-16","UTF-8"); char i[]="abc"; char*ip=i; char*op=out; size_t in=3,on=100; iconv(c,&ip,&in,&op,&on); iconv_close(c))
T(iconv_jp, iconv_t c=iconv_open("ISO-2022-JP","UTF-8"); char i[]="あ"; char*ip=i; char*op=out; size_t in=3,on=100; iconv(c,&ip,&in,&op,&on); iconv_close(c))
T(crypt_des, crypt("pw","ab"))
T(crypt_md5, crypt("pw","$1$abcdefgh$"))
T(crypt_sha256, crypt("pw","$5$rounds=1000$abcdefgh$"))
T(crypt_sha512, crypt("pw","$6$rounds=1000$abcdefgh$"))
T(crypt_bf, crypt("pw","$2a$04$abcdefghijklmnopqrstuu"))
T(syslog_, syslog(LOG_DEBUG,"x %d",1))
T(setlocale_, setlocale(LC_ALL,"C.UTF-8"); newlocale(LC_ALL_MASK,"C",0))
T(math_l, volatile long double x=1.3L; x=powl(x,x); x=expl(x); x=logl(x); x=tgammal(x); x=lgammal(x); x=sinl(x*1e300L))
T(math_d, volatile double x=1.3; x=pow(x,x); x=sin(x*1e300); x=tgamma(x+2); x=jn(3,x); x=erf(x))
T(hsearch_, hcreate(10); hsearch((ENTRY){"a","b"},ENTER); hdestroy())
T(getopt_, char*a[]={"x","-a",0}; optind=1; getopt(2,a,"a"))
T(wcs, mbstowcs(wout,"héllo",100); wcstombs(out,wout,100); wcscoll(wout,wout))
T(perror_, FILE*f=freopen("/dev/null","w",stderr); (void)f; perror("x"))
T(dlopen_, void*h=dlopen("libnosuch.so",RTLD_NOW); (void)h; dlerror())
T(thread_, pthread_t t; pthread_attr_t a; pthread_attr_init(&a); if(!pthread_create(&t,&a,(void*(*)(void*))pthread_self,0)) pthread_join(t,0))
T(sysconf_, sysconf(_SC_NPROCESSORS_ONLN); sysconf(_SC_PHYS_PAGES))
T(ttyname_, ttyname_r(0,out,100))
T(getlogin_, getlogin())
T(rand_, srandom(1); random(); rand())
T(strsignal_, strsignal(9); strerror(5))
T(memmem_, memmem(deep,20000,"111112",6); strstr(deep,"11111111112"); strstr(deep,"111111111111111111111111111111111111112"))
T(putenv_, setenv("A","b",1); unsetenv("A"))
T(getentropy_, getentropy(out,16))
T(nl_, nl_langinfo(CODESET); localeconv())
T(sleep_, usleep(1))
/* Only measured: some of these need more than 16 KiB with musl too. */
struct big { int key; char rest[296]; };
static int cmpr(const void*a,const void*b,void*c){(void)c;return cmpi(a,b);}
T(sscanf_s, char b[100]; sscanf("abc def","%99s",b))
T(sscanf_many, int a,b,c; char d[9]; double e; sscanf("1 2 3 abc 1.5","%d %x %i %8s %lf",&a,&b,&c,d,&e))
T(sscanf_Lf_17, long double x; sscanf("123456789.12345678901e-4000","%Lf",&x))
T(sscanf_Lf_300, long double x; char b[320]; memset(b,'7',300); strcpy(b+300,"e100"); sscanf(b,"%Lf",&x))
T(sscanf_lf_300, double x; char b[320]; memset(b,'7',300); strcpy(b+300,"e-100"); sscanf(b,"%lf",&x))
T(fscanf_d, int x; FILE*f=fmemopen("12 ",3,"r"); fscanf(f,"%d",&x); fclose(f))
T(swscanf_d, int x; swscanf(L"12",L"%d",&x))
T(strtof_s, strtof("1.5e-10",0))
T(strtold_s, strtold("1.5e-10",0))
T(strtold_17, strtold("123456789.12345678901e-4000",0))
T(strtold_hex, strtold("0x1.8p-16400",0))
T(strtold_300, char b[320]; memset(b,'7',300); strcpy(b+300,"e100"); strtold(b,0))
T(strtod_300, char b[320]; memset(b,'7',300); strcpy(b+300,"e-100"); strtod(b,0))
T(strtof_deep, strtof(deep,0))
T(wcstod_s, wcstod(L"1.5e-10",0))
T(printf_s, snprintf(out,100,"%-20s|",  "x"))
T(printf_e, snprintf(out,1000,"%.40e",0.1))
T(printf_Lg, snprintf(out,1000,"%.21Lg",0.1L))
T(printf_ls, snprintf(out,100,"%ls",L"x"))
T(asprintf_, char*p; if(asprintf(&p,"%d",3)>0) free(p))
T(dprintf_, dprintf(-1,"%d",3))
T(qsort_1000, static int a[1000]; for(int i=0;i<1000;i++)a[i]=(i*7919)%1000; qsort(a,1000,sizeof*a,cmpi))
T(qsort_300, static struct big a[500]; for(int i=0;i<500;i++)a[i].key=(i*7919)%500; qsort(a,500,sizeof*a,cmpi))
T(qsort_r_, static int a[1000]; for(int i=0;i<1000;i++)a[i]=(i*7919)%1000; qsort_r(a,1000,sizeof*a,cmpr,0))
T(gai_dns, struct addrinfo*r; if(!getaddrinfo("nosuch.invalid","80",0,&r)) freeaddrinfo(r))
T(gni_name, struct sockaddr_in s={.sin_family=AF_INET,.sin_port=htons(80)}; s.sin_addr.s_addr=htonl(0x7f000001); getnameinfo((void*)&s,sizeof s,out,100,out+100,100,NI_NUMERICHOST))
struct t { const char *n; void (*f)(void); };
#define E(x) {#x, f_##x},
static const struct t all[] = {
	E(nothing) E(sscanf_d) E(sscanf_f) E(sscanf_f_deep) E(sscanf_Lf) E(sscanf_Lf_deep) E(fscanf_Lf_deep)
	E(swscanf_Lf_deep) E(sscanf_set) E(strtod_s) E(strtod_deep) E(strtold_deep) E(wcstold_deep) E(printf_d)
	E(printf_f) E(printf_f_max) E(printf_f_small) E(printf_Lf) E(printf_Lf_small) E(printf_a) E(printf_pos)
	E(printf_file) E(stderr_printf) E(wprintf_f) E(wprintf_Lf) E(cvt) E(strfmon_) E(fopen_) E(getline_)
	E(popen_) E(system_) E(tmpfile_) E(tmpnam_) E(memstream) E(qsort_) E(malloc_) E(strftime_) E(mktime_)
	E(strptime_) E(getdate_) E(regcomp_) E(regbref) E(glob_) E(fnmatch_) E(realpath_) E(getcwd_) E(getpwnam_)
	E(getpwnam_miss) E(getgrnam_) E(getgrouplist_) E(inet) E(gai_num) E(gai_local) E(gni) E(ghbn)
	E(getservbyname_) E(wordexp_) E(spawn_) E(execvp_) E(scandir_) E(nftw_) E(iconv_) E(iconv_jp) E(crypt_des)
	E(crypt_md5) E(crypt_sha256) E(crypt_sha512) E(crypt_bf) E(syslog_) E(setlocale_) E(math_l) E(math_d)
	E(hsearch_) E(getopt_) E(wcs) E(perror_) E(dlopen_) E(thread_) E(sysconf_) E(ttyname_) E(getlogin_) E(rand_)
	E(strsignal_) E(memmem_) E(putenv_) E(getentropy_) E(nl_) E(sleep_)
};
static const struct t more[] = {
	E(sscanf_s) E(sscanf_many) E(sscanf_Lf_17) E(sscanf_Lf_300) E(sscanf_lf_300) E(fscanf_d) E(swscanf_d)
	E(strtof_s) E(strtold_s) E(strtold_17) E(strtold_hex) E(strtold_300) E(strtod_300) E(strtof_deep) E(wcstod_s)
	E(printf_s) E(printf_e) E(printf_Lg) E(printf_ls) E(asprintf_) E(dprintf_)
	E(qsort_1000) E(qsort_300) E(qsort_r_) E(gai_dns) E(gni_name)
};
/* Each call gets a new stack of 16 KiB above an inaccessible page. */
#define SIZE 16384
static void *run(void *a)
{
	((const struct t *)a)->f();
	return 0;
}
/* The bytes below the start of the thread that a call changed. */
static int measure(const struct t *x)
{
	enum { BIG = 1 << 20 };
	unsigned char *s = mmap(0, BIG, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
	pthread_attr_t a;
	pthread_t t;
	size_t n = 0;
	if (s == MAP_FAILED) return 1;
	memset(s, 0xa5, BIG);
	pthread_attr_init(&a);
	pthread_attr_setstack(&a, s, BIG);
	if (pthread_create(&t, &a, run, (void *)x) || pthread_join(t, 0)) return 2;
	while (s[n] == 0xa5) n++;
	printf("%s %zu\n", x->n, BIG - n);
	return munmap(s, BIG);
}
int main(int argc, char **argv)
{
	(void)argv;
	memset(deep, '1', 19994);
	strcpy(deep + 19994, "e-9000");
	for (int i = 0; i < 20001; i++) wdeep[i] = deep[i];
	setvbuf(stdout, 0, _IONBF, 0);
	if (argc > 1) {
		for (size_t i = 0; i < sizeof all / sizeof *all; i++) if (measure(all + i)) return 3;
		for (size_t i = 0; i < sizeof more / sizeof *more; i++) if (measure(more + i)) return 3;
		return 0;
	}
	for (size_t i = 0; i < sizeof all / sizeof *all; i++) {
		char *s = mmap(0, SIZE + 65536, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
		pthread_attr_t a;
		pthread_t t;
		if (s == MAP_FAILED || mprotect(s + 65536, SIZE, PROT_READ | PROT_WRITE)) return 1;
		pthread_attr_init(&a);
		pthread_attr_setstack(&a, s + 65536, SIZE);
		printf("%s", all[i].n);
		if (pthread_create(&t, &a, run, (void *)&all[i]) || pthread_join(t, 0)) return 2;
		puts(" fits");
		munmap(s, SIZE + 65536);
	}
	return 0;
}
