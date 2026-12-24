extern "C" long write(int, const void *, __SIZE_TYPE__);
extern "C" void _Exit(int);
static volatile int state;
struct Object {
    Object() {
        if (state != 0) _Exit(60);
        state = 1;
    }
    ~Object() {
        if (state != 2) _Exit(61);
        if (write(1, "cpp dtor\n", 9) != 9) _Exit(62);
    }
};
static Object instance;
int main() {
    if (state != 1) return 63;
    state = 2;
    return 24;
}
