// An object without any code that runs at load time, with each kind of table.
#include <string.h>
extern char **environ;
static int own[4] = {1, 2, 3, 4};
int *local_pointer = &own[2];
char ***imported_data = &environ;
size_t (*imported_code)(const char *) = strlen;
char zeroed[9000];
int answer(const char *s) { return (int)strlen(s) + *local_pointer + (environ != 0); }
