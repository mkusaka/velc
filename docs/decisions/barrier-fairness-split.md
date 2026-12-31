# Separate phase wake from departure fairness

The first barrier model put publication, phase wake and departure fairness
in one premise. Consequently the two phase theorems carried an unused
assumption that participants eventually left. Publication and phase wake
should not depend on whether a participant reaches the shared-entry exit.

Keep the same states and steps. The phase theorems now use P9 alone:
weak fairness of the last arrival's writes and phase wake. The drainage
theorem starts from a published round and uses P10 alone: weak fairness of
actual departures. Destruction starts after publication and uses that drain
theorem plus the leaving wake and observation premises of P11.

The focused Verus-TLA replay checked 16 items and refused seven wrong
versions in 37 seconds on four workers
([52870935160](https://github.com/mkusaka/velc/actions/runs/52870935160)).
Removing fill, preparation, publication or phase-wake fairness failed the
corresponding P9 obligation. Removing departure fairness failed the drain
obligation. There are no shipped source changes in this stage.

This does not establish that any participant is scheduled, that the shared
entry wait ends, or that a shared destroyer completes its VM wait. Revisit
those boundaries when those operations have their own checked progress steps.
