#define _GNU_SOURCE
#include <mntent.h>
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int same(struct mntent *m,const char *fs,const char *dir,const char *ty,const char *op,int freq,int pass){
 return m && !strcmp(m->mnt_fsname,fs) && !strcmp(m->mnt_dir,dir) && !strcmp(m->mnt_type,ty) &&
 !strcmp(m->mnt_opts,op) && m->mnt_freq==freq && m->mnt_passno==pass;
}
int main(void){
 _Static_assert(sizeof(struct mntent)==40 && _Alignof(struct mntent)==8,"LP64");
 FILE *f=fopen("entry-fixture","w");
 K(f && fputs("\n\t# x y z 9 5\nn0 /hint ext4 rw\n",f)>=0 &&
   fputs("fs\\040one /mnt\\011dir ext4 rw,noexec=1,uid=1400,,prefer +2 -3\n",f)>=0 &&
   fputs("a\\\\b\\7c\\000d\\400e\\377f\\777g /t vfat defaults\n",f)>=0 &&
   fputs("lonely\n",f)>=0 && fputs("brk /tail tmpfs size=1 1 0",f)>=0 &&
   fclose(f)==0);
 K((f=setmntent("entry-fixture","r"))!=0);
 struct mntent entry;
 char b[512];char *o;
 K(same(getmntent_r(f,&entry,b,sizeof b),"n0","/hint","ext4","rw",9,5));
 K(same(getmntent_r(f,&entry,b,sizeof b),"fs one","/mnt\tdir","ext4","rw,noexec=1,uid=1400,,prefer",2,-3));
 K(hasmntopt(&entry,"no")==0 && hasmntopt(&entry,"exec")==0);
 o=hasmntopt(&entry,"noexec");K(o==entry.mnt_opts+3 && !strncmp(o,"noexec=1,",9));
 o=hasmntopt(&entry,"uid=1400");K(o && !strncmp(o,"uid=1400,",9));
 o=hasmntopt(&entry,"");K(o && *o==',');
 entry.mnt_opts="rw,a,b=c,";
 K(hasmntopt(&entry,"a,b")==entry.mnt_opts+3);
 K(hasmntopt(&entry,"")==entry.mnt_opts+9);
 K(same(getmntent_r(f,&entry,b,sizeof b),"a\\b\7c\\000d\\400e\377f\377g","/t","vfat","defaults",0,0));
 K(same(getmntent_r(f,&entry,b,sizeof b),"lonely","","","",0,0));
 errno=ERANGE;K(getmntent_r(f,&entry,b,sizeof b)==0 && feof(f) && errno==ERANGE);
 K(endmntent(f)==1 && endmntent(0)==1);
 K((f=fopen("long-fixture","w"))!=0);
 for(unsigned i=0;i<199;i++)K(fputc('x',f)=='x');
 K(fputs(" /p t ro 1 2\nnext / ext4 ro 1 2\n",f)>=0 && fclose(f)==0);
 K((f=setmntent("long-fixture","r"))!=0);
 errno=0;K(getmntent_r(f,&entry,b,12)==0 && errno==ERANGE);
 K(same(getmntent_r(f,&entry,b,sizeof b),"next","/","ext4","ro",1,2));
 K(endmntent(f)==1 && (f=setmntent("long-fixture","r"))!=0);
 struct mntent *one=getmntent(f);
 K(one && strlen(one->mnt_fsname)==199 && strcmp(one->mnt_dir,"/p")==0);
 K(same(getmntent(f),"next","/","ext4","ro",1,2) && endmntent(f)==1);
 K((f=setmntent("write-fixture","w+"))!=0);
 struct mntent a={"s p","/a\\b","tmpfs","ro,uid=9",-4,2};
 K(addmntent(f,&a)==0 && fseek(f,0,SEEK_SET)==0 && fgets(b,sizeof b,f)!=0);
 K(strcmp(b,"s p\t/a\\b\ttmpfs\tro,uid=9\t-4\t2\n")==0 && endmntent(f)==1);
 K((f=setmntent("write-fixture","r"))!=0 && addmntent(f,&a)==1 && endmntent(f)==1);
 K(unlink("entry-fixture")==0 && unlink("long-fixture")==0 && unlink("write-fixture")==0);
 K((f=setmntent("octal-fixture","w+"))!=0);
 for(int w=1,cap=8;w<=3;w++,cap*=8)
  for(int i=0;i<cap;i++)K(fprintf(f,"x\\%0*oZ / v rw\n",w,(unsigned)i)>0);
 K(fseek(f,0,SEEK_SET)==0);
 for(int w=1,cap=8;w<=3;w++,cap*=8){
  for(int i=0;i<cap;i++){
   char expected[16];
   if((i&255)==0)K(snprintf(expected,sizeof expected,"x\\%0*oZ",w,(unsigned)i)>0);
   else { expected[0]='x';expected[1]=(char)i;expected[2]='Z';expected[3]=0; }
   K(same(getmntent_r(f,&entry,b,sizeof b),expected,"/","v","rw",0,0));
  }
 }
 K(getmntent_r(f,&entry,b,sizeof b)==0 && feof(f) && endmntent(f)==1 && unlink("octal-fixture")==0);
 puts("mount text fixtures: 584 octal inputs, optional numbers, ERANGE/EOF, option boundaries, literal append");
 return 80;
}
