#include <stdio.h>
const char *const text[]={"ordinary RELRO tail","extra argument"};
int main(int argc,char **argv)
{
    (void)argv;
    return puts(text[argc>1])<0;
}
