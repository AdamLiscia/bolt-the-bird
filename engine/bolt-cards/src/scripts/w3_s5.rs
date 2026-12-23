//! Cards push 3, Standard lane S5: cards of the sets staying in Standard, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w3_s5.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::{G13Effect, LpDEffect, LpPaEffect, LpPbEffect, LpPdEffect};

/// Any permanent.
const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

/// "Empower Jace N." (Reality Fracture), as Fatehold Charm's.
fn empower_jace(n: u8, t: &Tokens) -> Effect {
    let def = t.grown("jace_empower");
    Effect::LaneLpPb(LpPbEffect::G13(G13Effect::EmpowerJace { n, def }))
}

/// Basic landcycling {2}, as pre_pb's.
fn basic_landcycling(d: &mut CardDef) {
    let n = activated(
        d,
        "{2}",
        false,
        vec![],
        vec![search(SearchFor::BasicLand, SearchTo::Hand)],
    );
    d.activated[n].from_hand_discard = true;
    d.activated[n].cycling = true;
}

/// "This creature enters prepared." with its sorcery half, as Studious First-Year.
fn prepare(d: &mut CardDef, name: &str, cost: &str, spell: Ability) {
    d.prepare.card = true;
    d.prepare.enters_prepared = true;
    d.omen = Some(bolt_core::Omen {
        name: name.into(),
        cost: ManaCost::parse(cost).expect("cost"),
        instant: false,
        spell,
    });
}

/// `n` `def` tokens for you.
fn make_token(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// Recruit, as Patient Instructor's: the white Human Soldier.
fn recruit(t: &Tokens) -> Effect {
    Effect::GrowPd(bolt_core::GrowPdEffect::Recruit {
        def: t.grown("human_soldier_1_1_white"),
    })
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "The Needs of the Many" => s(&["As an additional cost to cast this spell, sacrifice a creature.", "Creatures you control gain hexproof and indestructible until end of turn. You gain hexproof until end of turn. Prevent all damage that would be dealt to you this turn. Exile The Needs of the Many."], |d, _| {
            d.extra_cost = Some(ExtraCost::SacrificeCreature);
            let both = Keywords::HEXPROOF.with(Keywords::INDESTRUCTIBLE);
            let effects = vec![
                Effect::GrantAll { who: Who::You, keywords: both },
                Effect::YouGainHexproofEot,
                Effect::PreventAllDamageToYouThisTurn,
                Effect::ExileSourceSpell,
            ];
            spell(d, vec![], effects);
        }),
        "Hit It!" => s(&["Creatures you control have haste.", "When this enchantment enters, reveal the top five cards of your library. Put a land card from among them onto the battlefield tapped and the rest into your graveyard."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
            let look = Effect::LookAtTop {
                n: 5,
                pick: Pick::Land,
                chosen_to: LookTo::BattlefieldTapped,
                rest_to: LookRest::GraveyardTakeOne,
            };
            on(d, When::Enters, vec![], vec![look]);
        }),
        "The Unicomplex" => s(&["This land enters tapped unless you control two or more other lands.", "When this land enters untapped, choose one —", "• Put target creature card from your graveyard on top of your library.", "• Surveil 1.", "{T}: Add {B}."], |d, _| {
            // As Shattered Sanctum's tapped clause and Witch's Cottage's trigger.
            d.mana_ext.enters_tapped_unless_other_lands = 2;
            d.mana = Some(ManaSource::of(&[Color::Black]));
            let back = Ability::new(vec![graveyard_cards(true, Controller::You)], vec![Effect::ToLibrary(0, true)]);
            let surveil = Ability::new(vec![], vec![Effect::Surveil { n: 1 }]);
            on_modal(d, When::EntersUntapped, None, vec![back, surveil]);
        }),
        "Bat'leth" => s(&["When this Equipment enters, target creature an opponent controls gets -2/-2 until end of turn.", "Equipped creature gets +2/+0.", "Equip {2}"], |d, _| {
            on(d, When::Enters, vec![OPP_CREATURE], vec![Effect::Pump { slot: 0, power: -2, toughness: -2 }]);
            attached(d, false, 2, 0, Keywords::NONE);
            equip(d, "{2}");
        }),
        "Impossible Choice" => s(&["Choose one —", "• Surgical Separation — Destroy target creature. Its controller creates two 1/1 red Officer creature tokens.", "• Remain Fused — You draw two cards and each player loses 2 life."], |d, t| {
            let officers = Effect::CreateToken { who: Who::ControllerOf(0), def: t.grown("officer_1_1_red"), n: 2 };
            let lose = |who| Effect::LoseLife { who, n: 2 };
            modes(
                d,
                vec![
                    Ability::new(vec![CREATURE], vec![Effect::Destroy(0), officers]),
                    Ability::new(vec![], vec![draw(2), lose(Who::You), lose(Who::EachOpponent)]),
                ],
            );
        }),
        "Munitions Enthusiast" => s(&["When this creature dies, it deals 1 damage to any target."], |d, _| {
            on(d, When::Dies, vec![Filter::ANY], vec![damage(1, Recipient::Target(0))]);
        }),
        "Saru, Unthreatened" => s(&["When Saru enters, another target creature you control gains hexproof until end of turn."], |d, _| {
            let another = Filter { other: true, ..YOUR_CREATURE };
            on(d, When::Enters, vec![another], vec![Effect::Grant { slot: 0, keywords: Keywords::HEXPROOF }]);
        }),
        "Constable Odo" => s(&["When Constable Odo enters, choose one —", "• Tap target creature an opponent controls. Put two stun counters on it.", "• Investigate twice."], |d, t| {
            // TapAndStun taps and adds one stun counter (as Riverwheel Sweep).
            let stun = Ability::new(vec![OPP_CREATURE], vec![Effect::TapAndStun(0), Effect::TapAndStun(0)]);
            let clues = Ability::new(vec![], vec![Effect::Investigate { def: t.clue, n: 2 }]);
            on_modal(d, When::Enters, None, vec![stun, clues]);
        }),
        "Humpback Whales" => s(&["Vigilance, ward {2}", "Basic landcycling {2}"], |d, _| {
            d.keywords = d.keywords.with(Keywords::VIGILANCE);
            d.ward = ManaCost::parse("{2}");
            basic_landcycling(d);
        }),
        "Plasma Cascade" => s(&["Plasma Cascade deals 3 damage to any target. You may discard a card. If you do, draw a card."], |d, _| {
            spell(d, vec![Filter::ANY], vec![damage(3, Recipient::Target(0)), Effect::MayDiscardToDraw]);
        }),
        "Dominion Assault Force" => s(&["When this creature enters, choose one —", "• Exile target card from a graveyard.", "• Surveil 1."], |d, _| {
            let exile = Ability::new(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
            let surveil = Ability::new(vec![], vec![Effect::Surveil { n: 1 }]);
            on_modal(d, When::Enters, None, vec![exile, surveil]);
        }),
        "Andoria" => s(&["This land enters tapped.", "When this land enters, you gain 1 life.", "{T}: Add {U} or {R}."], |d, _| {
            gain_land(d, Color::Blue, Color::Red);
        }),
        "The Echoverse Fulcrum" => s(&["When The Echoverse Fulcrum enters, draw a card, then discard a card.", "{5}, {T}, Exile The Echoverse Fulcrum: Destroy all creatures. Activate only as a sorcery."], |d, _| {
            on(d, When::Enters, vec![], vec![draw(1), discard(1)]);
            let n = activated(d, "{5}", true, vec![], vec![Effect::DestroyAllCreatures]);
            d.activated[n].exile_self = true;
            d.activated[n].sorcery = true;
        }),
        "Theorist's Proxy" => s(&["When this creature enters, empower Jace 3.", "{U}, Sacrifice this creature: The next spell you cast this turn can't be countered."], |d, t| {
            on(d, When::Enters, vec![], vec![empower_jace(3, t)]);
            let n = activated(d, "{U}", false, vec![], vec![Effect::NextSpellUncounterable]);
            d.activated[n].sacrifice_self = true;
        }),
        "Gardenize" => s(&["Whenever a creature you control dies, put a charge counter on this enchantment.", "At the beginning of your first main phase, add {G} for each charge counter on this enchantment."], |d, _| {
            // Its charge counters are its kind counters (as Black Market).
            on(d, When::CreatureYouControlDies, vec![], vec![Effect::KindCounterSelf(1)]);
            let mana = Effect::LaneLpD(LpDEffect::AddManaPerKindCounter(Color::Green));
            on(d, When::FirstMainPhaseYourTurn, vec![], vec![mana]);
        }),
        "Rescue Girl, First Responder" => s(&["{T}: Return another target permanent you control to its owner's hand. Activate only during your turn."], |d, _| {
            let another = Filter { other: true, controller: Controller::You, ..PERMANENT };
            let n = activated(d, "", true, vec![another], vec![Effect::Bounce(0)]);
            d.activated[n].your_turn_only = true;
        }),
        "Way of the Warlord" => s(&["When Way of the Warlord enters, empower Jace 5.", "Planeswalkers you control have \"[−4]: This planeswalker deals 2 damage to up to one target creature or planeswalker and 2 damage to target player.\""], |d, t| {
            on(d, When::Enters, vec![], vec![empower_jace(5, t)]);
            // The player is the required target, so it's slot 0; the creature or planeswalker is optional.
            let mut shot = Ability::new(
                vec![Filter::PLAYER, CREATURE_OR_PLANESWALKER],
                vec![damage(2, Recipient::Target(1)), damage(2, Recipient::Target(0))],
            );
            shot.min_targets = Some(1);
            d.your_planeswalkers_have_loyalty = vec![(-4, shot)];
        }),
        "Pia, Aether Ascetic" => s(&["When Pia enters, you may discard a card. If you do, search your library for an enchantment card, reveal it, put it into your hand, then shuffle."], |d, _| {
            let effects = vec![Effect::MayDiscardThen, search(SearchFor::Enchantment, SearchTo::Hand)];
            on(d, When::Enters, vec![], effects);
        }),
        "Memory Trap" => s(&["When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."], |d, _| {
            on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
        }),
        "Apex Witchstalker" => s(&["When this creature enters or dies, you gain 2 life.", "Basic landcycling {2}"], |d, _| {
            let gain = Effect::GainLife { who: Who::You, n: 2 };
            on(d, When::Enters, vec![], vec![gain]);
            on(d, When::Dies, vec![], vec![gain]);
            basic_landcycling(d);
        }),
        "Hallway Heckler // Vicious Verse" => s(&["This creature enters prepared.", "{T}, Discard a card: Draw a card."], |d, _| {
            let opponent = Filter::PLAYER.controlled_by(Controller::Opponent);
            let verse = Ability::new(vec![opponent], vec![damage(1, Recipient::Target(0))]);
            prepare(d, "Vicious Verse", "{B/R}", verse);
            let n = activated(d, "", true, vec![], vec![draw(1)]);
            d.activated[n].discard_any_card = true;
        }),
        "Blessed Ghoul" => s(&["{2}{W/B}: Return this card from your graveyard to your hand."], |d, _| {
            let n = activated(d, "{2}{W/B}", false, vec![], vec![Effect::ReturnSelfToHand]);
            d.activated[n].from_graveyard = true;
        }),
        "Stingerquill Annex" => s(&["This land enters tapped unless you control a planeswalker.", "{T}: Add {B} or {R}."], |d, _| {
            d.lp_pd.enters_tapped_unless_planeswalker = true;
            d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
        }),
        "Bolg's Company" => s(&["This creature has haste as long as you control another Goblin.", "{T}, Sacrifice another Goblin: Add {B}{R}."], |d, _| {
            // It's a Goblin itself, so "another Goblin" is two or more.
            static_on(d, Scope::This, false, Keywords::HASTE);
            d.statics.last_mut().expect("just added").condition =
                Some(StaticCondition::LpPbControlSubtypeAtLeast("Goblin", 2));
            let mana = |color| Effect::AddMana { color, n: 1 };
            let n = activated(d, "", true, vec![], vec![mana(Color::Black), mana(Color::Red)]);
            d.activated[n].sacrifice_subtype = Some("Goblin");
            d.activated[n].sacrifice_another = true;
        }),
        "Dwarven Mauler" => s(&["Equip abilities you activate that target this creature cost {2} less to activate."], |d, _| {
            d.lp_f.equip_discount_targeting_self = 2;
        }),
        "Wilderland Scrounger" => s(&["Ferocious — Whenever this creature attacks while you control a creature with power 4 or greater, put a +1/+1 counter on each creature you control."], |d, _| {
            let grow = vec![Effect::CountersAll { who: Who::You, n: 1 }];
            conditional(d, When::Attacks, Condition::ControlPowerAtLeast(4), vec![], grow);
        }),
        "Magnificent End" => s(&["This spell costs {3} less to cast if it targets a tapped creature.", "Magnificent End deals 5 damage to target creature."], |d, _| {
            d.reduction = Some(Reduction::IfTargetsTapped(3));
            spell(d, vec![CREATURE], vec![damage(5, Recipient::Target(0))]);
        }),
        "Lakeshore Apothecary" => s(&["Whenever you draw your second card each turn, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouDrawSecond, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Ravening Warg" => s(&["Ferocious — Whenever this creature attacks while you control a creature with power 4 or greater, you gain 2 life."], |d, _| {
            let gain = vec![Effect::GainLife { who: Who::You, n: 2 }];
            conditional(d, When::Attacks, Condition::ControlPowerAtLeast(4), vec![], gain);
        }),
        "Lake-town" => s(&["This land enters tapped.", "{T}: Add {W} or {U}.", "{2}{W}{U}, {T}, Sacrifice this land: Put two +1/+1 counters on target Human you control. Activate only as a sorcery."], |d, _| {
            d.enters_tapped = true;
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
            let human = Filter { subtype: Some("Human"), controller: Controller::You, ..PERMANENT };
            let n = activated(d, "{2}{W}{U}", true, vec![human], vec![Effect::Counters { slot: 0, n: 2 }]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].sorcery = true;
        }),
        "Arnim Zola, Bio-Fanatic" => s(&["{3}, {T}: Create a tapped 2/1 black Villain creature token with menace. Activate only if there are two or more creature cards in your graveyard."], |d, t| {
            let villain = Effect::LaneLpPd(LpPdEffect::CreateTapped { def: t.grown("villain_2_1_black_menace") });
            let n = activated(d, "{3}", true, vec![], vec![villain]);
            d.activated[n].lpa_only_if = Some(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(2));
        }),
        "Truck Toss" => s(&["This spell costs {2} less to cast if you control a Vehicle.", "Truck Toss deals 4 damage to any target."], |d, _| {
            d.reduction = Some(Reduction::IfYouControl("Vehicle".into(), 2));
            spell(d, vec![Filter::ANY], vec![damage(4, Recipient::Target(0))]);
        }),
        "Take Up the Shield" => s(&["Put a +1/+1 counter on target creature. It gains lifelink and indestructible until end of turn."], |d, _| {
            let keywords = Keywords::LIFELINK.with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::Grant { slot: 0, keywords }]);
        }),
        "Crimson Operative" => s(&["Prowess", "When this creature enters, exile the top card of your library. Until the end of your next turn, you may play that card."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::PumpSelf { power: 1, toughness: 1 }]);
            // Not ExileTopToPlayAll: its "next turn" is right for two players only.
            let exile = Effect::LaneLpPb(LpPbEffect::ExileTopPlayableUntilYourNextTurn { creature_subtype: None });
            on(d, When::Enters, vec![], vec![exile]);
        }),
        "Guerrilla Gorilla" => s(&["Sacrifice this creature: Destroy target noncreature artifact or noncreature enchantment. Activate only as a sorcery."], |d, _| {
            let noncreature = Filter { noncreature: true, ..ARTIFACT_OR_ENCHANTMENT };
            let n = activated(d, "", false, vec![noncreature], vec![Effect::Destroy(0)]);
            d.activated[n].sacrifice_self = true;
            d.activated[n].sorcery = true;
        }),
        "Super Strength" => s(&["Enchant creature", "Enchanted creature gets +4/+4 and has trample and ward {1}."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![CREATURE], vec![]));
            attached(d, false, 4, 4, Keywords::TRAMPLE);
            d.enchanted_ward = ManaCost::parse("{1}");
        }),
        "A.I.M. Labs" => s(&["This land enters tapped.", "When this land enters, you gain 1 life.", "{T}: Add {U} or {B}."], |d, _| {
            gain_land(d, Color::Blue, Color::Black);
        }),
        "Pensive Professor" => s(&["Increment", "Whenever one or more +1/+1 counters are put on this creature, draw a card."], |d, _| {
            // As Topiary Lecturer.
            on(d, When::YouCast, vec![], vec![Effect::IncrementSelf]);
            on(d, When::PlusCountersPutOnThis, vec![], vec![draw(1)]);
        }),
        "Flashback" => s(&["Target instant or sorcery card in your graveyard gains flashback until end of turn. The flashback cost is equal to its mana cost."], |d, _| {
            let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
            spell(d, vec![card], vec![Effect::GrantFlashback(0)]);
        }),
        "Hardened Academic" => s(&["Discard a card: This creature gains lifelink until end of turn.", "Whenever one or more cards leave your graveyard, put a +1/+1 counter on target creature you control."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::LIFELINK }]);
            d.activated[n].discard_any_card = true;
            on(d, When::CardsLeaveYourGraveyard, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Colossus of the Blood Age" => s(&["When this creature enters, it deals 3 damage to each opponent and you gain 3 life.", "When this creature dies, discard any number of cards, then draw that many cards plus one."], |d, _| {
            let gain = Effect::GainLife { who: Who::You, n: 3 };
            on(d, When::Enters, vec![], vec![damage(3, Recipient::EachOpponent), gain]);
            // "That many plus one": that many, then one more.
            on(d, When::Dies, vec![], vec![Effect::DiscardUpToThenDrawThatMany(u8::MAX), draw(1)]);
        }),
        "Stress Dream" => s(&["Stress Dream deals 5 damage to up to one target creature. Look at the top two cards of your library. Put one of those cards into your hand and the other on the bottom of your library."], |d, _| {
            let look = Effect::LookAtTop {
                n: 2,
                pick: Pick::Any,
                chosen_to: LookTo::Hand,
                rest_to: LookRest::BottomAnyOrderTakeOne,
            };
            d.spell = Some(up_to(vec![CREATURE], vec![damage(5, Recipient::Target(0)), look]));
        }),
        "Ascendant Dustspeaker" => s(&["When this creature enters, put a +1/+1 counter on another target creature you control.", "At the beginning of combat on your turn, exile up to one target card from a graveyard."], |d, _| {
            let another = Filter { other: true, ..YOUR_CREATURE };
            on(d, When::Enters, vec![another], vec![Effect::Counters { slot: 0, n: 1 }]);
            let ability = up_to(vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
            d.triggers.push(Trigger { when: When::BeginCombatYourTurn, ability });
        }),
        "Cost of Brilliance" => s(&["Target player draws two cards and loses 2 life. Put a +1/+1 counter on up to one target creature."], |d, _| {
            let who = Who::TargetPlayer(0);
            let mut ability = Ability::new(
                vec![Filter::PLAYER, CREATURE],
                vec![Effect::Draw { who, n: 2 }, Effect::LoseLife { who, n: 2 }, Effect::Counters { slot: 1, n: 1 }],
            );
            ability.min_targets = Some(1);
            d.spell = Some(ability);
        }),
        "Unsubtle Mockery" => s(&["Unsubtle Mockery deals 4 damage to target creature. Surveil 1."], |d, _| {
            spell(d, vec![CREATURE], vec![damage(4, Recipient::Target(0)), Effect::Surveil { n: 1 }]);
        }),
        "Oracle's Restoration" => s(&["Target creature you control gets +1/+1 until end of turn. You draw a card and gain 1 life."], |d, _| {
            let pump = Effect::Pump { slot: 0, power: 1, toughness: 1 };
            spell(d, vec![YOUR_CREATURE], vec![pump, draw(1), Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "Grapple with Death" => s(&["Destroy target artifact or creature. You gain 1 life."], |d, _| {
            let artifact_or_creature = Filter { artifacts: true, ..CREATURE };
            spell(d, vec![artifact_or_creature], vec![Effect::Destroy(0), Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        "Stadium Tidalmage" => s(&["Whenever this creature enters or attacks, you may draw a card. If you do, discard a card."], |d, _| {
            may(d, When::Enters, vec![], vec![draw(1), discard(1)]);
            may(d, When::Attacks, vec![], vec![draw(1), discard(1)]);
        }),
        "Casey Jones, Vigilante" => s(&["When Casey Jones enters, draw three cards. At the beginning of your next upkeep, discard three cards at random."], |d, _| {
            // The delayed trigger as Pact of Negation's.
            on(d, When::Enters, vec![], vec![draw(3), Effect::DelayedAtYourNextUpkeep { trigger: 1 }]);
            on(d, When::Never, vec![], vec![Effect::DiscardAtRandom { who: Who::You, n: 3 }]);
        }),
        "April, Reporter of the Weird" => s(&["Whenever April deals combat damage to a player, draw that many cards, then discard a card."], |d, _| {
            on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::DrawAmount, discard(1)]);
        }),
        "Death in the Family" => s(&["Exile target creature with mana value 3 or less."], |d, _| {
            spell(d, vec![Filter { max_mana_value: Some(3), ..CREATURE }], vec![Effect::Exile(0)]);
        }),
        "Casey Jones, Jury-Rig Justiciar" => s(&["When Casey Jones enters, look at the top four cards of your library. You may reveal an artifact card from among them and put it into your hand. Put the rest on the bottom of your library in a random order."], |d, _| {
            let look = Effect::LookAtTop {
                n: 4,
                pick: Pick::LpGuArtifact,
                chosen_to: LookTo::Hand,
                rest_to: LookRest::BottomRandom,
            };
            on(d, When::Enters, vec![], vec![look]);
        }),
        "Skateboard" => s(&["When this Equipment enters, tap target permanent.", "Equipped creature gets +1/+0 and has haste.", "Equip {1}"], |d, _| {
            on(d, When::Enters, vec![PERMANENT], vec![Effect::Tap(0)]);
            attached(d, false, 1, 0, Keywords::HASTE);
            equip(d, "{1}");
        }),
        "Jennika, Bad Apple Big Sister" => s(&["When Jennika enters, create a 2/2 red Mutant creature token.", "Plainscycling {2}"], |d, t| {
            on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("mutant"), n: 1 }]);
            let plains = SearchFor::LandTypes { types: land_types(&["Plains"]), basic: false };
            let n = activated(d, "{2}", false, vec![], vec![search(plains, SearchTo::Hand)]);
            d.activated[n].from_hand_discard = true;
            d.activated[n].cycling = true;
        }),
        "Pain 101" => s(&["Until end of turn, target creature gains deathtouch and \"When this creature dies, return it to the battlefield tapped under its owner's control.\""], |d, _| {
            // The granted trigger as Malakir Rebirth's.
            let grant = Effect::Grant { slot: 0, keywords: Keywords::DEATHTOUCH };
            spell(d, vec![CREATURE], vec![grant, Effect::GrantDiesTrigger { slot: 0, trigger: 0 }]);
            on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReturnTapped(0)]);
        }),
        "Guac & Marshmallow Pizza" => s(&["When this artifact enters, target creature gets +2/+2 until end of turn. Untap it.", "{2}, {T}, Sacrifice this artifact: You gain 3 life."], |d, _| {
            let pump = Effect::Pump { slot: 0, power: 2, toughness: 2 };
            on(d, When::Enters, vec![CREATURE], vec![pump, Effect::UntapTarget(0)]);
            let n = activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            d.activated[n].sacrifice_self = true;
        }),
        "EPF Point Squad" => s(&["Alliance — Whenever another creature you control enters, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::AnotherCreatureYouControlEnters, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Clachan Festival" => s(&["When this enchantment enters, create two 1/1 green and white Kithkin creature tokens.", "{4}{W}: Create a 1/1 green and white Kithkin creature token."], |d, t| {
            let kithkin = |n| Effect::CreateToken { who: Who::You, def: t.kithkin, n };
            on(d, When::Enters, vec![], vec![kithkin(2)]);
            activated(d, "{4}{W}", false, vec![], vec![kithkin(1)]);
        }),
        "Protective Response" => s(&["Convoke", "Destroy target attacking or blocking creature."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![Filter { in_combat: true, ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        // ---- Token sweep Y3 ----
        "Gaseous Anomaly" => s(
            &[
                "{T}: Add {C}.",
                "{5}{U}, {T}, Sacrifice this land: Draw two cards. Create a tapped Planet land token named New Planet with \"{T}: Add one mana of any color.\"",
            ],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let planet = Effect::CreateTokensTapped { def: t.grown("new_planet"), n: 1 };
                let n = activated(d, "{5}{U}", true, vec![], vec![draw(2), planet]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Prudent Fateseer // Peer Review" => s(
            &[
                "This creature enters prepared.",
                "Whenever you scry or surveil, creatures you control get +1/+0 until end of turn. This ability triggers only once each turn.",
            ],
            |d, t| {
                let review = vec![make_token(t.grown("cadet"), 1), Effect::Surveil { n: 1 }];
                prepare(d, "Peer Review", "{2}{W/U}", Ability::new(vec![], review));
                let pump = Effect::PumpAll { who: Who::You, power: 1, toughness: 0 };
                on(d, When::YouScryOrSurveil, vec![], vec![Effect::OnlyOnceEachTurn, pump]);
            },
        ),
        // The exile as Grasp of Fate's: one optional target per opponent.
        "Celebrate the Mountain-king" => s(
            &[
                "When this enchantment enters, for each opponent, exile up to one target nonland permanent that player controls until this enchantment leaves the battlefield.",
                "When this enchantment enters, recruit.",
            ],
            |d, t| {
                let targets = per_player(OPP_NONLAND, bolt_core::LpPdSlot::EachUpTo);
                let effects = per_slot(OPP_NONLAND, Effect::ExileUntilSourceLeaves);
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(targets, effects) });
                on(d, When::Enters, vec![], vec![recruit(t)]);
            },
        ),
        // Genghis Frog is a Mutant, so its own entering counts too.
        "Genghis Frog" => s(
            &["Whenever Genghis Frog or another Mutant you control enters, create a Mutagen token."],
            |d, t| on(d, When::SubtypeYouControlEnters("Mutant"), vec![], vec![make_token(t.grown("mutagen"), 1)]),
        ),
        "Return to the Sewers" => s(
            &["Target creature's owner puts it on their choice of the top or bottom of their library. You create a Mutagen token."],
            |d, t| spell(d, vec![CREATURE], vec![Effect::Tuck(0), make_token(t.grown("mutagen"), 1)]),
        ),
        "Mouser Foundry" => s(
            &[
                "When this artifact enters or leaves the battlefield, create a 1/1 colorless Robot artifact creature token.",
                "{4}{R}, Sacrifice this artifact: It deals 3 damage to target creature.",
            ],
            |d, t| {
                for when in [When::Enters, When::LeavesBattlefield] {
                    on(d, when, vec![], vec![make_token(t.grown("robot_1_1_artifact"), 1)]);
                }
                let n = activated(d, "{4}{R}", false, vec![CREATURE], vec![damage(3, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "The Sentry, Golden Guardian" => s(
&["When The Sentry enters, target opponent creates The Void, a legendary 5/5 black Horror Villain creature token with flying, indestructible, and \"The Void attacks each combat if able.\""],
|d, t| {
let void = Effect::CreateToken { who: Who::TargetPlayer(0), def: t.grown("the_void"), n: 1 };
on(d, When::Enters, vec![Filter::PLAYER.controlled_by(Controller::Opponent)], vec![void]);
},
),
        "Eternal Student" => s(
&["{1}{B}, Exile this card from your graveyard: Create two 1/1 white and black Inkling creature tokens with flying."],
|d, t| {
let inklings = make_token(t.grown("inkling_1_1_white_black_flying"), 2);
let n = activated(d, "{1}{B}", false, vec![], vec![inklings]);
d.activated[n].from_graveyard = true;
d.activated[n].exile_self = true;
},
),
        "Artistic Process" => s(
&["Choose one —", "• Artistic Process deals 6 damage to target creature.", "• Artistic Process deals 2 damage to each creature you don't control.", "• Create a 3/3 blue and red Elemental creature token with flying. It gains haste until end of turn."],
|d, t| {
let theirs = Effect::DamageEachOpponentAndTheirs { amount: 2, player: false, planeswalkers: false };
let elemental = make_token(t.grown("elemental_3_3_blue_red_flying"), 1);
modes(d, vec![
Ability::new(vec![CREATURE], vec![damage(6, Recipient::Target(0))]),
Ability::new(vec![], vec![theirs]),
Ability::new(vec![], vec![elemental, Effect::GrantCreated(Keywords::HASTE)]),
]);
},
),
        "Mutable Explorer" => s(&["Changeling", "When this creature enters, create a tapped Mutavault token."], |d, t| {
d.changeling = true;
let land = Effect::LaneLpPa(LpPaEffect::TokenTapped(t.grown("mutavault")));
on(d, When::Enters, vec![], vec![land]);
}),
        _ => None,
    }
}

/// Every card scripted here, for the test.
pub const W3_S5_SCRIPTED: &[&str] = &[
    "The Needs of the Many",
    "Hit It!",
    "The Unicomplex",
    "Bat'leth",
    "Impossible Choice",
    "Munitions Enthusiast",
    "Saru, Unthreatened",
    "Constable Odo",
    "Humpback Whales",
    "Plasma Cascade",
    "Dominion Assault Force",
    "Andoria",
    "The Echoverse Fulcrum",
    "Theorist's Proxy",
    "Gardenize",
    "Rescue Girl, First Responder",
    "Way of the Warlord",
    "Pia, Aether Ascetic",
    "Memory Trap",
    "Apex Witchstalker",
    "Hallway Heckler // Vicious Verse",
    "Blessed Ghoul",
    "Stingerquill Annex",
    "Bolg's Company",
    "Dwarven Mauler",
    "Wilderland Scrounger",
    "Magnificent End",
    "Lakeshore Apothecary",
    "Ravening Warg",
    "Lake-town",
    "Arnim Zola, Bio-Fanatic",
    "Truck Toss",
    "Take Up the Shield",
    "Crimson Operative",
    "Guerrilla Gorilla",
    "Super Strength",
    "A.I.M. Labs",
    "Pensive Professor",
    "Flashback",
    "Hardened Academic",
    "Colossus of the Blood Age",
    "Stress Dream",
    "Ascendant Dustspeaker",
    "Cost of Brilliance",
    "Unsubtle Mockery",
    "Oracle's Restoration",
    "Grapple with Death",
    "Stadium Tidalmage",
    "Casey Jones, Vigilante",
    "April, Reporter of the Weird",
    "Death in the Family",
    "Casey Jones, Jury-Rig Justiciar",
    "Skateboard",
    "Jennika, Bad Apple Big Sister",
    "Pain 101",
    "Guac & Marshmallow Pizza",
    "EPF Point Squad",
    "Clachan Festival",
    "Protective Response",
    "Gaseous Anomaly",
    "Prudent Fateseer // Peer Review",
    "Celebrate the Mountain-king",
    "Genghis Frog",
    "Return to the Sewers",
    "Mouser Foundry",
    "The Sentry, Golden Guardian",
    "Eternal Student",
    "Artistic Process",
    "Mutable Explorer",
];
