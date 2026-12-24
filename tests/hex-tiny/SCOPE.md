One original C source object exercises snprintf, swprintf and fwprintf to a
private open_wmemstream. Check identical formatted bytes, return value, errno,
floating-point flags and (for the stream) published wchar_t count. The fixed
binary64/binary80 corpus covers signed zero, subnormal endpoints, neighboring
normal values, high magnitudes and precision transitions under four rounding
directions. Not a universal rounding or performance claim.
