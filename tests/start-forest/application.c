#define _GNU_SOURCE
#include <sqlite3.h>
#include <zlib.h>
#include <dlfcn.h>
#include <sys/stat.h>
#include <stdio.h>
#include <string.h>
#include <stdlib.h>
static unsigned char input[8192],compressed[16384];static int all(int rc){return rc==SQLITE_OK;}
static int same_owner(void *f,const char *path){
 Dl_info i;struct stat a,b;return dladdr(f,&i)&&!stat(i.dli_fname,&a)&&!stat(path,&b)&&a.st_dev==b.st_dev&&a.st_ino==b.st_ino;
}
int main(int ac,char**av){
 if(ac!=3||!same_owner((void *)sqlite3_open,av[1])||!same_owner((void *)compress2,av[2]))return 1;
 sqlite3 *db=NULL;sqlite3_stmt *s=NULL;unsigned char got[8192];
 if(!all(sqlite3_open(":memory:",&db)) || !all(sqlite3_exec(db,"create table data(i integer primary key,p blob not null); begin",0,0,0)))return 2;
 if(!all(sqlite3_prepare_v2(db,"insert into data values(?,?)",-1,&s,0)))return 3;
 for(unsigned n=1;n<49;n++){
  for(unsigned i=0;i<sizeof input;i++)input[i]=(unsigned char)(i*13u+n*(i>>5));
  unsigned long len=sizeof compressed;
  if(compress2(compressed,&len,input,sizeof input,6)!=Z_OK||!all(sqlite3_bind_int(s,1,(int)n))||
     !all(sqlite3_bind_blob(s,2,compressed,(int)len,SQLITE_TRANSIENT))||sqlite3_step(s)!=SQLITE_DONE||!all(sqlite3_reset(s)))return 4;
 }
 if(!all(sqlite3_finalize(s))||!all(sqlite3_exec(db,"commit",0,0,0))||!all(sqlite3_prepare_v2(db,"select i,p from data order by i",-1,&s,0)))return 5;
 unsigned n=0;unsigned long digest=0;int rc;
 while((rc=sqlite3_step(s))==SQLITE_ROW){
  ++n;if(sqlite3_column_int(s,0)!=(int)n)return 6;
  unsigned long len=sizeof got;
  if(uncompress(got,&len,sqlite3_column_blob(s,1),(unsigned)sqlite3_column_bytes(s,1))!=Z_OK||len!=sizeof got)return 7;
  for(unsigned i=0;i<len;i++)if(got[i]!=(unsigned char)(i*13u+n*(i>>5)))return 8;
  digest=crc32(digest,got,sizeof got);
 }
 if(rc!=SQLITE_DONE||n!=48||!all(sqlite3_finalize(s))||!all(sqlite3_close(db)))return 9;
 printf("%d %s %u %08lx\n",sqlite3_libversion_number(),zlibVersion(),n,digest);return 0;
}
