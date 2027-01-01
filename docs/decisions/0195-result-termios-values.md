# 0195: Credit the local terminal values and raw-mode update

**2027-01-01 · Adopted**

Pinned musl reads the input and output speed encodings from CIBAUD and
CBAUD in the control word. Its raw-mode transform clears the specified
flags, selects CS8 and writes VTIME=0 and VMIN=1, without touching the
other bytes. The Linux `grantpt` disposition is always zero, independent
of the descriptor. No PTY or ioctl state is needed to prove these calls.

Name I1 and U3 for the exact termios field loans and their erasure. Change
both speed selections, change both raw-mode stores, and change the stub
result; require result failures, keeping the independent wrong-address
refusal as a safety control. Arm already has three complete bounded
checks; this adds five missing result target/name pairs.
