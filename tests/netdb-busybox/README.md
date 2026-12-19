# BusyBox legacy network-number fallback

Offline static application regression using unmodified BusyBox v1.37.0
(libbb/inet_common.c, xconnect.c, xfuncs_printf.c), built from one generated
Linux x86-64 BusyBox header profile with CONFIG_FEATURE_ETC_NETWORKS enabled.
This is an alternate single-call-site test, not coverage of an additional
applet in the existing stock 115-applet profile.

```sh
tests/netdb-busybox/check.sh BUSYBOX_SOURCE MUSL_PREFIX target/velc
```

Supply the original Git checkout, the pinned musl 1.2.6 prefix, and the actual
velc build artifact directory. The driver archives the pinned Git tree into
a private directory and generates headers from the tracked 115-profile JSON
plus FEATURE_ETC_NETWORKS. It does not build or run BusyBox applets or write to
the original tree. The script builds one set of C objects and
links the same objects against both static archives. The upstream object must
contain an actual getnetbyaddr relocation. Link wrappers for getnetbyaddr and
getnameinfo check the arguments and count calls, and defer to each actual
provider: this is not a mocked result. A missing archive symbol is a hard link
failure; no fallback provider or extra owner object is accepted. A fixture's
only BusyBox hooks are its errno pointer and fatal-only allocation reporters.

The fixture exercises three documentation-prefix network numbers (not host
lookups), checks the reference-empty NULL/errno result, the resulting numeric
address, and three cache hits per address, including mutation of the original
returned string. No open, networking, or program execution is allowed after
installation of the required process-local seccomp filter. Neither this
fixture nor the always-empty exported ABI implies a supported network
database, DNS, or other real resolution. Static only.
