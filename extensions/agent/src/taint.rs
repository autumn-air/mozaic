use mozaic_wit_json::U64;

use crate::mozaic_agent::{ReadNote, SessionRead, SessionTaint};

pub const SENDING_ASK: &str = "-send-";

pub fn noted(mut taint: SessionTaint, note: &ReadNote, at: u64) -> SessionTaint {
    let read = || SessionRead {
        what: note.what.clone(),
        at: U64(at),
    };
    if note.untrusted {
        taint.untrusted.get_or_insert_with(read);
    }
    if note.private {
        taint.private.get_or_insert_with(read);
    }
    taint
}
