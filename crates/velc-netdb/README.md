# Offline numeric netdb slice

This is not a general name service. Linux x86-64 musl layout and the four
strong public entries getaddrinfo/freeaddrinfo/getnameinfo/gai_strerror only.
Supported inputs include bounded numeric IPv4 (legacy component forms),
IPv6, numeric scope ID, IPv4-mapped IPv6, decimal service, null node/service
with another supplied, passive/loopback and hint normalization. Canonical
names reuse the original numeric literal, matching pinned musl. Where both
families are generated, ordering is deterministic and not host-route-aware.

Never opens a socket or reads resolv.conf, /etc/hosts, /etc/services, NSS or
accounts. AI_ADDRCONFIG and a real hostname lookup return EAI_FAIL instead of
claiming no such host; AI_NUMERICHOST invalid literals return EAI_NONAME.
No named service database (EAI_SERVICE, or EAI_NONAME when explicitly numeric).
Numeric getnameinfo requires NI_NUMERICHOST / NI_NUMERICSERV when requesting
each corresponding field, with NI_NAMEREQD causing EAI_NONAME. Scope output
always uses a numeric ID, not an interface name. gai_strerror is C locale.

Valid C arguments and disjoint ownership for detached list segments are
caller contracts. The checked helpers cover the decimal increment, supported
ABI sizes, bounded list counts/successors, final buffer-capacity decisions and
owner release arithmetic. They do not prove allocator effects, physical memory
or atomic concurrency; itanium/non-x86 ABI, routing/delivery, interface
lookup and async resolver/locale behavior are excluded.

The paired test uses only fixed addresses, numeric options and fixture data.
Both C programs install the same x86-64 seccomp filter that denies socket and
connect plus related networking calls before resolving; no real hostname is
requested of the reference. Coverage includes allocation failure and freeing
detached list segments, bounded writing and no-output error sentinels.
