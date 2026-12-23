//! Push 4 core piece dmgtrig2: more damage triggers and excess damage
//! (bolt-core/src/game/w4c_dmgtrig2.rs, and variants of w4c_dmgtrig.rs). Card text:
//! assets/CMD_oracle_ext.json. Tests: tests/w4_c_dmgtrig2.rs.

use super::*;
use bolt_core::effect::{W3cBAct, W3cBEffect, W3cBWho, W3cHEffect};
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAMana as Mana, W3cAStat as Stat, W3cATo as To, W3cAWho as W,
};
use bolt_core::game::w3c_g::{W3cGEffect as G, W3cGNum, W3cGPlus, W3cGPool};
use bolt_core::game::w4c_dmgtrig::{DmgTrig, DmgWho, W4cDmgtrigEffect as Dmg};
use bolt_core::game::w4c_dmgtrig2::{
    ExcessDeal, Hitters, W4cDmgtrig2Effect as Dmg2, W4cDmgtrig2When as When2,
};
use bolt_core::{LpBEffect, LpDEffect, W3cFEffect, W3cHCount, W3cHKinds};

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);
const GROW: Effect = Effect::CountersSelf { n: 1 };

const fn dmg(e: Dmg) -> Effect {
    Effect::LaneW4cDmgtrig(e)
}

const fn dmg2(e: Dmg2) -> Effect {
    Effect::LaneW4cDmgtrig2(e)
}

/// The card pools are built once per process, so this leaks a few small lists, once.
fn fx(v: Vec<Effect>) -> &'static [Effect] {
    v.leak()
}

fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// Deals the damage, then `then` with the excess damage as the amount and X.
fn excess(deal: ExcessDeal, then: Vec<Effect>) -> Effect {
    dmg2(Dmg2::ExcessThen { deal, then: fx(then) })
}

/// A trigger of game/w4c_dmgtrig2.rs.
fn on2(d: &mut CardDef, when: When2, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.zones.w4c_dmgtrig2 = true;
    on(d, When::LaneW4cDmgtrig2(when), targets, effects);
}

fn hits(which: Hitters, one_or_more: bool) -> When2 {
    When2::HitsYourOpponent { which, one_or_more }
}

static ENERGY: std::sync::LazyLock<Effect> = std::sync::LazyLock::new(|| run(N::Amount, Do::Energy));

static COUNTER_ON_IT: Effect = Effect::Counters { slot: 0, n: 1 };
static WHEN_YOU_DO: Effect = Effect::Reflexive(1);

const fn attached_is_dealt() -> When {
    When::LaneW4cDmgtrig(DmgTrig::IsDealt {
        who: DmgWho::Attached,
        first_each_turn: false,
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Puppet Master, String Puller" => s(
            &[
                "Whenever you attack, goad target creature an opponent controls. It can't block this turn.",
                "Whenever one or more goaded creatures deal combat damage to one of your opponents, create a Treasure token.",
            ],
            |d, t| {
                let goad = Effect::LaneW3cF(W3cFEffect::GoadCantBlockThisTurn { slot: 0 });
                on(d, When::YouAttack, vec![OPP_CREATURE], vec![goad]);
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on2(d, hits(Hitters::Goaded, true), vec![], vec![treasure]);
            },
        ),
        "Donna Noble" => s(
            &[
                "Soulbond",
                "Whenever Donna Noble or a creature it's paired with is dealt damage, Donna Noble deals that much damage to target opponent.",
                "Doctor's companion",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![Effect::SoulbondPairOnEnter]);
                let it = Filter { triggering: true, ..CREATURE };
                may(d, When::AnotherCreatureYouControlEnters, vec![it], vec![Effect::SoulbondPairWith(0)]);
                let dealt = When::LaneW4cDmgtrig(DmgTrig::ThisOrPairedIsDealt);
                on(d, dealt, vec![OPPONENT], vec![dmg(Dmg::AmountTo(0))]);
            },
        ),
        "The Beast, Deathless Prince" => s(
            &[
                "When you cast this spell, gain control of target creature until end of turn. Untap it. It gains menace and haste until end of turn.",
                "The Beast enters tapped with six stun counters on it.",
                "Whenever a creature deals combat damage to its owner, untap The Beast and draw a card.",
            ],
            |d, _| {
                let steal = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::UntapTarget(0),
                    Effect::Grant { slot: 0, keywords: Keywords::MENACE.with(Keywords::HASTE) },
                ];
                on(d, When::YouCastThis, vec![CREATURE], steal);
                d.enters_tapped = true;
                d.lp_pb.w3c_h.on = true;
                d.lp_pb.w3c_h.enters_with = Some((W3cHKinds::STUN, 6));
                on2(d, When2::CreatureHitsItsOwner, vec![], vec![Effect::UntapSelf, draw(1)]);
            },
        ),
        "The Master, Mesmerist" => s(
            &[
                "{T}: Target creature an opponent controls with power less than or equal to The Master's power gains skulk until end of turn. Goad it.",
                "Whenever a creature with skulk deals combat damage to one of your opponents, put a +1/+1 counter on The Master and draw a card.",
            ],
            |d, _| {
                let weak = Filter { grpd_power_at_most_source_power: true, ..OPP_CREATURE };
                activated(d, "", true, vec![weak], vec![dmg2(Dmg2::GrantSkulk(0)), Effect::Goad(0)]);
                on2(d, hits(Hitters::Skulk, false), vec![], vec![GROW, draw(1)]);
            },
        ),
        "The Red Terror" => s(
            &["Advanced Species — Whenever a red source you control deals damage to one or more permanents and/or players, put a +1/+1 counter on The Red Terror."],
            |d, _| on(d, When::LaneW4cDmgtrig(DmgTrig::YourRedSourceDeals), vec![], vec![GROW]),
        ),
        "Strax, Sontaran Nurse" => s(
            &[
                "Grenades! — {2}, {T}, Sacrifice an artifact: Choose a player at random. When you do, Strax fights another target creature that player controls.",
                "Glory of Battle — Whenever Strax deals damage to a creature, put a +1/+1 counter on Strax.",
            ],
            |d, _| {
                d.zones.w4c_dmgtrig2 = true;
                let random = Effect::LaneW3cG(G::PickRandom { pool: W3cGPool::Players, n: 1, at: 0 });
                let n = activated(d, "{2}", true, vec![], vec![random, dmg2(Dmg2::ReflexiveAboutThatPlayer(1))]);
                d.activated[n].sacrifice_artifact = true;
                on(d, When::LaneW4cDmgtrig(DmgTrig::ThisDealsToCreature), vec![], vec![GROW]);
                let theirs = Filter { other: true, lppa_about_controls: true, ..CREATURE };
                on(d, When::Never, vec![theirs], vec![Effect::Fight(0)]); // trigger 1: "when you do"
            },
        ),
        "Foot Chopper" => s(
            &[
                "When this Equipment enters, create a 1/1 black Ninja creature token, then attach this Equipment to it.",
                "Equipped creature has flying.",
                "Whenever equipped creature deals combat damage to a player, you may sacrifice it. If you do, draw cards equal to its power.",
                "Equip {2}",
            ],
            |d, t| {
                let ninja = LpBEffect::CreateTokenAttachSource(t.grown("ninja_1_1_black"));
                on(d, When::Enters, vec![], vec![Effect::LaneLpB(ninja)]);
                attached(d, false, 0, 0, Keywords::FLYING);
                let it = Filter { triggering: true, ..CREATURE };
                let sacrifice = Effect::LaneW3cB(W3cBEffect::May {
                    who: W3cBWho::You,
                    act: W3cBAct::SacrificeSlot(0),
                    then: fx(vec![run(N::Extra(Stat::Power), Do::Draw(W::You))]),
                    otherwise: &[],
                });
                on2(d, When2::AttachedHitsPlayer, vec![it], vec![sacrifice]);
                equip(d, "{2}");
            },
        ),
        "Blazing Sunsteel" => s(
            &[
                "Equipped creature gets +1/+0 for each opponent you have.",
                "Whenever equipped creature is dealt damage, it deals that much damage to any target.",
                "Equip {4}",
            ],
            |d, _| {
                attached(d, false, 1, 0, Keywords::NONE);
                d.statics.last_mut().expect("just added").scale = Some(N::OpponentCount.scale());
                let dealt = When::LaneW4cDmgtrig(DmgTrig::IsDealt { who: DmgWho::Attached, first_each_turn: false });
                on(d, dealt, vec![Filter::ANY], vec![dmg(Dmg::ThatCreatureDealsAmountTo(0))]);
                equip(d, "{4}");
            },
        ),
        "Hellish Rebuke" => s(
            &["Until end of turn, permanents your opponents control gain \"When this permanent deals damage to the player who cast Hellish Rebuke, sacrifice this permanent. You lose 2 life.\""],
            |d, _| {
                d.zones.w4c_dmgtrig2 = true;
                spell(d, vec![], vec![dmg2(Dmg2::Rebuke)]);
            },
        ),
        "Sword of Hours" => s(
            &[
                "Whenever equipped creature attacks, put a +1/+1 counter on it.",
                "Whenever equipped creature deals combat damage, roll a d12. If the result is greater than the damage dealt or the result is 12, double the number of +1/+1 counters on that creature.",
                "Equip {2}",
            ],
            |d, _| {
                on(d, When::EquippedAttacks, vec![], vec![Effect::CountersOnAttached(1)]);
                // X keeps the damage dealt; the roll is the amount.
                let double = fx(vec![dmg2(Dmg2::DoubleCountersIfRollBeats { or: 12 })]);
                let roll = G::RollTable { sides: 12, plus: W3cGPlus::Nothing, rows: vec![(1, double)].leak() };
                let keep = Effect::LaneW3cG(G::SetX(W3cGNum::Amount));
                on2(d, When2::AttachedDeals, vec![], vec![keep, Effect::LaneW3cG(roll)]);
                equip(d, "{2}");
            },
        ),
        "Bottle-Cap Blast" => s(
            &[
                "Improvise",
                "Bottle-Cap Blast deals 5 damage to any target. If excess damage was dealt to a permanent this way, create that many tapped Treasure tokens.",
            ],
            |d, t| {
                d.mana_ext.improvise = true;
                d.zones.w4c_dmgtrig2 = true;
                let treasures = Effect::CreateTokensAmountTapped { def: t.treasure };
                spell(d, vec![Filter::ANY], vec![excess(ExcessDeal::Damage { slot: 0, n: 5 }, vec![treasures])]);
            },
        ),
        "Overclocked Electromancer" => s(
            &[
                "At the beginning of combat on your turn, you may pay {E}{E}{E}. If you do, put a +1/+1 counter on this creature.",
                "Whenever this creature attacks, double its power until end of turn.",
                "Whenever this creature deals combat damage to a creature, if that creature was dealt excess damage this turn, you get X {E}, where X is that excess damage.",
            ],
            |d, _| {
                d.lp_pb.w3c_h.on = true;
                let pay = W3cHEffect::MayPayEnergy { n: W3cHCount::Fixed(3), then: &[GROW] };
                on(d, When::BeginCombatYourTurn, vec![], vec![Effect::LaneW3cH(pay)]);
                on(d, When::Attacks, vec![], vec![Effect::DoublePowerSelf]);
                let energy = dmg2(Dmg2::WithExcessOfThat(&ENERGY));
                on2(d, When2::ThisHitsCreatureDealtExcess, vec![], vec![energy]);
            },
        ),
        "Windswift Slice" => s(
            &["Target creature you control deals damage equal to its power to target creature you don't control. Create a number of 1/1 green Elf Warrior creature tokens equal to the amount of excess damage dealt this way."],
            |d, t| {
                d.zones.w4c_dmgtrig2 = true;
                let elves = Effect::CreateTokensAmount { def: t.elf_warrior };
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![excess(ExcessDeal::Bite, vec![elves])]);
            },
        ),
        "Razor Rings" => s(
            &["Razor Rings deals 4 damage to target attacking or blocking creature. You gain life equal to the excess damage dealt this way."],
            |d, _| {
                d.zones.w4c_dmgtrig2 = true;
                let fighting = Filter { lpo_attacking_or_blocking: true, ..CREATURE };
                let deal = ExcessDeal::Damage { slot: 0, n: 4 };
                spell(d, vec![fighting], vec![excess(deal, vec![Effect::GainLifeAmount])]);
            },
        ),
        "Archaic's Agony" => s(
            &["Converge — Archaic's Agony deals X damage to target creature, where X is the number of colors of mana spent to cast this spell. Exile cards from the top of your library equal to the excess damage dealt to that creature this way. You may play those cards until the end of your next turn."],
            |d, _| {
                d.zones.w4c_dmgtrig2 = true;
                let exile = Effect::LaneLpD(LpDEffect::ExileTopXToPlayUntilNextTurn);
                spell(d, vec![CREATURE], vec![excess(ExcessDeal::Converge { slot: 0 }, vec![exile])]);
            },
        ),
        "The Last Agni Kai" => s(
            &[
                "Target creature you control fights target creature an opponent controls. If the creature the opponent controls is dealt excess damage this way, add that much {R}.",
                "Until end of turn, you don't lose unspent red mana as steps and phases end.",
            ],
            |d, _| {
                d.zones.w4c_dmgtrig2 = true;
                let red = W3cAEffect::Mana(N::Amount, Mana::Color(3)).effect();
                let effects = vec![excess(ExcessDeal::Fight, vec![red]), dmg2(Dmg2::KeepRedMana)];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], effects);
            },
        ),
        "Pain for All" => s(
            &[
                "Enchant creature you control",
                "When this Aura enters, enchanted creature deals damage equal to its power to any other target.",
                "Whenever enchanted creature is dealt damage, it deals that much damage to each opponent.",
            ],
            |d, _| {
                d.aura = true;
                d.zones.w4c_dmgtrig2 = true;
                spell(d, vec![YOUR_CREATURE], vec![]);
                on(d, When::Enters, vec![Filter::ANY], vec![dmg(Dmg::HostsPowerTo(0))]);
                let dealt = When::LaneW4cDmgtrig(DmgTrig::IsDealt { who: DmgWho::Attached, first_each_turn: false });
                on(d, dealt, vec![], vec![dmg(Dmg::ThatCreatureDealsAmountToEachOpponent)]);
            },
        ),
        "Soul Link" => s(
            &[
                "Enchant creature",
                "Whenever enchanted creature deals damage, you gain that much life.",
                "Whenever enchanted creature is dealt damage, you gain that much life.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                let deals = When::LaneW4cDmgtrig(DmgTrig::Deals(DmgWho::Attached));
                on(d, deals, vec![], vec![Effect::GainLifeAmount]);
                on(d, attached_is_dealt(), vec![], vec![Effect::GainLifeAmount]);
            },
        ),
        "Sleep Magic" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature.",
                "Enchanted creature doesn't untap during its controller's untap step.",
                "When enchanted creature is dealt damage, sacrifice this Aura.",
            ],
            |d, _| {
                d.aura = true;
                spell(d, vec![CREATURE], vec![]);
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.enchanted_doesnt_untap = true;
                on(d, attached_is_dealt(), vec![], vec![Effect::SacrificeSource]);
            },
        ),
        "Red Hulk" => s(
            &["Enrage — Whenever Red Hulk is dealt damage, put a +1/+1 counter on him. When you do, he deals damage equal to the number of +1/+1 counters on him to any other target."],
            |d, _| {
                // Only if he's still there to get the counter: that creature is Red Hulk.
                let it = |e: &'static Effect| dmg(Dmg::WithThatPermanent(e));
                let dealt = When::LaneW4cDmgtrig(DmgTrig::IsDealt { who: DmgWho::This, first_each_turn: false });
                on(d, dealt, vec![], vec![it(&COUNTER_ON_IT), it(&WHEN_YOU_DO)]);
                let other = Filter { other: true, ..Filter::ANY };
                let hit = run(N::Source(Stat::PlusCounters), Do::Damage(To::Slot(0)));
                on(d, When::Never, vec![other], vec![hit]); // trigger 1: "when you do"
            },
        ),
        "Self-Destruct" => s(
            &["Target creature you control deals X damage to any other target and X damage to itself, where X is its power."],
            |d, _| {
                d.zones.w4c_dmgtrig2 = true;
                spell(d, vec![YOUR_CREATURE, Filter::ANY], vec![dmg2(Dmg2::PowerToOtherAndItself)]);
            },
        ),
        "The Rani" => s(
            &[
                "Whenever The Rani enters or attacks, create a red Aura enchantment token named Mark of the Rani attached to another target creature. That token has enchant creature and \"Enchanted creature gets +2/+2 and is goaded.\"",
                "Whenever a goaded creature deals combat damage to one of your opponents, investigate.",
            ],
            |d, t| {
                let another = Filter { other: true, ..CREATURE };
                for when in [When::Enters, When::Attacks] {
                    let mark = Effect::CreateRoleAttached { def: t.grown("mark_of_the_rani"), slot: 0 };
                    on(d, when, vec![another], vec![mark]);
                }
                let clue = Effect::Investigate { def: t.clue, n: 1 };
                on2(d, hits(Hitters::Goaded, false), vec![], vec![clue]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_DMGTRIG2_SCRIPTED: &[&str] = &[
    "Puppet Master, String Puller",
    "Donna Noble",
    "The Beast, Deathless Prince",
    "The Master, Mesmerist",
    "The Red Terror",
    "Strax, Sontaran Nurse",
    "Foot Chopper",
    "Blazing Sunsteel",
    "Hellish Rebuke",
    "Sword of Hours",
    "Bottle-Cap Blast",
    "Overclocked Electromancer",
    "Windswift Slice",
    "Razor Rings",
    "Archaic's Agony",
    "The Last Agni Kai",
    "Pain for All",
    "Soul Link",
    "Sleep Magic",
    "Red Hulk",
    "Self-Destruct",
    "The Rani",
];
