// Exercise ABI-neutral integer ranges and explicit C-allocated buffer RAII,
// generation, sorting, move, lower_bound and a formatting-independent report.
#include <algorithm>
#include <array>
#include <charconv>
#include <cstdint>
#include <string_view>
#include <span>
#include <utility>
#include <cstring>
extern "C" long write(int,const void*,unsigned long);
extern "C" void* malloc(unsigned long);
extern "C" void free(void*);
// Linux LP64 only. The application intentionally uses the C allocation interface
// for its buffer; this is not the default libstdc++ vector/exception runtime.
static unsigned lifecycle=0;
struct Lifetime {
 Lifetime(){lifecycle=47; static const char line[]="construct\n"; (void)write(1,line,sizeof line-1);}
 ~Lifetime(){static const char line[]="destroy\n";(void)write(1,line,sizeof line-1);}
};
static Lifetime object;
struct Buffer {
 std::uint32_t *p;
 Buffer():p(static_cast<std::uint32_t*>(malloc(257*sizeof(std::uint32_t)))){}
 Buffer(Buffer&& b) noexcept:p(std::exchange(b.p,nullptr)){}
 ~Buffer(){free(p);}
 Buffer(const Buffer&)=delete;
};
int main(int argc,char **argv){
 if(argc!=3||lifecycle!=47)return 20;
 std::uint32_t state=0;std::string_view seed{argv[1]};
 auto conv=std::from_chars(seed.data(),seed.data()+seed.size(),state);
 if(conv.ec!=std::errc{}||conv.ptr!=seed.data()+seed.size())return 21;
 std::uint32_t key=0;std::string_view input{argv[2]};conv=std::from_chars(input.data(),input.data()+input.size(),key);
 if(conv.ec!=std::errc{}||conv.ptr!=input.data()+input.size())return 22;
 Buffer data;if(!data.p)return 25;
 for(unsigned i=0;i<257;i++){state=1664525U*state+1013904223U;data.p[i]=state%251;}
 Buffer owner=std::move(data);if(data.p)return 26;
 std::span<std::uint32_t,257> moved{owner.p,257};
 std::sort(moved.begin(),moved.end());
 auto lo=std::lower_bound(moved.begin(),moved.end(),key);
 auto hi=std::upper_bound(lo,moved.end(),key);
 std::uint64_t checksum=7;for(auto x:moved)checksum=checksum*127+x;
 std::array<char,128> buf{};char *end=buf.data();
 for(auto x:std::array<std::uint64_t,4>{moved.size(),(std::uint64_t)(lo-moved.begin()),(std::uint64_t)(hi-lo),checksum}){
  auto t=std::to_chars(end,buf.data()+buf.size()-1,x);if(t.ec!=std::errc{})return 23;end=t.ptr;*end++='\n';
 }
 return write(1,buf.data(),end-buf.data())==end-buf.data()?0:24;
}
