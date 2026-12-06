//! Playgroup decks, Mac lane G: The Gitrog Monster (NL 305). Conventions: docs/lane-brief.md. Card
//! text: assets/CMD_oracle.json. Tests: tests/pg_lp_g.rs. Engine pieces: bolt-core/src/game/lp_g.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpGEffect;

/// An empty static, so the permanent is among the game's static sources (as lane C's).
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

/// A land card in your graveyard (a target).
const YOUR_GRAVEYARD_LAND: Filter = Filter {
    land_cards: true,
    ..graveyard_cards(false, Controller::You)
};

fn lane(e: LpGEffect) -> Effect {
    Effect::LaneLpG(e)
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Constant Mists" => s(
            &["Buyback\u{2014}Sacrifice a land.", "Prevent all combat damage that would be dealt this turn."],
            |d, _| {
                // Buyback as Walk the Aeons's: cast kicked, the engine sacrifices the land (a tapped
                // one first) and the card returns to its owner's hand as it resolves.
                d.kicker = Some(ManaCost::default());
                d.buyback_sacrifice = Some(("Land", 1));
                spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
            },
        ),
        "Culling Ritual" => s(
            &["Destroy each nonland permanent with mana value 2 or less. Add {B} or {G} for each permanent destroyed this way."],
            |d, _| spell(d, vec![], vec![lane(LpGEffect::CullingRitual)]),
        ),
        "Elvish Reclaimer" => s(
            &[
                "This creature gets +2/+2 as long as there are three or more land cards in your graveyard.",
                "{2}, {T}, Sacrifice a land: Search your library for a land card, put it onto the battlefield tapped, then shuffle.",
            ],
            |d, _| {
                d.statics.push(Static {
                    condition: Some(StaticCondition::LpGLandCardsInGraveyardAtLeast(3)),
                    power: 2,
                    toughness: 2,
                    ..listed_static()
                });
                let fetch = search(SearchFor::Land, SearchTo::Battlefield { tapped: true });
                let n = activated(d, "{2}", true, vec![], vec![fetch]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        "Glacial Chasm" => s(
            &[
                "Cumulative upkeep\u{2014}Pay 2 life.",
                "When this land enters, sacrifice a land.",
                "Creatures you control can't attack.",
                "Prevent all damage that would be dealt to you.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![lane(LpGEffect::CumulativeUpkeepPayLife(2))]);
                on(d, When::Enters, vec![], vec![Effect::SacrificeLands(1)]);
                d.zones.lpg_your_creatures_cant_attack = true;
                d.zones.lpg_prevent_damage_to_you = true;
                d.statics.push(listed_static());
            },
        ),
        "Life from the Loam" => s(
            &["Return up to three target land cards from your graveyard to your hand.", "Dredge 3"],
            |d, _| {
                let f = YOUR_GRAVEYARD_LAND;
                d.spell = Some(up_to(vec![f, f, f], vec![Effect::Bounce(0), Effect::Bounce(1), Effect::Bounce(2)]));
                d.zones.lpg_dredge = 3;
            },
        ),
        "Lotus Field" => s(
            &["This land enters tapped.", "When this land enters, sacrifice two lands.", "{T}: Add three mana of any one color."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::SacrificeLands(2)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_amount = 3;
            },
        ),
        "Nissa, Resurgent Animist" => s(
            &["Landfall \u{2014} Whenever a land you control enters, add one mana of any color. Then if this is the second time this ability has resolved this turn, reveal cards from the top of your library until you reveal an Elf or Elemental card. Put that card into your hand and the rest on the bottom of your library in a random order."],
            |d, _| {
                let effects = vec![Effect::AddManaAnyColor, lane(LpGEffect::NissaSecondResolutionReveal)];
                on(d, When::LandYouControlEnters, vec![], effects);
            },
        ),
        "Nurturing Peatland" => s(
            &["{T}, Pay 1 life: Add {B} or {G}.", "{1}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                // As Sunbaked Canyon: a mana ability activated at priority.
                let n = activated(d, "", true, vec![], vec![Effect::AddManaEither(Color::Black, Color::Green)]);
                d.activated[n].life = 1;
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Rain of Filth" => s(
            &["Until end of turn, lands you control gain \"Sacrifice this land: Add {B}.\""],
            |d, _| spell(d, vec![], vec![lane(LpGEffect::LandsGainSacrificeForBlackThisTurn)]),
        ),
        "Realms Uncharted" => s(
            &["Search your library for up to four land cards with different names and reveal them. An opponent chooses two of those cards. Put the chosen cards into your graveyard and the rest into your hand. Then shuffle."],
            |d, _| spell(d, vec![], vec![lane(LpGEffect::RealmsUncharted)]),
        ),
        "Skirge Familiar" => s(&["Discard a card: Add {B}."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Black, n: 1 }]);
            d.activated[n].discard_cost = true;
        }),
        "Squandered Resources" => s(
            &["Sacrifice a land: Add one mana of any type the sacrificed land could produce."],
            |d, _| {
                let n = activated(d, "", false, vec![], vec![lane(LpGEffect::AddManaSacrificedLandCouldProduce)]);
                d.activated[n].sacrifice_land = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Titania, Protector of Argoth" => s(
            &[
                "When Titania enters, return target land card from your graveyard to the battlefield.",
                "Whenever a land you control is put into a graveyard from the battlefield, create a 5/3 green Elemental creature token.",
            ],
            |d, t| {
                on(d, When::Enters, vec![YOUR_GRAVEYARD_LAND], vec![Effect::Reanimate(0)]);
                let token = Effect::CreateToken { who: Who::You, def: t.elemental_5_3_green, n: 1 };
                on(d, When::LpGLandYouControlToGraveyardFromBattlefield, vec![], vec![token]);
            },
        ),
        "Undergrowth Recon" => s(
            &["At the beginning of your upkeep, return target land card from your graveyard to the battlefield tapped."],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![YOUR_GRAVEYARD_LAND], vec![Effect::ReanimateTapped(0)]);
            },
        ),
        "Zuran Orb" => s(&["Sacrifice a land: You gain 2 life."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            d.activated[n].sacrifice_land = true;
        }),
        _ => None,
    }
}

pub const PG_LP_G_SCRIPTED: &[&str] = &[
    "Constant Mists",
    "Culling Ritual",
    "Elvish Reclaimer",
    "Glacial Chasm",
    "Life from the Loam",
    "Lotus Field",
    "Nissa, Resurgent Animist",
    "Nurturing Peatland",
    "Rain of Filth",
    "Realms Uncharted",
    "Skirge Familiar",
    "Squandered Resources",
    "Titania, Protector of Argoth",
    "Undergrowth Recon",
    "Zuran Orb",
];
