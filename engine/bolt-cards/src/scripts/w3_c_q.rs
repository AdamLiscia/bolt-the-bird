//! Cards push 3, lane C_Q: firebending (bolt-core game/w3c_q.rs) and the cards it unlocks.
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_c_q.rs.

use super::*;
use bolt_core::W3cQEffect;

/// One of this lane's effects.
fn w(e: W3cQEffect) -> Effect {
    Effect::LaneW3cQ(e)
}

/// "Firebending N"
fn firebending(d: &mut CardDef, n: u8) {
    on(d, When::W3cQFirebending, vec![], vec![w(W3cQEffect::Firebend(n))]);
}

/// "Exhaust — [cost]: [effects]" (CR 702.177).
fn exhaust(d: &mut CardDef, cost: &str, effects: Vec<Effect>) {
    let n = activated(d, cost, false, vec![], effects);
    d.activated[n].exhaust = true;
}

/// Foretell (CR 702.143), as w3_l8's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Firebending N ----
        "Fire Sages" => s(
            &["Firebending 1", "{1}{R}{R}: Put a +1/+1 counter on this creature."],
            |d, _| {
                firebending(d, 1);
                activated(d, "{1}{R}{R}", false, vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Vindictive Warden" => s(
            &["Menace", "Firebending 1", "{3}: This creature deals 1 damage to each opponent."],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::MENACE);
                firebending(d, 1);
                activated(d, "{3}", false, vec![], vec![damage(1, Recipient::EachOpponent)]);
            },
        ),
        "Rough Rhino Cavalry" => s(
            &["Firebending 2", "Exhaust — {8}: Put two +1/+1 counters on this creature. It gains trample until end of turn."],
            |d, _| {
                firebending(d, 2);
                exhaust(d, "{8}", vec![Effect::CountersSelf { n: 2 }, Effect::GrantSelf { keywords: Keywords::TRAMPLE }]);
            },
        ),
        "Azula, On the Hunt" => s(
            &["Firebending 2", "Whenever Azula attacks, you lose 1 life and create a Clue token."],
            |d, t| {
                firebending(d, 2);
                let clue = Effect::CreateToken { who: Who::You, def: t.clue, n: 1 };
                on(d, When::Attacks, vec![], vec![Effect::LoseLife { who: Who::You, n: 1 }, clue]);
            },
        ),
        "Zuko, Exiled Prince" => s(
            &["Firebending 3", "{3}: Exile the top card of your library. You may play that card this turn."],
            |d, _| {
                firebending(d, 3);
                activated(d, "{3}", false, vec![], vec![Effect::ExileTopToPlayThisTurn(1)]);
            },
        ),
        "Uncle Iroh" => s(&["Firebending 1", "Lesson spells you cast cost {1} less to cast."], |d, _| {
            firebending(d, 1);
            d.mana_ext.subtype_spell_discount = Some(("Lesson", 1));
        }),
        "Tundra Tank" => s(
            &[
                "Firebending 1",
                "When this Vehicle enters, target creature you control gains indestructible until end of turn.",
                "Crew 1",
            ],
            |d, _| {
                firebending(d, 1);
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 1;
            },
        ),
        // The copy of the next Lesson spell as Ral, Storm Conduit's of an instant or sorcery.
        "Jeong Jeong, the Deserter" => s(
            &[
                "Firebending 1",
                "Exhaust — {3}: Put a +1/+1 counter on Jeong Jeong. When you next cast a Lesson spell this turn, copy it and you may choose new targets for the copy.",
            ],
            |d, _| {
                firebending(d, 1);
                let trigger = d.triggers.len();
                on(d, When::Never, vec![], vec![w(W3cQEffect::CopyCastSpell)]);
                exhaust(d, "{3}", vec![Effect::CountersSelf { n: 1 }, w(W3cQEffect::CopyNextLessonThisTurn { trigger })]);
            },
        ),
        "Ran and Shaw" => s(
            &[
                "Flying, firebending 2",
                "When Ran and Shaw enter, if you cast them and there are three or more Dragon and/or Lesson cards in your graveyard, create a token that's a copy of Ran and Shaw, except it's not legendary.",
                "{3}{R}: Dragons you control get +2/+0 until end of turn.",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                firebending(d, 2);
                let cards = Condition::W3cQDragonLessonCardsInGraveyardAtLeast(3);
                let both = Condition::Both(Box::new(Condition::CastIt), Box::new(cards));
                conditional(d, When::Enters, both, vec![], vec![w(W3cQEffect::CopySourceNonlegendary)]);
                activated(d, "{3}{R}", false, vec![], vec![Effect::PumpYourSubtypeEot { sub: "Dragon", power: 2, toughness: 0 }]);
            },
        ),
        "Fire Lord Azula" => s(
            &[
                "Firebending 2",
                "Whenever you cast a spell while Fire Lord Azula is attacking, copy that spell. You may choose new targets for the copy.",
            ],
            |d, _| {
                firebending(d, 2);
                on(d, When::W3cQYouCastWhileAttacking, vec![], vec![w(W3cQEffect::CopyCastSpell)]);
            },
        ),
        // ---- Firebending X ----
        "Firebending Student" => s(&["Prowess", "Firebending X, where X is this creature's power."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            on(d, When::W3cQFirebending, vec![], vec![w(W3cQEffect::FirebendSourcePower)]);
        }),
        "Fire Lord Zuko" => s(
            &[
                "Firebending X, where X is Fire Lord Zuko's power.",
                "Whenever you cast a spell from exile and whenever a permanent you control enters from exile, put a +1/+1 counter on each creature you control.",
            ],
            |d, _| {
                on(d, When::W3cQFirebending, vec![], vec![w(W3cQEffect::FirebendSourcePower)]);
                for when in [When::YouCastSpellFromExile, When::W3cQPermanentYouControlEntersFromExile] {
                    on(d, when, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
                }
            },
        ),
        "Sun Warriors" => s(
            &["Firebending X, where X is the number of creatures you control.", "{5}: Create a 1/1 white Ally creature token."],
            |d, t| {
                on(d, When::W3cQFirebending, vec![], vec![w(W3cQEffect::FirebendPerCreatureYouControl)]);
                let ally = Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 };
                activated(d, "{5}", false, vec![], vec![ally]);
            },
        ),
        // ---- Firebending while, and granted ----
        "Fire Nation Cadets" => s(
            &[
                "This creature has firebending 2 as long as there's a Lesson card in your graveyard.",
                "{2}: This creature gets +1/+0 until end of turn.",
            ],
            |d, _| {
                on(d, When::W3cQFirebendingWithLessonInGraveyard, vec![], vec![w(W3cQEffect::Firebend(2))]);
                activated(d, "{2}", false, vec![], vec![Effect::PumpSelf { power: 1, toughness: 0 }]);
            },
        ),
        // Trigger 0 is the firebending it grants, as Fire Nation Palace's.
        "Sozin's Comet" => s(
            &["Each creature you control gains firebending 5 until end of turn.", "Foretell {2}{R}"],
            |d, _| {
                on(d, When::LpPbGrantedOnly, vec![], vec![w(W3cQEffect::Firebend(5))]);
                spell(d, vec![], vec![w(W3cQEffect::YourCreaturesGainAttackTrigger { trigger: 0 })]);
                foretell(d, "{2}{R}");
            },
        ),
        _ => None,
    }
}

pub const W3_C_Q_SCRIPTED: &[&str] = &[
    // Firebending N
    "Fire Sages",
    "Vindictive Warden",
    "Rough Rhino Cavalry",
    "Azula, On the Hunt",
    "Zuko, Exiled Prince",
    "Uncle Iroh",
    "Tundra Tank",
    "Jeong Jeong, the Deserter",
    "Ran and Shaw",
    "Fire Lord Azula",
    // Firebending X
    "Firebending Student",
    "Fire Lord Zuko",
    "Sun Warriors",
    // Firebending while, and granted
    "Fire Nation Cadets",
    "Sozin's Comet",
];
