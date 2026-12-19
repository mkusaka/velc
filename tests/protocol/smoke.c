#include <errno.h>
#include <netdb.h>
#include <stdio.h>
#include <string.h>

#define REQ(x) do {if(!(x)){fprintf(stderr,"protocol line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static const char *names[]={"ip","icmp","igmp","ggp","ipencap","st","tcp","egp","pup","udp","hmp","xns-idp","rdp","iso-tp4","xtp","ddp","idpr-cmtp","ipv6","ipv6-route","ipv6-frag","idrp","rsvp","gre","esp","ah","skip","ipv6-icmp","ipv6-nonxt","ipv6-opts","rspf","vmtp","ospf","ipip","encap","pim","raw"};
static const int ids[]={0,1,2,3,4,5,6,8,12,17,20,22,27,29,36,37,38,41,43,44,45,46,47,50,51,57,58,59,60,73,81,89,94,98,103,255};
#define N (sizeof ids/sizeof *ids)
static int matches(const struct protoent *p,unsigned idx)
{
    return p && idx<N && p->p_name && !strcmp(p->p_name,names[idx]) &&
        p->p_proto==ids[idx] && p->p_aliases && !p->p_aliases[0];
}
int main(void)
{
    errno=71;
    struct protoent *base=getprotoent();
    REQ(matches(base,0) && errno==71);
    for(unsigned i=1;i<N;i++) {
        struct protoent *p=getprotoent();
        REQ(p==base && matches(p,i) && errno==71);
    }
    REQ(!getprotoent() && !getprotoent() && matches(base,N-1));
    for(unsigned i=0;i<N;i++) {
        struct protoent *p=getprotobyname(names[i]);
        REQ(p==base && matches(p,i) && errno==71);
        p=getprotoent();
        if(i+1==N) REQ(!p);
        else REQ(matches(p,i+1) && p==base);
        p=getprotobynumber(ids[i]);
        REQ(matches(p,i) && p==base && errno==71);
    }
    for(int q=-1;q<=256;q++) {
        unsigned at=0;
        while(at<N && ids[at]!=q)at++;
        if(at<N) REQ(matches(getprotobynumber(q),at));
        else REQ(!getprotobynumber(q) && !getprotoent() && matches(base,N-1));
    }
    static const char *missing[]={"","TCP","6","ip ","ipv6-icmp\200","ipenc","rawish","ipv6-\360\240"," udp"};
    for(unsigned m=0;m<sizeof missing/sizeof *missing;m++) {
        REQ(!getprotobyname(missing[m]) && !getprotoent() && matches(base,N-1));
        setprotoent((int)m-5);
        REQ(matches(getprotoent(),0) && matches(getprotoent(),1));
        endprotoent();
        REQ(matches(getprotoent(),0));
    }
    REQ(errno==71);
    puts("native protocol: whole table, cursor, static result, numeric and miss cases passed");
    return 96;
}
