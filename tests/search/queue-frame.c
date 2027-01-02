#define _GNU_SOURCE
#include <errno.h>
#include <search.h>
#include <stdio.h>

struct link {
    struct link *next;
    struct link *prev;
    unsigned payload;
};

static int check(struct link *const *order, unsigned n, int ring)
{
    for (unsigned i = 0; i < n; ++i) {
        if (order[i]->prev != (i ? order[i-1] : ring ? order[n-1] : NULL)) return 0;
        if (order[i]->next != (i+1 < n ? order[i+1] : ring ? order[0] : NULL)) return 0;
    }
    return 1;
}

int main(void)
{
    unsigned cases = 0;
    for (int ring = 0; ring <= 1; ++ring) {
        for (unsigned n = 1; n <= 4; ++n) {
            for (unsigned k = 0; k < n; ++k) {
                struct link items[5];
                struct link *order[5];
                errno = 77;
                for (unsigned i = 0; i <= n; ++i) {
                    items[i].payload = i+5;
                    order[i] = &items[i];
                }
                if (ring) items[0].next = items[0].prev = &items[0];
                else insque(&items[0], NULL);
                for (unsigned i = 1; i < n; ++i) insque(&items[i], &items[i-1]);
                if (!check(order, n, ring)) return 1;
                insque(&items[n], &items[k]);
                for (unsigned i = n; i > k+1; --i) order[i] = order[i-1];
                order[k+1] = &items[n];
                if (!check(order, n+1, ring)) return 2;
                struct link *old_next = items[k].next, *old_prev = items[k].prev;
                remque(&items[k]);
                for (unsigned i = k; i < n; ++i) order[i] = order[i+1];
                if (!check(order, n, ring)) return 3;
                if (items[k].next != old_next || items[k].prev != old_prev) return 4;
                for (unsigned i = 0; i <= n; ++i) if (items[i].payload != i+5) return 5;
                if (errno != 77) return 6;
                ++cases;
            }
        }
    }
    struct link single = { &single, &single, 11 };
    remque(&single);
    if (single.next != &single || single.prev != &single || single.payload != 11) return 7;
    printf("PASS insque/remque: %u ordered linear and circular edits\n", cases+1);
    return 0;
}
