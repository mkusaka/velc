extern void chain_event(int);
static int live;
__attribute__((constructor)) static void open_leaf(void) { live = 41; chain_event(1); }
int chain_leaf(void) { return live; }

extern void chain_fini(int);
__attribute__((destructor)) static void close_chain(void) { chain_fini(1); }
