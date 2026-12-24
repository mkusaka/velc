#include <stdlib.h>
// This module has an ordinary unsatisfied application import: both
// runtimes must reject the load before either constructor or publication.
extern int nonexistent_program_counter;
int *candidate_counter = &nonexistent_program_counter;
__attribute__((constructor)) static void must_not_run(void) { _Exit(87); }
