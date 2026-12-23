//! Cards push 4, core lane casttrig: "whenever [a player] casts [a spell]", and abilities that trigger
//! while their card is in a graveyard (bolt-core game/w4c_casttrig.rs).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_c_casttrig.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::W3cACount;
use bolt_core::{
    GrowPdEffect, LpPaEffect, W3cBAct, W3cBEffect, W3cBWho, W3cDAmount, W3cDCount, W3cDPermanents,
    W3cDSpellCost, W3cDSpells, W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen, W3cHCount,
    W3cHEffect, W3cHFrom, W3cHKinds,
};
use bolt_core::{
    W4cCasttrigAmount as Amount, W4cCasttrigEffect as Op, W4cCasttrigEvent as Event,
    W4cCasttrigFrom as Place, W4cCasttrigKind as Kind, W4cCasttrigSpell as Spell,
    W4cCasttrigTargets as Targets, W4cCasttrigTo as To, W4cCasttrigWhen as Watch, W4cCasttrigWho as By,
};

const GROW: Effect = Effect::CountersSelf { n: 1 };

const fn op(e: Op) -> Effect {
    Effect::LaneW4cCasttrig(e)
}

/// `e` with its number the trigger's; nothing if that's 0.
const fn that_many(e: &'static Effect) -> Effect {
    Effect::LaneW3cH(W3cHEffect::With {
        count: W3cHCount::EventAmount,
        e,
    })
}

/// "whenever you cast [a spell of this kind]"
const fn you(kind: Kind) -> Spell {
    Spell::of(By::You, kind)
}

fn pay(cost: &str) -> Effect {
    Effect::MayPay(ManaCost::parse(cost).expect("cost"))
}

/// "As this enters, choose a color."
fn chooses_color(d: &mut CardDef) {
    d.choose_color = true;
    d.lp_pd.as_enters_any_way = true; // CR 614.12: however it enters
}

/// "Opus — Whenever you cast an instant or sorcery spell, `small`. If five or more mana was spent to
/// cast that spell, `big` instead."
fn opus(d: &mut CardDef, targets: Vec<Filter>, big: &'static [Effect], small: &'static [Effect]) {
    let cast = Watch::casts(Spell {
        amount: Amount::ManaSpent,
        ..you(Kind::InstantOrSorcery)
    });
    let pick = Op::IfAtLeast {
        n: 5,
        then: big,
        otherwise: small,
    };
    on(d, cast, targets, vec![op(pick)]);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- From the graveyard ----
        "Masked Admirers" => s(
            &[
                "When this creature enters, draw a card.",
                "Whenever you cast a creature spell, you may pay {G}{G}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![draw(1)]);
                let cast = Watch::in_graveyard(Event::Casts(you(Kind::Creature)));
                on(d, cast, vec![], vec![pay("{G}{G}"), op(Op::ReturnSource(To::Hand))]);
            },
        ),
        "Shambling Cie'th" => s(
            &[
                "This creature enters tapped.",
                "Whenever you cast a noncreature spell, you may pay {B}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                d.enters_tapped = true;
                let cast = Watch::in_graveyard(Event::Casts(you(Kind::Noncreature)));
                on(d, cast, vec![], vec![pay("{B}"), op(Op::ReturnSource(To::Hand))]);
            },
        ),
        "Kozilek's Return" => s(
            &[
                "Devoid",
                "Kozilek's Return deals 2 damage to each creature.",
                "Whenever you cast an Eldrazi creature spell with mana value 7 or greater, you may exile this card from your graveyard. If you do, this card deals 5 damage to each creature.",
            ],
            |d, _| {
                d.colors = [false; 5]; // Devoid (CR 702.114a)
                spell(d, vec![], vec![damage(2, Recipient::EachCreature { without_flying: false })]);
                let cast = Watch::in_graveyard(Event::Casts(Spell {
                    subtype: "Eldrazi",
                    min_mana_value: 7,
                    ..you(Kind::Creature)
                }));
                let five = damage(5, Recipient::EachCreature { without_flying: false });
                may(d, cast, vec![], vec![op(Op::ExileSourceOrStop), five]);
            },
        ),
        "Skyfire Phoenix" => s(
            &["When you cast your commander, return this card from your graveyard to the battlefield."],
            |d, _| {
                let cast = Watch::in_graveyard(Event::Casts(Spell { commander: true, ..you(Kind::Any) }));
                on(d, cast, vec![], vec![op(Op::ReturnSource(To::Battlefield))]);
            },
        ),
        "Sproutback Trudge" => s(
            &[
                "This spell costs {X} less to cast, where X is the amount of life you gained this turn.",
                "At the beginning of your end step, if you gained life this turn, you may cast this creature from your graveyard.",
            ],
            |d, _| {
                d.mana_ext.w3c_d.reduction = Some(W3cDAmount::Per(W3cDCount::LifeYouGainedThisTurn, 1));
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::Source,
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: true,
                    free: false,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                let gained = Condition::LpALifeGainedThisTurnAtLeast(1);
                conditional(d, Watch::in_graveyard(Event::YourEndStep), gained, vec![], vec![cast]);
            },
        ),
        "Silversmote Ghoul" => s(
            &[
                "At the beginning of your end step, if you gained 3 or more life this turn, return this card from your graveyard to the battlefield tapped.",
                "{1}{B}, Sacrifice this creature: Draw a card.",
            ],
            |d, _| {
                let gained = Condition::LpALifeGainedThisTurnAtLeast(3);
                let back = op(Op::ReturnSource(To::BattlefieldTapped));
                conditional(d, Watch::in_graveyard(Event::YourEndStep), gained, vec![], vec![back]);
                let n = activated(d, "{1}{B}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Boneyard Scourge" => s(
            &["Whenever a Dragon you control dies while this card is in your graveyard, you may pay {1}{B}. If you do, return this card from your graveyard to the battlefield."],
            |d, _| {
                let dies = Watch::in_graveyard(Event::CreatureOfYoursDies("Dragon"));
                on(d, dies, vec![], vec![pay("{1}{B}"), op(Op::ReturnSource(To::Battlefield))]);
            },
        ),
        "Punishing Fire" => s(
            &[
                "Punishing Fire deals 2 damage to any target.",
                "Whenever an opponent gains life, you may pay {R}. If you do, return this card from your graveyard to your hand.",
            ],
            |d, _| {
                spell(d, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                let gains = Watch::in_graveyard(Event::OpponentGainsLife);
                on(d, gains, vec![], vec![pay("{R}"), op(Op::ReturnSource(To::Hand))]);
            },
        ),
        "Dogged Detective" => s(
            &[
                "When this creature enters, surveil 2.",
                "Whenever an opponent draws their second card each turn, you may return this card from your graveyard to your hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 2 }]);
                let draws = Watch::in_graveyard(Event::OpponentDrawsSecond);
                may(d, draws, vec![], vec![op(Op::ReturnSource(To::Hand))]);
            },
        ),
        // ---- From the battlefield ----
        "Lunar Mystic" => s(
            &["Whenever you cast an instant spell, you may pay {1}. If you do, draw a card."],
            |d, _| on(d, Watch::casts(you(Kind::Instant)), vec![], vec![pay("{1}"), draw(1)]),
        ),
        "Bygone Bishop" => s(
            &["Whenever you cast a creature spell with mana value 3 or less, investigate."],
            |d, t| {
                let cast = Watch::casts(Spell { max_mana_value: Some(3), ..you(Kind::Creature) });
                on(d, cast, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
            },
        ),
        "Paradise Plume" => s(
            &[
                "As this artifact enters, choose a color.",
                "Whenever a player casts a spell of the chosen color, you may gain 1 life.",
                "{T}: Add one mana of the chosen color.",
            ],
            |d, _| {
                chooses_color(d);
                d.mana_of_chosen_color = true;
                let cast = Watch::casts(Spell { chosen_color: true, ..Spell::by(By::Anyone) });
                may(d, cast, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Diamond Mare" => s(
            &[
                "As this creature enters, choose a color.",
                "Whenever you cast a spell of the chosen color, you gain 1 life.",
            ],
            |d, _| {
                chooses_color(d);
                let cast = Watch::casts(Spell { chosen_color: true, ..you(Kind::Any) });
                on(d, cast, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
            },
        ),
        "Voracious Bibliophile" => s(
            &["Whenever you cast a spell with one or more targets, draw that many cards."],
            |d, _| {
                const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };
                let cast = Watch::casts(Spell { targets: Targets::OneOrMore, ..you(Kind::Any) });
                on(d, cast, vec![], vec![that_many(&DRAW)]);
            },
        ),
        "Zaxara, the Exemplary" => s(
            &[
                "{T}: Add two mana of any one color.",
                "Whenever you cast a spell with {X} in its mana cost, create a 0/0 green Hydra creature token, then put X +1/+1 counters on it.",
            ],
            |d, t| {
                d.mana = Some(ManaSource::of(&Color::ALL));
                d.mana_amount = 2;
                let cast = Watch::casts(Spell { has_x: true, amount: Amount::X, ..you(Kind::Any) });
                let hydra = Effect::CreateToken { who: Who::You, def: t.hydra_x, n: 1 };
                on(d, cast, vec![], vec![hydra, op(Op::CountersOnCreated)]);
            },
        ),
        "Curse of Vengeance" => s(
            &[
                "Enchant player",
                "Whenever enchanted player casts a spell, put a spite counter on this Aura.",
                "When enchanted player loses the game, you gain X life and draw X cards, where X is the number of spite counters on this Aura.",
            ],
            |d, _| {
                const GAIN: Effect = Effect::GainLife { who: Who::You, n: 1 };
                const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };
                d.aura = true;
                spell(d, vec![Filter::PLAYER], vec![]);
                d.lp_pb.w3c_h.on = true; // its spite counters: its own kind, gone once it leaves
                let spite = Effect::LaneW3cH(W3cHEffect::Put { on: W3cHFrom::Source, kind: W3cHKinds::OWN, n: 1 });
                on(d, Watch::casts(Spell::by(By::EnchantedPlayer)), vec![], vec![spite]);
                let loses = When::W4cCasttrig(Watch {
                    from: bolt_core::W4cCasttrigFrom::Battlefield,
                    event: Event::EnchantedPlayerLoses,
                });
                on(d, loses, vec![], vec![that_many(&GAIN), that_many(&DRAW)]);
            },
        ),
        "Titania's Chosen" => s(
            &["Whenever a player casts a green spell, put a +1/+1 counter on this creature."],
            |d, _| on(d, Watch::casts(Spell { colors: &[4], ..Spell::by(By::Anyone) }), vec![], vec![GROW]),
        ),
        "Screamer-Killer" => s(
            &["Bio-Plasmic Scream — Whenever you cast a creature spell with mana value 5 or greater, this creature deals 5 damage to any target."],
            |d, _| {
                let cast = Watch::casts(Spell { min_mana_value: 5, ..you(Kind::Creature) });
                on(d, cast, vec![Filter::ANY], vec![damage(5, Recipient::Target(0))]);
            },
        ),
        "Zuri, Warrior of Wakanda" => s(
            &["Whenever you cast an artifact spell with mana value 4 or greater, put a +1/+1 counter on each creature you control."],
            |d, _| {
                let cast = Watch::casts(Spell { min_mana_value: 4, ..you(Kind::Artifact) });
                on(d, cast, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]);
            },
        ),
        "T'Challa, the Black Panther" => s(
            &[
                "Whenever T'Challa enters or attacks, create a tapped Vibranium token.",
                "Whenever you cast an artifact spell with mana value 4 or greater, put two +1/+1 counters on T'Challa.",
            ],
            |d, t| {
                for when in [When::Enters, When::Attacks] {
                    on(d, when, vec![], vec![Effect::LaneLpPa(LpPaEffect::TokenTapped(t.grown("vibranium")))]);
                }
                let cast = Watch::casts(Spell { min_mana_value: 4, ..you(Kind::Artifact) });
                on(d, cast, vec![], vec![Effect::CountersSelf { n: 2 }]);
            },
        ),
        "Kalemne, Disciple of Iroas" => s(
            &[
                "Whenever you cast a creature spell with mana value 5 or greater, you get an experience counter.",
                "Kalemne gets +1/+1 for each experience counter you have.",
            ],
            |d, _| {
                let cast = Watch::casts(Spell { min_mana_value: 5, ..you(Kind::Creature) });
                on(d, cast, vec![], vec![Effect::GrowPd(GrowPdEffect::ExperienceCounter)]);
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(W3cACount::Experience.scale()));
            },
        ),
        "Solarium Sentry" => s(
            &["Whenever an opponent casts a spell with mana value 2 or less, you gain 2 life."],
            |d, _| {
                let cast = Watch::casts(Spell { max_mana_value: Some(2), ..Spell::by(By::Opponent) });
                on(d, cast, vec![], vec![Effect::GainLife { who: Who::You, n: 2 }]);
            },
        ),
        "Mindsparker" => s(
            &["Whenever an opponent casts a white or blue instant or sorcery spell, this creature deals 2 damage to that player."],
            |d, _| {
                let cast = Watch::casts(Spell { colors: &[0, 1], ..Spell::of(By::Opponent, Kind::InstantOrSorcery) });
                on(d, cast, vec![], vec![damage(2, Recipient::OpponentThatPlayer)]);
            },
        ),
        "Mold Adder" => s(
            &["Whenever an opponent casts a blue or black spell, you may put a +1/+1 counter on this creature."],
            |d, _| {
                let cast = Watch::casts(Spell { colors: &[1, 2], ..Spell::by(By::Opponent) });
                may(d, cast, vec![], vec![GROW]);
            },
        ),
        "Mockingbird, Ace Agent" => s(
            &["Whenever you cast a spell that targets a creature you control, put a +1/+1 counter on Mockingbird."],
            |d, _| on(d, Watch::casts(Spell { targets: Targets::YourCreature, ..you(Kind::Any) }), vec![], vec![GROW]),
        ),
        "Colleen Wing, Street Samurai" => s(
            &["Whenever you cast a spell that targets a creature you control, put a +1/+1 counter on Colleen Wing. Scry 1."],
            |d, _| {
                let cast = Watch::casts(Spell { targets: Targets::YourCreature, ..you(Kind::Any) });
                on(d, cast, vec![], vec![GROW, Effect::Scry { n: 1 }]);
            },
        ),
        "Danitha, Spear of Agony" => s(
            &["Whenever you cast a spell that targets an opponent or a creature an opponent controls, put a +1/+1 counter on Danitha."],
            |d, _| {
                let cast = Watch::casts(Spell { targets: Targets::OpponentOrTheirCreature, ..you(Kind::Any) });
                on(d, cast, vec![], vec![GROW]);
            },
        ),
        "Mana Cannons" => s(
            &["Whenever you cast a multicolored spell, this enchantment deals X damage to any target, where X is the number of colors that spell is."],
            |d, _| {
                const HIT: Effect = Effect::Damage { amount: 1, kicked: None, to: Recipient::Target(0) };
                let cast = Watch::casts(Spell { multicolored: true, amount: Amount::Colors, ..you(Kind::Any) });
                on(d, cast, vec![Filter::ANY], vec![that_many(&HIT)]);
            },
        ),
        "Crystal, Inhuman Princess" => s(
            &[
                "Whenever you cast a noncreature spell, Crystal deals X damage to each opponent, where X is the number of colors that spell is.",
                "{T}: Add {R}, {G}, {W}, or {U}.",
            ],
            |d, _| {
                const HIT: Effect = Effect::Damage { amount: 1, kicked: None, to: Recipient::EachOpponent };
                let cast = Watch::casts(Spell { amount: Amount::Colors, ..you(Kind::Noncreature) });
                on(d, cast, vec![], vec![that_many(&HIT)]);
                d.mana = Some(ManaSource::of(&[Color::Red, Color::Green, Color::White, Color::Blue]));
            },
        ),
        // ---- "Opus": what the spell cost ----
        "Thunderdrum Soloist" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, this creature deals 1 damage to each opponent. If five or more mana was spent to cast that spell, this creature deals 3 damage to each opponent instead."],
            |d, _| {
                const ONE: Effect = Effect::Damage { amount: 1, kicked: None, to: Recipient::EachOpponent };
                const THREE: Effect = Effect::Damage { amount: 3, kicked: None, to: Recipient::EachOpponent };
                opus(d, vec![], &[THREE], &[ONE]);
            },
        ),
        "Tackle Artist" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, put a +1/+1 counter on this creature. If five or more mana was spent to cast that spell, put two +1/+1 counters on this creature instead."],
            |d, _| opus(d, vec![], &[Effect::CountersSelf { n: 2 }], &[GROW]),
        ),
        "Spectacular Skywhale" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, this creature gets +3/+0 until end of turn. If five or more mana was spent to cast that spell, put three +1/+1 counters on this creature instead."],
            |d, _| {
                let small = &[Effect::PumpSelf { power: 3, toughness: 0 }];
                opus(d, vec![], &[Effect::CountersSelf { n: 3 }], small);
            },
        ),
        "Expressive Firedancer" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, this creature gets +1/+1 until end of turn. If five or more mana was spent to cast that spell, this creature also gains double strike until end of turn."],
            |d, _| {
                const PUMP: Effect = Effect::PumpSelf { power: 1, toughness: 1 };
                const STRIKE: Effect = Effect::GrantSelf { keywords: Keywords::DOUBLE_STRIKE };
                opus(d, vec![], &[PUMP, STRIKE], &[PUMP]);
            },
        ),
        "Deluge Virtuoso" => s(
            &[
                "When this creature enters, tap target creature an opponent controls and put a stun counter on it.",
                "Opus — Whenever you cast an instant or sorcery spell, this creature gets +1/+1 until end of turn. If five or more mana was spent to cast that spell, this creature gets +2/+2 until end of turn instead.",
            ],
            |d, _| {
                on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                let big = &[Effect::PumpSelf { power: 2, toughness: 2 }];
                opus(d, vec![], big, &[Effect::PumpSelf { power: 1, toughness: 1 }]);
            },
        ),
        "Exhibition Tidecaller" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, target player mills three cards. If five or more mana was spent to cast that spell, that player mills ten cards instead."],
            |d, _| {
                let big = &[Effect::Mill { who: Who::TargetPlayer(0), n: 10 }];
                opus(d, vec![Filter::PLAYER], big, &[Effect::Mill { who: Who::TargetPlayer(0), n: 3 }]);
            },
        ),
        "Muse Seeker" => s(
            &["Opus — Whenever you cast an instant or sorcery spell, draw a card. Then discard a card unless five or more mana was spent to cast that spell."],
            |d, _| {
                const DRAW: Effect = Effect::Draw { who: Who::You, n: 1 };
                opus(d, vec![], &[DRAW], &[DRAW, Effect::Discard { who: Who::You, n: 1 }]);
            },
        ),
        "Shantotto, Tactician Magician" => s(
            &["Whenever you cast a noncreature spell, Shantotto gets +X/+0 until end of turn, where X is the amount of mana spent to cast that spell. If X is 4 or more, draw a card."],
            |d, _| {
                const PUMP: Effect = Effect::PumpSelf { power: 1, toughness: 0 };
                let cast = Watch::casts(Spell { amount: Amount::ManaSpent, ..you(Kind::Noncreature) });
                let more = op(Op::IfAtLeast { n: 4, then: &[Effect::Draw { who: Who::You, n: 1 }], otherwise: &[] });
                on(d, cast, vec![], vec![that_many(&PUMP), more]);
            },
        ),
        "Aberrant Manawurm" => s(
            &["Whenever you cast an instant or sorcery spell, this creature gets +X/+0 until end of turn, where X is the amount of mana spent to cast that spell."],
            |d, _| {
                const PUMP: Effect = Effect::PumpSelf { power: 1, toughness: 0 };
                let cast = Watch::casts(Spell { amount: Amount::ManaSpent, ..you(Kind::InstantOrSorcery) });
                on(d, cast, vec![], vec![that_many(&PUMP)]);
            },
        ),
        "Ultros, Obnoxious Octopus" => s(
            &[
                "Whenever you cast a noncreature spell, if at least four mana was spent to cast it, tap target creature an opponent controls and put a stun counter on it.",
                "Whenever you cast a noncreature spell, if at least eight mana was spent to cast it, put eight +1/+1 counters on Ultros.",
            ],
            |d, _| {
                let paid = |n| Watch::casts(Spell { min_mana_spent: n, ..you(Kind::Noncreature) });
                on(d, paid(4), vec![OPP_CREATURE], vec![Effect::TapAndStun(0)]);
                on(d, paid(8), vec![], vec![Effect::CountersSelf { n: 8 }]);
            },
        ),
        "Tokka & Rahzar, Terrible Twos" => s(
            &[
                "This spell can't be countered.",
                "Whenever a player casts a spell, if the amount of mana spent to cast it was less than its mana value, Tokka & Rahzar deal 3 damage to that player.",
            ],
            |d, _| {
                d.uncounterable = true;
                let cast = Watch::casts(Spell { underpaid: true, ..Spell::by(By::Anyone) });
                on(d, cast, vec![], vec![op(Op::DamageThatPlayer(3))]);
            },
        ),
        // ---- Other casts ----
        "Tuvasa the Sunlit" => s(
            &[
                "Tuvasa gets +1/+1 for each enchantment you control.",
                "Whenever you cast your first enchantment spell each turn, draw a card.",
            ],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.toughness, st.scale) = (1, 1, Some(Scale::PerEnchantmentYouControl));
                let cast = Watch::casts(Spell { first: true, ..you(Kind::Enchantment) });
                on(d, cast, vec![], vec![draw(1)]);
            },
        ),
        "Matterbending Mage" => s(
            &[
                "When this creature enters, return up to one other target creature to its owner's hand.",
                "Whenever you cast a spell with {X} in its mana cost, this creature can't be blocked this turn.",
            ],
            |d, _| {
                let other = Filter { other: true, ..CREATURE };
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![other], vec![Effect::Bounce(0)]) });
                let cast = Watch::casts(Spell { has_x: true, ..you(Kind::Any) });
                on(d, cast, vec![], vec![Effect::GrantSelf { keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Unwelcome Sprite" => s(
            &["Whenever you cast a spell during an opponent's turn, surveil 2."],
            |d, _| on(d, When::YouCastOnOpponentsTurn, vec![], vec![Effect::Surveil { n: 2 }]),
        ),
        "Pearl-Ear, Imperial Advisor" => s(
            &[
                "Enchantment spells you cast have affinity for Auras.",
                "Whenever you cast an Aura spell that targets a modified permanent you control, draw a card.",
            ],
            |d, _| {
                let auras = W3cDAmount::Per(W3cDCount::YouControl(W3cDPermanents::Subtype("Aura")), 1);
                d.mana_ext.w3c_d.spell_costs.push(W3cDSpellCost::less(W3cDSpells::Enchantment, auras));
                let cast = Watch::casts(Spell { subtype: "Aura", targets: Targets::YourModified, ..you(Kind::Any) });
                on(d, cast, vec![], vec![draw(1)]);
            },
        ),
        "Dirgur Focusmage" => s(
            &[
                "Instant and sorcery spells you cast cost {1} less to cast.",
                "Whenever you cast an instant or sorcery spell with mana value 5 or greater from your hand, this creature becomes prepared.",
            ],
            |d, _| {
                d.spell_discount = 1;
                d.prepare.card = true;
                d.omen = Some(bolt_core::Omen {
                    name: "Braingeyser".into(),
                    cost: ManaCost::parse("{X}{U}{U}").expect("cost"),
                    instant: false,
                    spell: Ability::new(vec![Filter::PLAYER], vec![Effect::DrawXTarget(0)]),
                });
                let cast = Watch::casts(Spell { min_mana_value: 5, from_hand: true, ..you(Kind::InstantOrSorcery) });
                on(d, cast, vec![], vec![Effect::LaneLpPa(LpPaEffect::BecomePrepared)]);
            },
        ),
        "Bill Potts" => s(
            &[
                "Whenever you cast an instant or sorcery spell that targets only Bill Potts or activate an ability that targets only Bill Potts, copy that spell or ability. You may choose new targets for the copy. This ability triggers only once each turn.",
                "Doctor's companion", // a deck-building rule (CR 702.124m)
            ],
            |d, _| {
                let aimed = When::W4cCasttrig(Watch { from: Place::Battlefield, event: Event::YouAimAtOnlyThis });
                on(d, aimed, vec![], vec![op(Op::CopyCause)]);
            },
        ),
        "The First Doctor" => s(
            &[
                "When The First Doctor enters, search your library and/or graveyard for a card named TARDIS, reveal it, and put it into your hand. If you search your library this way, shuffle.",
                "Whenever you cast a spell with cascade, put a +1/+1 counter on target artifact or creature.",
            ],
            |d, _| {
                const TARDIS: &str = "TARDIS";
                const LIBRARY: &[Effect] = &[Effect::Search {
                    what: SearchFor::Named(&[TARDIS]),
                    to: SearchTo::Hand,
                    n: 1,
                    kicked_n: None,
                }];
                // One in the graveyard: take it, or else search the library.
                const ASK: &[Effect] = &[Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::Choose,
                    then: &[op(Op::NamedFromGraveyard(TARDIS))],
                    otherwise: LIBRARY,
                })];
                let find = op(Op::IfNamedInGraveyard { name: TARDIS, then: ASK, otherwise: LIBRARY });
                on(d, When::Enters, vec![], vec![find]);
                let cast = Watch::casts(Spell { cascade: true, ..you(Kind::Any) });
                let target = Filter { creatures: true, ..ARTIFACT };
                on(d, cast, vec![target], vec![Effect::Counters { slot: 0, n: 1 }]);
            },
        ),
        "The Thirteenth Doctor" => s(
            &[
                "Paradox — Whenever you cast a spell from anywhere other than your hand, put a +1/+1 counter on target creature.",
                "Team TARDIS — At the beginning of your end step, untap each creature you control with a counter on it.",
            ],
            |d, _| {
                on(d, When::LpPbYouCastNotFromHand, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
                let end = When::EndStep { your_turn_only: true };
                on(d, end, vec![], vec![op(Op::UntapYoursWithCounters)]);
            },
        ),
        "Darklight Phoenix" => s(
            &["At the beginning of combat on your turn, if two or more creatures died this turn, return this card from your graveyard to the battlefield."],
            |d, _| {
                let combat = Watch::in_graveyard(Event::YourCombatAfterDeaths(2));
                on(d, combat, vec![], vec![op(Op::ReturnSource(To::Battlefield))]);
            },
        ),
        _ => None,
    }
}

/// Every card this module scripts.
pub const W4_C_CASTTRIG_SCRIPTED: &[&str] = &[
    "Masked Admirers",
    "Kozilek's Return",
    "Lunar Mystic",
    "Bygone Bishop",
    "Paradise Plume",
    "Voracious Bibliophile",
    "Zaxara, the Exemplary",
    "Curse of Vengeance",
    "Skyfire Phoenix",
    "Sproutback Trudge",
    "Boneyard Scourge",
    "Punishing Fire",
    "Dogged Detective",
    "Silversmote Ghoul",
    "Shambling Cie'th",
    "Titania's Chosen",
    "Screamer-Killer",
    "Zuri, Warrior of Wakanda",
    "Kalemne, Disciple of Iroas",
    "Solarium Sentry",
    "Mindsparker",
    "Mold Adder",
    "Diamond Mare",
    "Mockingbird, Ace Agent",
    "Colleen Wing, Street Samurai",
    "Danitha, Spear of Agony",
    "Mana Cannons",
    "Crystal, Inhuman Princess",
    "Bill Potts",
    "The First Doctor",
    "The Thirteenth Doctor",
    "Pearl-Ear, Imperial Advisor",
    "Dirgur Focusmage",
    "Thunderdrum Soloist",
    "Tackle Artist",
    "Spectacular Skywhale",
    "Expressive Firedancer",
    "Deluge Virtuoso",
    "Exhibition Tidecaller",
    "Muse Seeker",
    "Shantotto, Tactician Magician",
    "Aberrant Manawurm",
    "Ultros, Obnoxious Octopus",
    "Tokka & Rahzar, Terrible Twos",
    "Tuvasa the Sunlit",
    "Matterbending Mage",
    "Unwelcome Sprite",
    "Darklight Phoenix",
    "T'Challa, the Black Panther",
];
