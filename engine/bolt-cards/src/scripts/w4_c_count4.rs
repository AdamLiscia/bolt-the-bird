//! Cards push 4, core lane count4: precon cards that need a count nobody had, unlocked by
//! game/w4c_count4.rs. Card text: assets/CMD_oracle*.json. Tests: tests/w4_c_count4.rs.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAOn as On, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::game::w4c_count4::{W4cCount4Count as C, W4cCount4Effect as E, W4cCount4Ext};
use bolt_core::{W3cHEffect, W3cHFrom, W3cHKinds, W3cHWhen};

// Waiting for another lane:
// Genesis of the Daleks: lane p3 (the villainous choice, faced by a target opponent). With it, "the total power of
// Daleks that died this turn" is a record of this lane's kind: note each Dalek's power as it dies (game.rs, where
// `last_power` is set) and add those of this turn up
// Conformer Shuriken: lane atktrig (an attack trigger the equipped creature has). With it, "the difference" is
// max(0, power of slot 0 - power of the attacker) as +1/+1 counters on the attacker

/// Count on resolution, then do it (lane A).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn ext(d: &mut CardDef, e: W4cCount4Ext) {
    d.subsystems.w4c_count4 = Some(Box::new(e));
}

/// The last static gets its power and toughness once per `n`.
fn per(d: &mut CardDef, n: N) {
    d.statics.last_mut().expect("just added").scale = Some(n.scale());
}

/// "This creature gets +p/+t for each ...".
fn self_per(d: &mut CardDef, p: i32, t: i32, n: N) {
    static_on(d, Scope::This, false, Keywords::NONE);
    let st = d.statics.last_mut().expect("just added");
    st.power = p;
    st.toughness = t;
    per(d, n);
}

const YOUR_UPKEEP: When = When::Upkeep { your_turn_only: true };
const YOUR_END: When = When::EndStep { your_turn_only: true };

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "First Family" => s(
            &["You draw X cards and gain X life, where X is the number of colors among permanents you control and spells you've cast this turn."],
            |d, _| {
                let e = W4cCount4Ext { counts_spell_colors: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let keep = W3cAEffect::Keep(C::ColorsAmongYoursAndSpellsCast.count()).effect();
                spell(d, vec![], vec![keep, run(N::Kept, Do::Draw(W::You)), run(N::Kept, Do::GainLife(W::You))]);
            },
        ),
        "Titan of Littjara" => s(
            &[
                "As this creature enters, choose a creature type.",
                "This creature is the chosen type in addition to its other types.",
                "Whenever this creature enters or attacks, you may draw a card for each other creature you control that shares a creature type with it. If you do, discard a card.",
            ],
            |d, _| {
                d.choose_creature_type = true;
                let e = W4cCount4Ext { is_chosen_type: true, ..W4cCount4Ext::default() };
                ext(d, e);
                for when in [When::Enters, When::Attacks] {
                    may(d, when, vec![], vec![E::DrawThenDiscard(C::OthersSharingItsType.count()).effect()]);
                }
            },
        ),
        "Rampant Frogantua" => s(
            &[
                "This creature gets +10/+10 for each player who has lost the game.",
                "Whenever this creature deals combat damage to a player, you may mill that many cards. Put any number of land cards from among them onto the battlefield tapped.",
            ],
            |d, _| {
                self_per(d, 10, 10, C::PlayersWhoLost.count());
                may(d, When::DealsCombatDamageToPlayer, vec![], vec![E::MillAmountTakeLands.effect()]);
            },
        ),
        "Wojek Investigator" => s(
            &["At the beginning of your upkeep, investigate once for each opponent who has more cards in hand than you."],
            |d, t| on(d, YOUR_UPKEEP, vec![], vec![E::Investigate(t.clue, C::OpponentsWithMoreCards.count()).effect()]),
        ),
        "The First Tyrannic War" => s(
            &[
                "I — You may put a creature card from your hand onto the battlefield. If its mana cost contains {X}, it enters with a number of +1/+1 counters on it equal to the number of lands you control.",
                "II, III — Double the number of each kind of counter on target creature you control.",
            ],
            |d, _| {
                chapter(d, 1, Ability::new(vec![], vec![E::CreatureFromHandCountersIfX.effect()]));
                d.lp_pb.w3c_h.on = true;
                for n in [2, 3] {
                    let double = Effect::LaneW3cH(W3cHEffect::DoubleEachKind { on: W3cHFrom::Slot(0) });
                    chapter(d, n, Ability::new(vec![YOUR_CREATURE], vec![double]));
                }
            },
        ),
        "Junk Jet" => s(
            &[
                "When this Equipment enters, create a Junk token.",
                "{3}, Sacrifice another artifact: Double equipped creature's power until end of turn.",
                "Equip {1}",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("junk"), n: 1 }]);
                let e = W4cCount4Ext { notes_host: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let n = activated(d, "{3}", false, vec![], vec![E::DoubleHostPower.effect()]);
                d.activated[n].sacrifice_artifact = true;
                d.activated[n].sacrifice_another = true;
                equip(d, "{1}");
            },
        ),
        "Estinien Varlineau" => s(
            &[
                "Whenever you cast a noncreature spell, put a +1/+1 counter on Estinien Varlineau. It gains flying until end of turn.",
                "At the beginning of your second main phase, you draw X cards and lose X life, where X is the number of your opponents who were dealt combat damage by Estinien Varlineau or a Dragon this turn.",
            ],
            |d, _| {
                let e = W4cCount4Ext { counts_damage: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let fly = W3cAEffect::Grant(On::Source, Keywords::FLYING).effect();
                on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }, fly]);
                let keep = W3cAEffect::Keep(C::OpponentsDealtCombatDamageBySourceOrDragon.count()).effect();
                let fx = vec![keep, run(N::Kept, Do::Draw(W::You)), run(N::Kept, Do::LoseLife(W::You))];
                on(d, When::PostcombatMainYourTurn, vec![], fx);
            },
        ),
        "Observed Stasis" => s(
            &[
                "Enchant creature an opponent controls",
                "When this Aura enters, remove enchanted creature from combat. Then draw a card for each tapped creature its controller controls.",
                "Enchanted creature loses all abilities and can't attack or block.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![OPP_CREATURE], vec![]));
                let e = W4cCount4Ext { notes_host: true, ..W4cCount4Ext::default() };
                ext(d, e);
                on(d, When::Enters, vec![], vec![E::HostLeavesCombatDrawPerTapped.effect()]);
                d.zones.enchanted_cant_attack_or_block = true;
                attached(d, false, 0, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").lose_abilities = true;
            },
        ),
        "Shriekwood Devourer" => s(
            &["Whenever you attack with one or more creatures, untap up to X lands, where X is the greatest power among those creatures."],
            |d, _| {
                let e = W4cCount4Ext { counts_attackers: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let untap = E::UntapLandsUpTo(C::GreatestPowerAmongAttackers.count()).effect();
                on(d, When::YouAttack, vec![], vec![untap]);
            },
        ),
        "Shaile, Dean of Radiance" => s(
            &[
                "{T}: Put a +1/+1 counter on each creature that entered the battlefield under your control this turn.",
                "Back: {T}: Put a +1/+1 counter on another target creature, then Embrose deals 2 damage to that creature.",
                "Back: Whenever a creature you control with a +1/+1 counter on it dies, draw a card.",
            ],
            |d, _| {
                let e = W4cCount4Ext { counts_entered: true, ..W4cCount4Ext::default() };
                ext(d, e);
                activated(d, "", true, vec![], vec![E::PlusCountersOnEntered.effect()]);
                d.lp_pb.w3c_h.on = true;
                d.modal_back = true;
                let b = d.back.as_mut().expect("Embrose, Dean of Shadow");
                b.lp_pb.w3c_h.on = true;
                let another = Filter { other: true, ..CREATURE };
                let fx = vec![Effect::Counters { slot: 0, n: 1 }, damage(2, Recipient::Target(0))];
                activated(b, "", true, vec![another], fx);
                let with_counter = W3cHWhen::CreatureDiesWith {
                    whose: Controller::You,
                    nontoken: false,
                    kinds: W3cHKinds::PLUS,
                };
                on(b, When::W3cH(with_counter), vec![], vec![draw(1)]);
            },
        ),
        "Serene Sleuth" => s(
            &[
                "When this creature enters, investigate.",
                "At the beginning of combat on your turn, investigate for each goaded creature you control. Then each creature you control is no longer goaded.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
                let each = E::Investigate(t.clue, C::GoadedCreatures.count()).effect();
                on(d, When::BeginCombatYourTurn, vec![], vec![each, E::EndGoads.effect()]);
            },
        ),
        "Aura Gnarlid" => s(
            &[
                "Creatures with power less than this creature's power can't block it.",
                "This creature gets +1/+1 for each Aura on the battlefield.",
            ],
            |d, _| {
                d.not_blocked_by_lesser_power = true;
                self_per(d, 1, 1, C::Auras(false).count());
            },
        ),
        "Eidolon of Countless Battles" => s(
            &[
                "Bestow {2}{W}{W}",
                "This creature and enchanted creature each get +1/+1 for each creature you control and +1/+1 for each Aura you control.",
            ],
            |d, _| {
                d.alt_cost = Some((ManaCost::parse("{2}{W}{W}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                static PARTS: std::sync::OnceLock<[N; 2]> = std::sync::OnceLock::new();
                let creatures = N::Permanents(W::You, What::CREATURE);
                let both = N::Sum(PARTS.get_or_init(|| [creatures, C::Auras(true).count()]));
                self_per(d, 1, 1, both);
                attached(d, false, 1, 1, Keywords::NONE);
                per(d, both);
            },
        ),
        "Sandsteppe War Riders" => s(
            &["At the beginning of combat on your turn, bolster X, where X is the number of differently named artifact tokens you control."],
            |d, _| {
                let artifact_tokens = What { token: true, ..What::ARTIFACT };
                let bolster = E::Bolster(N::DistinctNames(W::You, artifact_tokens)).effect();
                on(d, When::BeginCombatYourTurn, vec![], vec![bolster]);
            },
        ),
        "Sudden Salvation" => s(
            &["Choose up to three target permanent cards in graveyards that were put there from the battlefield this turn. Return them to the battlefield tapped under their owners' control. You draw a card for each opponent who controls one or more of those permanents."],
            |d, _| {
                let f = Filter {
                    permanent_cards: true,
                    from_battlefield_this_turn: true,
                    ..graveyard_cards(false, Controller::Any)
                };
                let fx = vec![E::ReturnTapped.effect(), E::DrawPerOpponentWithReturned.effect()];
                d.spell = Some(up_to(vec![f; 3], fx));
            },
        ),
        "Gyome, Master Chef" => s(
            &[
                "At the beginning of your end step, create a number of Food tokens equal to the number of nontoken creatures you had enter the battlefield under your control this turn.",
                "{1}, Sacrifice a Food: Target creature gains indestructible until end of turn. Tap it.",
            ],
            |d, t| {
                let e = W4cCount4Ext { counts_entered: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let foods = Do::Tokens { who: W::You, def: t.food };
                on(d, YOUR_END, vec![], vec![run(C::NontokenCreaturesEntered.count(), foods)]);
                let grant = W3cAEffect::Grant(On::Slot(0), Keywords::INDESTRUCTIBLE).effect();
                let n = activated(d, "{1}", false, vec![CREATURE], vec![grant, Effect::Tap(0)]);
                d.activated[n].sacrifice_subtype = Some("Food");
            },
        ),
        "Skemfar Shadowsage" => s(
            &[
                "When this creature enters, choose one —",
                "• Each opponent loses X life, where X is the greatest number of creatures you control that have a creature type in common.",
                "• You gain X life, where X is the greatest number of creatures you control that have a creature type in common.",
            ],
            |d, _| {
                let shared = C::GreatestSharedType.count();
                let modes = [Do::LoseLife(W::Opponents), Do::GainLife(W::You)];
                let modes = modes.map(|what| Ability::new(vec![], vec![run(shared, what)]));
                on_modal(d, When::Enters, None, modes.to_vec());
            },
        ),
        "Notorious Throng" => s(
            &[
                "Prowl {5}{U}",
                "Create X 1/1 black Faerie Rogue creature tokens with flying, where X is the damage dealt to your opponents this turn. If this spell's prowl cost was paid, take an extra turn after this one.",
            ],
            |d, t| {
                d.alt_cost = Some((ManaCost::parse("{5}{U}").expect("cost"), 0));
                d.mana_ext.prowl = true;
                let e = W4cCount4Ext { counts_damage: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let rogues = Do::Tokens { who: W::You, def: t.faerie_rogue };
                let fx = vec![run(C::DamageDealtToOpponents.count(), rogues), E::ExtraTurnIfProwled.effect()];
                spell(d, vec![], fx);
            },
        ),
        "Hobgoblin Bandit Lord" => s(
            &[
                "Other Goblins you control get +1/+1.",
                "{R}, {T}: This creature deals damage equal to the number of Goblins that entered the battlefield under your control this turn to any target.",
            ],
            |d, _| {
                lord(d, "Goblin");
                let e = W4cCount4Ext { counts_entered: true, ..W4cCount4Ext::default() };
                ext(d, e);
                let hit = run(C::GoblinsEntered.count(), Do::Damage(To::Slot(0)));
                activated(d, "{R}", true, vec![Filter::ANY], vec![hit]);
            },
        ),
        "White Lotus Tile" => s(
            &[
                "This artifact enters tapped.",
                "{T}: Add X mana of any one color, where X is the greatest number of creatures you control that have a creature type in common.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let add = W3cAEffect::Mana(C::GreatestSharedType.count(), Mana::OneColor).effect();
                activated(d, "", true, vec![], vec![add]);
            },
        ),
        "Kithkeeper" => s(
            &[
                "Vivid — When this creature enters, create X 1/1 green and white Kithkin creature tokens, where X is the number of colors among permanents you control.",
                "Tap three untapped creatures you control: This creature gets +3/+0 and gains flying until end of turn.",
            ],
            |d, t| {
                let kithkin = Do::Tokens { who: W::You, def: t.kithkin };
                on(d, When::Enters, vec![], vec![run(N::ColorsAmong(W::You, What::ANY), kithkin)]);
                let pump = Do::Pump { on: On::Source, power: 3, toughness: 0 };
                let fly = W3cAEffect::Grant(On::Source, Keywords::FLYING).effect();
                let n = activated(d, "", false, vec![], vec![run(N::Fixed(1), pump), fly]);
                d.activated[n].tap_named_permanent = Some(YOUR_CREATURE);
                d.activated[n].tap_named_count = 3;
            },
        ),
        _ => None,
    }
}

pub const W4_C_COUNT4_SCRIPTED: &[&str] = &[
    "First Family",
    "Titan of Littjara",
    "Rampant Frogantua",
    "Wojek Investigator",
    "The First Tyrannic War",
    "Junk Jet",
    "Estinien Varlineau",
    "Observed Stasis",
    "Shriekwood Devourer",
    "Shaile, Dean of Radiance",
    "Serene Sleuth",
    "Aura Gnarlid",
    "Eidolon of Countless Battles",
    "Sandsteppe War Riders",
    "Sudden Salvation",
    "Gyome, Master Chef",
    "Skemfar Shadowsage",
    "Notorious Throng",
    "Hobgoblin Bandit Lord",
    "White Lotus Tile",
    "Kithkeeper",
];
