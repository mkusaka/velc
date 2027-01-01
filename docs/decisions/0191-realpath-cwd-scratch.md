# 0191: Reuse the realpath walk buffer for getcwd

**2027-01-01 · Adopted**

Step 122's `realpath("files/../input", out)` lost in both layouts on both
processors. After walking the path, Velc moved its entire 4,097-byte
pending buffer into another stack slot before issuing getcwd. Musl 1.2.6
reuses its walk buffer in `src/misc/realpath.c`.

Once the walk finishes, borrow `rest.buf` directly. No old bytes from the
walk are needed: getcwd supplies the prefix and length, and the same
bounded copies and cancellation of leading `..` follow. The checked
output and syscall contracts, interposition, and readlink and getcwd
order stay the same. No new trusted body.

In trial 53190745180, the emitted `realpath` lost one stack page and the
full-size copy on both CPUs. For sixteen relative walks (plus preparation)
both libraries and the trial made 17 getcwd and 48 readlink calls. In the
x86-64 target row the two layouts went from 3,884/3,957 to 2,967/2,958 ns
vs musl 3,141/3,135 ns. The Arm target also recovered the measured loss;
other Arm path variants can still trail musl. Use the same comparison
across absolute, relative, symlink, error, automatic allocation and long
working directory cases. The native differential includes a deterministic
long working directory and a leading-parent walk as well as random paths.
