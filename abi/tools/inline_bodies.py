"""Project-written bodies for the inline functions of the public headers.

The generator takes only the signature of an inline function from the interface
facts. A function without an entry here is an error.
"""

_ordered = "__x == __x && __y == __y && "


def _port_in(suffix, kind):
    return (f"    unsigned {kind} __val;\n"
            f'    __asm__ volatile ("in{suffix} %1, %0" : "=a" (__val) : "Nd" (__port));\n'
            "    return __val;")


def _port_out(suffix):
    return f'    __asm__ volatile ("out{suffix} %0, %1" : : "a" (__val), "Nd" (__port));'


def _port_string(instruction, register):
    # The ABI already guarantees a clear direction flag at every call.
    return (f'    __asm__ volatile ("rep {instruction}" : "+{register}" (__buf), "+c" (__n)'
            ' : "d" (__port) : "memory");')


BODIES = {
    "__isspace": "    return _c == ' ' || (_c >= '\\t' && _c <= '\\r');",
    "__FLOAT_BITS": "    union { float __value; unsigned __bits; } __u = { __f };\n    return __u.__bits;",
    "__DOUBLE_BITS": "    union { double __value; unsigned long long __bits; } __u = { __f };\n    return __u.__bits;",
}
for _name in ("__bswap16", "__bswap_16"):
    BODIES[_name] = "    return (uint16_t)((__x << 8) | (__x >> 8));"
for _name in ("__bswap32", "__bswap_32"):
    BODIES[_name] = ("    return (__x << 24) | ((__x & 0xff00) << 8) | ((__x >> 8) & 0xff00) | (__x >> 24);")
for _name, _half in (("__bswap64", "__bswap32"), ("__bswap_64", "__bswap_32")):
    BODIES[_name] = (f"    return ((uint64_t){_half}((uint32_t)__x) << 32) | {_half}((uint32_t)(__x >> 32));")
# The self-comparisons are quiet, so a NaN operand raises no exception.
for _name, _test in (("__isless", "__x < __y"), ("__islessequal", "__x <= __y"), ("__isgreater", "__x > __y"),
                     ("__isgreaterequal", "__x >= __y"), ("__islessgreater", "(__x < __y || __x > __y)")):
    for _suffix in ("", "f", "l"):
        BODIES[_name + _suffix] = f"    return {_ordered}{_test};"
for _name, _operator in (("AND", "&"), ("OR", "|"), ("XOR", "^")):
    BODIES[f"__CPU_{_name}_S"] = (
        "    const unsigned long *__a = (const unsigned long *)__src1, *__b = (const unsigned long *)__src2;\n"
        "    unsigned long *__out = (unsigned long *)__dest;\n"
        "    size_t __i;\n"
        f"    for (__i = 0; __i < __size / sizeof *__out; __i++) __out[__i] = __a[__i] {_operator} __b[__i];")
for _suffix, _kind in (("b", "char"), ("w", "short"), ("l", "int")):
    BODIES[f"in{_suffix}"] = _port_in(_suffix, _kind)
    BODIES[f"out{_suffix}"] = _port_out(_suffix)
    BODIES[f"ins{_suffix}"] = _port_string(f"ins{_suffix}", "D")
    BODIES[f"outs{_suffix}"] = _port_string(f"outs{_suffix}", "S")
