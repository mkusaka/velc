# Protected function definitions on Linux x86-64

A shared object may define global and weak functions with STV_PROTECTED. They
are visible to other objects at startup and in local groups like every other
function; visibility does not publish hidden definitions.

There are two call paths in the same object. GNU ld binds the direct call to the
protected definition. A volatile function pointer gets an R_X86_64_64 relocation
with the symbol. If the program has a function of the same name, musl 1.2.6
searches the global order for that pointer, and the two paths call different
code. velc does the same. A build of the linker with the configuration
`velc_protected_local` binds the pointer to the object's own function instead;
interposition and searches from outside stay as they are. This is no claim that
the whole system follows the gABI.

`gabi-test.sh target/velc` verifies and compiles that configuration, compares
both objects, and runs the same program and shared object with musl, velc and the
configured build, for three hash styles, at startup and with dlopen.
`verification/mutants.py` has the wrong versions of the rule.
