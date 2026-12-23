//! Cards push 3, lane L4: NL league-deck and precon cards, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_l4.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::LpPaEffect;

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // Life from the Loam's three up-to slots (identical slots pick different cards); the graveyard copy as Soul of Zendikar's.
        "Soul of Innistrad" => s(
            &[
                "{3}{B}{B}: Return up to three target creature cards from your graveyard to your hand.",
                "{3}{B}{B}, Exile this card from your graveyard: Return up to three target creature cards from your graveyard to your hand.",
            ],
            |d, _| {
                let f = graveyard_cards(true, Controller::You);
                let back = vec![Effect::Bounce(0), Effect::Bounce(1), Effect::Bounce(2)];
                let n = activated(d, "{3}{B}{B}", false, vec![f, f, f], back.clone());
                d.activated[n].ability.min_targets = Some(0);
                let n = activated(d, "{3}{B}{B}", false, vec![f, f, f], back);
                d.activated[n].ability.min_targets = Some(0);
                d.activated[n].from_graveyard = true;
                d.activated[n].exile_self = true;
            },
        ),
        // Growing Rites' look (any permanent card); landfall as Gateway Shade's pump.
        "Boughside Wanderers" => s(
            &[
                "When this creature enters, look at the top four cards of your library. You may reveal a permanent card from among them and put it into your hand. Put the rest on the bottom of your library in a random order.",
                "Landfall — Whenever a land you control enters, this creature gets +2/+2 until end of turn.",
            ],
            |d, _| {
                let look = Effect::LookAtTop { n: 4, pick: Pick::Permanent, chosen_to: LookTo::Hand, rest_to: LookRest::BottomRandom };
                on(d, When::Enters, vec![], vec![look]);
                on(d, When::LandYouControlEnters, vec![], vec![Effect::PumpSelf { power: 2, toughness: 2 }]);
            },
        ),
        // As Blight Rot, on entering.
        "Skinrender" => s(&["When this creature enters, put three -1/-1 counters on target creature."], |d, _| {
            on(d, When::Enters, vec![CREATURE], vec![Effect::LaneLpPa(LpPaEffect::MinusCounters { slot: 0, n: 3 })]);
        }),
        // Jade-Cast Sentinel's tuck, on entering.
        "Vessel of Endless Rest" => s(
            &["When this artifact enters, put target card from a graveyard on the bottom of its owner's library.", "{T}: Add one mana of any color."],
            |d, _| {
                let card = Filter { players: false, creatures: false, planeswalkers: false, graveyard: Some(false), ..Filter::ANY };
                on(d, When::Enters, vec![card], vec![Effect::ToLibrary(0, false)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Nomads' Assembly" => s(&["Create a 1/1 white Kor Soldier creature token for each creature you control.", "Rebound"], |d, t| {
            let kor = Effect::CreateTokensPerCreatureYouControl { def: t.grown("kor_soldier_1_1_white") };
            spell(d, vec![], vec![kor, Effect::Rebound]);
        }),
        // Morbid as Deathreap Ritual's (each end step).
        "Vashta Nerada" => s(
            &["Morbid — At the beginning of each end step, if a creature died this turn, put a +1/+1 counter on this creature."],
            |d, _| {
                let mut a = Ability::new(vec![], vec![Effect::CountersSelf { n: 1 }]);
                a.condition = Some(Condition::CreatureDiedThisTurn);
                d.triggers.push(Trigger { when: When::EndStep { your_turn_only: false }, ability: a });
            },
        ),
        // The other attacker as Avenging Huntbonder's, up to one.
        "Trygon Prime" => s(
            &["Subterranean Assault — Whenever this creature attacks, put a +1/+1 counter on it and a +1/+1 counter on up to one other target attacking creature. That creature can't be blocked this turn."],
            |d, _| {
                let other = Filter { attacking: true, other: true, ..CREATURE };
                let effects = vec![
                    Effect::CountersSelf { n: 1 },
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE },
                ];
                d.triggers.push(Trigger { when: When::Attacks, ability: up_to(vec![other], effects) });
            },
        ),
        // The defending player's creature as The Tarrasque's.
        "The Wasp, Winsome Avenger" => s(
            &["When The Wasp enters, target Hero gains hexproof until end of turn.", "Whenever The Wasp attacks, tap target creature defending player controls."],
            |d, _| {
                let hero = Filter { subtype: Some("Hero"), ..CREATURE };
                on(d, When::Enters, vec![hero], vec![Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }]);
                let theirs = Filter { mp_that_player: true, ..OPP_CREATURE };
                on(d, When::Attacks, vec![theirs], vec![Effect::Tap(0)]);
            },
        ),
        // "You may exile it. When you do": Academy Rector's exile, then Skyfisher Spider's
        // reflexive trigger with Grasp of Fate's per-opponent slots. Cycling as Void Beckoner's.
        "The Balrog of Moria" => s(
            &[
                "When The Balrog of Moria dies, you may exile it. When you do, for each opponent, exile up to one target creature that player controls.",
                "Cycling {3}{R}",
                "When you cycle this card, create two Treasure tokens.",
            ],
            |d, t| {
                may(d, When::Dies, vec![], vec![Effect::ExileSourceFromGraveyardOrStop, Effect::Reflexive(1)]);
                let targets = per_player(OPP_CREATURE, bolt_core::LpPdSlot::EachUpTo);
                let effects = per_slot(OPP_CREATURE, Effect::Exile);
                d.triggers.push(Trigger { when: When::Never, ability: up_to(targets, effects) }); // trigger 1
                let n = activated(d, "{3}{R}", false, vec![], vec![draw(1)]);
                d.activated[n].from_hand_discard = true;
                d.activated[n].cycling = true;
                on(d, When::YouCycleThis, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 2 }]);
            },
        ),
        // Vanishing as Deep Forest Hermit's; the exile as Grasp of Fate's.
        "Crack in Time" => s(
            &[
                "Vanishing 3",
                "When this enchantment enters and at the beginning of your first main phase, exile target creature an opponent controls until this enchantment leaves the battlefield.",
            ],
            |d, _| {
                d.vanishing = 3;
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::VanishingTick]);
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
                on(d, When::FirstMainPhaseYourTurn, vec![OPP_CREATURE], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        // Any Spirit permanent you control (Mirrorform's any-permanent filter).
        "Spectral Shepherd" => s(&["{1}{U}: Return target Spirit you control to its owner's hand."], |d, _| {
            let spirit = Filter {
                players: false,
                creatures: false,
                planeswalkers: false,
                any_permanent: true,
                subtype: Some("Spirit"),
                controller: Controller::You,
                ..Filter::ANY
            };
            activated(d, "{1}{U}", false, vec![spirit], vec![Effect::Bounce(0)]);
        }),
        // Lion's Eye Diamond's one-color mana, gated as Endless Atlas.
        "Sceptre of Eternal Glory" => s(
            &[
                "{T}: Add one mana of any color.",
                "{T}: Add three mana of any one color. Activate only if you control three or more lands with the same name.",
            ],
            |d, _| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                let n = activated(d, "", true, vec![], vec![Effect::AddManaOneColor(3)]);
                d.activated[n].lpa_only_if = Some(Condition::LpALandsWithSameNameAtLeast(3));
            },
        ),
        _ => None,
    }
}

pub const W3_L4_SCRIPTED: &[&str] = &[
    "Soul of Innistrad",
    "Boughside Wanderers",
    "Skinrender",
    "Vessel of Endless Rest",
    "Nomads' Assembly",
    "Vashta Nerada",
    "Trygon Prime",
    "The Wasp, Winsome Avenger",
    "The Balrog of Moria",
    "Crack in Time",
    "Spectral Shepherd",
    "Sceptre of Eternal Glory",
];
