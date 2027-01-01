# 0167: Keep the first static thread record in process-lifetime storage

**2027-01-01 · Adopted**

On step 121, Arm also mmapped 2,656 bytes for an empty static program
while musl 1.2.6 used its built-in record (53175404879). See the
[x86-64 startup split](pending-x86-static-startup.md) for the earlier
comparison. Both targets now select the zeroed, 16-byte-aligned built-in
record if the existing checked TLS envelope fits. As in musl, the buffer
has the thread record plus sixteen pointer words; alignment and TLS image
space must fit in the same buffer. A larger envelope still uses mmap.

The static CRT claims the buffer once, before constructors or threads.
The loader's writable, zeroed image and the existing only-thread right
(M9) are the premises; the same placement, copy, canary, DTV, auxv and
robust-list code runs with either storage choice. A failed fresh mmap is
rolled back, but population cannot dispose of caller-supplied storage.
Musl's interpreter uses a built-in early record and can reuse it at final
TLS setup; Velc's interpreter uses a different TLS installation path and
retains its current allocation and ownership policy in this change.

Both forms of the first **static** record publish a zero reaping range.
Join and late detach wait for clear-TID and take the proved empty release
range. For early detach, the `cleanup_route` proof allows the unmap leaf
only with a nonzero mapping length and successful robust-list cleanup.
The last thread goes through process exit without a thread-record reap.
Fork inherits the storage and its reaping fields; child reset does not
acquire ownership of or allocate another built-in record. Dynamic TLS
cleanup only releases loader-owned images, not the initial record.

In the two-layout comparison (53177633025), the empty startup path
removed one mmap on each CPU. The paired candidate-minus-musl wait4 wall
medians were −0.23 / +0.72 µs on Arm and +2.58 / +3.51 µs on x86-64
(about +2 / +3 percent). Empty entry-to-main Arm medians were about 45
25 MHz counter ticks (musl 46–47); x86-64 retained a 6.1–7.7k TSC-cycle
excess, down from a 25k-plus excess earlier. With 528 bytes of PT_TLS,
both libraries still mapped. Isolated text grew by 68 B Arm and 112 B
x86-64, with unchanged data and 2,768 B more BSS on each target.
EOF