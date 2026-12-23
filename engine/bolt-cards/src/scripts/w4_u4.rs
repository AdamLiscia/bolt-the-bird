//! Cards push 4, lane U4: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPbEffect;

const NONLAND: Filter = Filter {
    controller: Controller::Any,
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // "Choose one or more": mode k - 1 is the set of modes in the bits of k, in printed order. The
        // copy uses the creature's card, so it still works if the same spell bounced that creature.
        "Sublime Epiphany" => s(
            &[
                "Choose one or more —",
                "• Counter target spell.",
                "• Counter target activated or triggered ability.",
                "• Return target nonland permanent to its owner's hand.",
                "• Create a token that's a copy of target creature you control.",
                "• Target player draws a card.",
            ],
            |d, _| {
                type Mode = (Filter, fn(u8) -> Effect);
                let all: [Mode; 5] = [
                    (SPELL, Effect::Counter),
                    (Filter { abilities: true, spells: false, ..SPELL }, Effect::CounterSpellOrAbility),
                    (NONLAND, Effect::Bounce),
                    (YOUR_CREATURE, |slot| Effect::CopyToken { slot: Some(slot), haste_and_sacrifice: false, extra_subtype: None }),
                    (Filter::PLAYER, |slot| Effect::Draw { who: Who::TargetPlayer(slot), n: 1 }),
                ];
                let sets = (1u8..32).map(|bits| {
                    let (mut targets, mut effects) = (Vec::new(), Vec::new());
                    for (k, (filter, effect)) in all.iter().enumerate() {
                        if bits & (1 << k) != 0 {
                            effects.push(effect(targets.len() as u8));
                            targets.push(*filter);
                        }
                    }
                    Ability::new(targets, effects)
                });
                modes(d, sets.collect());
            },
        ),
        "Fertilid" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "{1}{G}, Remove a +1/+1 counter from this creature: Target player searches their library for a basic land card, puts it onto the battlefield tapped, then shuffles.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::BasicLand, to: SearchTo::Battlefield { tapped: true } };
                let n = activated(d, "{1}{G}", false, vec![Filter::PLAYER], vec![find]);
                d.activated[n].remove_plus_counters = 1;
            },
        ),
        // Evoke by a pitched card as Endurance (pg_d1). Each target gets at least 1 of the 4 damage, so
        // "any number" is at most four.
        "Fury" => s(
            &[
                "When this creature enters, it deals 4 damage divided as you choose among any number of target creatures and/or planeswalkers.",
                "Evoke—Exile a red card from your hand.",
            ],
            |d, _| {
                let mut burn = up_to(vec![CREATURE_OR_PLANESWALKER; 4], vec![Effect::DividedDamage]);
                burn.divide = 4;
                d.triggers.push(Trigger { when: When::Enters, ability: burn });
                d.mana_ext.pitch_with_life = Some((3, 0)); // a red card, no life
                d.mana_ext.evoke = true;
                d.mana_ext.evoke_by_pitch = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
            },
        ),
        // One trigger per discard; the card (slot 0) picks which of the three it is, as Waste Not.
        "Bone Miser" => s(
            &[
                "Whenever you discard a creature card, create a 2/2 black Zombie creature token.",
                "Whenever you discard a land card, add {B}{B}.",
                "Whenever you discard a noncreature, nonland card, draw a card.",
            ],
            |d, t| {
                let that = Filter { triggering: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::YouDiscard, vec![that], vec![Effect::LaneLpPb(LpPbEffect::WasteNot { zombie: t.zombie })]);
            },
        ),
        "Mindless Automaton" => s(
            &[
                "This creature enters with two +1/+1 counters on it.",
                "{1}, Discard a card: Put a +1/+1 counter on this creature.",
                "Remove two +1/+1 counters from this creature: Draw a card.",
            ],
            |d, _| {
                d.enters_counters = Some((2, Condition::Always));
                let n = activated(d, "{1}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
                d.activated[n].discard_any_card = true;
                let n = activated(d, "", false, vec![], vec![draw(1)]);
                d.activated[n].remove_plus_counters = 2;
            },
        ),
        "Persistent Constrictor" => s(
            &[
                "At the beginning of each opponent's upkeep, they lose 1 life and you put a -1/-1 counter on up to one target creature they control.",
                "Persist",
            ],
            |d, _| {
                let theirs = Filter { mppb_active_player: true, ..OPP_CREATURE };
                let lose = Effect::LoseLife { who: Who::ActivePlayer, n: 1 };
                let mut squeeze = up_to(vec![theirs], vec![lose, Effect::MinusCounter(0)]);
                squeeze.condition = Some(Condition::NotYourTurn);
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: false }, ability: squeeze });
                on(d, When::Dies, vec![], vec![Effect::Persist]);
            },
        ),
        // Partner with on the SlotPlayerSearches recipe (Timin, w3_d1). "Triggers only once each turn" is
        // checked as it resolves (the accepted cap).
        "Merry, Warden of Isengard" => s(
            &[
                "Partner with Pippin, Warden of Isengard",
                "Whenever one or more artifacts you control enter, create a 1/1 white Soldier creature token with lifelink. This ability triggers only once each turn.",
            ],
            |d, t| {
                let find = Effect::SlotPlayerSearches { slot: 0, what: SearchFor::Named(&["Pippin, Warden of Isengard"]), to: SearchTo::Hand };
                on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier_lifelink, n: 1 };
                on(d, When::OneOrMoreArtifactsYouControlEnter, vec![], vec![Effect::OnlyOnceEachTurn, soldier]);
            },
        ),
        // The black Dragon as Nim Deathmantle's black Zombie, the base 4/2 as Almost Perfect.
        "Eye of Nidhogg" => s(
            &[
                "Enchant creature",
                "Enchanted creature is a black Dragon with base power and toughness 4/2, has flying and deathtouch, and is goaded.",
                "When Eye of Nidhogg is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::FLYING.with(Keywords::DEATHTOUCH));
                d.statics.last_mut().expect("just added").base_pt = Some((4, 2));
                d.attached_colors_become = Some([false, false, true, false, false]);
                d.enchanted_creature_type_becomes = Some("Dragon");
                d.goads_enchanted = true;
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Otepec Huntmaster" => s(
            &["Dinosaur spells you cast cost {1} less to cast.", "{T}: Target Dinosaur gains haste until end of turn."],
            |d, _| {
                d.mana_ext.subtype_spell_discount = Some(("Dinosaur", 1));
                let dino = Filter { subtype: Some("Dinosaur"), ..CREATURE };
                activated(d, "", true, vec![dino], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }]);
            },
        ),
        // "Choose one" as one ability per mode with the same cost, so choosing the ability is choosing the
        // mode. "Skeleton, Spirit, or Zombie" is any permanent with one of those types.
        "Phoenix Down" => s(
            &[
                "{1}{W}, {T}, Exile this artifact: Choose one —",
                "• Return target creature card with mana value 4 or less from your graveyard to the battlefield tapped.",
                "• Exile target Skeleton, Spirit, or Zombie.",
            ],
            |d, _| {
                let dead = Filter { max_mana_value: Some(4), ..graveyard_cards(true, Controller::You) };
                let undead = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    any_permanent: true,
                    subtypes_any: &["Skeleton", "Spirit", "Zombie"],
                    ..Filter::ANY
                };
                for (target, effect) in [(dead, Effect::ReanimateTapped(0)), (undead, Effect::Exile(0))] {
                    let n = activated(d, "{1}{W}", true, vec![target], vec![effect]);
                    d.activated[n].exile_self = true;
                }
            },
        ),
        _ => None,
    }
}

pub const W4_U4_SCRIPTED: &[&str] = &[
    "Sublime Epiphany",
    "Fertilid",
    "Fury",
    "Bone Miser",
    "Mindless Automaton",
    "Persistent Constrictor",
    "Merry, Warden of Isengard",
    "Eye of Nidhogg",
    "Otepec Huntmaster",
    "Phoenix Down",
];
