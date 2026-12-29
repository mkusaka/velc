// Keep the pointer-writing macro apart from plain entries checked by contracts.py.
macro_rules! quotient_entry {
    ($name:ident, $t:ty, $inner:ident) => {
        /// # Safety
        /// The caller must supply a pointer writable for one C int.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn $name(x: $t, y: $t, q: *mut i32) -> $t {
            unsafe { q.write_volatile(0) };
            let (f, i) = velc_math::remquo::$inner(x, y);
            unsafe { q.write(i) };
            f
        }
    };
}
