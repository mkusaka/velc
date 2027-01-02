//! Address-only window images; these entries never dereference stream data.
use super::*;

pub(crate) fn window([rpos, rend, floor, wpos, wbase, wend, buf, size]: [usize; 8]) -> Buffer {
    let p = ptr::without_provenance_mut::<u8>;
    Buffer {
        c: Cursors {
            rpos: p(rpos),
            rend: p(rend),
            floor: p(floor),
            wpos: p(wpos),
            wbase: p(wbase),
            wend: p(wend),
            buf: p(buf),
            size,
        },
        bytes: Tracked::assume_new(),
    }
}

pub(crate) fn image(buffer: &Buffer) -> [usize; 8] {
    let Cursors {
        rpos,
        rend,
        floor,
        wpos,
        wbase,
        wend,
        buf,
        size,
    } = buffer.c;
    [
        rpos.addr(),
        rend.addr(),
        floor.addr(),
        wpos.addr(),
        wbase.addr(),
        wend.addr(),
        buf.addr(),
        size,
    ]
}
