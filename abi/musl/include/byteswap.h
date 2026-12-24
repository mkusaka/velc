#ifndef VELC_BYTESWAP_H
#define VELC_BYTESWAP_H
#include <stdint.h>
static inline uint16_t __bswap_16(uint16_t v) { return __builtin_bswap16(v); }
static inline uint32_t __bswap_32(uint32_t v) { return __builtin_bswap32(v); }
static inline uint64_t __bswap_64(uint64_t v) { return __builtin_bswap64(v); }
#define bswap_16(v) __bswap_16(v)
#define bswap_32(v) __bswap_32(v)
#define bswap_64(v) __bswap_64(v)
#endif
