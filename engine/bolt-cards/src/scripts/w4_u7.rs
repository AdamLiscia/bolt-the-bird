//! Cards push 4, lane U7: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u7.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{LpGuCost, LpPdSlot};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The cost as Hedron Detonator's: the player names both artifacts.
        "Sai, Master Thopterist" => s(
            &[
                "Whenever you cast an artifact spell, create a 1/1 colorless Thopter artifact creature token with flying.",
                "{1}{U}, Sacrifice two artifacts: Draw a card.",
            ],
            |d, t| {
                on(d, When::YouCastArtifact, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
                let n = activated(d, "{1}{U}", false, vec![], vec![draw(1)]);
                d.lp_gu.named_cost = Some((n, LpGuCost::SacrificeArtifacts(2)));
            },
        ),
        "Lorehold Charm" => s(
            &[
                "Choose one —",
                "• Each opponent sacrifices a nontoken artifact of their choice.",
                "• Return target artifact or creature card with mana value 2 or less from your graveyard to the battlefield.",
                "• Creatures you control get +1/+1 and gain trample until end of turn.",
            ],
            |d, _| {
                let small = Filter {
                    artifact_or_creature_card: true,
                    max_mana_value: Some(2),
                    ..graveyard_cards(false, Controller::You)
                };
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 1 };
                let trample = Effect::GrantAll { who: Who::You, keywords: Keywords::TRAMPLE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![], vec![Effect::SacrificeNontokenArtifact(Who::EachOpponent)]),
                        Ability::new(vec![small], vec![Effect::Reanimate(0)]),
                        Ability::new(vec![], vec![pump, trample]),
                    ],
                );
            },
        ),
        // "You may exile it. When you do" as The Balrog of Moria's.
        "Undead Butler" => s(
            &[
                "When this creature enters, mill three cards.",
                "When this creature dies, you may exile it. When you do, return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Reflexive(2)]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]); // trigger 2
            },
        ),
        // The restricted mana as Mudflat Village's, in red.
        "Rockface Village" => s(
            &[
                "{T}: Add {C}.",
                "{T}: Add {R}. Spend this mana only to cast a creature spell.",
                "{R}, {T}: Target Lizard, Mouse, Otter, or Raccoon you control gets +1/+0 and gains haste until end of turn. Activate only as a sorcery.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                activated(d, "", true, vec![], vec![Effect::AddCreatureSpellMana(1, Color::Red)]);
                let small = Filter { subtypes_any: &["Lizard", "Mouse", "Otter", "Raccoon"], ..YOUR_CREATURE };
                let pump = Effect::Pump { slot: 0, power: 1, toughness: 0 };
                let haste = Effect::Grant { slot: 0, keywords: Keywords::HASTE };
                let n = activated(d, "{R}", true, vec![small], vec![pump, haste]);
                d.activated[n].sorcery = true;
            },
        ),
        // Deflecting Swat's new targets, then See Double's copy (which takes the targets as changed
        // unless its controller picks others).
        "Wild Ricochet" => s(
            &["You may choose new targets for target instant or sorcery spell. Then copy that spell. You may choose new targets for the copy."],
            |d, _| {
                let instant_or_sorcery = Filter { spell_instant_or_sorcery: true, ..SPELL };
                spell(d, vec![instant_or_sorcery], vec![Effect::ChangeTargets(0), Effect::CopyTargetSpell(0)]);
            },
        ),
        // "Knight creatures you control": this one and the others, as Bonescythe Sliver's.
        "Kinsbaile Cavalier" => s(&["Knight creatures you control have double strike."], |d, _| {
            static_on(d, Scope::This, false, Keywords::DOUBLE_STRIKE);
            static_on(d, Scope::OtherYourSubtype("Knight"), false, Keywords::DOUBLE_STRIKE);
        }),
        // One "up to one" target slot for each opponent, as The Balrog of Moria's.
        "Hammers of Moradin" => s(
            &["Myriad", "Whenever this creature attacks, for each opponent, tap up to one target creature that player controls."],
            |d, _| {
                d.mana_ext.myriad = 1;
                let ability = up_to(per_player(OPP_CREATURE, LpPdSlot::EachUpTo), per_slot(OPP_CREATURE, Effect::Tap));
                d.triggers.push(Trigger { when: When::Attacks, ability });
            },
        ),
        "Scaretiller" => s(
            &[
                "Whenever this creature becomes tapped, choose one —",
                "• You may put a land card from your hand onto the battlefield tapped.",
                "• Return target land card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let modes = vec![
                    Ability::new(vec![], vec![Effect::MayPutLandFromHandTapped]),
                    Ability::new(vec![land], vec![Effect::ReturnTapped(0)]),
                ];
                on_modal(d, When::BecomesTapped, None, modes);
            },
        ),
        // "Do this only once each turn" as Cosmic Crucible's: a turned-down offer comes back with the
        // next token. "Partner—Character select" is deck building only (CR 702.124).
        "Leonardo, the Balance" => s(
            &[
                "Whenever a token you control enters, you may put a +1/+1 counter on each creature you control. Do this only once each turn.",
                "{W}{U}{B}{R}{G}: Creatures you control gain menace, trample, and lifelink until end of turn.",
                "Partner—Character select",
            ],
            |d, _| {
                let counters = Effect::CountersAll { who: Who::You, n: 1 };
                let once = vec![Effect::StopIfDoneThisTurn, Effect::MayContinue, Effect::MarkDoneThisTurn, counters];
                on(d, When::TokenYouControlEnters, vec![], once);
                let keywords = Keywords::MENACE.with(Keywords::TRAMPLE).with(Keywords::LIFELINK);
                activated(d, "{W}{U}{B}{R}{G}", false, vec![], vec![Effect::GrantAll { who: Who::You, keywords }]);
            },
        ),
        _ => None,
    }
}

pub const W4_U7_SCRIPTED: &[&str] = &[
    "Sai, Master Thopterist",
    "Lorehold Charm",
    "Undead Butler",
    "Rockface Village",
    "Wild Ricochet",
    "Kinsbaile Cavalier",
    "Hammers of Moradin",
    "Scaretiller",
    "Leonardo, the Balance",
];
