#include <stdlib.h>
static double (*parser)(const char *)=atof;
int main(void){return parser(" -.125e2")!=-12.5;}
