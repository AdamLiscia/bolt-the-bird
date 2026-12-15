//! 12-14 wanted batch, core group (f3): cards that needed new bolt-core pieces. Muldrotha's two:
//! Oko, Thief of Crowns (`LpPaEffect::BecomeCreatureForm`, `TypeChange::creature_form`) and
//! Pernicious Deed (`LpPaEffect::DestroyEachMvAtMostX`). Corrupting Influence's nine (lane PA
//! effects and `LpPaExt` flags, game/lp_pa.rs). Tests: tests/wanted_core.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

/// "target artifact or creature": anyone's.
const ARTIFACT_OR_CREATURE: Filter = Filter {
    players: false,
    planeswalkers: false,
    artifacts: true,
    ..Filter::ANY
};

const GREEN: [bool; 5] = [false, false, false, false, true];

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Oko, Thief of Crowns" => s(
            &[
                "+2: Create a Food token.",
                "+1: Target artifact or creature loses all abilities and becomes a green Elk creature with base power and toughness 3/3.",
                "\u{2212}5: Exchange control of target artifact or creature you control and target creature an opponent controls with power 3 or less.",
            ],
            |d, t| {
                loyalty(d, 2, Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]));
                let elk = LpPaEffect::BecomeCreatureForm { slot: 0, subtype: "Elk", pt: (3, 3), colors: GREEN };
                loyalty(d, 1, Ability::new(vec![ARTIFACT_OR_CREATURE], vec![Effect::LaneLpPa(elk)]));
                // CR 701.12b: neither changes unless both are still legal (LpPaEffect::ExchangeControl).
                let yours = ARTIFACT_OR_CREATURE.controlled_by(Controller::You);
                let theirs = Filter { creature_max_power: Some(3), ..CREATURE.controlled_by(Controller::Opponent) };
                loyalty(d, -5, Ability::new(vec![yours, theirs], vec![Effect::LaneLpPa(LpPaEffect::ExchangeControl(0, 1))]));
            },
        ),
        "Pernicious Deed" => s(
            &["{X}, Sacrifice this enchantment: Destroy each artifact, creature, and enchantment with mana value X or less."],
            |d, _| {
                let deed = LpPaEffect::DestroyEachMvAtMostX { nonland: false };
                let n = activated(d, "{X}", false, vec![], vec![Effect::LaneLpPa(deed)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- Corrupting Influence (Adam) ----
        "Expand the Sphere" => s(
            &["Look at the top six cards of your library. Put up to two land cards from among them onto the battlefield tapped and the rest on the bottom of your library in a random order. If you put fewer than two lands onto the battlefield this way, proliferate a number of times equal to the difference."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::TopLandsTappedProliferateShort { n: 6, up_to: 2 })]),
        ),
        "Feed the Infection" => s(
            &[
                "You draw three cards and you lose 3 life.",
                "Corrupted \u{2014} Each opponent who has three or more poison counters loses 3 life.",
            ],
            |d, _| {
                let corrupted = LpPaEffect::EachPoisonedOpponentLoses { poison: 3, n: 3 };
                spell(
                    d,
                    vec![],
                    vec![draw(3), Effect::LoseLife { who: Who::You, n: 3 }, Effect::LaneLpPa(corrupted)],
                );
            },
        ),
        "Fumigate" => s(
            &["Destroy all creatures. You gain 1 life for each creature destroyed this way."],
            |d, _| spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::DestroyAllCreaturesGainPerDestroyed)]),
        ),
        "Geth's Summons" => s(
            &[
                "Return up to one target creature card from your graveyard to the battlefield.",
                "Corrupted \u{2014} For each opponent who has three or more poison counters as you cast this spell, put up to one target creature card from that player's graveyard onto the battlefield under your control.",
            ],
            |d, _| {
                // Slot 0: yours. Then one optional slot per opponent (lane PD's per-player slots),
                // only that player's cards and only if they have 3+ poison: checked as the targets
                // are chosen (as it's cast) and again on resolution (poison doesn't go down on its own).
                let theirs = Filter {
                    lppa_owner_poison_at_least: 3,
                    ..graveyard_cards(true, Controller::Opponent)
                };
                let mut targets = vec![graveyard_cards(true, Controller::You)];
                targets.extend(per_player(theirs, bolt_core::LpPdSlot::EachUpTo));
                let effects = (0..targets.len() as u8).map(Effect::Reanimate).collect();
                d.spell = Some(up_to(targets, effects));
            },
        ),
        "Phyrexian Atlas" => s(
            &[
                "{T}: Add one mana of any color.",
                "Corrupted \u{2014} Whenever this artifact becomes tapped, each opponent who has three or more poison counters loses 1 life.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let corrupted = LpPaEffect::EachPoisonedOpponentLoses { poison: 3, n: 1 };
                on(d, When::BecomesTapped, vec![], vec![Effect::LaneLpPa(corrupted)]); // City of Brass
            },
        ),
        "Phyrexian Rebirth" => s(
            &["Destroy all creatures, then create an X/X colorless Phyrexian Horror artifact creature token, where X is the number of creatures destroyed this way."],
            |d, t| {
                let def = t.grown("horror_x_artifact_colorless");
                spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::DestroyAllCreaturesThenTokenXxX { def })]);
            },
        ),
        "Phyrexian Vindicator" => s(
            &["If damage would be dealt to this creature, prevent that damage. When damage is prevented this way, this creature deals that much damage to any other target."],
            |d, _| {
                // Trigger 0 (`Game::lppa_vindicator_prevents` queues it with the amount).
                d.lp_pa.prevent_damage_redirect = true;
                let other = Filter { other: true, ..Filter::ANY };
                on(d, When::Never, vec![other], vec![Effect::DamageAmountToAny(0)]);
            },
        ),
        "Trailblazer's Boots" => s(&["Equipped creature has nonbasic landwalk.", "Equip {2}"], |d, _| {
            d.lp_pa.equipped_nonbasic_landwalk = true;
            equip(d, "{2}");
        }),
        "Wurmquake" => s(
            &[
                "Corrupted \u{2014} Create an X/X green Phyrexian Wurm creature token with trample and toxic 1, where X is the amount of mana spent to cast this spell. Then for each opponent with three or more poison counters, you create another one of those tokens.",
                "Flashback {8}{G}{G}",
            ],
            |d, t| {
                let def = t.grown("wurm_x_green_trample_toxic1");
                spell(d, vec![], vec![Effect::LaneLpPa(LpPaEffect::TokensManaSpentXxXPerPoisonedOpponent { def, poison: 3 })]);
                d.flashback = ManaCost::parse("{8}{G}{G}");
            },
        ),
        _ => None,
    }
}

pub const WANTED_CORE_SCRIPTED: &[&str] = &[
    "Oko, Thief of Crowns",
    "Pernicious Deed",
    "Expand the Sphere",
    "Feed the Infection",
    "Fumigate",
    "Geth's Summons",
    "Phyrexian Atlas",
    "Phyrexian Rebirth",
    "Phyrexian Vindicator",
    "Trailblazer's Boots",
    "Wurmquake",
];
