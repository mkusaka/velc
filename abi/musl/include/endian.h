#ifndef VELC_ENDIAN_H
#define VELC_ENDIAN_H
#include <features.h>
#include <stdint.h>
#define __LITTLE_ENDIAN 1234
#define __BIG_ENDIAN 4321
#define __PDP_ENDIAN 3412
#define __BYTE_ORDER __LITTLE_ENDIAN
#define LITTLE_ENDIAN __LITTLE_ENDIAN
#define BIG_ENDIAN __BIG_ENDIAN
#define PDP_ENDIAN __PDP_ENDIAN
#define BYTE_ORDER __BYTE_ORDER
static inline uint16_t __bswap16(uint16_t v) { return __builtin_bswap16(v); }
static inline uint32_t __bswap32(uint32_t v) { return __builtin_bswap32(v); }
static inline uint64_t __bswap64(uint64_t v) { return __builtin_bswap64(v); }
#define htobe16(v) __bswap16(v)
#define htobe32(v) __bswap32(v)
#define htobe64(v) __bswap64(v)
#define be16toh(v) __bswap16(v)
#define be32toh(v) __bswap32(v)
#define be64toh(v) __bswap64(v)
#define htole16(v) (uint16_t)(v)
#define htole32(v) (uint32_t)(v)
#define htole64(v) (uint64_t)(v)
#define le16toh(v) (uint16_t)(v)
#define le32toh(v) (uint32_t)(v)
#define le64toh(v) (uint64_t)(v)
#if defined(_GNU_SOURCE) || defined(_BSD_SOURCE)
#define betoh16(v) __bswap16(v)
#define betoh32(v) __bswap32(v)
#define betoh64(v) __bswap64(v)
#define letoh16(v) (uint16_t)(v)
#define letoh32(v) (uint32_t)(v)
#define letoh64(v) (uint64_t)(v)
#endif
#endif
