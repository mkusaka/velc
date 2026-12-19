#include <stdatomic.h>
struct pair { unsigned long lo, hi; };
static _Atomic(struct pair) wide;
int main(void) {
    struct pair value={12,78};
    atomic_store_explicit(&wide,value,memory_order_seq_cst);
    value=atomic_load_explicit(&wide,memory_order_seq_cst);
    return value.lo!=12 || value.hi!=78;
}
