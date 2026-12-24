unsigned long __real___getauxval(unsigned long k);
unsigned long __wrap___getauxval(unsigned long k){
 return k==23?1:__real___getauxval(k);
}
