#define _GNU_SOURCE
#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <time.h>
static unsigned count;
static uint32_t rng;
static unsigned key(const void*p) { uint32_t u;memcpy(&u,p,4);return u; }
static int cmp(const void*a,const void*b){unsigned x=key(a),y=key(b);++count;return(x>y)-(x<y);}
static int cmp_r(const void*a,const void*b,void*tag){ if(*(unsigned*)tag!=0x1432u)abort();return cmp(a,b);}
static unsigned next(void){rng^=rng<<13;rng^=rng>>17;rng^=rng<<5;return rng;}
static uint64_t ticks(void){struct timespec t;if(clock_gettime(CLOCK_MONOTONIC,&t))abort();return (uint64_t)t.tv_sec*1000000000u+t.tv_nsec;}
static void swap(uint8_t*b,unsigned i,unsigned j,unsigned w){for(unsigned k=0;k<w;k++){unsigned char z=b[i*w+k];b[i*w+k]=b[j*w+k];b[j*w+k]=z;}}
int main(int ac,char**av){
 if(ac!=6)return 2;
 unsigned n=atoi(av[1]),w=atoi(av[2]),mode=atoi(av[3]),rounds=atoi(av[4]),reentrant=atoi(av[5]);if(n<8||n>65536||w<4||w>128||mode>11||rounds<1||rounds>8192||n*w*(uint64_t)rounds>64000000)return 3;
 size_t size=n*w;uint8_t*ref=malloc(size),*src=malloc(size),*buf=malloc(size*rounds+2);
 if(!ref||!src||!buf)abort();
 for(unsigned i=0;i<n;++i){memcpy(ref+i*w,&i,4);for(unsigned j=4;j<w;++j)ref[i*w+j]=(uint8_t)(i*17+j);}
 memcpy(src,ref,size);rng=0xbeef7661u;
 if(mode==1)for(unsigned i=0;i<n/2;i++) swap(src,i,n-1-i,w);
 if(mode==2)for(unsigned i=n-1;i;i--)swap(src,i,next()%(i+1),w);
 if(mode==3)swap(src,n/2,n/2+1,w);
 if(mode==4||mode==5||mode==6){unsigned k=mode==4?16:mode==5?64:65;for(unsigned i=0;i<k;i++){unsigned a=(8+i*((n-9)/(k+1)))%(n-1);swap(src,a,a+1,w);}}
 if(mode==7){unsigned j=n/2;for(unsigned i=0;i<7;i++)swap(src,j+i,j+i+1,w);}
 if(mode==8)swap(src,0,1,w);
 if(mode==9){for(unsigned i=0;i<n;i++)swap(src,i,next()%n,w);}
 if(mode==10){for(unsigned i=3*n/4;i>n/2;--i)swap(src,i-1,i,w);}
 if(mode==11){for(unsigned i=n/8;i+1<n;i+=2)swap(src,i,i+1,w);}
 memset(buf,0xa5,size*rounds+2);for(unsigned j=0;j<rounds;j++)memcpy(buf+1+j*size,src,size);
 unsigned tag=0x1432u;count=0;uint64_t t=ticks();
 for(unsigned j=0;j<rounds;j++){void*b=buf+1+j*size;if(reentrant)qsort_r(b,n,w,cmp_r,&tag);else qsort(b,n,w,cmp);}
 uint64_t ns=ticks()-t;if(buf[0]!=0xa5||buf[1+rounds*size]!=0xa5)abort();
 uint64_t h=1469598103934665603ULL;for(unsigned j=0;j<rounds;j++){
 if(memcmp(buf+1+j*size,ref,size))abort();
 for(unsigned k=0;k<size;k++){h^=buf[1+j*size+k];h*=1099511628211ULL;}}
 printf("%llu %u %llx\n",(unsigned long long)ns,count,(unsigned long long)h);
 free(buf);free(src);free(ref);return 0;
}
