//! Cards push 3, lane L5: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l5.rs.
#![allow(unused_imports)]

use super::*;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // The life payment as Toxic Deluge's; the pump as Kessig Wolf Run's.
        "Hatred" => s(
            &["As an additional cost to cast this spell, pay X life.", "Target creature gets +X/+0 until end of turn."],
            |d, _| {
                d.mana_ext.pay_x_life = true;
                spell(d, vec![CREATURE], vec![Effect::PumpXAndGrant { slot: 0, keywords: Keywords::NONE }]);
            },
        ),
        "Letter of Acceptance" => s(&["{T}: Add one mana of any color.", "{2}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Frilled Mystic, without the "may".
        "Mystic Snake" => s(&["When this creature enters, counter target spell."], |d, _| {
            on(d, When::Enters, vec![SPELL], vec![Effect::Counter(0)]);
        }),
        "Grazing Gladehart" => s(&["Landfall — Whenever a land you control enters, you may gain 2 life."], |d, _| {
            may(d, When::LandYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
        }),
        "Tower of Fortunes" => s(&["{8}, {T}: Draw four cards."], |d, _| {
            activated(d, "{8}", true, vec![], vec![draw(4)]);
        }),
        "Impassioned Orator" => s(&["Whenever another creature you control enters, you gain 1 life."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // As Red XIII's Cosmo Memory, with the "may".
        "Ironclad Slayer" => s(&["When this creature enters, you may return target Aura or Equipment card from your graveyard to your hand."], |d, _| {
            let card = Filter { subtypes_any: &["Aura", "Equipment"], ..graveyard_cards(false, Controller::You) };
            may(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
        }),
        // "Each of X targets" as Firestorm's: a slot per possible target (12, Firestorm's cap),
        // exactly X of them filled.
        "Meteor Blast" => s(&["Meteor Blast deals 4 damage to each of X targets."], |d, _| {
            let mut a = Ability::new(vec![Filter::ANY; 12], (0..12).map(|i| damage(4, Recipient::Target(i))).collect());
            a.min_targets = Some(0);
            a.targets_exactly_x = true;
            d.lp_pb.distinct_player_targets = true; // X different targets (CR 115.3)
            d.spell = Some(a);
        }),
        // Madness as Dihada's Ploy's (w2_l4).
        "Anje's Ravager" => s(
            &["This creature attacks each combat if able.", "Whenever this creature attacks, discard your hand, then draw three cards.", "Madness {1}{R}"],
            |d, _| {
                d.must_attack = true;
                on(d, When::Attacks, vec![], vec![Effect::YouDiscardHand, draw(3)]);
                d.mana_ext.madness = Some(ManaCost::parse("{1}{R}").expect("cost"));
                on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
            },
        ),
        // As Synchronized Charge's second sentence.
        "Chocobo Knights" => s(
            &["Whenever you attack, creatures you control with counters on them gain double strike until end of turn."],
            |d, _| {
                on(d, When::YouAttack, vec![], vec![Effect::GrantYourCreaturesWithCounters(Keywords::DOUBLE_STRIKE)]);
            },
        ),
        // Ravenous as Jacked Rabbit's.
        "Tyrant Guard" => s(
            &["Ravenous", "Shieldwall — Sacrifice this creature: Creatures you control with counters on them gain hexproof and indestructible until end of turn."],
            |d, _| {
                d.enters_with_x_counters = true;
                conditional(d, When::Enters, Condition::XAtLeast(5), vec![], vec![draw(1)]);
                let k = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
                let n = activated(d, "", false, vec![], vec![Effect::GrantYourCreaturesWithCounters(k)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // Combat damage to a planeswalker isn't seen (as Grateful Apparition): players only.
        "Bladewing, Deathless Tyrant" => s(
            &["Whenever Bladewing deals combat damage to a player or planeswalker, for each creature card in your graveyard, create a 2/2 black Zombie Knight creature token with menace."],
            |d, t| {
                let def = t.grown("zombie_knight_2_2_black_menace");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::CreateTokensPerGraveyardCreature { def, tapped: false }]);
            },
        ),
        // The Adventure as Stormkeld Vanguard's.
        "Embereth Shieldbreaker // Battle Display" => s(&["Omen: Destroy target artifact."], |d, _| {
            omen(d, Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]));
            d.adventure = true;
        }),
        // The energy as Aether Hub's; crew as Great Gilded Boat's.
        "Aethersphere Harvester" => s(
            &["When this Vehicle enters, you get {E}{E} .", "Pay {E}: This Vehicle gains lifelink until end of turn.", "Crew 1"],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Energy(2)]);
                let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::LIFELINK }]);
                d.activated[n].lppa_energy = 1;
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        _ => None,
    }
}

pub const W3_L5_SCRIPTED: &[&str] = &[
    "Hatred",
    "Letter of Acceptance",
    "Mystic Snake",
    "Grazing Gladehart",
    "Tower of Fortunes",
    "Impassioned Orator",
    "Ironclad Slayer",
    "Meteor Blast",
    "Anje's Ravager",
    "Chocobo Knights",
    "Tyrant Guard",
    "Bladewing, Deathless Tyrant",
    "Embereth Shieldbreaker // Battle Display",
    "Aethersphere Harvester",
];
