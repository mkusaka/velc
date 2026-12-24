#include <string.h>
#include <unistd.h>
int main(int argc,char **argv)
{
    static const char frame[]="owned frame\n";
    if (argc!=2 || strcmp(argv[0],"fixture-command") || strcmp(argv[1],"emit"))
        return 90;
    return write(1,frame,sizeof frame-1)==sizeof frame-1 ? 0 : 91;
}
