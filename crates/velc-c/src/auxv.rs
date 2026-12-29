#[cfg(not(test))]
core::arch::global_asm!(".weak getauxval", ".set getauxval, __getauxval");

#[cfg_attr(not(test), unsafe(no_mangle))]
pub extern "C" fn __getauxval(key: usize) -> usize {
    velc_base::auxv::getauxval(key)
}
