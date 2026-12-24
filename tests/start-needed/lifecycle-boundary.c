// Two ordinary C additions to the existing startup leaf, each built
// separately. No state, callbacks or inputs are needed by these definitions.
#if defined(VELC_FIXTURE_DUPLICATE)
#include <limits.h>
#include <stdlib.h>
int abs(int x) {
    return x == INT_MIN ? INT_MIN : x < 0 ? -x : x;
}
#elif defined(VELC_FIXTURE_ALTERNATE_INIT)
__attribute__((visibility("hidden"))) void leaf_alternate_init(void) {}
#else
#error select a fixture
#endif
