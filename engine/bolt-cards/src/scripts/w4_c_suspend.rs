//! Push 4, core lane suspend: suspend, vanishing, time counters and time travel. Engine pieces:
//! bolt-core's game/w4c_suspend.rs. Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_suspend.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{W4cCastingEffect, W4cSuspendEffect, W4cSuspendExt, W4cSuspendIf, W4cSuspendWho};

const fn lane(e: W4cSuspendEffect) -> Effect {
    Effect::LaneW4cSuspend(e)
}

/// "Time travel", this many times.
const fn travel(times: u8) -> Effect {
    lane(W4cSuspendEffect::TimeTravel(times))
}

/// "Exile [this spell] with N time counters on it."
const fn exile_this(n: u8) -> Effect {
    Effect::LaneW4cCasting(W4cCastingEffect::ExileThisSpellWithTimeCounters(n))
}

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const YOUR_UPKEEP: When = When::Upkeep { your_turn_only: true };

/// Marks one of this lane's cards; the rest of its pieces are set on what this returns.
fn ext(d: &mut CardDef) -> &mut W4cSuspendExt {
    d.mana_ext.w4c_suspend.card = true;
    &mut d.mana_ext.w4c_suspend
}

/// "Suspend N—{cost}" (CR 702.62) on a card cast at sorcery timing.
fn suspend(d: &mut CardDef, n: u8, cost: &str) {
    let i = activated(d, cost, false, vec![], vec![Effect::SuspendSource(n)]);
    d.activated[i].plot = true;
    d.activated[i].sorcery = true;
    ext(d);
}

/// "Vanishing N" (CR 702.63); the sacrifice is the engine's own trigger.
fn vanishing(d: &mut CardDef, n: u8) {
    d.vanishing = n;
    on(d, YOUR_UPKEEP, vec![], vec![Effect::VanishingTick]);
    ext(d);
}

/// A trigger only this lane's engine code fires: its number.
fn fired(d: &mut CardDef, effects: Vec<Effect>) -> Option<usize> {
    on(d, When::Never, vec![], effects);
    Some(d.triggers.len() - 1)
}

/// "Partner with X": "When this creature enters, target player may put X into their hand from their
/// library, then shuffle." The rest is deck building.
fn partner_with(d: &mut CardDef, other: &'static [&'static str]) {
    let find = Effect::SlotPlayerSearches {
        slot: 0,
        what: SearchFor::Named(other),
        to: SearchTo::Hand,
    };
    on(d, When::Enters, vec![Filter::PLAYER], vec![find]);
}

/// Foretell (CR 702.143), as pg_d1's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Doctors and companions ----
        "The Tenth Doctor" => s(
            &[
                "Allons-y! — Whenever you attack, exile cards from the top of your library until you exile a nonland card. Put three time counters on it. If it doesn't have suspend, it gains suspend.",
                "Timey-Wimey — {7}: Time travel three times. Activate only as a sorcery.",
            ],
            |d, _| {
                ext(d);
                on(d, When::YouAttack, vec![], vec![lane(W4cSuspendEffect::ExileUntilNonland { n: 3 })]);
                let n = activated(d, "{7}", false, vec![], vec![travel(3)]);
                d.activated[n].sorcery = true;
            },
        ),
        "The Eleventh Doctor" => s(
            &[
                "I. AM. TALKING! — Whenever The Eleventh Doctor deals combat damage to a player, you may exile a card from your hand with a number of time counters on it equal to its mana value. If it doesn't have suspend, it gains suspend.",
                "{2}: Target creature with power 3 or less can't be blocked this turn.",
            ],
            |d, _| {
                ext(d);
                let exile = lane(W4cSuspendEffect::MayExileFromHand { who: W4cSuspendWho::You, nonland: false });
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![exile]);
                let small = Filter { creature_max_power: Some(3), ..CREATURE };
                activated(d, "{2}", false, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "The War Doctor" => s(
            &[
                "Whenever one or more other permanents phase out and whenever one or more other cards are put into exile from anywhere, put a time counter on The War Doctor.",
                "Whenever The War Doctor attacks, it deals damage equal to the number of time counters on it to any target. If a creature dealt damage this way would die this turn, exile it instead.",
            ],
            |d, _| {
                let put = || vec![lane(W4cSuspendEffect::PutOnSource(1))];
                let phased_out = fired(d, put());
                let exiled = fired(d, put());
                *ext(d) = W4cSuspendExt { card: true, phased_out, exiled, ..W4cSuspendExt::default() };
                on(d, When::Attacks, vec![Filter::ANY], vec![lane(W4cSuspendEffect::DamageByCounters { slot: 0 })]);
            },
        ),
        "The Face of Boe" => s(
            &["{T}: You may cast a spell with suspend from your hand. If you do, pay its suspend cost rather than its mana cost. Activate only as a sorcery."],
            |d, _| {
                ext(d);
                let n = activated(d, "", true, vec![], vec![lane(W4cSuspendEffect::CastFromHandForSuspendCost)]);
                d.activated[n].sorcery = true;
            },
        ),
        "Amy Pond" => s(
            &[
                "Partner with Rory Williams",
                "Whenever Amy Pond deals combat damage to a player, choose a suspended card you own and remove that many time counters from it.",
                "Doctor's companion",
            ],
            |d, _| {
                ext(d);
                partner_with(d, &["Rory Williams"]);
                let remove = lane(W4cSuspendEffect::RemoveThatManyFromSuspended);
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![remove]);
            },
        ),
        "Rory Williams" => s(
            &[
                "Partner with Amy Pond",
                "The Last Centurion — When you cast this spell from anywhere other than exile, exile it with three time counters on it. It gains suspend. Then investigate.",
            ],
            |d, t| {
                ext(d);
                partner_with(d, &["Amy Pond"]);
                conditional(
                    d,
                    When::YouCastThis,
                    Condition::W4cSuspend(W4cSuspendIf::NotCastFromExile),
                    vec![],
                    vec![lane(W4cSuspendEffect::ExileOwnSpell(3)), Effect::Investigate { def: t.clue, n: 1 }],
                );
            },
        ),
        "Wilfred Mott" => s(
            &["Look to the Stars — At the beginning of your upkeep, put a time counter on Wilfred Mott. Then look at the top X cards of your library, where X is the number of time counters on Wilfred Mott. You may put a nonland permanent card with mana value 3 or less from among them onto the battlefield. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                ext(d);
                let look = lane(W4cSuspendEffect::LookForPermanent { max: 3 });
                on(d, YOUR_UPKEEP, vec![], vec![lane(W4cSuspendEffect::PutOnSource(1)), look]);
            },
        ),
        "Kate Stewart" => s(
            &[
                "Whenever you put one or more time counters on a permanent you control, create a 1/1 white Soldier creature token.",
                "Whenever Kate Stewart attacks, you may pay {8}. If you do, attacking creatures get +X/+X until end of turn, where X is the number of time counters among permanents you control.",
            ],
            |d, t| {
                let soldier = Effect::CreateToken { who: Who::You, def: t.soldier, n: 1 };
                let put = fired(d, vec![soldier]);
                ext(d).you_put = put;
                let pay = Effect::MayPay(ManaCost::parse("{8}").expect("cost"));
                on(d, When::Attacks, vec![], vec![pay, lane(W4cSuspendEffect::PumpAttackersByCounters)]);
            },
        ),
        "Kang Prime" => s(
            &["Whenever Kang Prime enters or attacks, exile cards from the top of your library until you exile a nonland card. Put two time counters on that card. If it doesn't have suspend, it gains suspend."],
            |d, _| {
                ext(d);
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![lane(W4cSuspendEffect::ExileUntilNonland { n: 2 })]);
                }
            },
        ),
        // ---- time travel ----
        "Wibbly-wobbly, Timey-wimey" => s(&["Time travel.", "Draw a card."], |d, _| {
            ext(d);
            spell(d, vec![], vec![travel(1), draw(1)]);
        }),
        "All of History, All at Once" => s(&["Time travel.", "Storm"], |d, _| {
            ext(d);
            spell(d, vec![], vec![travel(1)]);
            on(d, When::YouCastThis, vec![], vec![Effect::CopySourceSpell { storm: true }]);
        }),
        "Coward // Killer" => s(
            &[
                "Target creature can't block this turn and becomes a Coward in addition to its other types until end of turn.",
                "Time travel.",
                "Split: Killer deals 3 damage to target creature and each other creature that shares a creature type with it.",
            ],
            |d, _| {
                ext(d);
                let coward = W4cSuspendEffect::AlsoSubtypeThisTurn { slot: 0, subtype: &["Coward"] };
                let grant = Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK };
                spell(d, vec![CREATURE], vec![grant, lane(coward), travel(1)]);
                let kill = lane(W4cSuspendEffect::DamageAllSharingType { slot: 0, n: 3 });
                omen(d, Ability::new(vec![CREATURE], vec![kill]));
            },
        ),
        "Rotating Fireplace" => s(
            &[
                "This artifact enters tapped with a time counter on it.",
                "{T}: Add an amount of {C} equal to the number of time counters on this artifact.",
                "{4}, {T}: Time travel. Activate only as a sorcery.",
            ],
            |d, _| {
                ext(d).enters_with = 1;
                d.enters_tapped = true;
                activated(d, "", true, vec![], vec![lane(W4cSuspendEffect::AddColorlessPerCounter)]);
                let n = activated(d, "{4}", true, vec![], vec![travel(1)]);
                d.activated[n].sorcery = true;
            },
        ),
        "The Parting of the Ways" => s(
            &[
                "I — Exile the top five cards of your library. For each nonland card exiled this way, put a number of time counters on that card equal to its mana value. If it doesn't have suspend, it gains suspend.",
                "II — Time travel, then time travel.",
                "III — For each opponent, destroy up to one target artifact that player controls.",
            ],
            |d, _| {
                ext(d);
                chapter(d, 1, Ability::new(vec![], vec![lane(W4cSuspendEffect::ExileTopByManaValue(5))]));
                chapter(d, 2, Ability::new(vec![], vec![travel(2)]));
                // Per opponent, up to one target, as Dismantling Wave's.
                let theirs = ARTIFACT.controlled_by(Controller::Opponent);
                let each = per_player(theirs, bolt_core::LpPdSlot::EachUpTo);
                chapter(d, 3, up_to(each, per_slot(theirs, Effect::Destroy)));
            },
        ),
        // The opponent "does the same": draws two, then may exile a nonland card.
        "The Wedding of River Song" => s(
            &[
                "Draw two cards, then you may exile a nonland card from your hand with a number of time counters on it equal to its mana value. Then target opponent does the same. Cards exiled this way that don't have suspend gain suspend.",
                "Time travel.",
            ],
            |d, _| {
                ext(d);
                let mut effects = vec![];
                for who in [W4cSuspendWho::You, W4cSuspendWho::Slot(0)] {
                    effects.push(lane(W4cSuspendEffect::Draws { who, n: 2 }));
                    effects.push(lane(W4cSuspendEffect::MayExileFromHand { who, nonland: true }));
                }
                effects.push(travel(1));
                spell(d, vec![OPPONENT], effects);
            },
        ),
        // ---- vanishing and time counters ----
        "Regenerations Restored" => s(
            &[
                "Vanishing 12",
                "Whenever one or more time counters are removed from this enchantment, scry 1 and you gain 1 life. Then if this enchantment has no time counters on it, exile it. When you do, take an extra turn after this one.",
            ],
            |d, _| {
                vanishing(d, 12);
                let turn = fired(d, vec![Effect::ExtraTurn]).expect("its number");
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                let empty = lane(W4cSuspendEffect::ExileSourceIfEmptyThen(turn));
                let removed = fired(d, vec![Effect::Scry { n: 1 }, gain, empty]);
                ext(d).removed_batch = removed;
            },
        ),
        "Deadwood Treefolk" => s(
            &[
                "Vanishing 3",
                "When this creature enters or leaves the battlefield, return another target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                vanishing(d, 3);
                let card = Filter { other: true, ..graveyard_cards(true, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
                on(d, When::Never, vec![card], vec![Effect::Bounce(0)]);
                let left = d.triggers.len() - 1;
                ext(d).left = Some(left);
            },
        ),
        "As Foretold" => s(
            &[
                "At the beginning of your upkeep, put a time counter on this enchantment.",
                "Once each turn, you may pay {0} rather than pay the mana cost for a spell you cast with mana value X or less, where X is the number of time counters on this enchantment.",
            ],
            |d, _| {
                on(d, YOUR_UPKEEP, vec![], vec![lane(W4cSuspendEffect::PutOnSource(1))]);
                ext(d).free_by_counters = true;
            },
        ),
        // ---- giving suspend ----
        "Sibylline Soothsayer" => s(
            &["Temporal Foresight — When this creature enters, reveal cards from the top of your library until you reveal a nonland card with mana value 3 or greater. Exile that card with three time counters on it. If it doesn't have suspend, it gains suspend. Put the rest of the revealed cards on the bottom of your library in a random order."],
            |d, _| {
                ext(d);
                on(d, When::Enters, vec![], vec![lane(W4cSuspendEffect::RevealUntilManaValue { min: 3, n: 3 })]);
            },
        ),
        "Sinister Concierge" => s(
            &["When this creature dies, you may exile it and put three time counters on it. If you do, exile up to one target creature and put three time counters on it. Each card exiled this way that doesn't have suspend gains suspend."],
            |d, _| {
                ext(d);
                let exile = lane(W4cSuspendEffect::ExileDeadSourceAndSlot { slot: 0, n: 3 });
                d.triggers.push(Trigger { when: When::Dies, ability: up_to(vec![CREATURE], vec![exile]).optional() });
            },
        ),
        "Ecstatic Beauty" => s(
            &[
                "Exile the top three cards of your library. You may play those cards until end of turn. Put four time counters on each of those cards that has suspend.",
                "Suspend 4—{R}",
            ],
            |d, _| {
                spell(d, vec![], vec![lane(W4cSuspendEffect::ExileTopToPlay { n: 3, time: 4 })]);
                suspend(d, 4, "{R}");
            },
        ),
        // Buyback as Fanning the Flames's: a kicker, and the card returns as it resolves.
        "Clockspinning" => s(
            &[
                "Buyback {3}",
                "Choose a counter on target permanent or suspended card. Remove that counter from that permanent or card or put another of those counters on it.",
            ],
            |d, _| {
                ext(d);
                d.kicker = ManaCost::parse("{3}");
                d.zones.buyback_mana = true;
                let any = Filter { players: false, any_permanent: true, w4c_suspended_too: true, ..Filter::ANY };
                spell(d, vec![any], vec![lane(W4cSuspendEffect::ChooseCounter { slot: 0 })]);
            },
        ),
        // ---- suspend ----
        "Rousing Refrain" => s(
            &[
                "Add {R} for each card in target opponent's hand. Until end of turn, you don't lose this mana as steps and phases end. Exile Rousing Refrain with three time counters on it.",
                "Suspend 3—{1}{R}",
            ],
            |d, _| {
                spell(d, vec![OPPONENT], vec![lane(W4cSuspendEffect::AddRedPerCardInHand { slot: 0 }), exile_this(3)]);
                suspend(d, 3, "{1}{R}");
            },
        ),
        "Charnel Serenade" => s(
            &[
                "Surveil 3, then return a creature card from your graveyard to the battlefield with a finality counter on it. Exile Charnel Serenade with three time counters on it.",
                "Suspend 3—{2}{B}",
            ],
            |d, _| {
                let back = lane(W4cSuspendEffect::ReturnCreatureWithFinality);
                spell(d, vec![], vec![Effect::Surveil { n: 3 }, back, exile_this(3)]);
                suspend(d, 3, "{2}{B}");
            },
        ),
        "Venture Forth" => s(
            &[
                "Exile cards from the top of your library until you exile a land card. Put that card onto the battlefield and the rest on the bottom of your library in a random order. Exile Venture Forth with three time counters on it.",
                "Suspend 3—{1}{G}",
            ],
            |d, _| {
                spell(d, vec![], vec![lane(W4cSuspendEffect::LandFromTop), exile_this(3)]);
                suspend(d, 3, "{1}{G}");
            },
        ),
        "Judoon Enforcers" => s(
            &["No more than one creature can attack you each combat.", "Suspend 6—{1}{R}{W}"],
            |d, _| {
                suspend(d, 6, "{1}{R}{W}");
                ext(d).one_attacker = true;
            },
        ),
        "Aeon Chronicler" => s(
            &[
                "Aeon Chronicler's power and toughness are each equal to the number of cards in your hand.",
                "Suspend X—{X}{3}{U}. X can't be 0.",
                "Whenever a time counter is removed from this card while it's exiled, draw a card.",
            ],
            |d, _| {
                d.pt_hand_size = true;
                suspend(d, 0, "{X}{3}{U}"); // X time counters: `suspend_x`
                let removed = fired(d, vec![draw(1)]);
                ext(d).suspend_x = true;
                ext(d).each_removed_in_exile = removed;
            },
        ),
        "Deep-Sea Kraken" => s(
            &[
                "This creature can't be blocked.",
                "Suspend 9—{2}{U}",
                "Whenever an opponent casts a spell, if this card is suspended, remove a time counter from it.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
                suspend(d, 9, "{2}{U}");
                let casts = fired(d, vec![lane(W4cSuspendEffect::RemoveFromSuspendedSource)]);
                ext(d).opponent_casts_in_exile = casts;
            },
        ),
        "Greater Gargadon" => s(
            &[
                "Suspend 10—{R}",
                "Sacrifice an artifact, creature, or land: Remove a time counter from this card. Activate only if this card is suspended.",
            ],
            |d, _| {
                suspend(d, 10, "{R}");
                let n = activated(d, "", false, vec![], vec![lane(W4cSuspendEffect::RemoveFromSuspendedSource)]);
                d.activated[n].sacrifice_artifact_or_creature = true;
                ext(d).sacrifices_lands_too = true;
                ext(d).while_suspended = Some(n);
            },
        ),
        "Nihilith" => s(
            &[
                "Suspend 7—{1}{B}",
                "Whenever a card is put into an opponent's graveyard from anywhere, if this card is suspended, you may remove a time counter from this card.",
            ],
            |d, _| {
                suspend(d, 7, "{1}{B}");
                may(d, When::Never, vec![], vec![lane(W4cSuspendEffect::RemoveFromSuspendedSource)]);
                let n = d.triggers.len() - 1;
                ext(d).opponents_graveyard_in_exile = Some(n);
            },
        ),
        // Only its owner removes its counters in exile, with every card there is.
        "Watcher of Hours" => s(
            &[
                "Flying, ward {3}",
                "Whenever you remove a time counter from this card while it's exiled, surveil 1.",
                "Suspend 6—{1}{U}",
            ],
            |d, _| {
                d.keywords = d.keywords.with(Keywords::FLYING);
                d.ward = ManaCost::parse("{3}");
                let removed = fired(d, vec![Effect::Surveil { n: 1 }]);
                suspend(d, 6, "{1}{U}");
                ext(d).each_removed_in_exile = removed;
            },
        ),
        // ---- paradox ----
        "Impending Flux" => s(
            &[
                "Paradox — Impending Flux deals X damage to each opponent and each creature they control, where X is 1 plus the number of spells you've cast from anywhere other than your hand this turn.",
                "Foretell {1}{R}{R}",
            ],
            |d, _| {
                ext(d);
                spell(d, vec![], vec![lane(W4cSuspendEffect::DamagePerSpellFromElsewhere)]);
                foretell(d, "{1}{R}{R}");
            },
        ),
        _ => None,
    }
}

pub const W4_C_SUSPEND_SCRIPTED: &[&str] = &[
    "The Tenth Doctor",
    "The Eleventh Doctor",
    "The War Doctor",
    "The Face of Boe",
    "Amy Pond",
    "Rory Williams",
    "Wilfred Mott",
    "Kate Stewart",
    "Kang Prime",
    "Wibbly-wobbly, Timey-wimey",
    "All of History, All at Once",
    "Coward // Killer",
    "Rotating Fireplace",
    "The Parting of the Ways",
    "The Wedding of River Song",
    "Regenerations Restored",
    "Deadwood Treefolk",
    "As Foretold",
    "Sibylline Soothsayer",
    "Sinister Concierge",
    "Ecstatic Beauty",
    "Clockspinning",
    "Rousing Refrain",
    "Charnel Serenade",
    "Venture Forth",
    "Judoon Enforcers",
    "Aeon Chronicler",
    "Deep-Sea Kraken",
    "Greater Gargadon",
    "Nihilith",
    "Watcher of Hours",
    "Impending Flux",
];
