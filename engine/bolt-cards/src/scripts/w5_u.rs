//! Cards push 5, lane U: the next most-used Commander cards (pool round 3), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_u.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::effect::{W3cWhen, W3cWhich};
use bolt_core::game::w3c_a::{W3cACount, W3cADo, W3cAEffect, W3cAOn, W3cATo, W3cAWhat, W3cAWho};
use bolt_core::{W3cBCond, W3cBEffect, W3cHCount, W3cHEffect, W3cHKinds, W4cP910What, W4cP910When};

/// You create one `def` token.
fn one(def: usize) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n: 1,
    }
}

/// "Modular N" (CR 702.43a), as Arcbound Ravager's (w3_c_h).
fn modular(d: &mut CardDef, n: i32) {
    d.lp_pb.w3c_h.on = true;
    d.enters_counters = Some((n, Condition::Always));
    const SHARE: Effect = Effect::Counters { slot: 0, n: 1 };
    let machine = Filter {
        artifact_cards: true,
        ..CREATURE
    };
    let count = W3cHCount::OnSource(W3cHKinds::PLUS);
    may(
        d,
        When::Dies,
        vec![machine],
        vec![Effect::LaneW3cH(W3cHEffect::With { count, e: &SHARE })],
    );
}

/// `n` +1/+1 counters on each of `on`.
fn counters_each(on: W3cAOn, n: i32) -> Effect {
    W3cAEffect::Run(W3cACount::Fixed(n), W3cADo::Counters(on)).effect()
}

fn aura_on_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

fn pump(slot: u8, power: i32, toughness: i32) -> Effect {
    Effect::Pump {
        slot,
        power,
        toughness,
    }
}

fn grant(slot: u8, keywords: Keywords) -> Effect {
    Effect::Grant { slot, keywords }
}

/// The last static ability pushed, scaled.
fn scaled(d: &mut CardDef, scale: Scale) {
    d.statics.last_mut().expect("just added").scale = Some(scale);
}

fn ninjutsu(d: &mut CardDef, cost: &str) {
    let ninja = Effect::LaneLpCl(bolt_core::LpClEffect::Ninjutsu);
    let n = activated(d, cost, false, vec![], vec![ninja]);
    d.activated[n].lpcl_ninjutsu = true;
}

/// "Squad {cost}" (CR 702.157), as w5_t's.
fn squad(d: &mut CardDef, cost: &str) {
    d.mana_ext.multikicker = ManaCost::parse(cost);
    d.mana_ext.w3c_f.squad = true;
    on(
        d,
        When::W3cFSquadEnters,
        vec![],
        vec![Effect::LaneW3cF(bolt_core::W3cFEffect::SquadCopies)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Sokka's Charge" => s(
            &["During your turn, Allies you control have double strike and lifelink."],
            |d, _| {
                // "Other" leaves out only the source, which isn't a creature.
                let k = Keywords::DOUBLE_STRIKE.with(Keywords::LIFELINK);
                static_on(d, Scope::OtherYourSubtype("Ally"), true, k);
            },
        ),
        "Wild Guess" => s(&["As an additional cost to cast this spell, discard a card.", "Draw two cards."], |d, _| {
            d.extra_cost = Some(ExtraCost::Discard);
            spell(d, vec![], vec![draw(2)]);
        }),
        // The counter trigger as Baral's (game/lp_pa.rs); the Merfolk tap cost as Kumena's.
        "Lullmage Mentor" => s(
            &[
                "Whenever a spell or ability you control counters a spell, you may create a 1/1 blue Merfolk creature token.",
                "Tap seven untapped Merfolk you control: Counter target spell.",
            ],
            |d, t| {
                d.lp_pa.counters_a_spell_trigger = Some(d.triggers.len());
                on(d, When::Never, vec![], vec![Effect::MayContinue, one(t.grown("merfolk_1_1_blue"))]);
                let n = activated(d, "", false, vec![SPELL], vec![Effect::Counter(0)]);
                d.activated[n].tap_named_permanent = Some(Filter { subtype: Some("Merfolk"), ..YOUR_CREATURE });
                d.activated[n].tap_named_count = 7;
                d.activated[n].tap_named_includes_source = true;
            },
        ),
        "Goblin Assault Team" => s(
            &["When this creature dies, put a +1/+1 counter on target creature you control."],
            |d, _| on(d, When::Dies, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]),
        ),
        "Miasmic Mummy" => s(&["When this creature enters, each player discards a card."], |d, _| {
            let theirs = Effect::Discard { who: Who::EachOpponent, n: 1 };
            on(d, When::Enters, vec![], vec![discard(1), theirs]);
        }),
        "Celestial Unicorn" => s(&["Whenever you gain life, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        "Goblin Boom Keg" => s(
            &[
                "At the beginning of your upkeep, sacrifice this artifact.",
                "When this artifact is put into a graveyard from the battlefield, it deals 3 damage to any target.",
            ],
            |d, _| {
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::SacrificeSource]);
                let hit = damage(3, Recipient::Target(0));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![Filter::ANY], vec![hit]);
            },
        ),
        "Allied Teamwork" => s(
            &["When this enchantment enters, create a 1/1 white Ally creature token.", "Allies you control get +1/+1."],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.grown("ally_1_1_white"))]);
                lord(d, "Ally"); // "other" leaves out only the source, which isn't a creature
            },
        ),
        "Sneaking Guide" => s(
            &["{2}, {T}: Target creature with power 2 or less can't be blocked this turn."],
            |d, _| {
                let small = Filter { creature_max_power: Some(2), ..CREATURE };
                activated(d, "{2}", true, vec![small], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        "Arcbound Crusher" => s(
            &["Whenever another artifact enters, put a +1/+1 counter on this creature.", "Modular 1"],
            |d, _| {
                let another = W3cWhich { other: true, creature: false, artifact: true, ..W3cWhich::CREATURE };
                on(d, When::W3cC(W3cWhen::Enters(another)), vec![], vec![Effect::CountersSelf { n: 1 }]);
                modular(d, 1);
            },
        ),
        "Scout the Borders" => s(
            &["Reveal the top five cards of your library. You may put a creature or land card from among them into your hand. Put the rest into your graveyard."],
            |d, _| {
                let look = Effect::LookAtTop { n: 5, pick: Pick::CreatureOrLand, chosen_to: LookTo::Hand, rest_to: LookRest::Graveyard };
                spell(d, vec![], vec![look]);
            },
        ),
        "Fountainport Bell" => s(
            &[
                "When this artifact enters, you may search your library for a basic land card, reveal it, then shuffle and put that card on top.",
                "{1}, Sacrifice this artifact: Draw a card.",
            ],
            |d, _| {
                may(d, When::Enters, vec![], vec![search(SearchFor::BasicLand, SearchTo::Top)]);
                let n = activated(d, "{1}", false, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Inferno" => s(&["Inferno deals 6 damage to each creature and each player."], |d, _| {
            let creatures = damage(6, Recipient::EachCreature { without_flying: false });
            spell(d, vec![], vec![creatures, damage(6, Recipient::EachPlayer)]);
        }),
        "Katara, Heroic Healer" => s(
            &["When Katara enters, put a +1/+1 counter on each other creature you control."],
            |d, _| {
                let others = W3cAOn::Each(W3cAWho::You, W3cAWhat::CREATURE.other());
                on(d, When::Enters, vec![], vec![counters_each(others, 1)]);
            },
        ),
        "Leather Armor" => s(
            &["Equipped creature gets +0/+1 and has ward {1}.", "Equip {0}. Activate only once each turn."],
            |d, _| {
                attached(d, false, 0, 1, Keywords::NONE);
                d.enchanted_ward = Some(ManaCost::parse("{1}").expect("cost"));
                equip(d, "{0}");
                d.activated.last_mut().expect("the equip ability").once_each_turn = true;
            },
        ),
        "Mind Rot" => s(&["Target player discards two cards."], |d, _| {
            spell(d, vec![Filter::PLAYER], vec![Effect::Discard { who: Who::TargetPlayer(0), n: 2 }]);
        }),
        "Lightning Spear" => s(
            &["Equipped creature gets +1/+0 and has trample.", "{2}{R}, Sacrifice this Equipment: It deals 3 damage to any target.", "Equip {1}"],
            |d, _| {
                attached(d, false, 1, 0, Keywords::TRAMPLE);
                let n = activated(d, "{2}{R}", false, vec![Filter::ANY], vec![damage(3, Recipient::Target(0))]);
                d.activated[n].sacrifice_self = true;
                equip(d, "{1}");
            },
        ),
        "Samut's Sprint" => s(&["Target creature gets +2/+1 and gains haste until end of turn. Scry 1."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 1), grant(0, Keywords::HASTE), Effect::Scry { n: 1 }]);
        }),
        "Furnace of Rath" => s(
            &["If a source would deal damage to a permanent or player, it deals double that damage to that permanent or player instead."],
            |d, _| d.gr_pc.doubles_all_damage = true,
        ),
        "Jeskai Barricade" => s(
            &["When this creature enters, you may return another target creature you control to its owner's hand."],
            |d, _| may(d, When::Enters, vec![Filter { other: true, ..YOUR_CREATURE }], vec![Effect::Bounce(0)]),
        ),
        "Fogwell's Gym" => s(
            &["{T}: Add {R}. This land deals 1 damage to you.", "{2}{R}, {T}, Discard a card: Draw a card."],
            |d, _| {
                d.mana = Some(ManaSource::of(&[Color::Red]));
                d.pain_colored = true;
                let n = activated(d, "{2}{R}", true, vec![], vec![draw(1)]);
                d.activated[n].discard_any_card = true;
            },
        ),
        "Fountain of Youth" => s(&["{2}, {T}: You gain 1 life."], |d, _| {
            activated(d, "{2}", true, vec![], vec![Effect::GainLife { who: Who::You, n: 1 }]);
        }),
        // TapAndStun taps and adds one stun counter (as Constable Odo's two).
        "Freeze in Place" => s(
            &["Tap target creature an opponent controls and put three stun counters on it. Scry 2."],
            |d, _| {
                let stun = Effect::TapAndStun(0);
                spell(d, vec![OPP_CREATURE], vec![stun, stun, stun, Effect::Scry { n: 2 }]);
            },
        ),
        "Burrowguard Mentor" => s(
            &["Burrowguard Mentor's power and toughness are each equal to the number of creatures you control."],
            |d, _| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
            },
        ),
        "Granite Grip" => s(&["Enchant creature", "Enchanted creature gets +1/+0 for each Mountain you control."], |d, _| {
            aura_on_creature(d);
            attached(d, false, 1, 0, Keywords::NONE);
            scaled(d, Scale::PerYouControlSubtype("Mountain"));
        }),
        "Rotting Rats" => s(&["When this creature enters, each player discards a card.", "Unearth {1}{B}"], |d, _| {
            let theirs = Effect::Discard { who: Who::EachOpponent, n: 1 };
            on(d, When::Enters, vec![], vec![discard(1), theirs]);
            let n = activated(d, "{1}{B}", false, vec![], vec![Effect::Unearth]);
            d.activated[n].from_graveyard = true;
            d.activated[n].sorcery = true;
        }),
        // Combat damage to a planeswalker isn't seen (as Grateful Apparition's): players only.
        "Guildpact Informant" => s(
            &["Whenever this creature deals combat damage to a player or planeswalker, proliferate."],
            |d, _| on(d, When::DealsCombatDamageToPlayer, vec![], vec![Effect::Proliferate]),
        ),
        "Seal from Existence" => s(
            &["Ward {3}", "When this enchantment enters, exile target nonland permanent an opponent controls until this enchantment leaves the battlefield."],
            |d, _| {
                d.ward = ManaCost::parse("{3}");
                on(d, When::Enters, vec![OPP_NONLAND], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        "Barkform Harvester" => s(
            &["Changeling", "{2}: Put target card from your graveyard on the bottom of your library."],
            |d, _| {
                d.changeling = true;
                activated(d, "{2}", false, vec![graveyard_cards(false, Controller::You)], vec![Effect::ToLibrary(0, false)]);
            },
        ),
        "Grafted Wargear" => s(
            &["Equipped creature gets +3/+2.", "Whenever this Equipment becomes unattached from a permanent, sacrifice that permanent.", "Equip {0}"],
            |d, _| {
                attached(d, false, 3, 2, Keywords::NONE);
                d.gr_pd.sacrifice_when_unattached = Some(d.triggers.len() as u8);
                on(d, When::Never, vec![], vec![Effect::GrowPd(bolt_core::GrowPdEffect::SacrificeUnattached)]);
                equip(d, "{0}");
            },
        ),
        "Slimefoot, the Stowaway" => s(
            &[
                "Whenever a Saproling you control dies, Slimefoot deals 1 damage to each opponent and you gain 1 life.",
                "{4}: Create a 1/1 green Saproling creature token.",
            ],
            |d, t| {
                // As The Great Goblin's "another": Slimefoot is a Fungus, not a Saproling.
                d.lp_pb.another_dies_subtypes = Some(&["Saproling"]);
                let drain = vec![damage(1, Recipient::EachOpponent), Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::LpPbAnotherSubtypeDies, vec![], drain);
                activated(d, "{4}", false, vec![], vec![one(t.saproling)]);
            },
        ),
        "Brave-Kin Duo" => s(
            &["{1}, {T}: Target creature gets +1/+1 until end of turn. Activate only as a sorcery."],
            |d, _| {
                let n = activated(d, "{1}", true, vec![CREATURE], vec![pump(0, 1, 1)]);
                d.activated[n].sorcery = true;
            },
        ),
        "Triplicate Spirits" => s(&["Convoke", "Create three 1/1 white Spirit creature tokens with flying."], |d, t| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 3 }]);
        }),
        "Botanical Plaza" => s(
            &["This land enters tapped.", "{T}: Add {G} or {W}.", "{2}{G}{W}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::White]));
                let n = activated(d, "{2}{G}{W}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Bumbleflower's Sharepot" => s(
            &[
                "When this artifact enters, create a Food token.",
                "{5}, {T}, Sacrifice this artifact: Destroy target nonland permanent. Activate only as a sorcery.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.food)]);
                let nonland = OPP_NONLAND.controlled_by(Controller::Any);
                let n = activated(d, "{5}", true, vec![nonland], vec![Effect::Destroy(0)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Rampaging Ceratops" => s(&["This creature can't be blocked except by three or more creatures."], |d, _| {
            d.mana_ext.min_blockers = 3;
        }),
        "Regal Bunnicorn" => s(
            &["Regal Bunnicorn's power and toughness are each equal to the number of nonland permanents you control."],
            |d, _| {
                let n = W3cACount::Permanents(W3cAWho::You, W3cAWhat { nonland: true, ..W3cAWhat::ANY });
                d.subsystems.w3c_a.cda = Some((Some(n), Some(n)));
            },
        ),
        "Sunshower Druid" => s(
            &["When this creature enters, put a +1/+1 counter on target creature and you gain 1 life."],
            |d, _| {
                let gain = Effect::GainLife { who: Who::You, n: 1 };
                on(d, When::Enters, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, gain]);
            },
        ),
        "Cradle of the Accursed" => s(
            &["{T}: Add {C}.", "{3}, {T}, Sacrifice this land: Create a 2/2 black Zombie creature token. Activate only as a sorcery."],
            |d, t| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let n = activated(d, "{3}", true, vec![], vec![one(t.zombie)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Undying Rage" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +2/+2 and can't block.",
                "When this Aura is put into a graveyard from the battlefield, return it to its owner's hand.",
            ],
            |d, _| {
                aura_on_creature(d);
                attached(d, false, 2, 2, Keywords::CANT_BLOCK);
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![Effect::ReturnSelfToHand]);
            },
        ),
        "Balduvian Rage" => s(
            &["Target attacking creature gets +X/+0 until end of turn.", "Draw a card at the beginning of the next turn's upkeep."],
            |d, _| {
                let attacker = Filter { attacking: true, ..CREATURE };
                let later = Effect::NextUpkeepDraws { slot: 0, theirs: 0, yours: 1 };
                spell(d, vec![attacker], vec![Effect::PumpXAndGrant { slot: 0, keywords: Keywords::NONE }, later]);
            },
        ),
        "Captain's Claws" => s(
            &[
                "Equipped creature gets +1/+0.",
                "Whenever equipped creature attacks, create a 1/1 white Kor Ally creature token that's tapped and attacking.",
                "Equip {1}",
            ],
            |d, t| {
                attached(d, false, 1, 0, Keywords::NONE);
                let ally = Effect::CreateTokensTappedAndAttacking { def: t.grown("kor_ally_1_1_white"), n: 1 };
                on(d, When::EquippedAttacks, vec![], vec![ally]);
                equip(d, "{1}");
            },
        ),
        "Cleansing Wildfire" => s(
            &[
                "Destroy target land. Its controller may search their library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "Draw a card.",
            ],
            |d, _| {
                let land = Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY };
                spell(d, vec![land], vec![Effect::DestroyControllerMayFetchBasicTapped(0), draw(1)]);
            },
        ),
        "Eye of Vecna" => s(
            &[
                "When Eye of Vecna enters, you draw a card and you lose 2 life.",
                "At the beginning of your upkeep, you may pay {2}. If you do, you draw a card and you lose 2 life.",
            ],
            |d, _| {
                let lose = Effect::LoseLife { who: Who::You, n: 2 };
                on(d, When::Enters, vec![], vec![draw(1), lose]);
                let pay = Effect::MayPay(ManaCost::parse("{2}").expect("cost"));
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![pay, draw(1), lose]);
            },
        ),
        "Deadly Derision" => s(&["Destroy target creature or planeswalker. Create a Treasure token."], |d, t| {
            spell(d, vec![CREATURE_OR_PLANESWALKER], vec![Effect::Destroy(0), one(t.treasure)]);
        }),
        "Moonblade Shinobi" => s(
            &["Ninjutsu {2}{U}", "Whenever this creature deals combat damage to a player, create a 1/1 blue Illusion creature token with flying."],
            |d, t| {
                ninjutsu(d, "{2}{U}");
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![one(t.illusion_flying)]);
            },
        ),
        "Trapped in the Screen" => s(
            &[
                "Ward {2}",
                "When this enchantment enters, exile target artifact, creature, or enchantment an opponent controls until this enchantment leaves the battlefield.",
            ],
            |d, _| {
                d.ward = ManaCost::parse("{2}");
                let f = ART_ENCH.controlled_by(Controller::Opponent);
                on(d, When::Enters, vec![f], vec![Effect::ExileUntilSourceLeaves(0)]);
            },
        ),
        // The controller is read before the spell is countered (as Dream Fracture's draw).
        "Psychic Strike" => s(&["Counter target spell. Its controller mills two cards."], |d, _| {
            let mill = Effect::Mill { who: Who::ControllerOf(0), n: 2 };
            spell(d, vec![SPELL], vec![mill, Effect::Counter(0)]);
        }),
        "Hero of Goma Fada" => s(
            &["Rally — Whenever this creature or another Ally you control enters, creatures you control gain indestructible until end of turn."],
            |d, _| {
                let all = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
                on(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![all]);
            },
        ),
        "Angelic Exaltation" => s(
            &["Whenever a creature you control attacks alone, it gets +X/+X until end of turn, where X is the number of creatures you control."],
            |d, _| {
                let alone = When::W4cP910(W4cP910When::AttacksAlone { what: W4cP910What::Any, or_this: false });
                let x = W3cACount::Permanents(W3cAWho::You, W3cAWhat::CREATURE);
                let pump = W3cAEffect::Run(x, W3cADo::Pump { on: W3cAOn::Extra, power: 1, toughness: 1 });
                on(d, alone, vec![], vec![pump.effect()]);
            },
        ),
        "Black Panther, Claws of Bast" => s(
            &["Whenever a creature you control attacks alone, put a +1/+1 counter on it."],
            |d, _| {
                let alone = When::W4cP910(W4cP910When::AttacksAlone { what: W4cP910What::Any, or_this: false });
                on(d, alone, vec![], vec![counters_each(W3cAOn::Extra, 1)]);
            },
        ),
        "Arterial Flow" => s(
            &["Each opponent discards two cards. If you control a Vampire, each opponent loses 2 life and you gain 2 life."],
            |d, _| {
                let theirs = Effect::Discard { who: Who::EachOpponent, n: 2 };
                let drain = [Effect::LoseLife { who: Who::EachOpponent, n: 2 }, Effect::GainLife { who: Who::You, n: 2 }];
                let mut a = Ability::new(vec![], vec![theirs, Effect::StopUnlessCondition, drain[0], drain[1]]);
                a.condition = Some(Condition::ControlSubtypeAtLeast("Vampire", 1));
                d.spell = Some(a);
            },
        ),
        "Over the Edge" => s(
            &["Choose one —", "• Destroy target artifact or enchantment.", "• Target creature you control explores, then it explores again."],
            |d, _| {
                let twice = vec![Effect::Explore(0), Effect::Explore(0)];
                let destroy = Ability::new(vec![ARTIFACT_OR_ENCHANTMENT], vec![Effect::Destroy(0)]);
                modes(d, vec![destroy, Ability::new(vec![YOUR_CREATURE], twice)]);
            },
        ),
        "Mizzium Skin" => s(
            &["Target creature you control gets +0/+1 and gains hexproof until end of turn.", "Overload {1}{U}"],
            |d, _| {
                spell(d, vec![YOUR_CREATURE], vec![pump(0, 0, 1), grant(0, Keywords::HEXPROOF)]);
                d.alt_cost = Some((ManaCost::parse("{1}{U}").expect("cost"), 0));
                let all = vec![
                    Effect::PumpAll { who: Who::You, power: 0, toughness: 1 },
                    Effect::GrantAll { who: Who::You, keywords: Keywords::HEXPROOF },
                ];
                d.overload_spell = Some(Ability::new(vec![], all));
            },
        ),
        "Deathspore Thallid" => s(
            &[
                "At the beginning of your upkeep, put a spore counter on this creature.",
                "Remove three spore counters from this creature: Create a 1/1 green Saproling creature token.",
                "Sacrifice a Saproling: Target creature gets -1/-1 until end of turn.",
            ],
            |d, t| {
                // Spore counters are this card's own kind of counter (`Object::kind_counters`).
                on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::KindCounterSelf(1)]);
                let n = activated(d, "", false, vec![], vec![one(t.saproling)]);
                d.activated[n].remove_kind_counters = 3;
                let n = activated(d, "", false, vec![CREATURE], vec![pump(0, -1, -1)]);
                d.activated[n].sacrifice_subtype = Some("Saproling");
            },
        ),
        "Hell's Caretaker" => s(
            &["{T}, Sacrifice a creature: Return target creature card from your graveyard to the battlefield. Activate only during your upkeep."],
            |d, _| {
                let n = activated(d, "", true, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
                d.activated[n].sacrifice_creature = true;
                d.activated[n].lpa_only_if = Some(Condition::LpGuYourUpkeep);
            },
        ),
        "Electrickery" => s(&["Electrickery deals 1 damage to target creature you don't control.", "Overload {1}{R}"], |d, _| {
            spell(d, vec![OPP_CREATURE], vec![damage(1, Recipient::Target(0))]);
            d.alt_cost = Some((ManaCost::parse("{1}{R}").expect("cost"), 0));
            let sweep = Effect::DamageEachOpponentAndTheirs { amount: 1, player: false, planeswalkers: false };
            d.overload_spell = Some(Ability::new(vec![], vec![sweep]));
        }),
        "Funeral Rites" => s(&["You draw two cards, lose 2 life, then mill two cards."], |d, _| {
            let lose = Effect::LoseLife { who: Who::You, n: 2 };
            spell(d, vec![], vec![draw(2), lose, Effect::Mill { who: Who::You, n: 2 }]);
        }),
        "Altanak, the Thrice-Called" => s(
            &[
                "Whenever Altanak becomes the target of a spell or ability an opponent controls, draw a card.",
                "{1}{G}, Discard this card: Return target land card from your graveyard to the battlefield tapped.",
            ],
            |d, _| {
                on(d, When::LpWBecomesTargetOfOpponent, vec![], vec![draw(1)]);
                let land = Filter { land_cards: true, ..graveyard_cards(false, Controller::You) };
                let n = activated(d, "{1}{G}", false, vec![land], vec![Effect::ReturnTapped(0)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        "Grasping Dunes" => s(
            &["{T}: Add {C}.", "{1}, {T}, Sacrifice this land: Put a -1/-1 counter on target creature. Activate only as a sorcery."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                let minus = Effect::LaneLpPa(bolt_core::LpPaEffect::MinusCounters { slot: 0, n: 1 });
                let n = activated(d, "{1}", true, vec![CREATURE], vec![minus]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Honored Heirloom" => s(&["{T}: Add one mana of any color.", "{2}, {T}: Exile target card from a graveyard."], |d, _| {
            d.mana = Some(ManaSource::of(&Color::ALL));
            activated(d, "{2}", true, vec![graveyard_cards(false, Controller::Any)], vec![Effect::Exile(0)]);
        }),
        "Tuktuk Rubblefort" => s(&["Creatures you control have haste."], |d, _| {
            static_on(d, Scope::YourCreatures, false, Keywords::HASTE);
        }),
        "Proud Pack-Rhino" => s(
            &["When this creature enters, choose one —", "• Put a shield counter on target permanent.", "• Proliferate."],
            |d, _| {
                let permanent = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
                let shield = Effect::LaneW3cK(bolt_core::effect::W3cKEffect::ShieldCounterOnSlot(0));
                let m = vec![Ability::new(vec![permanent], vec![shield]), Ability::new(vec![], vec![Effect::Proliferate])];
                on_modal(d, When::Enters, None, m);
            },
        ),
        "Darkblast" => s(&["Target creature gets -1/-1 until end of turn.", "Dredge 3"], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, -1, -1)]);
            d.zones.lpg_dredge = 3;
        }),
        "Brazen Collector" => s(
            &["Whenever this creature attacks, add {R}. Until end of turn, you don't lose this mana as steps and phases end."],
            |d, _| on(d, When::Attacks, vec![], vec![Effect::LaneLpD(bolt_core::LpDEffect::AddRedUntilEndOfTurn)]),
        ),
        "Nightmare Lash" => s(&["Equipped creature gets +1/+1 for each Swamp you control.", "Equip—Pay 3 life."], |d, _| {
            attached(d, false, 1, 1, Keywords::NONE);
            scaled(d, Scale::PerYouControlSubtype("Swamp"));
            let n = activated(d, "", false, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }]);
            d.activated[n].sorcery = true;
            d.activated[n].life = 3;
        }),
        "Sinister Monolith" => s(
            &[
                "At the beginning of combat on your turn, each opponent loses 1 life and you gain 1 life.",
                "{T}, Pay 2 life, Sacrifice this artifact: Draw two cards. Activate only as a sorcery.",
            ],
            |d, _| {
                let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, Effect::GainLife { who: Who::You, n: 1 }];
                on(d, When::BeginCombatYourTurn, vec![], drain);
                let n = activated(d, "", true, vec![], vec![draw(2)]);
                d.activated[n].life = 2;
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        "Towering Viewpoint" => s(&["Leap of Faith — {3}: Target creature gains flying until end of turn."], |d, _| {
            activated(d, "{3}", false, vec![CREATURE], vec![grant(0, Keywords::FLYING)]);
        }),
        "Tome of the Guildpact" => s(
            &["Whenever you cast a multicolored spell, draw a card.", "{T}: Add one mana of any color."],
            |d, _| {
                on(d, When::YouCastMulticolored, vec![], vec![draw(1)]);
                d.mana = Some(ManaSource::of(&Color::ALL));
            },
        ),
        "Void Snare" => s(&["Return target nonland permanent to its owner's hand."], |d, _| {
            spell(d, vec![OPP_NONLAND.controlled_by(Controller::Any)], vec![Effect::Bounce(0)]);
        }),
        "Dissipate" => s(
            &["Counter target spell. If that spell is countered this way, exile it instead of putting it into its owner's graveyard."],
            |d, _| spell(d, vec![SPELL], vec![Effect::CounterExile(0)]),
        ),
        // "Choose two —": one mode for each pair, in printed order (as Incendiary Command's).
        "Return from the Wilds" => s(
            &[
                "Choose two —",
                "• Search your library for a basic land card, put it onto the battlefield tapped, then shuffle.",
                "• Create a 1/1 white Human creature token.",
                "• Create a Food token.",
            ],
            |d, t| {
                let land = search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true });
                let parts = [land, one(t.grown("human_1_1_white")), one(t.food)];
                let pair = |a: usize, b: usize| Ability::new(vec![], vec![parts[a], parts[b]]);
                modes(d, vec![pair(0, 1), pair(0, 2), pair(1, 2)]);
            },
        ),
        "Citizen V, Helmut Zemo" => s(&["Whenever you gain life, put a +1/+1 counter on each Villain you control."], |d, _| {
            on(d, When::YouGainLife, vec![], vec![Effect::CountersOnYourSubtype("Villain")]);
        }),
        "Norn's Wellspring" => s(
            &[
                "Whenever a creature you control dies, scry 1 and put an oil counter on this artifact.",
                "{1}, {T}, Remove two oil counters from this artifact: Draw a card.",
            ],
            |d, _| {
                // Oil counters are this card's own kind of counter (`Object::kind_counters`).
                on(d, When::CreatureYouControlDies, vec![], vec![Effect::Scry { n: 1 }, Effect::KindCounterSelf(1)]);
                let n = activated(d, "{1}", true, vec![], vec![draw(1)]);
                d.activated[n].remove_kind_counters = 2;
            },
        ),
        "Go Blank" => s(&["Target player discards two cards. Then exile that player's graveyard."], |d, _| {
            let who = Who::TargetPlayer(0);
            spell(d, vec![Filter::PLAYER], vec![Effect::Discard { who, n: 2 }, Effect::ExileGraveyard { who }]);
        }),
        "Malcolm, the Eyes" => s(&["Whenever you cast your second spell each turn, investigate."], |d, t| {
            on(d, When::YouCastSecondSpell, vec![], vec![Effect::Investigate { def: t.clue, n: 1 }]);
        }),
        "Spider Food" => s(
            &["Destroy up to one target artifact, enchantment, or creature with flying. Create a Food token."],
            |d, t| {
                let f = Filter { creature_needs_flying: true, ..ART_ENCH };
                d.spell = Some(up_to(vec![f], vec![Effect::Destroy(0), one(t.food)]));
            },
        ),
        "Saproling Migration" => s(
            &["Kicker {4}", "Create two 1/1 green Saproling creature tokens. If this spell was kicked, create four of those tokens instead."],
            |d, t| {
                let sap = t.saproling;
                d.kicker = ManaCost::parse("{4}");
                spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: sap, n: 2 }]);
                d.kicked_spell = Some(Ability::new(vec![], vec![Effect::CreateToken { who: Who::You, def: sap, n: 4 }]));
            },
        ),
        "Sturmgeist" => s(
            &[
                "Sturmgeist's power and toughness are each equal to the number of cards in your hand.",
                "Whenever this creature deals combat damage to a player, draw a card.",
            ],
            |d, _| {
                d.pt_hand_size = true;
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![draw(1)]);
            },
        ),
        "Grizzly Fate" => s(
            &[
                "Create two 2/2 green Bear creature tokens.",
                "Threshold — Create four 2/2 green Bear creature tokens instead if there are seven or more cards in your graveyard.",
                "Flashback {5}{G}{G}",
            ],
            |d, t| {
                // As Cabal Ritual's: two, then two more with threshold.
                let two = Effect::CreateToken { who: Who::You, def: t.bear, n: 2 };
                let mut a = Ability::new(vec![], vec![two, Effect::StopUnlessCondition, two]);
                a.condition = Some(Condition::Threshold);
                d.spell = Some(a);
                d.flashback = ManaCost::parse("{5}{G}{G}");
            },
        ),
        "Scrapyard Recombiner" => s(
            &["Modular 2", "{T}, Sacrifice an artifact: Search your library for a Construct card, reveal it, put it into your hand, then shuffle."],
            |d, _| {
                modular(d, 2);
                let n = activated(d, "", true, vec![], vec![search(SearchFor::Subtype("Construct"), SearchTo::Hand)]);
                d.activated[n].sacrifice_artifact = true;
            },
        ),
        "Refuse to Yield" => s(&["Target creature gets +2/+7 until end of turn. Untap it."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 2, 7), Effect::UntapTarget(0)]);
        }),
        "Luke Cage, Hero for Hire" => s(&["At the beginning of combat on your turn, create a Treasure token."], |d, t| {
            on(d, When::BeginCombatYourTurn, vec![], vec![one(t.treasure)]);
        }),
        "Boomerang" => s(&["Return target permanent to its owner's hand."], |d, _| {
            let any = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, ..Filter::ANY };
            spell(d, vec![any], vec![Effect::Bounce(0)]);
        }),
        "Rush of Vitality" => s(&["Target creature gets +1/+0 and gains lifelink and indestructible until end of turn."], |d, _| {
            spell(d, vec![CREATURE], vec![pump(0, 1, 0), grant(0, Keywords::LIFELINK.with(Keywords::INDESTRUCTIBLE))]);
        }),
        "Wall of Tanglecord" => s(&["{G}: This creature gains reach until end of turn."], |d, _| {
            activated(d, "{G}", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::REACH }]);
        }),
        "Salvager of Secrets" => s(
            &["When this creature enters, return target instant or sorcery card from your graveyard to your hand."],
            |d, _| {
                let card = Filter { instant_or_sorcery: true, ..graveyard_cards(false, Controller::You) };
                on(d, When::Enters, vec![card], vec![Effect::Bounce(0)]);
            },
        ),
        "Savage Punch" => s(
            &[
                "Target creature you control fights target creature you don't control.",
                "Ferocious — The creature you control gets +2/+2 until end of turn before it fights if you control a creature with power 4 or greater.",
            ],
            |d, _| {
                let four = W3cBCond::Holds(Condition::ControlPowerAtLeast(4));
                let ferocious = Effect::LaneW3cB(W3cBEffect::If { cond: Box::leak(Box::new(four)), then: vec![pump(0, 2, 2)].leak(), otherwise: &[] });
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![ferocious, Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        "Blood Fountain" => s(
            &[
                "When this artifact enters, create a Blood token.",
                "{3}{B}, {T}, Sacrifice this artifact: Return up to two target creature cards from your graveyard to your hand.",
            ],
            |d, t| {
                on(d, When::Enters, vec![], vec![one(t.blood)]);
                let card = graveyard_cards(true, Controller::You);
                let n = activated(d, "{3}{B}", true, vec![card, card], vec![Effect::Bounce(0), Effect::Bounce(1)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].ability.min_targets = Some(0);
            },
        ),
        "Shao Jun" => s(
            &[
                "Leap Strike — During your turn, Shao Jun has flying and first strike.",
                "Rope Dart — Tap two untapped artifacts you control: Shao Jun deals 1 damage to each opponent.",
            ],
            |d, _| {
                static_on(d, Scope::This, true, Keywords::FLYING.with(Keywords::FIRST_STRIKE));
                let n = activated(d, "", false, vec![], vec![damage(1, Recipient::EachOpponent)]);
                d.activated[n].tap_named_permanent = Some(Filter { controller: Controller::You, ..ARTIFACT });
                d.activated[n].tap_named_count = 2;
            },
        ),
        "Mist-Syndicate Naga" => s(
            &["Ninjutsu {2}{U}", "Whenever this creature deals combat damage to a player, create a token that's a copy of this creature."],
            |d, _| {
                ninjutsu(d, "{2}{U}");
                let copy = Effect::CopyToken { slot: None, haste_and_sacrifice: false, extra_subtype: None };
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![copy]);
            },
        ),
        "Manhole Cover" => s(
            &["When this artifact enters, target creature gains indestructible until end of turn.", "{2}, Sacrifice this artifact: Target player draws a card."],
            |d, _| {
                on(d, When::Enters, vec![CREATURE], vec![grant(0, Keywords::INDESTRUCTIBLE)]);
                let n = activated(d, "{2}", false, vec![Filter::PLAYER], vec![Effect::Draw { who: Who::TargetPlayer(0), n: 1 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Daily Bugle Newspaper" => s(&["{2}, {T}: Draw a card, then discard a card. Create a Treasure token."], |d, t| {
            activated(d, "{2}", true, vec![], vec![draw(1), discard(1), one(t.treasure)]);
        }),
        "Gideon's Lawkeeper" => s(&["{W}, {T}: Tap target creature."], |d, _| {
            activated(d, "{W}", true, vec![CREATURE], vec![Effect::Tap(0)]);
        }),
        "Lingering Tormentor" => s(&["Persist"], |d, _| {
            on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        "Vadmir, New Blood" => s(
            &[
                "Whenever you commit a crime, put a +1/+1 counter on Vadmir. This ability triggers only once each turn.",
                "As long as Vadmir has four or more +1/+1 counters on it, it has menace and lifelink.",
            ],
            |d, _| {
                on(d, When::LpPYouCommitCrimeOnceEachTurn, vec![], vec![Effect::CountersSelf { n: 1 }]);
                static_on(d, Scope::This, false, Keywords::MENACE.with(Keywords::LIFELINK));
                d.statics.last_mut().expect("just added").condition = Some(StaticCondition::CountersAtLeast(4));
            },
        ),
        "Galadhrim Brigade" => s(&["Squad {1}{G}", "Other Elves you control get +1/+1."], |d, _| {
            squad(d, "{1}{G}");
            lord(d, "Elf");
        }),
        "Silent Departure" => s(&["Return target creature to its owner's hand.", "Flashback {4}{U}"], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Bounce(0)]);
            d.flashback = ManaCost::parse("{4}{U}");
        }),
        "Mark of Mutiny" => s(
            &["Gain control of target creature until end of turn. Put a +1/+1 counter on it and untap it. That creature gains haste until end of turn."],
            |d, _| {
                let steal = vec![
                    Effect::GainControlUntilEot(0),
                    Effect::Counters { slot: 0, n: 1 },
                    Effect::UntapTarget(0),
                    grant(0, Keywords::HASTE),
                ];
                spell(d, vec![CREATURE], steal);
            },
        ),
        "Strength in Numbers" => s(
            &["Until end of turn, target creature gains trample and gets +X/+X, where X is the number of attacking creatures."],
            |d, _| {
                let attackers = W3cACount::Permanents(W3cAWho::Everyone, W3cAWhat { attacking: true, ..W3cAWhat::CREATURE });
                let pump = W3cAEffect::Run(attackers, W3cADo::Pump { on: W3cAOn::Slot(0), power: 1, toughness: 1 });
                spell(d, vec![CREATURE], vec![grant(0, Keywords::TRAMPLE), pump.effect()]);
            },
        ),
        "Helm of the Gods" => s(&["Equipped creature gets +1/+1 for each enchantment you control.", "Equip {1}"], |d, _| {
            attached(d, false, 1, 1, Keywords::NONE);
            scaled(d, Scale::PerEnchantmentYouControl);
            equip(d, "{1}");
        }),
        "Pointed Discussion" => s(&["You draw two cards, lose 2 life, then create a Blood token."], |d, t| {
            spell(d, vec![], vec![draw(2), Effect::LoseLife { who: Who::You, n: 2 }, one(t.blood)]);
        }),
        "Infuse with Vitality" => s(
            &[
                "Until end of turn, target creature gains deathtouch and \"When this creature dies, return it to the battlefield tapped under its owner's control.\"",
                "You gain 2 life.",
            ],
            |d, _| {
                // The granted trigger as Pain 101's.
                let gain = Effect::GainLife { who: Who::You, n: 2 };
                spell(d, vec![CREATURE], vec![grant(0, Keywords::DEATHTOUCH), Effect::GrantDiesTrigger { slot: 0, trigger: 0 }, gain]);
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![Effect::ReturnTapped(0)]);
            },
        ),
        _ => None,
    }
}

pub const W5_U_SCRIPTED: &[&str] = &[
    "Sokka's Charge",
    "Wild Guess",
    "Lullmage Mentor",
    "Goblin Assault Team",
    "Miasmic Mummy",
    "Celestial Unicorn",
    "Goblin Boom Keg",
    "Allied Teamwork",
    "Sneaking Guide",
    "Arcbound Crusher",
    "Scout the Borders",
    "Fountainport Bell",
    "Inferno",
    "Katara, Heroic Healer",
    "Leather Armor",
    "Mind Rot",
    "Lightning Spear",
    "Samut's Sprint",
    "Furnace of Rath",
    "Jeskai Barricade",
    "Fogwell's Gym",
    "Fountain of Youth",
    "Freeze in Place",
    "Burrowguard Mentor",
    "Granite Grip",
    "Rotting Rats",
    "Guildpact Informant",
    "Seal from Existence",
    "Barkform Harvester",
    "Grafted Wargear",
    "Slimefoot, the Stowaway",
    "Brave-Kin Duo",
    "Triplicate Spirits",
    "Botanical Plaza",
    "Bumbleflower's Sharepot",
    "Rampaging Ceratops",
    "Regal Bunnicorn",
    "Sunshower Druid",
    "Cradle of the Accursed",
    "Undying Rage",
    "Balduvian Rage",
    "Captain's Claws",
    "Cleansing Wildfire",
    "Eye of Vecna",
    "Deadly Derision",
    "Moonblade Shinobi",
    "Trapped in the Screen",
    "Psychic Strike",
    "Hero of Goma Fada",
    "Angelic Exaltation",
    "Black Panther, Claws of Bast",
    "Arterial Flow",
    "Over the Edge",
    "Mizzium Skin",
    "Deathspore Thallid",
    "Hell's Caretaker",
    "Electrickery",
    "Funeral Rites",
    "Altanak, the Thrice-Called",
    "Grasping Dunes",
    "Honored Heirloom",
    "Tuktuk Rubblefort",
    "Proud Pack-Rhino",
    "Darkblast",
    "Brazen Collector",
    "Nightmare Lash",
    "Sinister Monolith",
    "Towering Viewpoint",
    "Tome of the Guildpact",
    "Void Snare",
    "Dissipate",
    "Return from the Wilds",
    "Citizen V, Helmut Zemo",
    "Norn's Wellspring",
    "Go Blank",
    "Malcolm, the Eyes",
    "Spider Food",
    "Saproling Migration",
    "Sturmgeist",
    "Grizzly Fate",
    "Scrapyard Recombiner",
    "Refuse to Yield",
    "Luke Cage, Hero for Hire",
    "Boomerang",
    "Rush of Vitality",
    "Wall of Tanglecord",
    "Salvager of Secrets",
    "Savage Punch",
    "Blood Fountain",
    "Shao Jun",
    "Mist-Syndicate Naga",
    "Manhole Cover",
    "Daily Bugle Newspaper",
    "Gideon's Lawkeeper",
    "Lingering Tormentor",
    "Vadmir, New Blood",
    "Galadhrim Brigade",
    "Silent Departure",
    "Mark of Mutiny",
    "Strength in Numbers",
    "Helm of the Gods",
    "Pointed Discussion",
    "Infuse with Vitality",
];
