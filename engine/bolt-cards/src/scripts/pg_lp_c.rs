//! Playgroup decks, Mac lane C: Dakkon Blackblade (NL 475, Time's deck). Conventions:
//! docs/lane-brief.md. Card text: assets/CMD_oracle.json. Tests: tests/pg_lp_c.rs. Engine pieces:
//! bolt-core/src/game/lp_c.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpCEffect;

/// An empty static, so the permanent is among the game's static sources (as Kormus Bell's).
fn listed_static() -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Aether Spellbomb" => s(
            &[
                "{U}, Sacrifice this artifact: Return target creature to its owner's hand.",
                "{1}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                let n = activated(d, "{U}", false, vec![CREATURE], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Back to Basics" => s(&["Nonbasic lands don't untap during their controllers' untap steps."], |d, _| {
            d.mana_ext.nonbasic_lands_dont_untap = true;
            d.statics.push(listed_static());
        }),
        "Baleful Strix" => s(&["When this creature enters, draw a card."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1)]);
        }),
        "Cursed Totem" => s(&["Activated abilities of creatures can't be activated."], |d, _| {
            d.mana_ext.stops_creature_abilities = true;
            d.statics.push(listed_static());
        }),
        "Delay" => s(
            &["Counter target spell. If the spell is countered this way, exile it with three time counters on it instead of putting it into its owner's graveyard. If it doesn't have suspend, it gains suspend."],
            |d, _| {
                let delay = LpCEffect::CounterExileSuspended { slot: 0, time_counters: 3 };
                spell(d, vec![SPELL], vec![Effect::LaneLpC(delay)]);
            },
        ),
        "Dress Down" => s(
            &[
                "When this enchantment enters, draw a card.",
                "Creatures lose all abilities.",
                "At the beginning of the end step, sacrifice this enchantment.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                d.mana_ext.creatures_lose_all_abilities = true;
                d.statics.push(listed_static());
                on(d, When::EndStep { your_turn_only: false }, vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "March of Swirling Mist" => s(
            &[
                "As an additional cost to cast this spell, you may exile any number of blue cards from your hand. This spell costs {2} less to cast for each card exiled this way.",
                "Up to X target creatures phase out.",
            ],
            |d, _| {
                d.mana_ext.exile_blue_cards_for_two_less = true;
                // "Up to X": the slots past X aren't legal (as Kozilek's Command's).
                const UP_TO: u8 = 10;
                let creature = Filter { up_to_x: true, ..CREATURE };
                let effects = (0..UP_TO).map(Effect::PhaseOutSlot).collect();
                spell(d, vec![creature; UP_TO as usize], effects);
                d.spell.as_mut().expect("just set").min_targets = Some(0);
            },
        ),
        "Notion Thief" => s(
            &["If an opponent would draw a card except the first one they draw in each of their draw steps, instead that player skips that draw and you draw a card."],
            |d, _| d.mana_ext.steals_opponents_extra_draws = true,
        ),
        "Ranger-Captain of Eos" => s(
            &[
                "When this creature enters, you may search your library for a creature card with mana value 1 or less, reveal it, put it into your hand, then shuffle.",
                "Sacrifice this creature: Your opponents can't cast noncreature spells this turn.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::CreatureMvAtMost(1), SearchTo::Hand)]);
                let lock = Effect::LaneLpC(LpCEffect::OpponentsCantCastNoncreatureThisTurn);
                let n = activated(d, "", false, vec![], vec![lock]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Sevinne's Reclamation" => s(
            &[
                "Return target permanent card with mana value 3 or less from your graveyard to the battlefield. If this spell was cast from a graveyard, you may copy this spell and may choose a new target for the copy.",
                "Flashback {4}{W}",
            ],
            |d, _| {
                d.flashback = ManaCost::parse("{4}{W}");
                let card = Filter {
                    permanent_cards: true,
                    max_mana_value: Some(3),
                    ..graveyard_cards(false, Controller::You)
                };
                let effects = vec![
                    Effect::Reanimate(0),
                    Effect::LaneLpC(LpCEffect::MayIfCastFromGraveyard),
                    Effect::LaneLpC(LpCEffect::CopyThisSpell),
                ];
                spell(d, vec![card], effects);
            },
        ),
        "Snapcaster Mage" => s(
            &["When this creature enters, target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::GrantFlashback(0)]);
            },
        ),
        "Spellseeker" => s(
            &["When this creature enters, you may search your library for an instant or sorcery card with mana value 2 or less, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                let what = SearchFor::InstantOrSorceryMvAtMost(2);
                may(d, When::Enters, vec![], vec![search(what, SearchTo::Hand)]);
            },
        ),
        _ => None,
    }
}

pub const PG_LP_C_SCRIPTED: &[&str] = &[
    "Aether Spellbomb",
    "Back to Basics",
    "Baleful Strix",
    "Cursed Totem",
    "Delay",
    "Dress Down",
    "March of Swirling Mist",
    "Notion Thief",
    "Ranger-Captain of Eos",
    "Sevinne's Reclamation",
    "Snapcaster Mage",
    "Spellseeker",
];
