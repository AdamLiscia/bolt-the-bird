//! Cards push 3, lane L14: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l14.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpAEffect;

/// No object of any kind; a base to switch kinds on.
const NOTHING: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    ..Filter::ANY
};
const LAND: Filter = Filter {
    lands: true,
    ..NOTHING
};
const PERMANENT: Filter = Filter {
    any_permanent: true,
    ..NOTHING
};

/// "Cycling {cost}", as pre_ra's.
fn cycling(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![draw(1)]);
    d.activated[n].from_hand_discard = true;
}

/// "Foretell {cost}", as pre_ra's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

/// "Evoke {cost}", as Slithermuse's (pg_grow_r10_pa).
fn evoke(d: &mut CardDef, cost: &str) {
    d.alt_cost = Some((ManaCost::parse(cost).expect("cost"), 0));
    d.mana_ext.evoke = true;
    on(d, When::Enters, vec![], vec![Effect::SacrificeIfEvoked]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Vigilante Justice" => s(&["Whenever a Human you control enters, this enchantment deals 1 damage to any target."], |d, _| {
            on(d, When::SubtypeYouControlEnters("Human"), vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Saw It Coming" => s(&["Counter target spell.", "Foretell {1}{U}"], |d, _| {
            spell(d, vec![SPELL], vec![Effect::Counter(0)]);
            foretell(d, "{1}{U}");
        }),
        "Faultgrinder" => s(&["When this creature enters, destroy target land.", "Evoke {4}{R}"], |d, _| {
            on(d, When::Enters, vec![LAND], vec![Effect::Destroy(0)]);
            evoke(d, "{4}{R}");
        }),
        // "X target": X slots of one filter (one target word, so no creature twice), exactly X filled.
        "Dregs of Sorrow" => s(&["Destroy X target nonblack creatures. Draw X cards."], |d, _| {
            d.mana_ext.w4c_bugs18.leaves_at_once = true;
            let nonblack = Filter { not_color: Some(2), ..CREATURE };
            let mut effects: Vec<Effect> = (0..20).map(Effect::Destroy).collect();
            effects.push(Effect::DrawX);
            let mut a = Ability::new(vec![nonblack; 20], effects);
            a.min_targets = Some(0);
            a.targets_exactly_x = true;
            d.spell = Some(a);
        }),
        // The discount as Fortune Teller's Talent's level 3, always on.
        "Sage of the Beyond" => s(&["Spells you cast from anywhere other than your hand cost {2} less to cast.", "Foretell {4}{U}"], |d, _| {
            d.mana_ext.not_from_hand_discount = Some((1, 2));
            foretell(d, "{4}{U}");
        }),
        "Vizier of Tumbling Sands" => s(
            &["{T}: Untap another target permanent.", "Cycling {1}{U}", "When you cycle this card, untap target permanent."],
            |d, _| {
                activated(d, "", true, vec![Filter { other: true, ..PERMANENT }], vec![Effect::UntapTarget(0)]);
                cycling(d, "{1}{U}");
                on(d, When::YouCycleThis, vec![PERMANENT], vec![Effect::UntapTarget(0)]);
            },
        ),
        // As Jeska's Will's exile and Necropotence's skip.
        "Wild Wasteland" => s(
            &["Skip your draw step.", "At the beginning of your upkeep, exile the top two cards of your library. You may play those cards this turn."],
            |d, _| {
                d.skip_draw_step = true;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::ExileTopToPlayThisTurn(2)]);
            },
        ),
        // As Dormant Volcano (w2_l6).
        "Everglades" => s(
            &[
                "This land enters tapped.",
                "When this land enters, sacrifice it unless you return an untapped Swamp you control to its owner's hand.",
                "{T}: Add {C}{B}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![Effect::LaneLpA(LpAEffect::ReturnUntappedSubtypeOrSacrifice("Swamp"))]);
                let colorless = ManaSource { colorless: true, ..ManaSource::default() };
                d.paid_mana = Some((ManaCost::default(), [colorless, ManaSource::of(&[Color::Black])]));
            },
        ),
        // The reflexive trigger as Cavalier of Night's (pg_d3).
        "Dream Eater" => s(
            &["When this creature enters, surveil 4. When you do, you may return target nonland permanent an opponent controls to its owner's hand."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 4 }, Effect::Reflexive(1)]);
                may(d, When::Never, vec![OPP_NONLAND], vec![Effect::Bounce(0)]); // trigger 1: "when you do"
            },
        ),
        // The dig as Ainok Wayfarer's look (one land must be taken if any); the death as Greenwarden's.
        "Cavalier of Thorns" => s(
            &[
                "When this creature enters, reveal the top five cards of your library. Put a land card from among them onto the battlefield and the rest into your graveyard.",
                "When this creature dies, you may exile it. If you do, put another target card from your graveyard on top of your library.",
            ],
            |d, _| {
                let dig = Effect::LookAtTop { n: 5, pick: Pick::Land, chosen_to: LookTo::Battlefield, rest_to: LookRest::GraveyardTakeOne };
                on(d, When::Enters, vec![], vec![dig]);
                let another = Filter { other: true, ..graveyard_cards(false, Controller::You) };
                may(d, When::Dies, vec![another], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::ToLibrary(0, true)]);
            },
        ),
        _ => None,
    }
}

pub const W3_L14_SCRIPTED: &[&str] = &[
    "Vigilante Justice",
    "Saw It Coming",
    "Faultgrinder",
    "Dregs of Sorrow",
    "Sage of the Beyond",
    "Vizier of Tumbling Sands",
    "Wild Wasteland",
    "Everglades",
    "Dream Eater",
    "Cavalier of Thorns",
];
