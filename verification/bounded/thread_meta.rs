//! Functions that musl 1.2.6 answers with a constant.
use super::reference_disposition::*;

#[kani::proof]
fn constants() {
    let (p, out, n) = (core::ptr::without_provenance_mut(kani::any()), core::ptr::without_provenance_mut(kani::any()), kani::any());
    assert!(pthread_getconcurrency() == 0);
    assert!(pthread_setconcurrency(n) == if n < 0 { 22 } else if n > 0 { 11 } else { 0 });
    assert!(pthread_mutex_getprioceiling(p, out) == 22 && pthread_mutex_setprioceiling(p.cast(), n, out) == 22);
}
