//! Cards push 4, core lane gyback: graveyard cards and a few others, by game/w4c_gyback.rs. Card text:
//! assets/CMD_oracle*.json. Tests: tests/w4_c_gyback.rs.

use super::*;
use bolt_core::game::w3c_e::W3cECards;
use bolt_core::game::w4c_gyback::W4cGybackEffect as E;
use bolt_core::LpPdCheck;

// Parked:
// Cramped Vents // Access Maze: [needs:lane=dmgtrig2,addcost] the first door is dmgtrig2's `excess`. For the
//   second, addcost's `life_instead` (Demon of Fate's Design) needs two more words: any spell, from hand
//   only, and only while door 1 of the Room is unlocked. Claim kept.
// Grist, the Hunger Tide: [needs:other] a card that's a creature card everywhere but on the battlefield:
//   every place that reads a card's printed types in hands, libraries, graveyards, exile and on the stack.
//   The token exists (`insect_1_1_black_green`). Claim released.
// Nezumi Graverobber // Nighteyes the Desecrator: [needs:other] flip cards (CR 710), and the pool row has
//   no Nighteyes half. Not scripted on any branch. Claim released.

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Azorius Guildmage" => s(
            &["{2}{W}: Tap target creature.", "{2}{U}: Counter target activated ability."],
            |d, _| {
                activated(d, "{2}{W}", false, vec![CREATURE], vec![Effect::Tap(0)]);
                let ability = Filter {
                    abilities: true,
                    spells: false,
                    lp_pd_check: LpPdCheck::W4cGybackActivatedAbility,
                    ..SPELL
                };
                activated(d, "{2}{U}", false, vec![ability], vec![Effect::CounterSpellOrAbility(0)]);
            },
        ),
        "Vault 21: House Gambit" => s(
            &[
                "I, II \u{2014} Discard a card, then draw a card.",
                "III \u{2014} Reveal up to five nonland cards from your hand. For each of those cards that has the same mana value as another card revealed this way, create a Treasure token.",
            ],
            |d, t| {
                for n in 1..=2 {
                    chapter(d, n, Ability::new(vec![], vec![discard(1), draw(1)]));
                }
                let reveal = E::RevealForTokens { max: 5, def: t.treasure };
                chapter(d, 3, Ability::new(vec![], vec![reveal.effect()]));
            },
        ),
        // Monk Idealist's (w3_d1), optional.
        "Auramancer" => s(
            &["When this creature enters, you may return target enchantment card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { enchantment_cards: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Nucklavee" => s(
            &[
                "When this creature enters, you may return target red sorcery card from your graveyard to your hand.",
                "When this creature enters, you may return target blue instant card from your graveyard to your hand.",
            ],
            |d, _| {
                let yours = graveyard_cards(false, Controller::You);
                let sorcery = Filter {
                    color: Some(Color::Red as u8),
                    lp_pd_check: LpPdCheck::W4cGybackSorceryCard,
                    ..yours
                };
                let instant = Filter {
                    color: Some(Color::Blue as u8),
                    w3ce: W3cECards::Instant,
                    ..yours
                };
                may(d, When::Enters, vec![sorcery], vec![Effect::Bounce(0)]);
                may(d, When::Enters, vec![instant], vec![Effect::Bounce(0)]);
            },
        ),
        "Wake the Dead" => s(
            &[
                "Cast this spell only during combat on an opponent's turn.",
                "Return X target creature cards from your graveyard to the battlefield. Sacrifice those creatures at the beginning of the next end step.",
            ],
            |d, _| {
                d.lp_o.cast_only_during_opponents_combat = true;
                // "X target": as Entreat the Dead (pre_sb.rs).
                let mut effects: Vec<Effect> = (0..20).map(Effect::Reanimate).collect();
                effects.push(E::SacrificeTargetsAtNextEnd.effect());
                let mut a = Ability::new(vec![graveyard_cards(true, Controller::You); 20], effects);
                a.min_targets = Some(0);
                a.targets_exactly_x = true;
                d.spell = Some(a);
            },
        ),
        "Scrabbling Claws" => s(
            &[
                "{T}: Target player exiles a card from their graveyard.",
                "{1}, Sacrifice this artifact: Exile target card from a graveyard. Draw a card.",
            ],
            |d, _| {
                let own = E::PlayerExilesFromGraveyard(0);
                activated(d, "", true, vec![Filter::PLAYER], vec![own.effect()]);
                let card = graveyard_cards(false, Controller::Any);
                let n = activated(d, "{1}", false, vec![card], vec![Effect::Exile(0), draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_GYBACK_SCRIPTED: &[&str] = &[
    "Azorius Guildmage",
    "Vault 21: House Gambit",
    "Auramancer",
    "Nucklavee",
    "Wake the Dead",
    "Scrabbling Claws",
];
