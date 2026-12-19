#if defined(COLLIDE)
_Thread_local int cross_init=63;
#else
extern _Thread_local int cross_init;
#endif
extern _Thread_local int cross_zero;
extern int *provided(unsigned);
extern int provided_ready(void);
int *supplied(unsigned i){return provided(i);}
static int init_ok;
#ifdef OWNTLS
static _Thread_local volatile int own=71;
#endif
int *imported(unsigned i){return i?&cross_zero:&cross_init;}
int check_pair(int main_thread,int stamp) {
#ifdef OWNTLS
    if(own!=71)return 1;
    own=stamp;
#endif
    if(*imported(0)!=17 || *imported(1)!=(main_thread?43:0))return 2;
    if(imported(0)!=provided(0) || imported(1)!=provided(1) || imported(0)==imported(1))return 3;
    *imported(0)=stamp; *imported(1)=stamp+1;
    return 0;
}
__attribute__((constructor)) static void setup(void) {
#ifdef COLLIDE
    init_ok=provided_ready() && cross_init==63 && cross_zero==29;
#else
    init_ok=provided_ready() && cross_init==17 && cross_zero==29
        && imported(0)==provided(0) && imported(1)==provided(1);
#endif
    cross_zero=43;
}
int consumer_ready(void){return init_ok;}
