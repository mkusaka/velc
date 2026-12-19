#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
source "$root/tools/env.sh"
so=$(realpath "$1"); m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cat > "$d/plugin.c" <<'SRC'
#ifdef AMBIGUOUS
extern void _init(void);
void (*lifecycle_fixture_pointer)(void)=_init;
#endif
int lifecycle_fixture_value(void){return 42;}
SRC
cat > "$d/main.c" <<'SRC'
#include <dlfcn.h>
int main(int argc,char **argv){
 if(argc!=3)return 10;
 void *p=dlopen(argv[1],RTLD_NOW|RTLD_LOCAL);
 if(!p)return argv[2][0]=='r'&&dlerror()?0:11;
 if(argv[2][0]=='r')return 12;
 int (*val)(void)=(int(*)(void))dlsym(p,"lifecycle_fixture_value");
 if(!val||val()!=42||dlclose(p))return 13;
 return 0;
}
SRC
for n in plain ambiguous;do
 opts=(); [[ $n != ambiguous ]] || opts=(-DAMBIGUOUS)
 "$m" -O2 -std=c11 -shared -fPIC "${opts[@]}" "-Wl,-soname,lib$n.so,-z,now,-z,relro" "$d/plugin.c" -o "$d/lib$n.so"
done
for image in "$d/libplain.so" "$d/libambiguous.so" "$so";do
 binding=GLOBAL; [[ $image != "$so" ]] || binding=WEAK
 for symbol in _init _fini;do
  case "$symbol" in _init) dynamic_tag=INIT;; _fini) dynamic_tag=FINI;; esac
  addr=$(readelf --dyn-syms -W "$image" | awk -v sym="$symbol" -v binding="$binding" '
   $8==sym && $4=="FUNC" && $5==binding && $6=="DEFAULT" && $7~/^[0-9]+$/ {hit=$2;++n}
   END {if(n!=1)exit 1;print hit}')
  tag=$(readelf -dW "$image" | awk -v tag="($dynamic_tag)" '
   $2==tag {hit=$3;++n} END {if(n!=1)exit 1;print hit}')
  (( 0x$addr != 0 && 0x$addr == tag ))
 done
done
readelf -Wr "$d/libambiguous.so" | grep -E 'R_X86_64_64 .* _init \+ 0' > "$d/reloc"
test "$(wc -l < "$d/reloc")" -eq 1
if readelf -Wr "$d/libplain.so"|grep -E ' _init \+ ';then exit 14;fi
"$m" -O2 -std=c11 -fPIE -pie "-Wl,--dynamic-linker,$d/provider,-z,now,-z,relro" "$d/main.c" -o "$d/app"
before=$(sha256sum "$d/app" "$d/"lib*.so)
for who in pinned owned;do
 provider="$MUSL_SO"; [[ $who = pinned ]]||provider="$so"; ln -sfn "$provider" "$d/provider"
 for n in plain ambiguous;do
  expectation=accept; if [[ $who = owned && $n = ambiguous ]];then expectation=refuse;fi
  timeout 8 env -i LC_ALL=C "$d/app" "$d/lib$n.so" "$expectation"
 done
done
[[ $(sha256sum "$d/app" "$d/"lib*.so) = "$before" ]]
echo 'PASS ordinary GNU plugin; pinned ambiguous lifecycle relocation admitted, owned refuses'
