extern void chain_event(int);
extern int chain_leaf(void);
static int own;
#ifdef CHAIN_MISSING_IMPORT
extern int chain_bad_import(void);
__attribute__((constructor)) static void open_outer(void) { own = chain_bad_import(); chain_event(2); }
#else
__attribute__((constructor)) static void open_outer(void) { own = chain_leaf() + 1; chain_event(2); }
#endif
int chain_outer(void) { return own; }

extern void chain_fini(int);
__attribute__((destructor)) static void close_chain(void) { chain_fini(2); }
