//! Cards push 3, desktop lane D3: NL precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_d3.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Inquisitor Greyfax" => s(&["Unquestionable Wisdom — Other creatures you control get +1/+0 and have vigilance.", "Hunt for Heresy — {1}, {T}: Tap target creature an opponent controls. Investigate."], |d, t| {
static_on(d, Scope::OtherYourCreatures, false, Keywords::VIGILANCE);
d.statics.last_mut().expect("the anthem").power = 1;
activated(d, "{1}", true, vec![OPP_CREATURE], vec![Effect::Tap(0), Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Whitewater Naiads" => s(&["Constellation — Whenever this creature or another enchantment you control enters, target creature can't be blocked this turn."], |d, _| {
on(d, When::EnchantmentYouControlEnters, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
        }),
        // The upkeep trigger as Portal to Phyrexia's; the adventure as Curry Favor's (w2_l8).
        "Virtue of Persistence // Locthwain Scorn" => s(&["At the beginning of your upkeep, put target creature card from a graveyard onto the battlefield under your control.", "Omen: Target creature gets -3/-3 until end of turn. You gain 2 life."], |d, _| {
on(d, When::Upkeep { your_turn_only: true }, vec![graveyard_cards(true, Controller::Any)], vec![Effect::Reanimate(0)]);
let shrink = Effect::Pump { slot: 0, power: -3, toughness: -3 };
omen(d, Ability::new(vec![CREATURE], vec![shrink, Effect::GainLife { who: Who::You, n: 2 }]));
d.adventure = true;
        }),
        // As Dwarven Mine.
        "Gingerbread Cabin" => s(&["This land enters tapped unless you control three or more other Forests.", "When this land enters untapped, create a Food token."], |d, t| {
d.mana = Some(ManaSource::of(&[Color::Green]));
d.mana_ext.enters_tapped_unless_other_subtype = Some(("Forest", 3));
on(d, When::EntersUntapped, vec![], vec![Effect::CreateToken { who: Who::You, def: t.food, n: 1 }]);
        }),
        // The two modes, then both of them (entwined), as Kaya's Guile.
        "Road of Return" => s(&["Choose one —", "• Return target permanent card from your graveyard to your hand.", "• Put your commander into your hand from the command zone.", "Entwine {2}"], |d, _| {
let card = Filter { permanent_cards: true, ..graveyard_cards(false, Controller::You) };
modes(
    d,
    vec![
        Ability::new(vec![card], vec![Effect::Bounce(0)]),
        Ability::new(vec![], vec![Effect::CommanderFromCommandZoneToHand]),
        Ability::new(vec![card], vec![Effect::Bounce(0), Effect::CommanderFromCommandZoneToHand]),
    ],
);
d.entwine = ManaCost::parse("{2}");
        }),
        // The opponent-or-planeswalker slot as Burning Sun's Avatar's (your own planeswalkers aren't offered).
        "Scuttling Doom Engine" => s(&["This creature can't be blocked by creatures with power 2 or less.", "When this creature dies, it deals 6 damage to target opponent or planeswalker."], |d, _| {
d.not_blocked_by_power_at_most = Some(2);
let opp_or_pw = Filter { creatures: false, ..Filter::ANY }.controlled_by(Controller::Opponent);
on(d, When::Dies, vec![opp_or_pw], vec![damage(6, Recipient::Target(0))]);
        }),
        // Escape as Woe Strider's.
        "Charred Graverobber" => s(&["When this creature enters, return target outlaw card from your graveyard to your hand.", "Escape—{3}{B}{B}, Exile four other cards from your graveyard.", "This creature escapes with a +1/+1 counter on it."], |d, _| {
let outlaw = Filter {
    subtypes_any: &["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"],
    ..graveyard_cards(false, Controller::You)
};
on(d, When::Enters, vec![outlaw], vec![Effect::Bounce(0)]);
d.mana_ext.escape = Some((ManaCost::parse("{3}{B}{B}").expect("cost"), 4, 1));
        }),
        "Ur-Golem's Eye" => s(&["{T}: Add {C}{C}."], |d, _| {
d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
d.mana_amount = 2;
        }),
        // The distribution as Revival of the Ancestors', any creatures; then each target's counters doubled.
        "Biogenic Upgrade" => s(&["Distribute three +1/+1 counters among one, two, or three target creatures, then double the number of +1/+1 counters on each of those creatures."], |d, _| {
let mut a = Ability::new(
    vec![CREATURE; 3],
    vec![Effect::DividedCounters, Effect::DoubleCounters(0), Effect::DoubleCounters(1), Effect::DoubleCounters(2)],
);
a.min_targets = Some(1);
a.divide = 3;
d.spell = Some(a);
        }),
        // As Stonybrook Banneret.
        "Frogtosser Banneret" => s(&["Goblin spells and Rogue spells you cast cost {1} less to cast."], |d, _| {
d.lp_f.spell_discount_subtypes = &["Goblin", "Rogue"];
        }),
        "Glacial Floodplain" => s(&["This land enters tapped."], |d, _| {
d.enters_tapped = true;
d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
        }),
        // Check Map's two lands as Krosan Restorer's.
        "Pip-Boy 3000" => s(&["Whenever equipped creature attacks, choose one —", "• Sort Inventory — Draw a card, then discard a card.", "• Pick a Perk — Put a +1/+1 counter on that creature.", "• Check Map — Untap up to two target lands.", "Equip {2}"], |d, _| {
let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
on_modal(
    d,
    When::EquippedAttacks,
    None,
    vec![
        Ability::new(vec![], vec![draw(1), discard(1)]),
        Ability::new(vec![], vec![Effect::CountersOnAttached(1)]),
        up_to(vec![land; 2], vec![Effect::UntapTarget(0), Effect::UntapTarget(1)]),
    ],
);
equip(d, "{2}");
        }),
        _ => None,
    }
}

pub const W3_D3_SCRIPTED: &[&str] = &[
    "Inquisitor Greyfax",
    "Whitewater Naiads",
    "Virtue of Persistence // Locthwain Scorn",
    "Gingerbread Cabin",
    "Road of Return",
    "Scuttling Doom Engine",
    "Charred Graverobber",
    "Ur-Golem's Eye",
    "Biogenic Upgrade",
    "Frogtosser Banneret",
    "Glacial Floodplain",
    "Pip-Boy 3000",
];
