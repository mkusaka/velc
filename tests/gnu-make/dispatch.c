#include <string.h>
#include <unistd.h>
int main(int n,char **v,char **e){char *const a[]={"./helper",0};if(n!=3||strcmp(v[1],"-c")||strcmp(v[2],"./helper"))return 99;execve(a[0],a,e);return 98;}
