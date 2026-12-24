local function facts(n) if n==0 then return 1 end return n*facts(n-1) end
assert(facts(10)==3628800)
local mt={__call=function(t,i) return t[i]*t[i] end}
local t=setmetatable({3,5,11},mt);assert(t(2)==25)
local n=0;local co=coroutine.create(function()for i=1,100 do coroutine.yield(i*i) end end)
for i=1,100 do local ok,v=coroutine.resume(co);assert(ok);n=n+v end
assert(n==338350)
local code=string.dump(function(x)return x*2+1 end,true);assert(assert(load(code))(20)==41)
local s=utf8.char(0x20ac,0x1f600);assert(utf8.len(s)==2);local a,b=utf8.codepoint(s,1,-1);assert(a==0x20ac and b==0x1f600)
local expected=0;for i=1,10000 do local x={i,i+1};expected=expected+x[2]-x[1] end
collectgarbage("collect");assert(expected==10000)
print(string.format("Lua %d factorial %d coroutine %d collections %d",54,facts(10),n,expected))
local a={};for i=1,1024 do a[i]=1025-i end
table.sort(a);local sum=0;for i,v in ipairs(a) do assert(i==v);sum=sum+v end
assert(sum==524800 and table.concat({table.unpack(a,1,3)},",")=="1,2,3")
assert(os.date("!%Y-%m-%d",0)=="1970-01-01" and os.difftime(25,10)==15 and os.clock()>=0)
local path="owned-lua-fixture.bin"
local f=assert(io.open(path,"w+b"));assert(f:write("a\0b"));assert(f:seek("set",0)==0)
assert(f:read("*a")=="a\0b");assert(f:close());assert(os.remove(path))
print("table io os native: 1024/524800 and private file round trip")
