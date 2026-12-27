/* The text is in a buffer until exit. A library that loses the flush prints nothing and ends with 0. */
#include <stdio.h>
int main(void) { printf("%s %d", "text", 7); return 0; }
