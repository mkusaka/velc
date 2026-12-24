# Legacy resolver state ABI (musl v1.2.6)

The Linux x86-64 LP64 compatibility state is the process-wide, aligned,
zero-initialized 568-byte C object returned by `__res_state()`. The SDK macro
`_res` references it, including public bitfields and legacy macros.
Applications must synchronize accesses themselves. The state is not
consulted by name lookup. `res_init()` is the reference no-op: it returns
zero and does not change the object or errno. This is not resolver setup.

```sh
tests/res-state/check.sh target/velc
```

The test compiles SDK comparisons under C and C++, and one shared C application
object for both static providers and both interpreters of the same PIE. It
checks real strong definitions, layout/bit packing, process-lifetime pointer
identity, initial zero bytes, mutations through the macro, preserved errno and
bytes on res_init, fork copy-on-write, and sharing via thread creation/join
without concurrent unsynchronized access. The fixture's process-local syscall
guard blocks listed file-open/network calls before obtaining the state. It
does not use ambient files, accounts, external DNS, or any transport.
