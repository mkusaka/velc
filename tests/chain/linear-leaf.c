/* Same source, instantiated as private local test DSOs numbered 0..8. */
#define JOIN_(s,n) s##n
#define JOIN(s,n) JOIN_(s,n)
extern void record_init(int); extern void record_fini(int);
#if LEVEL > 0
extern int JOIN(level_value_,PREV)(void);
extern int level_value_0(void);
#endif
static int value;
__attribute__((constructor)) static void init(void){
#if LEVEL == 0
 value=3;
#else
 value=JOIN(level_value_,PREV)()+level_value_0()+1;
#endif
 record_init(LEVEL);
}
__attribute__((destructor)) static void fini(void){record_fini(LEVEL);}
int JOIN(level_value_,LEVEL)(void){return value;}
