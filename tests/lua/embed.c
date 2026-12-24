#include <lua.h>
#include <lauxlib.h>
#include <lualib.h>
#include <stdio.h>
static void lib(lua_State *l,const char *name,lua_CFunction f){luaL_requiref(l,name,f,1);lua_pop(l,1);}
int main(int ac,char **av){
 if(ac!=2)return 1;
 lua_State *l=luaL_newstate();if(!l)return 2;
 lib(l,"_G",luaopen_base);lib(l,"package",luaopen_package);lib(l,"debug",luaopen_debug);
 lib(l,"table",luaopen_table);lib(l,"os",luaopen_os);lib(l,"io",luaopen_io);
 lib(l,"coroutine",luaopen_coroutine);lib(l,"string",luaopen_string);lib(l,"utf8",luaopen_utf8);
 int stat=luaL_loadfile(l,av[1]);if(!stat) stat=lua_pcall(l,0,0,0);
 if(stat){fprintf(stderr,"%s\n",lua_tostring(l,-1));lua_close(l);return 3;}
 lua_close(l);return 0;
}
