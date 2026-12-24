#define _GNU_SOURCE
#include <errno.h>
#include <fcntl.h>
#include <stdio.h>
#include <stdio_ext.h>
#include <stdlib.h>
#include <sys/stat.h>
#include <unistd.h>
#include <wchar.h>

static void ck(int ok,int line) {
    if(!ok){fprintf(stderr,"line %d errno %d\n",line,errno);exit(1);}
}
#define CK(x) ck((x),__LINE__)

static void run(int push) {
    char filename[]="owned-reopen.XXXXXX";
    int regular=mkstemp(filename);
    CK(regular>=0 && write(regular,"Zoo",3)==3);
    struct stat new_inode;
    CK(fstat(regular,&new_inode)==0 && S_ISREG(new_inode.st_mode) && close(regular)==0);
    int ends[2];
    CK(pipe(ends)==0 && write(ends[1],"abc",3)==3 && close(ends[1])==0);
    FILE *f=fdopen(ends[0],"r");
    CK(f && fgetc(f)=='a' && __freadahead(f)==2);
    size_t before=__freadahead(f);
    if(push)CK(ungetc('!',f)=='!' && __freadahead(f)==3);
    errno=61;
    FILE *again=freopen(filename,"r",f);
    int reopen_errno=errno;
    if(again) {
        CK(again==f);
        int live=fileno(again);
        struct stat after;
        CK(fstat(live,&after)==0);
        int same_inode=after.st_dev==new_inode.st_dev && after.st_ino==new_inode.st_ino;
        size_t ahead=__freadahead(again);
        int oriented=fwide(again,0);
        int c=fgetc(again);
        int content=c=='Z' && fgetc(again)=='o' && fgetc(again)=='o' && fgetc(again)==EOF;
        printf("push=%d read_ahead_before=%zu success=1 reopen_errno=%d fd_preserved=%d inode_match=%d read_ahead_after=%zu orientation=%d first=%d content=%d\n",
            push,before,reopen_errno,live==ends[0],same_inode,ahead,oriented,c,content);
        CK(live==ends[0] && same_inode && ahead==0 && oriented==0 && content && fclose(again)==0);
    } else {
        errno=0;
        int status=fcntl(ends[0],F_GETFD);
        int fd_errno=errno;
        printf("push=%d read_ahead_before=%zu success=0 reopen_errno=%d old_fd_status=%d old_fd_errno=%d inode_match=na first=na\n",
            push,before,reopen_errno,status,fd_errno);
        CK(status==-1 && fd_errno==EBADF);
    }
    CK(unlink(filename)==0);
}
int main(void) {
    run(0);
    run(1);
    CK(fflush(stdout)==0);
    return 0;
}
