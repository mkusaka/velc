# Publish the private condition list at the gate's release

The gate used to transfer `Content` after checking the supplied order was
acquiring or releasing. Instead put the list, its node permissions and the
leaving-node state in `At<Content>` while the gate is free. Record that value
at the exact releasing swap, and open it only with the successful acquire's
receipt for that write. Both acquisition paths use the same operation. The
waiter mark touches an owned gate; futex operations change the queue, not
the publication. An initialized empty list has no preceding owner.

The proof uses the same direct stamp in `Eyes` as for a plain mutex. No
argument or executable operation changes; the existing swap contract gains
its write and read stamp effect. The two older-stamp controls distinguish a
publication from its predecessor even when the value of the word matches.
The last-owner C11 and Arm cases cover the three-thread, two-word,
seven-operation reads-from chain, not a condition's full execution.

This checks the gate transfer, not the handoff through the separate waiter
and signal words, the caller's lifetime promises, or the machine premise
needed to put their steps and the kernel in one order.
