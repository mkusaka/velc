"""Expose erased receipt fields in the bounded errno-store harness only."""
import re

STORE = ("velc-base", "errno", "store")
FRAME = '''{
    let (at, Tracked(mine)) = place();
    let Ghost(written) = store(at, code, Tracked(&mine));
    proof {
        frame.writes = frame.writes + 1;
        frame.last = written;
    }
}'''


def stage(text, body, control=""):
    # These projections must be reviewed again if the ghost contract or update changes.
    for expected in (
        "pub tracked struct Frame {\n    ghost writes: nat,\n    ghost last: i32,\n}",
        "pub closed spec fn writes(self) -> nat { self.writes }",
        "pub closed spec fn last_written(self) -> i32 { self.last }",
        "after.writes() == before.writes() + 1 && after.last_written() == code",
        "ensures Frame::wrote(*old(frame), *final(frame), code),\n    opens_invariants none\n" + FRAME,
    ):
        if text.count(expected) != 1:
            raise SystemExit("errno::set_framed: bounded projection needs review")
    # Keep the real store and materialize only its erased return value.
    if body.count("Ghost(code)") != 1:
        raise SystemExit("errno::store: bounded receipt projection needs review")
    body = body.replace("Ghost(code)", "code ^ 1" if control == "receipt-wrong" else "code")
    update = re.search(r"proof \{\n(.*?)\n    \}", FRAME, re.S)[1]
    if control == "frame-wrong":
        update = update.replace("frame.writes + 1", "frame.writes + 2")
    return ("\nfn store_receipt(at: *mut i32, code: i32) -> i32 " + body
            + "\nfn framed_store(at: *mut i32, code: i32, frame: &mut FrameModel) {\n"
            + "    let written = store_receipt(at, code);\n" + update + "\n}\n")
