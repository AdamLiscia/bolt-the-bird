//! Cards push 4, core lane count2: cards that need a count, or an X, lane A doesn't have, unlocked
//! by game/w4c_count2.rs. Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_count2.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cAWhat as What, W3cAWho as W,
};
use bolt_core::game::w4c_count2::{
    W4cCount2Count as C, W4cCount2Effect as E, W4cCount2EntersX, W4cCount2Ext, W4cCount2Who,
};
use bolt_core::LpBEffect;

// Waiting for another lane:
// Betor, Ancestor's Voice: lane targets (`skippable`: skip the first "up to one" target, take the second)
// Knickknack Ouphe: lane p4 (put any number of Auras from among the revealed cards)
// The next four: lane sunburst (game/w4c_sunburst.rs), whose record is read with `Game::w4c_sunburst_spent_on(card,
// entered)` or `w4c_sunburst_spent_by(&StackItem)`: colors, artifact, desert and total. Flags in `d.zones.w4c_sunburst`.
// Kurbis, Harvest Celebrant: `counts_mana_spent: true`, then `total` as it enters. The shield is
// `Effect::PreventNextDamageToTargetThisTurn { slot: 0, n: i32::MAX }` with `remove_plus_counters = 1`
// Gyrus, Waker of Corpses: `counts_mana_spent: true`, then `total` as it enters; the attack trigger with lane C's tokens
// Radiant Flames: `converge: true` (the caster chooses the colors) and, as its whole effect,
// `Effect::LaneW4cSunburst(W4cSunburstEffect::DamageEachCreaturePerColor)`. Its test must show that the player is asked
// when fewer colors are possible
// Cataclysmic Prospecting: `counts_desert_mana: true`, then a tapped Treasure for each of `desert`
// The Goose Mother (needs X, in a count): lane castx's general fix for X in a permanent's own "when this enters"
// ability (CR 107.3m), and lane p1 ("you may sacrifice a Food"):
//   d.enters_with_x_counters = true;
//   on(d, When::Enters, vec![], vec![run(N::HalfUp(&N::X), Do::Tokens { who: W::You, def: t.food })]);
//   on(d, When::Attacks, vec![], vec![<lane p1's "you may sacrifice a Food. If you do">, draw(1)]);
// Parked:
// Impact Resonance: [needs:ruling] is a source's damage to one recipient added up over the turn, or is X its largest
// single hit? The official note doesn't say: "Impact Resonance looks at the entire turn to see the greatest amount of
// damage dealt from a single source to a single permanent or player." (Gatherer note.) A judge forum moderator says the
// largest hit: "6 is the greatest single amount of damage dealt in any one instance by any one source to any one
// permanent or player." (Forum answer, 2015, not marked official: apps.magicjudges.org/forum/topic/17344.)

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn ext(d: &mut CardDef, e: W4cCount2Ext) {
    d.subsystems.w4c_count2 = Some(Box::new(e));
}

/// The card sacrifices a creature and counts it.
fn counts_sacrificed(d: &mut CardDef) {
    ext(
        d,
        W4cCount2Ext {
            counts_sacrificed: true,
            ..W4cCount2Ext::default()
        },
    );
}

/// [enters-x] Until the general fix (see the end of game/w4c_count2.rs).
fn enters_x(d: &mut CardDef, x: W4cCount2EntersX) {
    ext(
        d,
        W4cCount2Ext {
            enters_x: Some(x),
            ..W4cCount2Ext::default()
        },
    );
}

/// "Foretell {cost}", as pg_d1's.
fn foretell(d: &mut CardDef, cost: &str) {
    d.mana_ext.foretell = ManaCost::parse(cost);
    let n = activated(d, "{2}", false, vec![], vec![]);
    d.activated[n].foretell = true;
    d.activated[n].your_turn_only = true;
}

const YOUR_UPKEEP: When = When::Upkeep { your_turn_only: true };
const YOUR_END: When = When::EndStep { your_turn_only: true };
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const EACH_HAND: N = N::Hand(W::Each);
const EACH_LANDS: N = N::Permanents(W::Each, What::LAND);

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Counts ----
        "Reaper's Scythe" => s(
            &[
                "Job select",
                "At the beginning of your end step, put a soul counter on this Equipment for each player who lost life this turn.",
                "Equipped creature gets +1/+1 for each soul counter on this Equipment and is an Assassin in addition to its other types.",
                "Death Sickle — Equip {2}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(LpBEffect::CreateTokenAttachSource(t.hero))]);
                on(d, YOUR_END, vec![], vec![E::SoulCounters(C::PlayersWhoLostLife.count()).effect()]);
                attached(d, false, 1, 1, Keywords::NONE);
                let per_soul = Scale::W3cHPerCounterOnSource(bolt_core::W3cHKinds::One(4));
                d.statics.last_mut().expect("just added").scale = Some(per_soul);
                d.lp_b.equipped_subtype = Some("Assassin");
                equip(d, "{2}");
            },
        ),
        "Tangleweave Armor" => s(
            &[
                "Living weapon",
                "Equipped creature gets +X/+X, where X is the greatest mana value among your commanders.",
                "Equip {4}",
            ],
            |d, t| {
                let germ = Effect::CreateToken { who: Who::You, def: t.germ, n: 1 };
                on(d, When::Enters, vec![], vec![germ, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(C::CommanderManaValue.count().scale());
                equip(d, "{4}");
            },
        ),
        "Jyoti, Moag Ancient" => s(
            &[
                "When Jyoti enters, create a 1/1 green Forest Dryad land creature token for each time you've cast your commander from the command zone this game.",
                "At the beginning of each combat, land creatures you control get +X/+X until end of turn, where X is Jyoti's power.",
            ],
            |d, t| {
                let dryads = Do::Tokens { who: W::You, def: t.forest_dryad };
                on(d, When::Enters, vec![], vec![run(N::CommanderCasts(W::You), dryads)]);
                let pump = E::PumpLandCreatures(N::Source(Stat::Power)).effect();
                on(d, When::BeginCombatEachTurn, vec![], vec![pump]);
            },
        ),
        "Wreck Hunter" => s(
            &["When this creature enters, choose target player. You create a tapped Powerstone token for each nonland card in that player's graveyard that was put there from the battlefield this turn."],
            |d, t| {
                let wrecks = C::NonlandsPutInGraveyardFromBattlefield(0).count();
                on(d, When::Enters, vec![Filter::PLAYER], vec![run(wrecks, Do::TokensTapped { def: t.powerstone })]);
            },
        ),
        "Tales of the Ancestors" => s(
            &[
                "Each player with fewer cards in hand than the player with the most cards in hand draws cards equal to the difference.",
                "Foretell {1}{U}",
            ],
            |d, _| {
                const MOST: C = C::GreatestAmong(W4cCount2Who::Everyone, &EACH_HAND);
                static MOST_CARDS: N = N::LaneW4cCount2(&MOST);
                let difference = C::Less(&MOST_CARDS, &EACH_HAND).count();
                spell(d, vec![], vec![run(difference, Do::Draw(W::Everyone))]);
                foretell(d, "{1}{U}");
            },
        ),
        "Thought Sponge" => s(
            &[
                "This creature enters with a number of +1/+1 counters on it equal to the greatest number of cards an opponent has drawn this turn.",
                "When this creature dies, draw cards equal to its power.",
            ],
            |d, _| {
                d.subsystems.w3c_a.enters_counters = Some(C::GreatestDrawnByAnOpponent.count());
                on(d, When::Dies, vec![], vec![run(N::Source(Stat::Power), Do::Draw(W::You))]);
            },
        ),
        "Fresh Meat" => s(
            &["Create a 3/3 green Beast creature token for each creature put into your graveyard from the battlefield this turn."],
            |d, t| {
                d.subsystems.w3c_a.counts_deaths = true;
                let beasts = Do::Tokens { who: W::You, def: t.grown("beast_3_3_green") };
                spell(d, vec![], vec![run(C::CreaturesPutInYourGraveyard.count(), beasts)]);
            },
        ),
        "Prismatic Geoscope" => s(
            &[
                "This artifact enters tapped.",
                "Domain — {T}: Add X mana in any combination of colors, where X is the number of basic land types among lands you control.",
            ],
            |d, _| {
                d.enters_tapped = true;
                // As Axebane Guardian's: each mana pays for any color.
                activated(d, "", true, vec![], vec![E::ManaAnyCombination(C::Domain.count()).effect()]);
            },
        ),
        "Augury Adept" => s(
            &["Whenever this creature deals combat damage to a player, reveal the top card of your library and put that card into your hand. You gain life equal to its mana value."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![E::RevealTopToHandGainManaValue.effect()]),
        ),
        "Necroplasm" => s(
            &[
                "At the beginning of your upkeep, put a +1/+1 counter on this creature.",
                "At the beginning of your end step, destroy each creature with mana value equal to the number of +1/+1 counters on this creature.",
                "Dredge 2",
            ],
            |d, _| {
                on(d, YOUR_UPKEEP, vec![], vec![run(N::Fixed(1), Do::Counters(On::Source))]);
                let counters = N::Source(Stat::PlusCounters);
                on(d, YOUR_END, vec![], vec![E::DestroyCreaturesWithManaValue(counters).effect()]);
                d.zones.lpg_dredge = 2;
            },
        ),
        // ---- X of "when this enters" ----
        "Zoanthrope" => s(
            &[
                "Ravenous",
                "Flying, ward {2}",
                "Warp Blast — When this creature enters, it deals X damage to any target.",
            ],
            |d, _| {
                enters_x(d, W4cCount2EntersX::Cast); // [enters-x] needs X
                d.enters_with_x_counters = true;
                // The count again: a creature that became a copy of this wasn't cast with an X.
                let one = run(C::XAtLeast(5).count(), Do::Draw(W::You));
                conditional(d, When::Enters, Condition::W4cCount2XAtLeast(5), vec![], vec![one]); // [enters-x]
                d.ward = ManaCost::parse("{2}");
                on(d, When::Enters, vec![Filter::ANY], vec![E::Damage(0, N::X).effect()]);
            },
        ),
        "Bloodhusk Ritualist" => s(
            &["Multikicker {B}", "When this creature enters, target opponent discards a card for each time it was kicked."],
            |d, _| {
                d.mana_ext.multikicker = ManaCost::parse("{B}");
                enters_x(d, W4cCount2EntersX::TimesKicked); // [enters-x] needs the kicks
                on(d, When::Enters, vec![OPPONENT], vec![run(N::X, Do::Discard(W::Slot(0)))]);
            },
        ),
        // ---- Sacrificed or discarded this way ----
        "Tip the Scales" => s(
            &["Sacrifice a creature. When you do, all creatures get -X/-X until end of turn, where X is the sacrificed creature's toughness."],
            |d, _| {
                counts_sacrificed(d);
                let when_you_do = E::Reflexive(0, C::SacrificedToughness.count()).effect();
                spell(d, vec![], vec![E::SacrificeCreature { else_lose: 0 }.effect(), when_you_do]);
                let all = On::Each(W::Everyone, What::CREATURE);
                on(d, When::Never, vec![], vec![run(N::Amount, Do::Pump { on: all, power: -1, toughness: -1 })]);
            },
        ),
        "Grab the Reins" => s(
            &[
                "Choose one —",
                "• Until end of turn, you gain control of target creature and it gains haste.",
                "• Sacrifice a creature. Grab the Reins deals damage equal to that creature's power to any target.",
                "Entwine {2}{R}",
            ],
            |d, _| {
                counts_sacrificed(d);
                let steal = [
                    Effect::GainControlUntilEot(0),
                    W3cAEffect::Grant(On::Slot(0), Keywords::HASTE).effect(),
                ];
                let throw = |slot| {
                    let sacrifice = E::SacrificeCreature { else_lose: 0 }.effect();
                    [sacrifice, E::Damage(slot, C::SacrificedPower.count()).effect()]
                };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], steal.to_vec()),
                        Ability::new(vec![Filter::ANY], throw(0).to_vec()),
                        Ability::new(vec![CREATURE, Filter::ANY], [steal, throw(1)].concat()), // entwined
                    ],
                );
                d.entwine = ManaCost::parse("{2}{R}");
            },
        ),
        "Xathrid Demon" => s(
            &["At the beginning of your upkeep, sacrifice a creature other than this creature, then each opponent loses life equal to the sacrificed creature's power. If you can't sacrifice a creature, tap this creature and you lose 7 life."],
            |d, _| {
                counts_sacrificed(d);
                let drain = run(C::SacrificedPower.count(), Do::LoseLife(W::Opponents));
                on(d, YOUR_UPKEEP, vec![], vec![E::SacrificeCreature { else_lose: 7 }.effect(), drain]);
            },
        ),
        "Spellbound Dragon" => s(
            &["Whenever this creature attacks, draw a card, then discard a card. This creature gets +X/+0 until end of turn, where X is the discarded card's mana value."],
            |d, _| {
                let pump = Do::Pump { on: On::Source, power: 1, toughness: 0 };
                let fx = vec![draw(1), E::DiscardOne.effect(), run(C::DiscardedManaValue.count(), pump)];
                on(d, When::Attacks, vec![], fx);
            },
        ),
        "Malfegor" => s(
            &["When Malfegor enters, discard your hand. Each opponent sacrifices a creature of their choice for each card discarded this way."],
            |d, _| {
                let sacrifice = E::OpponentsSacrifice(C::DiscardedThisWay.count()).effect();
                on(d, When::Enters, vec![], vec![E::DiscardHand.effect(), sacrifice]);
            },
        ),
        // ---- Counted searches ----
        "Surveyor's Scope" => s(
            &["{T}, Exile this artifact: Search your library for up to X basic land cards, where X is the number of players who control at least two more lands than you. Put those cards onto the battlefield, then shuffle."],
            |d, _| {
                let search = E::SearchBasics(C::OpponentsAheadInLands(2).count()).effect();
                let n = activated(d, "", true, vec![], vec![search]);
                d.activated[n].exile_self = true;
            },
        ),
        "Scholarship Sponsor" => s(
            &["When this creature enters, each player who controls fewer lands than the player who controls the most lands searches their library for a number of basic land cards less than or equal to the difference, puts those cards onto the battlefield tapped, then shuffles."],
            |d, _| {
                static MOST_LANDS: N = N::LaneW4cCount2(&C::GreatestAmong(W4cCount2Who::Everyone, &EACH_LANDS));
                let difference = C::Less(&MOST_LANDS, &EACH_LANDS).count();
                on(d, When::Enters, vec![], vec![E::EachSearchesBasicsTapped(difference).effect()]);
            },
        ),
        "Trench Gorger" => s(
            &["When this creature enters, you may search your library for any number of land cards, exile them, then shuffle. If you do, this creature has base power and base toughness each equal to the number of cards exiled this way."],
            |d, _| {
                let fx = vec![E::SearchLandsToExile.effect(), E::ExileFoundSetBasePt.effect()];
                may(d, When::Enters, vec![], fx);
            },
        ),
        // ---- One card each ----
        "Surge of Brilliance" => s(
            &[
                "Paradox — Draw a card for each spell you've cast this turn from anywhere other than your hand.",
                "Foretell {1}{U}",
            ],
            |d, _| {
                ext(
                    d,
                    W4cCount2Ext {
                        counts_casts: true,
                        ..W4cCount2Ext::default()
                    },
                );
                spell(d, vec![], vec![run(C::SpellsCastNotFromHand.count(), Do::Draw(W::You))]);
                foretell(d, "{1}{U}");
            },
        ),
        "Svogthos, the Restless Tomb" => s(
            &[
                "{T}: Add {C}.",
                "{3}{B}{G}: Until end of turn, this land becomes a black and green Plant Zombie creature with \"This creature's power and toughness are each equal to the number of creature cards in your graveyard.\" It's still a land.",
            ],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 0,
                    toughness: 0,
                    subtypes: &["Plant", "Zombie"],
                    keywords: Keywords::NONE,
                    colors: Some([false, false, true, false, true]),
                    artifact: false,
                    all_creature_types: false,
                };
                let pt = E::PtIsYourGraveyardCreatures.effect();
                activated(d, "{3}{B}{G}", false, vec![], vec![animate, pt]);
            },
        ),
        "Vanish into Memory" => s(
            &["Exile target creature. You draw cards equal to that creature's power. At the beginning of your next upkeep, return that card to the battlefield under its owner's control. If you do, discard cards equal to that creature's toughness."],
            |d, _| {
                spell(d, vec![CREATURE], vec![E::ExileDrawPowerReturnNextUpkeep(0).effect()]);
                let back = vec![E::ReturnExiled.effect(), E::DiscardReturnedToughness.effect()];
                on(d, When::Never, vec![], back);
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNT2_SCRIPTED: &[&str] = &[
    "Reaper's Scythe",
    "Tangleweave Armor",
    "Jyoti, Moag Ancient",
    "Wreck Hunter",
    "Tales of the Ancestors",
    "Thought Sponge",
    "Fresh Meat",
    "Prismatic Geoscope",
    "Augury Adept",
    "Necroplasm",
    "Zoanthrope",
    "Bloodhusk Ritualist",
    "Tip the Scales",
    "Grab the Reins",
    "Xathrid Demon",
    "Spellbound Dragon",
    "Malfegor",
    "Surveyor's Scope",
    "Scholarship Sponsor",
    "Trench Gorger",
    "Surge of Brilliance",
    "Svogthos, the Restless Tomb",
    "Vanish into Memory",
];
