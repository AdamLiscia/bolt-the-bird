//! Cards push 4, core lane gypick: cards and permanents picked as an effect resolves, cards returned by
//! how they got into the graveyard, and cards put into a library at a given place, by
//! game/w4c_gypick.rs. Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_gypick.rs.

use super::*;
use bolt_core::game::w4c_gypick::{
    W4cGypickAbove as Above, W4cGypickCard as Card, W4cGypickEffect as E, W4cGypickTo as To,
    W4cGypickYours as Yours,
};
use bolt_core::{LpNsEffect, LpPaEffect};

// Waiting for another lane (claims kept):
// Lost to Legend: [needs:lane=p11] a target filter for a nonland historic permanent. Then:
//   let to = E::IntoLibraryBeneath { slot: 0, above: Above::N(3) }; (tested in game/w4c_gypick.rs)
//   spell(d, vec![<that filter>], vec![to.effect()]);
// Armored Skyhunter: [needs:lane=p4,asl] p4's look at the top six, and asl's `MayAttachPutEquipment` for
//   what was put onto the battlefield, an Aura's host included.

/// "Miracle {cost}" (CR 702.94), as in w3_d12.rs.
fn miracle(d: &mut CardDef, cost: &str) {
    d.lp_ns.miracle = ManaCost::parse(cost);
    let window = Effect::LaneLpNs(LpNsEffect::MiracleCastWindow);
    on(d, When::LpNsMiracle, vec![], vec![window]);
}

/// "Enchant [creature]" with "When enchanted creature dies, ...": the creature is the trigger's `extra`.
fn aura_when_it_dies(d: &mut CardDef, enchant: Filter, effects: Vec<Effect>) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![enchant], vec![]));
    d.lp_pa.ghostform_trigger = Some(d.triggers.len());
    d.lp_pa.ghostform_dies_only = true;
    on(d, When::Never, vec![], effects);
}

const NONLAND_PERMANENT: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Port of Karfell" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {U}.",
                "{3}{U}{B}{B}, {T}, Sacrifice this land: Mill four cards, then return a creature card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Blue]));
                let back = E::FromGraveyard {
                    what: Card::Creature,
                    to: To::BattlefieldTapped,
                    may: false,
                    otherwise: &[],
                };
                let mill = Effect::Mill { who: Who::You, n: 4 };
                let n = activated(d, "{3}{U}{B}{B}", true, vec![], vec![mill, back.effect()]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Thrilling Encore" => s(
            &["Put onto the battlefield under your control all creature cards in all graveyards that were put there from the battlefield this turn."],
            |d, _| spell(d, vec![], vec![E::AllThatDiedThisTurn.effect()]),
        ),
        "Faith's Reward" => s(
            &["Return to the battlefield all permanent cards in your graveyard that were put there from the battlefield this turn."],
            |d, _| spell(d, vec![], vec![E::YoursThatDiedThisTurn.effect()]),
        ),
        "Roots of Wisdom" => s(
            &["Mill three cards, then return a land card or Elf card from your graveyard to your hand. If you can't, draw a card."],
            |d, _| {
                const DRAW: &[Effect] = &[Effect::Draw { who: Who::You, n: 1 }];
                let back = E::FromGraveyard {
                    what: Card::LandOrElf,
                    to: To::Hand,
                    may: false,
                    otherwise: DRAW,
                };
                spell(d, vec![], vec![Effect::Mill { who: Who::You, n: 3 }, back.effect()]);
            },
        ),
        "Desecrator Hag" => s(
            &["When this creature enters, return to your hand the creature card in your graveyard with the greatest power. If two or more cards are tied for greatest power, you choose one of them."],
            |d, _| {
                let back = E::FromGraveyard {
                    what: Card::GreatestPowerCreature,
                    to: To::Hand,
                    may: false,
                    otherwise: &[],
                };
                on(d, When::Enters, vec![], vec![back.effect()]);
            },
        ),
        "The Mending of Dominaria" => s(
            &[
                "I, II \u{2014} Mill two cards, then you may return a creature card from your graveyard to your hand.",
                "III \u{2014} Return all land cards from your graveyard to the battlefield, then shuffle your graveyard into your library.",
            ],
            |d, _| {
                let back = E::FromGraveyard {
                    what: Card::Creature,
                    to: To::Hand,
                    may: true,
                    otherwise: &[],
                };
                for n in 1..=2 {
                    let mill = Effect::Mill { who: Who::You, n: 2 };
                    chapter(d, n, Ability::new(vec![], vec![mill, back.effect()]));
                }
                chapter(d, 3, Ability::new(vec![], vec![E::ReturnLandsShuffleGraveyard.effect()]));
            },
        ),
        "Gerrard, Weatherlight Hero" => s(
            &[
                "When Gerrard dies, exile it and return to the battlefield all artifact and creature cards in your graveyard that were put there from the battlefield this turn.",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![E::ExileThisReturnYoursThatDied.effect()]);
            },
        ),
        "The Promise of Kahless" => s(
            &["You may sacrifice a Klingon or Warrior. If you do, return all other Klingon and Warrior creature cards from your graveyard to the battlefield."],
            |d, _| spell(d, vec![], vec![E::SacrificeForKlingonsAndWarriors.effect()]),
        ),
        // The creature's return as Necrogen Communion's.
        "Journey to Eternity" => s(
            &[
                "Enchant creature you control",
                "When enchanted creature dies, return it to the battlefield under your control, then return this card to the battlefield transformed under your control.",
                "Back: {T}: Add one mana of any color.",
                "Back: {3}{B}{G}, {T}: Return target creature card from your graveyard to the battlefield.",
            ],
            |d, _| {
                let creature = Effect::LaneLpPa(LpPaEffect::ReturnExtraUnderYourControl);
                aura_when_it_dies(d, YOUR_CREATURE, vec![creature, E::ReturnThisTransformed.effect()]);
                let b = d.back.as_mut().expect("Atzal, Cave of Eternity");
                b.mana = Some(ManaSource::of(&Color::ALL));
                let card = graveyard_cards(true, Controller::You);
                activated(b, "{3}{B}{G}", true, vec![card], vec![Effect::Reanimate(0)]);
            },
        ),
        "Next of Kin" => s(
            &[
                "Enchant creature",
                "When enchanted creature dies, you may put a creature card you own with lesser mana value from your hand or from the command zone onto the battlefield. If you do, return this card to the battlefield attached to that creature at the beginning of the next end step.",
            ],
            |d, _| aura_when_it_dies(d, CREATURE, vec![E::PutLesserCreatureThenAura.effect()]),
        ),
        "Cass, Hand of Vengeance" => s(
            &[
                "Whenever Cass or another creature you control dies, if it was enchanted or equipped, return any number of Aura cards that were attached to it from your graveyard to the battlefield attached to target creature, then attach any number of Equipment that were attached to it to that creature.",
            ],
            |d, _| {
                let when = When::LaneW4cGypickDiedWithAttachments;
                on(d, when, vec![CREATURE], vec![E::ReattachTo(0).effect()]);
            },
        ),
        "Three Dog, Galaxy News DJ" => s(
            &["Whenever you attack, you may pay {2} and sacrifice an Aura attached to Three Dog. When you sacrifice an Aura this way, for each other attacking creature you control, create a token that's a copy of that Aura attached to that creature."],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![E::MayPaySacrificeAttachedAura.effect()]);
                on(d, When::Never, vec![], vec![E::AuraCopyForEachOtherAttacker.effect()]);
            },
        ),
        "Goldwardens' Gambit" => s(
            &[
                "Affinity for Equipment",
                "Create five 2/2 red Rebel creature tokens. They gain haste until end of turn. For each of those tokens, you may attach an Equipment you control to it.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerYouControl("Equipment"));
                let rebels = Effect::CreateToken { who: Who::You, def: t.rebel, n: 5 };
                let haste = Effect::GrantCreated(Keywords::HASTE);
                spell(d, vec![], vec![rebels, haste, E::MayEquipEachCreated.effect()]);
            },
        ),
        "Triumph of Saint Katherine" => s(
            &[
                "Praesidium Protectiva \u{2014} When this creature is put into your graveyard from the battlefield, exile it and the top six cards of your library in a face-down pile. If you do, shuffle that pile and put it back on top of your library.",
                "Miracle {1}{W}",
            ],
            |d, _| {
                on(d, When::Dies, vec![], vec![E::ShuffleThisIntoTop(6).effect()]);
                miracle(d, "{1}{W}");
            },
        ),
        "Unexpectedly Absent" => s(
            &["Put target nonland permanent into its owner's library just beneath the top X cards of that library."],
            |d, _| {
                let away = E::IntoLibraryBeneath { slot: 0, above: Above::X };
                spell(d, vec![NONLAND_PERMANENT], vec![away.effect()]);
            },
        ),
        "Riptide Gearhulk" => s(
            &[
                "Prowess",
                "When this creature enters, for each opponent, put up to one target nonland permanent that player controls into its owner's library third from the top.",
            ],
            |d, _| {
                let pump = Effect::PumpSelf { power: 1, toughness: 1 };
                on(d, When::YouCastNoncreature, vec![], vec![pump]);
                let away = |slot| E::IntoLibraryBeneath { slot, above: Above::N(2) }.effect();
                let targets = per_player(OPP_NONLAND, bolt_core::LpPdSlot::EachUpTo);
                let ability = up_to(targets, per_slot(OPP_NONLAND, away));
                d.triggers.push(Trigger { when: When::Enters, ability });
            },
        ),
        "Spell Crumple" => s(
            &["Counter target spell. If that spell is countered this way, put it on the bottom of its owner's library instead of into that player's graveyard. Put Spell Crumple on the bottom of its owner's library."],
            |d, _| spell(d, vec![SPELL], vec![E::CounterToBottom(0).effect(), E::ThisSpellToBottom.effect()]),
        ),
        "Gomazoa" => s(
            &[
                "{T}: Put this creature and each creature it's blocking on top of their owners' libraries, then those players shuffle.",
            ],
            |d, _| {
                activated(d, "", true, vec![], vec![E::ThisAndBlockedShuffledAway.effect()]);
            },
        ),
        "Quickling" => s(
            &[
                "When this creature enters, sacrifice it unless you return another creature you control to its owner's hand.",
            ],
            |d, _| {
                let back = E::ReturnYours { what: Yours::AnotherCreature, or_sacrifice: true };
                on(d, When::Enters, vec![], vec![back.effect()]);
            },
        ),
        "Fleetfoot Panther" => s(
            &["When this creature enters, return a green or white creature you control to its owner's hand."],
            |d, _| {
                let back = E::ReturnYours { what: Yours::GreenOrWhiteCreature, or_sacrifice: false };
                on(d, When::Enters, vec![], vec![back.effect()]);
            },
        ),
        "Living Twister" => s(
            &[
                "{1}{R}, Discard a land card: This creature deals 2 damage to any target.",
                "{G}: Return a tapped land you control to its owner's hand.",
            ],
            |d, _| {
                let n = activated(d, "{1}{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].discard_land_card = true;
                let back = E::ReturnYours { what: Yours::TappedLand, or_sacrifice: false };
                activated(d, "{G}", false, vec![], vec![back.effect()]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GYPICK_SCRIPTED: &[&str] = &[
    "Port of Karfell",
    "Thrilling Encore",
    "Faith's Reward",
    "Roots of Wisdom",
    "Desecrator Hag",
    "The Mending of Dominaria",
    "Gerrard, Weatherlight Hero",
    "The Promise of Kahless",
    "Journey to Eternity",
    "Next of Kin",
    "Cass, Hand of Vengeance",
    "Three Dog, Galaxy News DJ",
    "Goldwardens' Gambit",
    "Triumph of Saint Katherine",
    "Unexpectedly Absent",
    "Riptide Gearhulk",
    "Spell Crumple",
    "Gomazoa",
    "Quickling",
    "Fleetfoot Panther",
    "Living Twister",
];
