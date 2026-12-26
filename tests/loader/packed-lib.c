// Pointers that no linker can align: with packed relative relocations their
// places are no multiples of eight.
struct __attribute__((packed, aligned(2))) Entry { short tag; int *place; };
static int numbers[2] = {40, 2};
struct Entry entries[2] = {{1, numbers}, {2, numbers + 1}};
int *aligned = numbers;

int sum(void) { return *entries[0].place + *entries[1].place + (aligned == numbers); }
