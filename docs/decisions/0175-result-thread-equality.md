# 0175: Prove the two native thread identifier comparisons

**2027-01-01 · Adopted**

musl `pthread_equal` compares the two identifier words, and `thrd_equal`
uses the same entry. The C pointer and C++ `unsigned long` spellings
carry the same identifier on both 64-bit ABIs. The result is 1 for the
same valid ID and 0 otherwise. No thread memory is accessed, and there
is no promise about the lifetime or reuse of an invalid ID.

Prove the result at the shared body and bind both public symbols to it
with the native ELF check. The wrong control compares the left operand
with itself instead of the real right operand; a copied archive with a
wrong weak target must also fail. Use the native thread fixture and
object pair on the combined result-E tip.
