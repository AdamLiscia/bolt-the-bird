//! Cards week 12-20, lane WB: the still-unsupported cards of four playgroup decks (Temur Roar,
//! Magda, World Shaper, Jurassic Park), card-only (no engine-core changes). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/week_wb.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- World Shaper (Spr3adsh33t) ----
        // As Pernicious Deed's X sweep, the nonland form (planeswalkers and battles included).
        "Gaze of Granite" => s(
            &["Destroy each nonland permanent with mana value X or less."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![Effect::LaneLpPa(LpPaEffect::DestroyEachMvAtMostX {
                        nonland: true,
                    })],
                )
            },
        ),
        // ---- Magda (Time) ----
        // Maze's End's "Return this ... to its owner's hand" cost; no target and it adds mana, so it's
        // a mana ability (CR 605.1a) that resolves at once, only as a sorcery.
        "Grinning Ignus" => s(
            &["{R}, Return this creature to its owner's hand: Add {C}{C}{R}. Activate only as a sorcery."],
            |d, _| {
                let mana = vec![
                    Effect::AddColorless(2),
                    Effect::AddMana {
                        color: Color::Red,
                        n: 1,
                    },
                ];
                let n = activated(d, "{R}", false, vec![], mana);
                d.activated[n].sorcery = true;
                d.activated[n].lppb_return_self = true;
            },
        ),
        // As Fervor's haste and Sylvan Safekeeper's "Sacrifice a land" cost (the player picks the land).
        "Hammer of Purphoros" => s(
            &[
                "Creatures you control have haste.",
                "{2}{R}, {T}, Sacrifice a land: Create a 3/3 colorless Golem enchantment artifact creature token.",
            ],
            |d, t| {
                static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
                let golem = Effect::CreateToken { who: Who::You, def: t.grown("golem_3_3_enchantment_artifact"), n: 1 };
                let n = activated(d, "{2}{R}", true, vec![], vec![golem]);
                d.activated[n].sacrifice_land = true;
            },
        ),
        // Landfall on `When::LandYouControlEnters`; the dies trigger as pg_lp_a's "this or another Angel
        // you control dies" (Omnath's last known information deals the damage).
        "Omnath, Locus of Rage" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, create a 5/5 red and green Elemental creature token.",
                "Whenever Omnath or another Elemental you control dies, Omnath deals 3 damage to any target.",
            ],
            |d, t| {
                let elemental = Effect::CreateToken { who: Who::You, def: t.grown("elemental_5_5_red_green"), n: 1 };
                on(d, When::LandYouControlEnters, vec![], vec![elemental]);
                let when = When::ThisOrAnotherYouControlDiesWithSubtype("Elemental");
                on(d, when, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
            },
        ),
        // ---- Temur Roar (Adam) ----
        // Kicker and the intervening "if it was kicked" as Wanted lane C's kicker ETBs.
        "Verix Bladewing" => s(
            &[
                "Kicker {3}",
                "When Verix Bladewing enters, if it was kicked, create Karox Bladewing, a legendary 4/4 red Dragon creature token with flying.",
            ],
            |d, t| {
                d.kicker = ManaCost::parse("{3}");
                let karox = Effect::CreateToken { who: Who::You, def: t.grown("karox_bladewing"), n: 1 };
                conditional(d, When::Enters, Condition::Kicked, vec![], vec![karox]);
            },
        ),
        // ---- Scions and spellcraft (NL 1319) ----
        // As Orzhov Signet's two-mana ability.
        "Desolate Mire" => s(&["{1}, {T}: Add {W}{B}."], |d, _| two_mana_wb(d)),
        // Typed tapped duals: the land types' mana, as the Triomes.
        "Sunlit Marsh" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::White, Color::Black)),
        "Contaminated Aquifer" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::Blue, Color::Black)),
        "Idyllic Beachfront" => s(&["This land enters tapped."], |d, _| tapped_dual(d, Color::White, Color::Blue)),
        // Merciless Eviction's creature mode.
        "Final Judgment" => s(&["Exile all creatures."], |d, _| spell(d, vec![], vec![Effect::ExileAllOfType(1)])),
        // Partner with as Sylvia Brightspear's; Highspire Bell-Ringer's second-spell discount.
        "Alisaie Leveilleur" => s(
            &[
                "Partner with Alphinaud Leveilleur",
                "Dualcast \u{2014} The second spell you cast each turn costs {2} less to cast.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Alphinaud Leveilleur"]), SearchTo::Hand)]);
                d.second_spell_discount = 2;
            },
        ),
        // Partner with as above; flurry's "whenever you cast your second spell each turn".
        "Alphinaud Leveilleur" => s(
            &[
                "Partner with Alisaie Leveilleur",
                "Eukrasia \u{2014} Whenever you cast your second spell each turn, draw a card.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::Named(&["Alisaie Leveilleur"]), SearchTo::Hand)]);
                flurry(d, vec![], vec![draw(1)]);
            },
        ),
        // Ward as Gisa's; Rogue's Passage's "can't be blocked this turn" with a +1/+0 pump.
        "Hraesvelgr of the First Brood" => s(
            &[
                "Flying, vigilance, ward {2}",
                "Shiva's Aid \u{2014} When Hraesvelgr enters and whenever you cast a noncreature spell, target creature gets +1/+0 until end of turn and can't be blocked this turn.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING).with(Keywords::VIGILANCE);
                d.ward = ManaCost::parse("{2}");
                let aid = || {
                    vec![
                        Effect::Pump { slot: 0, power: 1, toughness: 0 },
                        Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE },
                    ]
                };
                on(d, When::Enters, vec![CREATURE], aid());
                on(d, When::YouCastNoncreature, vec![CREATURE], aid());
            },
        ),
        // An Adventure as Realm-Cloaked Giant's; Minor Misstep's mana-value counter.
        "Hypnotic Sprite // Mesmeric Glare" => s(&["Omen: Counter target spell with mana value 3 or less."], |d, _| {
            omen(d, Ability::new(vec![Filter { max_mana_value: Some(3), ..SPELL }], vec![Effect::Counter(0)]));
            d.adventure = true;
        }),
        // As Oblivion Ring's "until this leaves" exile.
        "White Auracite" => s(
            &[
                "When this artifact enters, exile target nonland permanent an opponent controls until this artifact leaves the battlefield.",
                "{T}: Add {W}.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
                d.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        // Ghost Quarter's destroy-and-fetch, then the controller's own optional basic search.
        "Demolition Field" => s(
            &[
                "{T}: Add {C}.",
                "{2}, {T}, Sacrifice this land: Destroy target nonbasic land an opponent controls. That land's controller may search their library for a basic land card, put it onto the battlefield, then shuffle. You may search your library for a basic land card, put it onto the battlefield, then shuffle.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let theirs = Filter {
                    players: false,
                    creatures: false,
                    planeswalkers: false,
                    lands: true,
                    nonbasic: true,
                    controller: Controller::Opponent,
                    ..Filter::ANY
                };
                let effects = vec![
                    Effect::DestroyControllerMayFetchBasic(0),
                    Effect::MayContinue,
                    search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: false }),
                ];
                let n = activated(d, "{2}", true, vec![theirs], effects);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- Sultai Arisen (NL 1323 / 1611) ----
        "Stitcher's Supplier" => s(&["When this creature enters or dies, mill three cards."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
            on(d, When::Dies, vec![], vec![Effect::Mill { who: Who::You, n: 3 }]);
        }),
        "Hedron Crab" => s(
            &["Landfall \u{2014} Whenever a land you control enters, target player mills three cards."],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            },
        ),
        // Phyrexian Reclamation's return, on a sacrificed land.
        "Memorial to Folly" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {B}.",
                "{2}{B}, {T}, Sacrifice this land: Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black]));
                let n = activated(d, "{2}{B}", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Nyx Weaver" => s(
            &[
                "At the beginning of your upkeep, mill two cards.",
                "{1}{B}{G}, Exile this creature: Return target card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Mill { who: Who::You, n: 2 }]);
                let n = activated(d, "{1}{B}{G}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
                d.activated[n].exile_self = true;
            },
        ),
        // Landfall counters; Survival of the Fittest's "Discard a creature card" cost.
        "Floral Evoker" => s(
            &[
                "Landfall \u{2014} Whenever a land you control enters, put a +1/+1 counter on this creature.",
                "{G}, Discard a creature card: Return target land card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                on(d, When::LandYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{G}", false, vec![land], vec![Effect::ReturnTapped(0)]);
                d.activated[n].discard_creature_card = true;
            },
        ),
        // Inspiration from Beyond's mill-then-return; the pick may be declined ("you may").
        "Grapple with the Past" => s(
            &["Mill three cards, then you may return a creature or land card from your graveyard to your hand."],
            |d, _| {
                spell(
                    d,
                    vec![],
                    vec![Effect::Mill { who: Who::You, n: 3 }, Effect::ReturnFromGraveyard { pick: Pick::CreatureOrLand }],
                )
            },
        ),
        _ => None,
    }
}

/// "{1}, {T}: Add {W}{B}." (Desolate Mire), as the Signets.
fn two_mana_wb(d: &mut CardDef) {
    d.paid_mana = Some((
        ManaCost::parse("{1}").expect("a mana cost"),
        [ManaSource::of(&[Color::White]), ManaSource::of(&[Color::Black])],
    ));
}

/// A two-type land that enters tapped ("({T}: Add {a} or {b}.)" is reminder text).
fn tapped_dual(d: &mut CardDef, a: Color, b: Color) {
    d.enters_tapped = true;
    d.mana = Some(ManaSource::of(&[a, b]));
}

pub const WEEK_WB_SCRIPTED: &[&str] = &[
    "Gaze of Granite",
    "Grinning Ignus",
    "Hammer of Purphoros",
    "Omnath, Locus of Rage",
    "Verix Bladewing",
    "Desolate Mire",
    "Sunlit Marsh",
    "Contaminated Aquifer",
    "Idyllic Beachfront",
    "Final Judgment",
    "Alisaie Leveilleur",
    "Alphinaud Leveilleur",
    "Hraesvelgr of the First Brood",
    "Hypnotic Sprite // Mesmeric Glare",
    "White Auracite",
    "Demolition Field",
    "Stitcher's Supplier",
    "Hedron Crab",
    "Memorial to Folly",
    "Nyx Weaver",
    "Floral Evoker",
    "Grapple with the Past",
];
