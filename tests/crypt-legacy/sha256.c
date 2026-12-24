#include <errno.h>
#include <stdio.h>
#include <string.h>
extern char *__crypt_sha256(const char *, const char *, char *);
static int one(const char *key,const char *setting) {
    unsigned char out[144];
    memset(out,0xa7,sizeof out);
    errno=29;
    char *p=__crypt_sha256(key,setting,(char *)out+8);
    int err=errno;
    if(p!=(char*)out+8 && (!p || strcmp(p,"*"))) return 1;
    printf("%d %d %s ",p==(char*)out+8,err,p);
    for(unsigned i=0;i<sizeof out;i++) printf("%02x",(unsigned)out[i]);
    puts("");
    return 0;
}
int main(void) {
    char longkey[258]; memset(longkey,'P',sizeof longkey);
    longkey[255]=longkey[256]=longkey[257]=0;
    const char high[] = "public\x80\xff", wide[] = "$5$rounds=1000$\x80salt";
    const char *settings[]={
        "", "$6$saltsalt","$5$saltsalt","$5$","$5$$hash",
        "$5$rounds=0999$salt","$5$rounds=1000$","$5$rounds=1001$salt",
        "$5$rounds=00001000$salt","$5$rounds=1000$salt$trailer",
        "$5$rounds=0$salt","$5$rounds=10000000$salt",
        "$5$rounds=+1000$salt","$5$rounds=1000","$5$rounds=$salt",
        "$5$rounds=1000x$salt","$5$rounds=18446744073709551615$s",
        "$5$rounds=18446744073709551616$s","$5$rounds=18446744073709551616x",
        "$5$colon:salt", "$5$new\nline","$5$rounds=1000$1234567890123456:ignored",
        "$5$rounds=1000$123456789012345678xx",wide,
        "$5$rounds=000000000000000000000000000000000000000000000000000000000001000$s"
    };
    for(unsigned i=0;i<sizeof settings/sizeof *settings;i++) {
        if(one("public synthetic",settings[i])) return 1;
        if(one(high,settings[i])) return 2;
        if(one("",settings[i])) return 3;
    }
    if(one(longkey,"$5$rounds=1000$s")) return 4;
    longkey[255]='P';
    if(one(longkey,"$5$rounds=1000$s")) return 5;
    longkey[256]='P';
    if(one(longkey,"$5$rounds=1000$s")) return 6;
    return 0;
}
