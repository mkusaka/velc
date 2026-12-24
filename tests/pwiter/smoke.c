#define _GNU_SOURCE
#include <errno.h>
#include <grp.h>
#include <pwd.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>
#define K(x) do{if(!(x)){fprintf(stderr,"line %d errno %d\n",__LINE__,errno);return 1;}}while(0)
static int make(void){
 FILE *p=fopen("pw-iter.fixture","w");
 FILE *g=fopen("gr-iter.fixture","w");
 K(p && g);
 K(fputs("incomplete\nalice:x:1:2:public:/owned/a:/path/none\n"
         "skip:x:-1:2:bad:/owned/b:/bin/not-used\ntraveler:x:4294967297:4294967298:public:/owned/b:/hyp",p)>=0);
 K(fputs("incomplete\nteam:x:9:alpha,beta\nmissing:x:no:alpha\n"
         "none:x:4294967297:\nmixed:x:10:a,,c,z\n",g)>=0);
 K(fclose(p)==0 && fclose(g)==0);
 return 0;
}
static int pw(struct passwd *p,const char *name,unsigned uid,unsigned gid,const char *shell){
 return p && !strcmp(p->pw_name,name) && !strcmp(p->pw_passwd,"x") && p->pw_uid==uid && p->pw_gid==gid && !strcmp(p->pw_shell,shell);
}
static int gr(struct group *g,const char *name,unsigned gid){
 return g && !strcmp(g->gr_name,name) && !strcmp(g->gr_passwd,"x") && g->gr_gid==gid && g->gr_mem;
}
static int explicit_case(void){
 FILE *p=fopen("pw-iter.fixture","r"),*g=fopen("gr-iter.fixture","r");
 K(p && g);
 errno=ENXIO;
 struct passwd *x=fgetpwent(p);
 K(pw(x,"alice",1,2,"/path/none") && errno==ENXIO);
 K(fgetpwent(p)==x && pw(x,"traveler",1,2,"/hy"));
 errno=ERANGE;K(fgetpwent(p)==0 && feof(p) && errno==ERANGE);
 rewind(p);K(pw(fgetpwent(p),"alice",1,2,"/path/none"));
 struct group *y=fgetgrent(g);
 K(gr(y,"team",9) && !strcmp(y->gr_mem[0],"alpha") && !strcmp(y->gr_mem[1],"beta") && !y->gr_mem[2]);
 K(fgetgrent(g)==y && gr(y,"none",1) && !y->gr_mem[0]);
 K(fgetgrent(g)==y && gr(y,"mixed",10));
 for(int i=0;y->gr_mem[i];i++)printf("<%s>",y->gr_mem[i]);
 puts("");
 errno=ENXIO;K(fgetgrent(g)==0 && feof(g) && errno==ENXIO);
 rewind(g);K(gr(fgetgrent(g),"team",9));
 K(fclose(p)==0 && fclose(g)==0);
 return 0;
}
static int default_case(void){
 setpwent();
 struct passwd *x=getpwent();
 K(pw(x,"alice",1,2,"/path/none"));
 K(getpwnam("traveler")==x && pw(x,"traveler",1,2,"/hy"));
 K(getpwent()==x && pw(x,"traveler",1,2,"/hy"));
 K(getpwent()==0);
 endpwent();K(getpwent()==x && pw(x,"alice",1,2,"/path/none"));setpwent();
 setgrent();
 struct group *y=getgrent();
 K(gr(y,"team",9));
 K(getgrgid(10)==y && gr(y,"mixed",10));
 K(getgrent()==y && gr(y,"none",1));
 K(getgrent()==y && gr(y,"mixed",10));
 K(getgrent()==0);
 endgrent();K(getgrent()==y && gr(y,"team",9));setgrent();
 puts("fixture-only default cursor, reset/end and shared lookup slots");
 return 0;
}
int main(int argc,char **argv){
 K(argc==2 && (!strcmp(argv[1],"--explicit") || !strcmp(argv[1],"--default")));
 K(make()==0 && explicit_case()==0);
 if(!strcmp(argv[1],"--default"))K(default_case()==0);
 K(unlink("pw-iter.fixture")==0 && unlink("gr-iter.fixture")==0);
 puts("native fixture account iteration, EOF, caller owns FILE");
 return 84;
}
