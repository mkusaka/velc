# Publish a private waiter's memory at its door

The acquiring load of a private waiter's door need not see its latest write.
The load contract records the actual write it read, if no nonreleasing write
used that value. A waiting door starts at 1 and its only write stores 0 with
Release. The proof uses the complete two-write history to show that an
Acquire load returning 0 read the publication, and opens the packaged node
permissions and thread token at that exact stamp. A timed-out waiter that
wins the earlier choice still recovers its node through the gate instead.

This reuses the view library's single-publication wrapper and the existing
acquiring-load and releasing-store boundaries. The immutable initializer
image is still a premise at the raw stack boundary. The count used by a
signal to wait for departing threads and the word that chooses a winner
retain their separate proof premises; this does not prove M8 across them.

The two-thread, two-word, four-operation message-passing cases compare a
Release store and Acquire load with the corresponding Relaxed endpoints in
C11 and Arm. They are models of that handoff, not of the scheduler or kernel.
The source controls attempt to attach the node to the older write or claim
that a read of the open door came from initialization.
