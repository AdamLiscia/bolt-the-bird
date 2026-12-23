//! Push 4, lane bugs16: helpers for rules fixes.
use super::*;

impl Game {
    /// A filter for something a cost or effect chooses without targeting it: shroud, hexproof and
    /// the like only stop targeting (CR 702.18a, 702.11b).
    pub(super) fn w4bugs16_untargeted(f: Filter) -> Filter {
        Filter {
            triggering: true,
            ..f
        }
    }

    /// `x`'s power if it is still the object that had the zone-change count `zcc` (`None`: not
    /// recorded), else its power as it last was on the battlefield (CR 400.7, 608.2h).
    pub(super) fn w4bugs16_power_of(&self, x: ObjId, zcc: Option<u32>) -> i32 {
        let o = self.obj(x);
        if o.zone == Zone::Battlefield && zcc.is_none_or(|z| z == o.zcc) {
            self.power(x)
        } else {
            o.last_power
        }
    }

    /// The target in `slot`, a player or an object, if it's still legal (CR 608.2b).
    pub(super) fn w4bugs16_target(item: &StackItem, legal: &[bool], slot: u8) -> Option<Target> {
        match item.targets.get(slot as usize) {
            Some(&Chosen::Object(x, _)) if legal[slot as usize] => Some(Target::Object(x)),
            Some(&Chosen::Player(q)) if legal[slot as usize] => Some(Target::Player(q)),
            _ => None,
        }
    }
}
