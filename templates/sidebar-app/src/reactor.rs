use mozaic_git::BranchChanged;
use mozaic_reactor::Restarted;
use mozaic_wit_json::Event;

use crate::me_branch_notes::{Reactor, SwitchNoted};

const STREAM: &str = crate::me_branch_notes::PACKAGE;

#[derive(Default)]
pub struct Noter;

impl Restarted for Noter {}

impl Reactor for Noter {
    fn branch_changed(&mut self, event: Event<BranchChanged>) -> Result<(), String> {
        let BranchChanged {
            root,
            previous,
            current,
        } = event.payload;
        let noted = SwitchNoted {
            root,
            previous,
            current,
        };
        mozaic_reactor::emit(STREAM, &noted, Some(&event.id))
    }
}
