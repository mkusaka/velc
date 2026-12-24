#define _GNU_SOURCE
#include <errno.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
struct cookie { unsigned char data[128]; off_t pos,len; int checks,reads,writes,seeks,closed,bad_read,bad_write,bad_close; size_t read_max; };
static void ck(int ok,const char *s) {if(!ok){fprintf(stderr,"cookie %s errno %d\n",s,errno);_Exit(31);}}
static ssize_t rd(void *v,char *p,size_t n){
 struct cookie *c=v;c->reads++;
 if(c->bad_read){errno=EIO;return -1;}
 if(c->pos>=c->len)return 0;
 size_t avail=(size_t)(c->len-c->pos);
 if(n>avail)n=avail;
 if(c->read_max&&n>c->read_max)n=c->read_max;
 memcpy(p,c->data+c->pos,n);c->pos+=(off_t)n;return (ssize_t)n;
}
static ssize_t wr(void *v,const char *p,size_t n){
 struct cookie *c=v;
 if(!n)return 0; /* intentionally does not treat stock zero-length callback housekeeping as data */
 c->writes++;
 if(c->bad_write){errno=ENOSPC;return -1;}
 if(c->pos>128||n>128-(size_t)c->pos){errno=EFBIG;return -1;}
 memcpy(c->data+c->pos,p,n);c->pos+=(off_t)n;if(c->pos>c->len)c->len=c->pos;
 return (ssize_t)n;
}
static int sk(void *v,off_t *off,int whence){
 struct cookie *c=v;c->seeks++;
 if(whence==SEEK_CUR)*off+=c->pos;
 else if(whence==SEEK_END)*off+=c->len;
 if(*off<0){errno=EINVAL;return -1;}
 c->pos=*off;return 0;
}
static int close_cb(void *v) {
 struct cookie *c=v;c->closed++;
 if(c->bad_close){errno=EACCES;return -2;}
 return 0;
}
static const cookie_io_functions_t io={rd,wr,sk,close_cb};
int main(void){
 struct cookie c={.data="abcdefghijk",.len=11};
 errno=0;ck(fopencookie(&c,"invalid",io)==NULL&&errno==EINVAL,"invalid mode");
 FILE *f=fopencookie(&c,"r+",io);ck(f!=NULL,"open update");
 errno=0;ck(fileno(f)==-1&&errno==EBADF,"no descriptor");
 unsigned char b[16]={0};
 ck(fread(b,1,3,f)==3&&memcmp(b,"abc",3)==0,"buffered read");
 ck(c.pos==11&&c.reads==2&&ftello(f)==3,"default lookahead and logical cursor");
 ck(ungetc('Z',f)=='Z'&&fgetc(f)=='Z'&&fgetc(f)=='d',"pushback");
 ck(ftello(f)==4&&fseeko(f,5,SEEK_SET)==0,"seek physical cursor");
 ck(fwrite("XY",1,2,f)==2&&c.writes==0&&ftello(f)==7,"buffered write");
 ck(fflush(f)==0&&c.writes==1&&memcmp(c.data,"abcdeXYhijk",11)==0,"flush");
 ck(fseeko(f,(off_t)1<<40,SEEK_SET)==0&&ftello(f)==((off_t)1<<40),"64-bit seek");
 ck(fseeko(f,9,SEEK_SET)==0&&fread(b,1,8,f)==2&&memcmp(b,"jk",2)==0&&!!feof(f)&&!ferror(f),"sticky eof");
 ck(fclose(f)==0&&c.closed==1,"close exactly once");
 printf("buffered data %.*s close %d\n",11,c.data,c.closed);

 struct cookie u={.data="abcdef",.len=6,.read_max=2};
 f=fopencookie(&u,"r+",io);
 ck(f&&setvbuf(f,NULL,_IONBF,0)==0,"unbuffered");
 ck(fread(b,1,5,f)==5&&u.reads==3&&memcmp(b,"abcde",5)==0,"short callback progress");
 u.bad_read=1;errno=0;
 ck(fread(b,1,1,f)==0&&errno==EIO&&!!ferror(f)&&!feof(f),"callback read error");
 clearerr(f);u.bad_read=0;
 ck(fwrite("K",1,1,f)==1&&u.writes==1,"unbuffered write");
 u.bad_write=1;errno=0;
 ck(fwrite("Z",1,1,f)==0&&errno==ENOSPC&&!!ferror(f),"callback write error");
 u.bad_close=1;errno=0;
 ck(fclose(f)==-2&&errno==EACCES&&u.closed==1,"close result");
 printf("unbuffered calls %d %d %d\n",u.reads,u.writes,u.closed);

 struct cookie s={.data="abc",.len=3};
 cookie_io_functions_t sf={rd,0,0,close_cb};
 f=fopencookie(&s,"r",sf);ck(f&&fgetc(f)=='a',"nonseekable buffer");
 errno=0;ck(ftello(f)==-1&&errno==ENOTSUP,"no seek callback");
 errno=0;ck(fflush(f)==0&&errno==ENOTSUP&&fgetc(f)==EOF,"nonseek flush");
 ck(fclose(f)==0&&s.closed==1,"close read-only");
 f=fopencookie(&s,"w",(cookie_io_functions_t){0,0,0,0});
 ck(f&&setvbuf(f,NULL,_IONBF,0)==0&&fputs("null writer",f)>=0&&fclose(f)==0,"null writer pinned behavior");
 puts("missing seek and callbacks");
 return 0;
}
