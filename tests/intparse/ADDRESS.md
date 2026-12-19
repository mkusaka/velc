# Linux x86-64 integer conversion entry identities

Pinned musl 1.2.6 gives separate ELF entry addresses to all 15 affected
ordinary names (six narrow, six wide, and atoi/atol/atoll). Each of the
six narrow internal names is a real WEAK alias to its matching ordinary
entry and to no other entry. Identical LP64 signatures by themselves do
not imply shared addresses.

Explicit per-entry code sections prevent LLVM folding the exported
wrappers in the release compiler/linker configuration. The wrappers
are five-byte tail jumps to the same signed/unsigned-specialized parser
implementations (and a single atoi-family implementation); they add no
raw pointer operations or alternate conversion policy. The guard
ensures the supported linker keeps exactly the reference address
partition, not that arbitrary linker/ICF settings do so.

The ABI gate checks the 21 names' address pairs and FUNC/binding/
visibility in both static executables and DSOs. It separately observes
real C function pointers in both static ELFs and in one PIE with both
interpreters. On the thin S44-ancillary comparison, it eliminates all
31 extra shared-address pairs within these names. The .text section
changed from 567777 to 567681 bytes; GNU size's broader text total
changed from 819613 to 819797 bytes. No latency comparison is implied.

The pre-existing guarded narrow and wide matrices were also streamed
byte for byte in both pairs of link modes (423945 and 1714788 records).
The actual scanner specs, raw C pointer assumptions and locale/base
contracts are unchanged. Link attributes are separately audited from
the Verus conversion proof.
