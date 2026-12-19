#include <arpa/nameser.h>
#include <resolv.h>
int main(void){
    static const unsigned char packet[]={3,'o','n','e',0,3,'t','w','o',0xc0,0};
    char d[20];
    int r=dn_expand(packet,packet+sizeof packet,packet+5,d,sizeof d);
    if(r!=6 || dn_skipname(packet+5,packet+sizeof packet)!=6)return 1;
    if(d[0]!='t'||d[3]!='.'||d[4]!='o'||d[7]!=0)return 2;
    return ns_name_uncompress(packet,packet+sizeof packet,packet+5,d,sizeof d)!=6;
}
