New reconstruction, not recovered prior source. This gate covers the complete
payload case and a failing terminal callback, for fflush(FILE), fflush(NULL)
and fclose. It intentionally does not model pinned musl's short/failed payload
retention or retry policy. Run the existing cookie/fault/exit and native
writev tests too before crediting the composed behavior.

The executable retain_pending helper chooses the exact source suffix and length
from valid counters. Overlapping raw copy, live/initialized storage and the
backend condition sent <= used remain the preexisting trusted C/implementation
boundary. No change to seek/raw drain behavior is intended. Verus, target Rust
compile and native parity are not yet validated for this reconstruction.
