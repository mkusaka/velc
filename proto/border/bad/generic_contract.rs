pub fn f<T: Size>(a: T, b: T) -> (r: T) ensures r == a { larger(a, b) }
