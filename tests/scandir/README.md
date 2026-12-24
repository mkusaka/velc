# Native scandir ownership and callback gate

Use bash tests/scandir/check.sh target/velc with the pinned musl prefix. Only
a generated 260-entry directory and local files are opened. Same-object static
reference/native tests inject ENOMEM at every top-level allocation in this
shape: one DIR calloc, nine realloc growths, and 260 record copies. The test
uses a non-reentrant tracking counter around each real allocator so provider
internal calls do not double count. Every allocation failure leaves the result
sentinel unchanged, releases all tracked storage, reuses the same directory fd
on the next controlled open, and never reaches the comparator. A clean
tracking pass confirms 261 ownership transfers (vector and 260 records), then
frees them and confirms no tracked live objects. An unmodified paired PIE test
covers genuine callbacks, return values, sorting, and the output digest
without allocation injection. Negative selector returns select entries, selector
errno is ignored across reads, and the successful comparator's errno is observed.

Run bash tests/scandir/state-negative.sh to exercise two real production
source changes that Verus rejects before object emission. The checked scan
cursor specifies capacity and count, initialized-slot indexing, growth,
reservation, rollback, and final integer conversion. It uses the record length
already verified by the native directory parser. C pointer/allocator ownership,
kernel effects, callback lifetime and ordering are not formally proved.
