//! Cards push 5, lane I: cards that finish the most Nerd Leagues decks, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_i.rs.
#![allow(unused_imports)]

use super::*;

/// "Target nonland permanent an opponent controls with mana value 2 or less".
const OPP_NONLAND_MV2: Filter = Filter {
    max_mana_value: Some(2),
    ..OPP_NONLAND
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Urza's Command" => s(
            &[
                "Choose two \u{2014}",
                "\u{2022} Creatures you don't control get -2/-0 until end of turn.",
                "\u{2022} Create a tapped Powerstone token.",
                "\u{2022} Create a tapped 0/0 colorless Construct artifact creature token with \"This token gets +1/+1 for each artifact you control.\"",
                "\u{2022} Scry 1, then draw a card.",
            ],
            |d, t| {
                // The two modes chosen, as one mode for each pair in printed order (CR 700.2), as
                // Austere Command's.
                let parts: [Vec<Effect>; 4] = [
                    vec![Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: 0 }],
                    vec![Effect::CreateTokensTapped { def: t.powerstone, n: 1 }],
                    vec![Effect::CreateTokensTapped { def: t.saga_construct, n: 1 }],
                    vec![Effect::Scry { n: 1 }, draw(1)],
                ];
                let mut pairs = Vec::new();
                for i in 0..4 {
                    for j in i + 1..4 {
                        let mut e = parts[i].clone();
                        e.extend(parts[j].iter().copied());
                        pairs.push(Ability::new(vec![], e));
                    }
                }
                modes(d, pairs);
            },
        ),
        "Portable Hole" => s(
            &["When this artifact enters, exile target nonland permanent an opponent controls with mana value 2 or less until this artifact leaves the battlefield."],
            |d, _| on(d, When::Enters, vec![OPP_NONLAND_MV2], vec![Effect::ExileUntilSourceLeaves(0)]),
        ),
        "Kabira Takedown // Kabira Plateau" => s(
            &[
                "Kabira Takedown deals damage equal to the number of creatures you control to target creature or planeswalker.",
                "Back: This land enters tapped.",
                "Back: {T}: Add {W}.",
            ],
            |d, _| {
                spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::DamagePerCreatures(0)]);
                d.modal_back = true;
                let b = d.back.as_mut().expect("Kabira Plateau");
                b.enters_tapped = true;
                b.mana = Some(ManaSource::of(&[Color::White]));
            },
        ),
        "Jagged Barrens" => s(
            &[
                "This land enters tapped.",
                "When this land enters, it deals 1 damage to target opponent.",
                "{T}: Add {B} or {R}.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let opp = Filter::PLAYER.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![opp], vec![damage(1, Recipient::Target(0))]);
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
            },
        ),
        "Multiversal Recruitment" => s(
            &[
                "Create a token that's a copy of target creature you control, except it isn't legendary.",
                "Flashback {5}{U}{U}",
            ],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![Effect::TokenCopyOfSlot { slot: 0, subtype: None, nonlegendary: true }]);
                d.flashback = ManaCost::parse("{5}{U}{U}");
            },
        ),
        "Archfiend of Sorrows" => s(
            &[
                "When this creature enters, creatures your opponents control get -2/-2 until end of turn.",
                "Unearth {3}{B}{B}",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::PumpAll { who: Who::EachOpponent, power: -2, toughness: -2 }]);
                let n = activated(d, "{3}{B}{B}", false, vec![], vec![Effect::Unearth]);
                d.activated[n].from_graveyard = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Kraum, Violent Cacophony" => s(
            &["Whenever you cast your second spell each turn, put a +1/+1 counter on Kraum and draw a card."],
            |d, _| on(d, When::YouCastSecondSpell, vec![], vec![Effect::CountersSelf { n: 1 }, draw(1)]),
        ),
        "Mobilize" => s(&["Untap all creatures you control."], |d, _| {
            spell(d, vec![], vec![Effect::UntapCreaturesYouControl]);
        }),
        "Blood Vassal" => s(&["Sacrifice this creature: Add {B}{B}."], |d, _| {
            // A mana ability activated at priority, like Wild Cantor's.
            let n = activated(d, "", false, vec![], vec![Effect::AddMana { color: Color::Black, n: 2 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "Molten Vortex" => s(
            &["{R}, Discard a land card: This enchantment deals 2 damage to any target."],
            |d, _| {
                let n = activated(d, "{R}", false, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                d.activated[n].discard_land_card = true;
            },
        ),
        _ => None,
    }
}

pub const W5_I_SCRIPTED: &[&str] = &[
    "Urza's Command",
    "Portable Hole",
    "Kabira Takedown // Kabira Plateau",
    "Jagged Barrens",
    "Multiversal Recruitment",
    "Archfiend of Sorrows",
    "Kraum, Violent Cacophony",
    "Mobilize",
    "Blood Vassal",
    "Molten Vortex",
];
