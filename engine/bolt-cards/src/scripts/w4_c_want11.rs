//! Cards push 4, engine lane want11: cards with one missing piece each (bolt-core
//! game/w4c_want11.rs). Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_want11.rs.
//! Keyword-only lines (flying, reach, trample) come from the oracle's keywords.

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{
    LpPdCheck, W3cBAct, W3cBEffect, W3cBWho, W3cDAmount, W3cDSpellCost, W3cDSpells, W3cEEffect, W3cEN,
    W3cEPlay, W3cEUntil, W3cEWho, W4cWant11Effect as Want,
};

const ATTACKER: Filter = Filter {
    attacking: true,
    ..CREATURE
};
const THAT_CREATURE: Filter = Filter {
    triggering: true,
    ..CREATURE
};
const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};
const YOUR_CREATURE_CARD: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    graveyard: Some(true),
    controller: Controller::You,
    ..Filter::ANY
};
const ONE: N = N::Fixed(1);

/// A static ability that does nothing yet.
fn neutral_static() -> Static {
    Static {
        subtype: None,
        lose_abilities: false,
        base_pt: None,
        protection: [false; 5],
        scale: None,
        scope: Scope::This,
        your_turn_only: false,
        condition: None,
        power: 0,
        toughness: 0,
        keywords: Keywords::NONE,
        set_colors: None,
        becomes_land: false,
    }
}

const fn want(e: Want) -> Effect {
    Effect::LaneW4cWant11(e)
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

fn on_when(d: &mut CardDef, when: When, only_if: Condition, targets: Vec<Filter>, effects: Vec<Effect>) {
    let mut ability = Ability::new(targets, effects);
    ability.condition = Some(only_if);
    d.triggers.push(Trigger { when, ability });
}

fn treasure(t: &Tokens) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def: t.treasure,
        n: 1,
    }
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Manabarbs" => s(
            &["Whenever a player taps a land for mana, this enchantment deals 1 damage to that player."],
            |d, _| {
                let burn = run(ONE, Do::Damage(To::Players(W::About)));
                on(d, When::W4cWant11PlayerTapsLandForMana, vec![], vec![burn]);
            },
        ),
        "March from the Black Gate" => s(
            &["When this enchantment enters and whenever an Army you control attacks, amass Orcs 1."],
            |d, t| {
                let amass = Effect::Amass { subtype: "Orc", n: 1, def: t.orc_army };
                on(d, When::Enters, vec![], vec![amass]);
                on(d, When::SubtypeYouControlAttacks("Army"), vec![], vec![amass]);
            },
        ),
        "Null Elemental Blast" => s(
            &[
                "Choose one —",
                "• Counter target multicolored spell.",
                "• Destroy target multicolored permanent.",
            ],
            |d, _| {
                let spell = Filter { lp_pd_check: LpPdCheck::Multicolored, ..SPELL };
                let permanent = Filter { lp_pd_check: LpPdCheck::Multicolored, ..PERMANENT };
                modes(
                    d,
                    vec![
                        Ability::new(vec![spell], vec![Effect::Counter(0)]),
                        Ability::new(vec![permanent], vec![Effect::Destroy(0)]),
                    ],
                );
            },
        ),
        "Nyxborn Hydra" => s(
            &[
                "Bestow {X}{G}{G}",
                "This permanent enters with X +1/+1 counters on it.",
                "Enchanted creature gets +1/+1 for each +1/+1 counter on this Aura and has reach and trample.",
            ],
            |d, _| {
                // Bestow (CR 702.103), as Nighthowler's (pg_lp_n); its X is asked for as it's cast.
                d.alt_cost = Some((ManaCost::parse("{X}{G}{G}").expect("cost"), 0));
                d.overload_spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.mana_ext.bestow = true;
                d.enters_with_x_counters = true;
                attached(d, false, 1, 1, Keywords::REACH.with(Keywords::TRAMPLE));
                let bonus = d.statics.last_mut().expect("just added");
                bonus.scale = Some(N::Source(Stat::PlusCounters).scale());
            },
        ),
        "One Ring to Rule Them All" => s(
            &[
                "I — The Ring tempts you, then each player mills cards equal to your Ring-bearer's power.",
                "II — Destroy all nonlegendary creatures.",
                "III — Each opponent loses 1 life for each creature card in that player's graveyard.",
            ],
            |d, _| {
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                let mill = want(Want::EachMillsRingBearerPower);
                chapter(d, 1, Ability::new(vec![], vec![tempts, mill]));
                let destroy = want(Want::DestroyNonlegendaryCreatures);
                chapter(d, 2, Ability::new(vec![], vec![destroy]));
                let lose = run(N::Cards(W::Each, What::CREATURE), Do::LoseLife(W::Opponents));
                chapter(d, 3, Ability::new(vec![], vec![lose]));
            },
        ),
        "Paladin Class" => s(
            &[
                "Spells your opponents cast during your turn cost {1} more to cast.",
                "{2}{W}: Level 2",
                "Creatures you control get +1/+1.",
                "{4}{W}: Level 3",
                "Whenever you attack, until end of turn, target attacking creature gets +1/+1 for each other attacking creature and gains double strike.",
            ],
            |d, _| {
                d.mana_ext.w4c_want11.opponents_tax_on_your_turn = 1;
                for (cost, level) in [("{2}{W}", 2), ("{4}{W}", 3)] {
                    let n = activated(d, cost, false, vec![], vec![Effect::ClassLevelUp(level)]);
                    d.activated[n].sorcery = true;
                    d.activated[n].level_up_to = level;
                }
                d.statics.push(Static {
                    scope: Scope::YourCreatures,
                    condition: Some(StaticCondition::ClassLevelAtLeast(2)),
                    power: 1,
                    toughness: 1,
                    ..neutral_static()
                });
                // The target is attacking, or the ability wouldn't resolve: the others are one less.
                const OTHERS: N = N::Sum(&[
                    N::Permanents(W::Everyone, What { attacking: true, ..What::CREATURE }),
                    N::Fixed(-1),
                ]);
                let grow = run(OTHERS, Do::Pump { on: On::Slot(0), power: 1, toughness: 1 });
                let strike = Effect::Grant { slot: 0, keywords: Keywords::DOUBLE_STRIKE };
                on_when(d, When::YouAttack, Condition::ClassLevelAtLeast(3), vec![ATTACKER], vec![grow, strike]);
            },
        ),
        "Party Thrasher" => s(
            &[
                "Noncreature spells you cast from exile have convoke.",
                "At the beginning of your first main phase, you may discard a card. If you do, exile the top two cards of your library, then choose one of them. You may play that card this turn.",
            ],
            |d, _| {
                d.mana_ext.w4c_want11.noncreature_exile_convoke = true;
                const EXILE: &[Effect] = &[want(Want::ExileTwoPlayOne)];
                let may = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Discard(1),
                    then: EXILE,
                    otherwise: &[],
                });
                on(d, When::FirstMainPhaseYourTurn, vec![], vec![may]);
            },
        ),
        "Proft's Eidetic Memory" => s(
            &[
                "When Proft's Eidetic Memory enters, draw a card.",
                "You have no maximum hand size.",
                "At the beginning of combat on your turn, if you've drawn more than one card this turn, put X +1/+1 counters on target creature you control, where X is the number of cards you've drawn this turn minus one.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                d.no_max_hand_size = true;
                const X: N = N::Sum(&[N::Drawn(W::You), N::Fixed(-1)]);
                let put = run(X, Do::Counters(On::Slot(0)));
                let drew = Condition::W4cWant11DrewAtLeast(2);
                on_when(d, When::BeginCombatYourTurn, drew, vec![YOUR_CREATURE], vec![put]);
            },
        ),
        "Rakdos Joins Up" => s(
            &[
                "When Rakdos Joins Up enters, return target creature card from your graveyard to the battlefield with two additional +1/+1 counters on it.",
                "Whenever a legendary creature you control dies, Rakdos Joins Up deals damage equal to that creature's power to target opponent.",
            ],
            |d, _| {
                let back = Effect::ReturnWith {
                    slot: Some(0),
                    counters: 2,
                    subtype: None,
                    keywords: Keywords::NONE,
                };
                on(d, When::Enters, vec![YOUR_CREATURE_CARD], vec![back]);
                let burn = run(N::Extra(Stat::Power), Do::Damage(To::Slot(0)));
                on(d, When::W4cWant11LegendaryCreatureYouControlDies, vec![OPPONENT], vec![burn]);
            },
        ),
        "Renata, Called to the Hunt" => s(
            &[
                "Renata's power is equal to your devotion to green.",
                "Each other creature you control enters with an additional +1/+1 counter on it.",
            ],
            |d, _| {
                let green = N::Devotion([false, false, false, false, true]);
                d.subsystems.w3c_a.cda = Some((Some(green), None));
                d.subsystems.w3c_a.others_enter_counters = Some((What::CREATURE, ONE));
            },
        ),
        "Sapling Nursery" => s(
            &[
                "Affinity for Forests",
                "Landfall — Whenever a land you control enters, create a 3/4 green Treefolk creature token with reach.",
                "{1}{G}, Exile this enchantment: Treefolk and Forests you control gain indestructible until end of turn.",
            ],
            |d, t| {
                d.reduction = Some(Reduction::PerYouControl("Forest"));
                let def = t.grown("treefolk_3_4_green_reach");
                on(d, When::LandYouControlEnters, vec![], vec![Effect::CreateToken { who: Who::You, def, n: 1 }]);
                let trees = On::Each(W::You, What::sub(&["Treefolk", "Forest"]));
                let grant = W3cAEffect::Grant(trees, Keywords::INDESTRUCTIBLE).effect();
                let n = activated(d, "{1}{G}", false, vec![], vec![grant]);
                d.activated[n].exile_self = true;
            },
        ),
        "Spider-Sense" => s(
            &[
                "Web-slinging {U}",
                "Counter target instant spell, sorcery spell, or triggered ability.",
            ],
            |d, _| {
                d.mana_ext.w4c_want11.web_slinging = ManaCost::parse("{U}");
                let target = Filter {
                    abilities: true,
                    lp_pd_check: LpPdCheck::W4cWant11InstantSorceryOrTriggered,
                    ..SPELL
                };
                spell(d, vec![target], vec![Effect::CounterSpellOrAbility(0)]);
            },
        ),
        "Spiteful Banditry" => s(
            &[
                "When this enchantment enters, it deals X damage to each creature.",
                "Whenever one or more creatures your opponents control die, you create a Treasure token. This ability triggers only once each turn.",
            ],
            |d, t| {
                d.mana_ext.w4c_want11.remembers_x = true;
                on(d, When::Enters, vec![], vec![want(Want::XDamageToEachCreature)]);
                on(d, When::W4cWant11OpponentCreaturesDieOnceEachTurn, vec![], vec![treasure(t)]);
            },
        ),
        "Starnheim Courser" => s(
            &["Artifact and enchantment spells you cast cost {1} less to cast."],
            |d, _| {
                let less = W3cDSpellCost::less(W3cDSpells::ArtifactOrEnchantment, W3cDAmount::Flat(1));
                d.mana_ext.w3c_d.spell_costs.push(less);
            },
        ),
        "Stinkweed Imp" => s(
            &[
                "Whenever this creature deals combat damage to a creature, destroy that creature.",
                "Dredge 5",
            ],
            |d, _| {
                let when = When::W4cWant11DealsCombatDamageToCreature;
                on(d, when, vec![THAT_CREATURE], vec![Effect::Destroy(0)]);
                d.zones.lpg_dredge = 5;
            },
        ),
        "The Key to the Vault" => s(
            &[
                "Whenever equipped creature deals combat damage to a player, look at that many cards from the top of your library. You may exile a nonland card from among them. Put the rest on the bottom of your library in a random order. You may cast the exiled card without paying its mana cost.",
                "Equip {2}{U}",
            ],
            |d, _| {
                let effects = [Want::LookExileNonland, Want::CastLookedAtFree].map(want);
                on(d, When::EquippedDealsCombatDamageToPlayer, vec![], effects.to_vec());
                equip(d, "{2}{U}");
            },
        ),
        "Unable to Scream" => s(
            &[
                "Enchant creature",
                "Enchanted creature loses all abilities and is a Toy artifact creature with base power and toughness 0/2 in addition to its other types.",
                "As long as enchanted creature is face down, it can't be turned face up.",
            ],
            |d, _| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                d.statics.push(Static {
                    scope: Scope::Attached,
                    lose_abilities: true,
                    base_pt: Some((0, 2)),
                    subtype: Some("Toy"),
                    ..neutral_static()
                });
                d.mana_ext.w4c_want11.artifact_kept_face_down = true;
            },
        ),
        "Valakut Exploration" => s(
            &[
                "Landfall — Whenever a land you control enters, exile the top card of your library. You may play that card for as long as it remains exiled.",
                "At the beginning of your end step, if there are cards exiled with this enchantment, put them into their owner's graveyard, then this enchantment deals that much damage to each opponent.",
            ],
            |d, _| {
                let exile = Effect::LaneW3cE(W3cEEffect::ExileTop {
                    who: W3cEWho::Who(Who::You),
                    n: W3cEN::Fixed(1),
                    play: Some(W3cEPlay::play(W3cEUntil::WhileExiled)),
                    link: true,
                    face_down: false,
                });
                on(d, When::LandYouControlEnters, vec![], vec![exile]);
                let burn = want(Want::ExiledWithThisBurn);
                let any = Condition::W4cWant11CardsExiledWithThis;
                on_when(d, When::EndStep { your_turn_only: true }, any, vec![], vec![burn]);
            },
        ),
        "Wild Magic Surge" => s(
            &["Destroy target permanent an opponent controls. Its controller reveals cards from the top of their library until they reveal a permanent card that shares a card type with that permanent. They put that card onto the battlefield and the rest on the bottom of their library in a random order."],
            |d, _| {
                let target = PERMANENT.controlled_by(Controller::Opponent);
                spell(d, vec![target], vec![want(Want::DestroyThenRevealSharedType(0))]);
            },
        ),
        "Witch-king of Angmar" => s(
            &[
                "Whenever one or more creatures deal combat damage to you, each opponent sacrifices a creature of their choice that dealt combat damage to you this turn. The Ring tempts you.",
                "Discard a card: Witch-king of Angmar gains indestructible until end of turn. Tap him.",
            ],
            |d, _| {
                let tempts = Effect::Subsystem(bolt_core::SubsystemEffect::RingTempts);
                let effects = vec![want(Want::OpponentsSacrificeWhatHitYou), tempts];
                on(d, When::W4cWant11CreaturesDealCombatDamageToYou, vec![], effects);
                let effects = vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf];
                let n = activated(d, "", false, vec![], effects);
                d.activated[n].discard_cost = true;
            },
        ),
        _ => None,
    }
}

pub const W4_C_WANT11_SCRIPTED: &[&str] = &[
    "Manabarbs",
    "March from the Black Gate",
    "Null Elemental Blast",
    "Nyxborn Hydra",
    "One Ring to Rule Them All",
    "Paladin Class",
    "Party Thrasher",
    "Proft's Eidetic Memory",
    "Rakdos Joins Up",
    "Renata, Called to the Hunt",
    "Sapling Nursery",
    "Spider-Sense",
    "Spiteful Banditry",
    "Starnheim Courser",
    "Stinkweed Imp",
    "The Key to the Vault",
    "Unable to Scream",
    "Valakut Exploration",
    "Wild Magic Surge",
    "Witch-king of Angmar",
];
