"""Observable effects of the clause-free stdio argument wrappers."""

ROWS = {
    ("velc-stdio", "arguments", "int"): (
        "", "r == Ok(expected as i32) && fields(&args) == after",
        "self.0.int()", "self.0.int().map(|x| x ^ 1)"),
    ("velc-stdio", "arguments", "word"): (
        "", "r == Ok(expected) && fields(&args) == after",
        "self.0.word()", "self.0.word().map(|x| x ^ 1)"),
    ("velc-stdio", "arguments", "pointer"): (
        "", "r == Ok(expected) && fields(&args) == after",
        "self.0.pointer()", "self.0.pointer().map(|_| core::ptr::null())"),
    ("velc-stdio", "arguments", "double_bits"): (
        "", "r == Ok(expected) && fields(&args) == after",
        "self.0.double_bits()", "self.0.double_bits().map(|x| x ^ 1)"),
    ("velc-stdio", "arguments", "long_double_bits"): (
        "", "r == expected && fields(&args) == after",
        "self.0.long_double_bits()", "{ let (sig, head) = self.0.long_double_bits(); (sig, head ^ 1) }"),
    ("velc-stdio", "arguments", "again"): (
        "", "fields(&args) == before && fields(&copy) == before",
        "Self(self.0)", "{ let mut other = Self(self.0); let _ = unsafe { other.word() }; other }"),
}
