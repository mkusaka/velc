#ifndef VELC_NET_ETHERNET_H
#define VELC_NET_ETHERNET_H
#include <stdint.h>
#include <netinet/if_ether.h>
struct ether_addr { uint8_t ether_addr_octet[ETH_ALEN]; };
struct ether_header {
    uint8_t ether_dhost[ETH_ALEN];
    uint8_t ether_shost[ETH_ALEN];
    uint16_t ether_type;
};
#endif
