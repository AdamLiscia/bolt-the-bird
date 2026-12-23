//! Push 4, lane bugs16: helpers for rules fixes.
use super::*;

/// The lane's state: empty except while permanents enter.
#[derive(Clone, Debug, Default)]
pub(crate) struct W4Bugs16State {
    /// The "lands you control enter untapped" permanents that entered since a player last had
    /// priority or something started to resolve: what enters along with one isn't affected.
    pub(crate) together: Vec<ObjId>,
    /// Lands whose controller has yet to say whether they enter tapped, with their zone-change
    /// counts.
    pub(crate) asks: Vec<(ObjId, u32)>,
    /// Who gets priority once that was answered.
    then: PlayerId,
}

impl Game {
    /// A filter for something a cost or effect chooses without targeting it: shroud, hexproof and
    /// the like only stop targeting (CR 702.18a, 702.11b).
    pub(super) fn w4bugs16_untargeted(f: Filter) -> Filter {
        Filter {
            triggering: true,
            ..f
        }
    }

    /// Whether `id` has an "as this enters, choose" (CR 614.12), asked however it enters.
    pub(super) fn w4bugs16_chooses_as_enters(&self, id: ObjId) -> bool {
        let d = self.def_of(id);
        d.choose_creature_type
            || d.choose_color
            || d.enter_modes
            || d.unleash
            || d.protection_chosen_card_type
            || d.choose_number.is_some()
    }

    /// The choice `x` still needs as it entered, for the kinds lane PD's
    /// `Game::lppd_ask_enter_choice` didn't have. An unleash that was asked has left its list.
    pub(super) fn w4bugs16_enter_choice(&self, x: ObjId) -> Option<Decision> {
        let (d, o) = (self.def_of(x), self.obj(x));
        if d.unleash {
            return Some(Decision::Unleash { card: x });
        }
        if d.protection_chosen_card_type && o.chosen_card_type.is_none() {
            return Some(Decision::ChooseCardType { card: x });
        }
        if let Some((min, max)) = d.choose_number.filter(|_| o.chosen_number.is_none()) {
            return Some(Decision::ChooseNumber { card: x, min, max });
        }
        if d.choose_creature_type && o.chosen_type.is_none() {
            let options: Vec<String> = if d.creature_type_choices.is_empty() {
                self.creature_types_known_to(o.controller)
            } else {
                d.creature_type_choices.iter().map(|s| s.to_string()).collect()
            };
            // With no creature cards to name, any choice does nothing (as when it's cast).
            if !options.is_empty() {
                return Some(Decision::ChooseCreatureType { card: x, options });
            }
        }
        None
    }

    /// An "as this enters" choice was made: the player who was to get priority before it was asked
    /// (the active player, asked as a spell resolved or a land was played).
    pub(super) fn w4bugs16_after_enter_choice(&mut self) {
        let then = self.lppd.enter_then.take().unwrap_or(self.active);
        if self.end_turn {
            self.end_the_turn();
        } else {
            self.give_priority(then);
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

    /// "Lands you control enter untapped" (Horizon Explorer, Spelunking), Gond Gate's Gates, and an
    /// untapped Archelos.
    pub(super) fn w4bugs16_enters_untapped(&self, id: ObjId) -> bool {
        let p = self.obj(id).controller;
        self.def_of(id).types.land
            && self.permanents(p).any(|x| {
                self.def_of(x).mana_ext.your_lands_enter_untapped
                    && !self.lost_abilities(x)
                    && !self.w4bugs16.together.contains(&x) // CR 614.12
            })
            || self.lppb_gates_enter_untapped(id, p) // game/lp_pb.rs
            || (self.w4g7.archelos && self.w4g7_has_it_enter(id, false)) // game/w4c_gaps7.rs
    }

    /// A replacement effect has `id` enter tapped. With one that has it enter `untapped` too, its
    /// controller says which comes last (CR 616.1), before anyone can act again; it's untapped
    /// until then, as a shock land is.
    pub(super) fn w4bugs16_enters_tapped(&mut self, id: ObjId, untapped: bool) {
        self.obj_mut(id).tapped = !untapped;
        let e = (id, self.obj(id).zcc);
        if untapped && !self.w4bugs16.asks.contains(&e) {
            self.w4bugs16.asks.push(e);
        }
    }

    /// Asks that for the next land, if any is still there; `p` gets priority afterwards.
    pub(super) fn w4bugs16_ask_enters_untapped(&mut self, p: PlayerId) -> bool {
        while !self.w4bugs16.asks.is_empty() {
            let (source, zcc) = self.w4bugs16.asks.remove(0);
            let o = self.obj(source);
            if o.zone == Zone::Battlefield && o.zcc == zcc {
                let player = o.controller;
                self.w4bugs16.then = p;
                let why = LpPbWhy::W4Bugs16EntersUntapped;
                self.ask(player, Decision::LpPbAsk { source, player, why });
                return true;
            }
        }
        false
    }

    /// `Yes`: the land `id` enters untapped, `No`: tapped.
    pub(super) fn w4bugs16_enters_untapped_answer(&mut self, id: ObjId, a: Action) {
        self.obj_mut(id).tapped = a == Action::No;
        let then = self.w4bugs16.then;
        self.give_priority(then);
    }

    /// An effect has just put `id` onto the battlefield "tapped": it's tapped, unless something has
    /// it enter untapped (CR 614.12: that applies to how the effect puts it there too).
    pub(super) fn w4bugs16_put_tapped(&mut self, id: ObjId) {
        if self.obj(id).zone != Zone::Battlefield || !self.w4bugs16_enters_untapped(id) {
            self.obj_mut(id).tapped = true;
        }
    }

    /// Whether the triggered ability of `item` still passes its condition as it resolves (CR 603.4).
    /// It passed it as it went on the stack.
    pub(super) fn w4bugs16_condition_still_holds(&self, ability: &Ability, item: &StackItem) -> bool {
        match &ability.condition {
            Some(c) if !self.still_same_source(item) => self.w4bugs16_held_as_it_left(c, item),
            _ => self.condition_holds(ability, item.controller, item.source),
        }
    }

    /// The same once its source has left: what the condition says about the source is about the
    /// object that was there (CR 400.7, 608.2h), not the card it is now.
    fn w4bugs16_held_as_it_left(&self, c: &Condition, item: &StackItem) -> bool {
        match c {
            Condition::Both(a, b) => {
                self.w4bugs16_held_as_it_left(a, item) && self.w4bugs16_held_as_it_left(b, item)
            }
            // How it was cast and what was chosen as it entered can't have changed since.
            Condition::Kicked
            | Condition::CastIt
            | Condition::CastFromHand
            | Condition::ManaSpentToCastIncludes(_)
            | Condition::ChosenMode(_) => true,
            // Not an "if": the source had the ability as it triggered, which is on the stack
            // whatever becomes of the source (CR 113.7a).
            Condition::ClassLevelAtLeast(_)
            | Condition::CaseSolved
            | Condition::LpPbHarnessed
            | Condition::AnimatedByOwnAbility => true,
            Condition::SourceQuestCountersAtLeast(n) => {
                let (zcc, quest) = self.obj(item.source).w4bugs16_last_quest;
                item.source_zcc == Some(zcc) && quest >= *n
            }
            _ => {
                let ability = Ability {
                    condition: Some(c.clone()),
                    ..Ability::default()
                };
                self.condition_holds(&ability, item.controller, item.source)
            }
        }
    }

    /// The ability that's resolving put its own source `src` onto the battlefield: the rest of it
    /// finds the object that became (CR 400.7).
    pub(super) fn w4bugs16_source_moved(&mut self, src: ObjId) {
        let zcc = self.obj(src).zcc;
        if let Some(r) = self.resolving.as_mut().filter(|r| r.item.source == src) {
            r.item.source_zcc = Some(zcc);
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
