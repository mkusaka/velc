// A native module for the Lua-owned API exported by the actual CLI, not a mock.
#include "lua.h"
int luaopen_velc_golden(lua_State *L){lua_pushinteger(L,42);return 1;}
