//! Cards push 4, engine lane ones2: precon cards that each need one small piece of their own
//! (bolt-core/src/game/w4c_ones2.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_ones2.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpPdCheck, W4cOnes2Effect as One, W4cOnes2When};

fn lane(e: One) -> Effect {
    Effect::LaneW4cOnes2(e)
}

/// A card with this lane's hooks (it turns them on in a game).
fn uses(d: &mut CardDef) {
    d.mana_ext.w4c_ones2.uses = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Boggart Cursecrafter's trigger, for two types.
        "Curzon Dax, Bound by Blood" => s(
            &[
                "Whenever another Klingon or Warrior you control dies, Curzon Dax deals 1 damage to each opponent.",
                "When Curzon Dax dies, you may put a creature card with mana value 3 or less from your hand onto the battlefield.",
            ],
            |d, _| {
                d.lp_pb.another_dies_subtypes = Some(&["Klingon", "Warrior"]);
                on(d, When::LpPbAnotherSubtypeDies, vec![], vec![damage(1, Recipient::EachOpponent)]);
                on(d, When::Dies, vec![], vec![lane(One::MayPutCreatureFromHandMvAtMost(3))]);
            },
        ),
        "Nurgle's Conscription" => s(
            &["Put target creature card from an opponent's graveyard onto the battlefield tapped under your control, then exile that player's graveyard."],
            |d, _| {
                let effects = vec![Effect::ReanimateTapped(0), lane(One::ExileGraveyardOfOwner(0))];
                spell(d, vec![graveyard_cards(true, Controller::Opponent)], effects);
            },
        ),
        "Trial // Error" => s(
            &[
                "Return all creatures blocking or blocked by target creature to their owner's hand.",
                "Split: Counter target multicolored spell.",
            ],
            |d, _| {
                spell(d, vec![CREATURE], vec![lane(One::BounceBlockingOrBlockedBy(0))]);
                let multicolored = Filter { lp_pd_check: LpPdCheck::Multicolored, ..SPELL };
                omen(d, Ability::new(vec![multicolored], vec![Effect::Counter(0)]));
            },
        ),
        // The second ability is the card's own, beside the one every monarch has (CR 724.2).
        "Archivist of Gondor" => s(
            &[
                "When your commander deals combat damage to a player, if there is no monarch, you become the monarch.",
                "At the beginning of the monarch's end step, that player draws a card.",
            ],
            |d, _| {
                uses(d);
                let hits = When::W4cOnes2(W4cOnes2When::YourCommanderHitsPlayer);
                on(d, hits, vec![], vec![lane(One::BecomeMonarchIfNone)]);
                let end = When::W4cOnes2(W4cOnes2When::MonarchsEndStep);
                on(d, end, vec![], vec![Effect::Draw { who: Who::ActivePlayer, n: 1 }]);
            },
        ),
        "Molten Disaster" => s(
            &[
                "Kicker {R}",
                "If this spell was kicked, it has split second.",
                "Molten Disaster deals X damage to each creature without flying and each player.",
            ],
            |d, _| {
                uses(d);
                d.mana_ext.multikicker = ManaCost::parse("{R}");
                d.mana_ext.w4c_ones2.kicked_once_with_x = true;
                d.mana_ext.w4c_ones2.kicked_split_second = true;
                let creatures = Effect::DamageX { to: Recipient::EachCreature { without_flying: true } };
                spell(d, vec![], vec![creatures, Effect::DamageX { to: Recipient::EachPlayer }]);
            },
        ),
        "Flood of Tears" => s(
            &["Return all nonland permanents to their owners' hands. If you return four or more nontoken permanents you control this way, you may put a permanent card from your hand onto the battlefield."],
            |d, _| {
                let effects = vec![lane(One::BounceAllNonlandIfYoursAtLeast(4)), Effect::PermanentsFromHandUpTo(1)];
                spell(d, vec![], effects);
            },
        ),
        "Day of the Dragons" => s(
            &[
                "When this enchantment enters, exile all creatures you control. Then create that many 5/5 red Dragon creature tokens with flying.",
                "When this enchantment leaves the battlefield, sacrifice all Dragons you control. Then return the exiled cards to the battlefield under your control.",
            ],
            |d, t| {
                uses(d);
                on(d, When::Enters, vec![], vec![lane(One::ExileYourCreaturesCreateThatMany(t.red_dragon_5))]);
                let back = vec![lane(One::SacrificeAllYours("Dragon")), lane(One::ReturnLinked { yours: true })];
                on(d, When::LeavesBattlefield, vec![], back);
            },
        ),
        "Wren's Run Packmaster" => s(
            &[
                "Champion an Elf",
                "{2}{G}: Create a 2/2 green Wolf creature token.",
                "Wolves you control have deathtouch.",
            ],
            |d, t| {
                uses(d);
                on(d, When::Enters, vec![], vec![lane(One::Champion("Elf"))]);
                on(d, When::LeavesBattlefield, vec![], vec![lane(One::ReturnLinked { yours: false })]);
                let wolf = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 1 };
                activated(d, "{2}{G}", false, vec![], vec![wolf]);
                static_on(d, Scope::OtherYourSubtype("Wolf"), false, Keywords::DEATHTOUCH);
                static_on(d, Scope::This, false, Keywords::DEATHTOUCH);
                let own = d.statics.last_mut().expect("just added");
                own.condition = Some(StaticCondition::W4cOnes2SourceIs("Wolf"));
            },
        ),
        _ => None,
    }
}

pub const W4_C_ONES2_SCRIPTED: &[&str] = &[
    "Curzon Dax, Bound by Blood",
    "Nurgle's Conscription",
    "Trial // Error",
    "Archivist of Gondor",
    "Molten Disaster",
    "Flood of Tears",
    "Day of the Dragons",
    "Wren's Run Packmaster",
];
