//! Push 4 core, lane pay2: payments on resolution, mana with a restriction or a rider, mana that stays,
//! and morph costs with {X} (engine: game/w4c_pay2.rs). Card text: assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_pay2.rs.
//!
//! As in lane mana, a mana ability with a restriction or a rider beside no plain one is activated by the
//! player; the automatic payment doesn't use it.

use super::*;
use bolt_core::effect::{W3cCast, W3cKind, W3cWhen};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_e::{W3cEAfter, W3cECards, W3cEEffect, W3cEMv, W3cEPool, W3cEThen};
use bolt_core::{
    LpHEffect, LpPaEffect, W4cManaCount, W4cManaEffect, W4cManaRider, W4cManaUse, W4cPay2Effect,
    W4cPay2Morph, W4cPay2Use,
};

const ANY_COLOR: [bool; 5] = [true; 5];

const PERMANENT: Filter = Filter {
    players: false,
    any_permanent: true,
    ..Filter::ANY
};

fn e(effect: W4cPay2Effect) -> Effect {
    Effect::LaneW4cPay2(effect)
}

/// A card of this lane: the engine's hooks run.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_pay2.card = true;
}

/// "Add one [mana]. Spend this mana only to ...", or with a rider: a mana ability's effect.
fn one_mana(mana: ManaSource, use_: Option<W4cManaUse>, rider: Option<W4cManaRider>) -> Effect {
    let n = W4cManaCount::Fixed(1);
    Effect::LaneW4cMana(W4cManaEffect::Add { mana, n, use_, rider })
}

/// "Reconfigure [cost]" (CR 702.151a), as Komainu Battle Armor's (pg_p3_reconfig.rs).
fn reconfigure(d: &mut CardDef, cost: &str) {
    d.lp_pa.reconfigure = true;
    let another = Filter {
        other: true,
        ..YOUR_CREATURE
    };
    let attach = Effect::LaneLpPa(LpPaEffect::ReconfigureAttach(0));
    let n = activated(d, cost, false, vec![another], vec![attach]);
    d.activated[n].sorcery = true;
    let unattach = Effect::LaneLpPa(LpPaEffect::ReconfigureUnattach);
    let n = activated(d, cost, false, vec![], vec![unattach]);
    d.activated[n].sorcery = true;
    d.activated[n].lpa_only_if = Some(Condition::LpPaSourceAttachedToCreature);
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- mana with a new restriction ----
        "Lord of the Forsaken" => s(
            &[
                "{B}, Sacrifice another creature: Target player mills three cards.",
                "Pay 1 life: Add {C}. Spend this mana only to cast a spell from your graveyard.",
            ],
            |d, _| {
                lane(d);
                let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 3 };
                let n = activated(d, "{B}", false, vec![Filter::PLAYER], vec![mill]);
                d.activated[n].sacrifice_other_creature = true;
                let c = ManaSource { colorless: true, ..ManaSource::default() };
                let graveyard = W4cManaUse::W4cPay2(W4cPay2Use::SpellsFromYourGraveyard);
                let n = activated(d, "", false, vec![], vec![one_mana(c, Some(graveyard), None)]);
                d.activated[n].life = 1;
            },
        ),
        "Galazeth Prismari" => s(
            &[
                "When Galazeth Prismari enters, create a Treasure token.",
                "Artifacts you control have \"{T}: Add one mana of any color. Spend this mana only to cast an instant or sorcery spell.\"",
            ],
            |d, t| {
                lane(d);
                d.mana_ext.w4c_pay2.artifacts_make_spell_mana = true;
                let treasure = Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 };
                on(d, When::Enters, vec![], vec![treasure]);
            },
        ),
        "Narset of the Ancient Way" => s(
            &[
                "+1: You gain 2 life. Add {U}, {R}, or {W}. Spend this mana only to cast a noncreature spell.",
                "\u{2212}2: Draw a card, then you may discard a card. When you discard a nonland card this way, Narset deals damage equal to that card's mana value to target creature or planeswalker.",
                "\u{2212}6: You get an emblem with \"Whenever you cast a noncreature spell, this emblem deals 2 damage to any target.\"",
            ],
            |d, _| {
                lane(d);
                let mana = W4cPay2Effect::AddOneColor {
                    of: [true, true, false, true, false],
                    n: W4cManaCount::Fixed(1),
                    kept: false,
                    use_: Some(W4cManaUse::W4cPay2(W4cPay2Use::NoncreatureSpells)),
                };
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                loyalty(d, 1, Ability::new(vec![], vec![gain, e(mana)]));
                // Trigger 0, "when you discard a nonland card this way"; trigger 1, the emblem's.
                let by_value = W3cAEffect::Run(W3cACount::Amount, W3cADo::Damage(W3cATo::Slot(0)));
                on(d, When::Never, vec![CREATURE_OR_PLANESWALKER], vec![by_value.effect()]);
                on(d, When::Never, vec![Filter::ANY], vec![damage(2, Recipient::Target(0))]);
                let discard = vec![
                    draw(1),
                    e(W4cPay2Effect::MayDiscardNoted),
                    e(W4cPay2Effect::ReflexiveIfNonlandDiscarded(0)),
                ];
                loyalty(d, -2, Ability::new(vec![], discard));
                let kind = EmblemKind::Triggered { when: When::YouCastNoncreature, trigger: 1 };
                loyalty(d, -6, Ability::new(vec![], vec![Effect::Emblem(kind)]));
            },
        ),
        "Elementalist's Palette" => s(
            &[
                "Whenever you cast a spell with {X} in its mana cost, put two charge counters on this artifact.",
                "{T}: Add one mana of any color.",
                "{T}: Add {C} for each charge counter on this artifact. Spend this mana only on costs that contain {X}.",
            ],
            |d, _| {
                lane(d);
                let x_spell = W3cCast { has_x: true, ..W3cCast::of(W3cKind::Any) };
                on(d, When::W3cC(W3cWhen::YouCast(x_spell)), vec![], vec![Effect::KindCounterSelf(2)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
                let add = W4cManaEffect::Add {
                    mana: ManaSource { colorless: true, ..ManaSource::default() },
                    n: W4cManaCount::SourceKindCounters,
                    use_: Some(W4cManaUse::W4cPay2(W4cPay2Use::CostsWithX)),
                    rider: None,
                };
                activated(d, "", true, vec![], vec![Effect::LaneW4cMana(add)]);
            },
        ),
        // ---- mana with a rider for the spell it pays for ----
        "Forger's Foundry" => s(
            &[
                "{T}: Add {U}. When you spend this mana to cast an instant or sorcery spell with mana value 3 or less, you may exile that spell instead of putting it into its owner's graveyard as it resolves.",
                "{3}{U}{U}, {T}: You may cast any number of spells from among cards exiled with this artifact without paying their mana costs. Activate only as a sorcery.",
            ],
            |d, _| {
                lane(d);
                let rider = Some(W4cManaRider::W4cPay2SmallInstantSorcery);
                activated(d, "", true, vec![], vec![one_mana(ManaSource::of(&[Color::Blue]), None, rider)]);
                on(d, When::LpPbManaSpent, vec![], vec![e(W4cPay2Effect::SpellMayBeExiled)]);
                let cast = Effect::LaneW3cE(W3cEEffect::CastNow {
                    pool: W3cEPool::ExiledWithSource,
                    cards: W3cECards::Any,
                    mv: W3cEMv::Any,
                    one: false,
                    free: true,
                    any_type: false,
                    after: W3cEAfter::Graveyard,
                    rest_to_bottom: false,
                    then: W3cEThen::Nothing,
                });
                let n = activated(d, "{3}{U}{U}", true, vec![], vec![cast]);
                d.activated[n].sorcery = true;
            },
        ),
        "Biophagus" => s(
            &["Genomic Enhancement \u{2014} {T}: Add one mana of any color. If this mana is spent to cast a creature spell, that creature enters with an additional +1/+1 counter on it."],
            |d, _| {
                lane(d);
                let rider = Some(W4cManaRider::W4cPay2CreatureCounter);
                activated(d, "", true, vec![], vec![one_mana(ManaSource::of(&Color::ALL), None, rider)]);
            },
        ),
        // ---- mana that stays, in a color chosen then ----
        "Photon, Mighty Marvel" => s(
            &["Whenever Photon deals combat damage to a player, add that much mana of any one color. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| {
                lane(d);
                let mana = W4cPay2Effect::AddOneColor { of: ANY_COLOR, n: W4cManaCount::Amount, kept: true, use_: None };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![e(mana)]);
            },
        ),
        "Tanuki Transplanter" => s(
            &[
                "Whenever this creature or equipped creature attacks, add an amount of {G} equal to its power. Until end of turn, you don't lose this mana as steps and phases end.",
                "Reconfigure {3}",
            ],
            |d, _| {
                lane(d);
                d.lp_pb.w4c_actcost2.equipped_attacks = true; // which creature it was
                let mana = ManaSource::of(&[Color::Green]);
                let add = |equipped| vec![e(W4cPay2Effect::AddKeptAttackersPower { mana, equipped })];
                on(d, When::Attacks, vec![], add(false));
                on(d, When::EquippedAttacks, vec![], add(true));
                reconfigure(d, "{3}");
            },
        ),
        "Branch of Vitu-Ghazi" => s(
            &[
                "{T}: Add {C}.",
                "Disguise {3}",
                "When this land is turned face up, add two mana of any one color. Until end of turn, you don't lose this mana as steps and phases end.",
            ],
            |d, _| {
                lane(d);
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                d.morph = ManaCost::parse("{3}");
                d.lp_pc.disguise = true;
                let mana = W4cPay2Effect::AddOneColor { of: ANY_COLOR, n: W4cManaCount::Fixed(2), kept: true, use_: None };
                on(d, When::TurnedFaceUp, vec![], vec![e(mana)]);
            },
        ),
        "Leyline Tyrant" => s(
            &[
                "You don't lose unspent red mana as steps and phases end.",
                "When this creature dies, you may pay any amount of {R}. When you do, it deals that much damage to any target.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_pay2.keeps_red_mana = true;
                // Trigger 0, "when you do".
                let that_much = W3cAEffect::Run(W3cACount::Amount, W3cADo::Damage(W3cATo::Slot(0)));
                on(d, When::Never, vec![Filter::ANY], vec![that_much.effect()]);
                on(d, When::Dies, vec![], vec![e(W4cPay2Effect::MayPayAnyAmount { color: 3, trigger: 0 })]);
            },
        ),
        "Plasm Capture" => s(
            &["Counter target spell. At the beginning of your next first main phase, add X mana in any combination of colors, where X is that spell's mana value."],
            |d, _| {
                lane(d);
                spell(d, vec![SPELL], vec![e(W4cPay2Effect::CounterAddAtNextFirstMain(0))]);
            },
        ),
        // ---- payments as something resolves ----
        "Shadow, Mysterious Assassin" => s(
            &["Throw \u{2014} Whenever Shadow deals combat damage to a player, you may sacrifice another nonland permanent. If you do, draw two cards and each opponent loses life equal to the mana value of the sacrificed permanent."],
            |d, _| {
                lane(d);
                let lose = W3cAEffect::Run(W3cACount::Amount, W3cADo::LoseLife(W3cAWho::Opponents));
                let throw = vec![e(W4cPay2Effect::MaySacrificeNonland), draw(2), lose.effect()];
                on(d, When::DealsCombatDamageToPlayer, vec![], throw);
            },
        ),
        "Tivash, Gloom Summoner" => s(
            &["At the beginning of your end step, if you gained life this turn, you may pay X life, where X is the amount of life you gained this turn. If you do, create an X/X black Demon creature token with flying."],
            |d, t| {
                lane(d);
                let demon = W3cADo::TokenXx { def: t.grown("demon_x_black_flying") };
                let effects = vec![
                    e(W4cPay2Effect::AmountIsLifeGained),
                    Effect::MayPayLifeAmount,
                    W3cAEffect::Run(W3cACount::Amount, demon).effect(),
                ];
                let end = When::EndStep { your_turn_only: true };
                conditional(d, end, Condition::YouGainedLifeThisTurn, vec![], effects);
            },
        ),
        "Phyrexian Processor" => s(
            &[
                "As this artifact enters, pay any amount of life.",
                "{4}, {T}: Create an X/X black Phyrexian Minion creature token, where X is the life paid as this artifact entered.",
            ],
            |d, t| {
                lane(d);
                d.mana_ext.w4c_pay2.pays_life_entering = true;
                let def = t.grown("phyrexian_minion_x_black");
                activated(d, "{4}", true, vec![], vec![e(W4cPay2Effect::TokenXxLifePaid { def })]);
            },
        ),
        "Jötun Grunt" => s(
            &["Cumulative upkeep\u{2014}Put two cards from a single graveyard on the bottom of their owner's library."],
            |d, _| {
                lane(d);
                let upkeep = When::Upkeep { your_turn_only: true };
                on(d, upkeep, vec![], vec![e(W4cPay2Effect::CumulativeUpkeepGraveyards)]);
            },
        ),
        "Fugitive of the Judoon" => s(
            &[
                "I \u{2014} Create a 1/1 white Human creature token with ward {2} and a 4/4 white Alien Rhino creature token.",
                "II \u{2014} Investigate.",
                "III \u{2014} You may exile a Human you control and an artifact you control. If you do, search your library for a Doctor card, put it onto the battlefield, then shuffle.",
            ],
            |d, t| {
                lane(d);
                let one = |key: &str| Effect::CreateToken { who: Who::You, def: t.grown(key), n: 1 };
                let both = vec![one("human_1_1_white_ward_2"), one("alien_rhino_4_4_white")];
                chapter(d, 1, Ability::new(vec![], both));
                chapter(d, 2, Ability::new(vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]));
                let find = search(SearchFor::AnySubtype(&["Doctor"]), SearchTo::Battlefield { tapped: false });
                chapter(d, 3, Ability::new(vec![], vec![e(W4cPay2Effect::MayExileHumanAndArtifact), find]));
            },
        ),
        // ---- unusual activation costs ----
        "Clay Golem" => s(
            &[
                "{6}, Roll a d8: Monstrosity X, where X is the result.",
                "Berserk \u{2014} When this creature becomes monstrous, destroy target permanent.",
            ],
            |d, _| {
                lane(d);
                let n = activated(d, "{6}", false, vec![], vec![Effect::LaneLpH(LpHEffect::MonstrosityX)]);
                d.activated[n].w4c_pay2.roll = 8;
                on(d, When::LpHBecomesMonstrous, vec![PERMANENT], vec![Effect::Destroy(0)]);
            },
        ),
        "Soul Foundry" => s(
            &[
                "Imprint \u{2014} When this artifact enters, you may exile a creature card from your hand.",
                "{X}, {T}: Create a token that's a copy of the exiled card. X is the mana value of that card.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![e(W4cPay2Effect::MayImprintCreature)]);
                let n = activated(d, "{X}", true, vec![], vec![e(W4cPay2Effect::TokenCopyOfExiled)]);
                d.activated[n].w4c_pay2.x_is_exiled_mana_value = true;
            },
        ),
        "Shelob, Dread Weaver" => s(
            &[
                "Whenever a nontoken creature an opponent controls dies, exile it.",
                "{2}{B}, Put a creature card exiled with Shelob into its owner's graveyard: Put two +1/+1 counters on Shelob. Draw a card.",
                "{X}{1}{B}: Put target creature card with mana value X exiled with Shelob onto the battlefield tapped under your control.",
            ],
            |d, _| {
                lane(d);
                let dies = When::W4cPay2OpponentNontokenCreatureDies;
                on(d, dies, vec![], vec![e(W4cPay2Effect::ExileTheDead)]);
                let n = activated(d, "{2}{B}", false, vec![], vec![Effect::CountersSelf { n: 2 }, draw(1)]);
                d.activated[n].w4c_pay2.exiled_creature_to_graveyard = true;
                let exiled = Filter { players: false, w4c_pay2_exiled_mv_x: true, ..Filter::ANY };
                activated(d, "{X}{1}{B}", false, vec![exiled], vec![e(W4cPay2Effect::ExiledOntoBattlefieldTapped(0))]);
            },
        ),
        "Mortarion, Daemon Primarch" => s(
            &["Primarch of the Death Guard \u{2014} At the beginning of your end step, you may pay {X}. If you do, create X 2/2 black Astartes Warrior creature tokens with menace. X can't be greater than the amount of life you lost this turn."],
            |d, t| {
                lane(d);
                let def = t.grown("astartes_warrior_2_2_black_menace");
                let end = When::EndStep { your_turn_only: true };
                on(d, end, vec![], vec![e(W4cPay2Effect::MayPayXTokensLifeLost { def })]);
            },
        ),
        // ---- morph costs that aren't mana, or with {X} ----
        "Fathom Seer" => s(
            &[
                "Morph\u{2014}Return two Islands you control to their owner's hand.",
                "When this creature is turned face up, draw two cards.",
            ],
            |d, _| {
                lane(d);
                d.morph = Some(ManaCost::default());
                d.mana_ext.w4c_pay2.morph = Some(W4cPay2Morph::ReturnTwoIslands);
                on(d, When::TurnedFaceUp, vec![], vec![draw(2)]);
            },
        ),
        "Gift of Doom" => s(
            &[
                "Enchant creature",
                "Enchanted creature has deathtouch and indestructible.",
                "Morph\u{2014}Sacrifice another creature.",
                "As this Aura is turned face up, you may attach it to a creature.",
            ],
            |d, _| {
                lane(d);
                d.aura = true;
                d.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(d, false, 0, 0, Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE));
                d.morph = Some(ManaCost::default());
                d.mana_ext.w4c_pay2.morph = Some(W4cPay2Morph::SacrificeAnotherCreature);
                d.mana_ext.w4c_pay2.attaches_turned_up = true;
            },
        ),
        "Bane of the Living" => s(
            &[
                "Morph {X}{B}{B}",
                "When this creature is turned face up, all creatures get -X/-X until end of turn.",
            ],
            |d, _| {
                lane(d);
                d.morph = ManaCost::parse("{X}{B}{B}");
                const ALL: W3cAOn = W3cAOn::Each(W3cAWho::Everyone, W3cAWhat::CREATURE);
                let shrink = W3cAEffect::Run(W3cACount::X, W3cADo::Pump { on: ALL, power: -1, toughness: -1 });
                on(d, When::TurnedFaceUp, vec![], vec![shrink.effect()]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_PAY2_SCRIPTED: &[&str] = &[
    "Lord of the Forsaken",
    "Galazeth Prismari",
    "Narset of the Ancient Way",
    "Biophagus",
    "Photon, Mighty Marvel",
    "Tanuki Transplanter",
    "Branch of Vitu-Ghazi",
    "Mortarion, Daemon Primarch",
    "Bane of the Living",
    "Elementalist's Palette",
    "Forger's Foundry",
    "Leyline Tyrant",
    "Plasm Capture",
    "Shadow, Mysterious Assassin",
    "Tivash, Gloom Summoner",
    "Phyrexian Processor",
    "Jötun Grunt",
    "Fugitive of the Judoon",
    "Clay Golem",
    "Soul Foundry",
    "Shelob, Dread Weaver",
    "Fathom Seer",
    "Gift of Doom",
];
