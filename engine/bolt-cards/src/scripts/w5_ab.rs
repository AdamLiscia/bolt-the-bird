//! Cards push 5, lane AB: the next most-used Commander cards (pool round 5), card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w5_ab.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::game::w3c_a::{
    W3cACount as N, W3cADo as Do, W3cAEffect, W3cAOn as On, W3cAStat as Stat, W3cATo as To, W3cAWhat as What,
    W3cAWho as W,
};
use bolt_core::{LpClEffect, LpPbEffect, SubsystemEffect};

/// Count on resolution, then do it (lane w3_c_a).
fn run(n: N, what: Do) -> Effect {
    W3cAEffect::Run(n, what).effect()
}

/// "[scope] get +power/+toughness for each ...", continuously (as w3_c_a's).
fn per(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, n: N) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.scale) = (power, toughness, Some(n.scale()));
}

/// "Ninjutsu {cost}", as Ink-Eyes'.
fn ninjutsu(d: &mut CardDef, cost: &str) {
    let n = activated(
        d,
        cost,
        false,
        vec![],
        vec![Effect::LaneLpCl(LpClEffect::Ninjutsu)],
    );
    d.activated[n].lpcl_ninjutsu = true;
}

/// "{cost}, {T}, Sacrifice this [permanent]: [effects]".
fn tap_sac(d: &mut CardDef, cost: &str, targets: Vec<Filter>, effects: Vec<Effect>) {
    let n = activated(d, cost, true, targets, effects);
    d.activated[n].sacrifice_self = true;
}

/// "Plot {cost}", as Railway Brawler's.
fn plot(d: &mut CardDef, cost: &str) {
    let n = activated(d, cost, false, vec![], vec![]);
    d.activated[n].plot = true;
    d.activated[n].sorcery = true;
}

const ARTIFACT_CREATURE_OR_LAND: Filter = Filter {
    artifacts: true,
    lands: true,
    ..CREATURE
};

const ENCHANTMENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    enchantments: true,
    ..Filter::ANY
};

/// "target nonland permanent": anyone's.
const NONLAND: Filter = OPP_NONLAND.controlled_by(Controller::Any);

fn opponent() -> Filter {
    Filter::PLAYER.controlled_by(Controller::Opponent)
}

fn enchant_creature(d: &mut CardDef) {
    d.aura = true;
    d.spell = Some(Ability::new(vec![CREATURE], vec![]));
}

/// A card in your graveyard, narrowed by `f`.
fn card_of(f: impl Fn(&mut Filter)) -> Filter {
    let mut c = graveyard_cards(false, Controller::You);
    f(&mut c);
    c
}

/// "Choose one or both —" between two targeted returns, as Soul Manipulation.
fn one_or_both(d: &mut CardDef, a: Filter, b: Filter) {
    modes(
        d,
        vec![
            Ability::new(vec![a], vec![Effect::Bounce(0)]),
            Ability::new(vec![b], vec![Effect::Bounce(0)]),
            Ability::new(vec![a, b], vec![Effect::Bounce(0), Effect::Bounce(1)]),
        ],
    );
}

/// "Madness {cost}", as Malevolent Whispers.
fn madness(d: &mut CardDef, cost: &str) {
    d.mana_ext.madness = Some(ManaCost::parse(cost).expect("cost"));
    on(d, When::MadnessExiled, vec![], vec![Effect::MadnessCastWindow]);
}

/// "Cipher", as Writ of Return: the spell's last effect, plus the encoded creature's trigger.
fn cipher(d: &mut CardDef) {
    if let Some(s) = d.spell.as_mut() {
        s.effects.push(Effect::LaneLpPb(LpPbEffect::Cipher));
    }
    on(
        d,
        When::LpPbEncodedCreatureHit,
        vec![],
        vec![Effect::LaneLpPb(LpPbEffect::CastCipherCopy)],
    );
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Kyoshi Battle Fan's static and Lightning Greaves' equip.
        "Shuko" => s(&["Equipped creature gets +1/+0.", "Equip {0}"], |d, _| {
            attached(d, false, 1, 0, Keywords::NONE);
            equip(d, "{0}");
        }),
        // As Monk Realist and Kiri-Onna.
        "Nikko-Onna" => s(
            &[
                "When this creature enters, destroy target enchantment.",
                "Whenever you cast a Spirit or Arcane spell, you may return this creature to its owner's hand.",
            ],
            |d, _| {
                on(d, When::Enters, vec![ENCHANTMENT], vec![Effect::Destroy(0)]);
                may(d, When::YouCastSubtype("Spirit"), vec![], vec![Effect::BounceSelf]);
                may(d, When::YouCastSubtype("Arcane"), vec![], vec![Effect::BounceSelf]);
            },
        ),
        // As Qasali Pridemage.
        "Akrasan Squire" => s(&["Exalted"], |d, _| {
            on(d, When::YouAttack, vec![], vec![Effect::Exalted]);
        }),
        // As Eject's bounce, with Commit // Memory's aftermath and Armus's targeted discard.
        "Consign // Oblivion" => s(
            &[
                "Return target nonland permanent to its owner's hand.",
                "Split: Aftermath",
                "Split: Target opponent discards two cards.",
            ],
            |d, _| {
                spell(d, vec![NONLAND], vec![Effect::Bounce(0)]);
                let discard = Effect::Discard { who: Who::TargetPlayer(0), n: 2 };
                omen(d, Ability::new(vec![opponent()], vec![discard]));
                d.aftermath = true;
            },
        ),
        // As Regrowth's return and Writ of Return's cipher.
        "Midnight Recovery" => s(&["Return target creature card from your graveyard to your hand.", "Cipher"], |d, _| {
            spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0)]);
            cipher(d);
        }),
        "Season of Renewal" => s(
            &[
                "Choose one or both \u{2014}",
                "\u{2022} Return target creature card from your graveyard to your hand.",
                "\u{2022} Return target enchantment card from your graveyard to your hand.",
            ],
            |d, _| {
                let ench = card_of(|c| c.enchantment_cards = true);
                one_or_both(d, graveyard_cards(true, Controller::You), ench);
            },
        ),
        // As Cetacean Ops.
        "Spellgorger Weird" => s(&["Whenever you cast a noncreature spell, put a +1/+1 counter on this creature."], |d, _| {
            on(d, When::YouCastNoncreature, vec![], vec![Effect::CountersSelf { n: 1 }]);
        }),
        // As Scatter the Seeds.
        "Spore Swarm" => s(&["Create three 1/1 green Saproling creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.saproling, n: 3 }]);
        }),
        "Lost Leonin" => s(&["Infect"], |d, _| {
            d.infect = true;
        }),
        // As Impulsive Pilferer.
        "Jewel-Eyed Cobra" => s(&["When this creature dies, create a Treasure token."], |d, t| {
            on(d, When::Dies, vec![], vec![Effect::CreateToken { who: Who::You, def: t.treasure, n: 1 }]);
        }),
        // As Coral Sword, with Skateboard's static.
        "Hidden Footblade" => s(
            &[
                "When this Equipment enters, attach it to target creature you control. That creature gains first strike until end of turn.",
                "Equipped creature gets +1/+0 and has haste.",
                "Equip {2}",
            ],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::FIRST_STRIKE };
                on(d, When::Enters, vec![YOUR_CREATURE], vec![Effect::Attach { slot: 0 }, grant]);
                attached(d, false, 1, 0, Keywords::HASTE);
                equip(d, "{2}");
            },
        ),
        // As Skyclave Shade's kicker and Invisible Stalker.
        "Aether Figment" => s(
            &[
                "Kicker {3}",
                "If this creature was kicked, it enters with two +1/+1 counters on it.",
                "This creature can't be blocked.",
            ],
            |d, _| {
                d.kicker = ManaCost::parse("{3}");
                d.enters_counters = Some((2, Condition::Kicked));
                static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
            },
        ),
        "Imposing Sovereign" => s(&["Creatures your opponents control enter tapped."], |d, _| {
            d.opponents_creatures_enter_tapped = true;
        }),
        "Phantom Warrior" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Archivist" => s(&["{T}: Draw a card."], |d, _| {
            activated(d, "", true, vec![], vec![draw(1)]);
        }),
        "Insatiable Gorgers" => s(&["This creature attacks each combat if able.", "Madness {3}{R}"], |d, _| {
            d.must_attack = true;
            madness(d, "{3}{R}");
        }),
        "Recollect" => s(&["Return target card from your graveyard to your hand."], |d, _| {
            spell(d, vec![graveyard_cards(false, Controller::You)], vec![Effect::Bounce(0)]);
        }),
        "Swift Response" => s(&["Destroy target tapped creature."], |d, _| {
            spell(d, vec![Filter { tapped_only: true, ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        // As Starlight Snare.
        "Claustrophobia" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature.",
                "Enchanted creature doesn't untap during its controller's untap step.",
            ],
            |d, _| {
                enchant_creature(d);
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.enchanted_doesnt_untap = true;
            },
        ),
        "Last Thoughts" => s(&["Draw a card.", "Cipher"], |d, _| {
            spell(d, vec![], vec![draw(1)]);
            cipher(d);
        }),
        // As Treasure Cruise's delve and Spectral Denial's counter.
        "Logic Knot" => s(&["Delve", "Counter target spell unless its controller pays {X}."], |d, _| {
            d.mana_ext.delve = true;
            spell(d, vec![SPELL], vec![Effect::CounterUnlessPaysX(0)]);
        }),
        "Remember the Fallen" => s(
            &[
                "Choose one or both \u{2014}",
                "\u{2022} Return target creature card from your graveyard to your hand.",
                "\u{2022} Return target artifact card from your graveyard to your hand.",
            ],
            |d, _| {
                let art = card_of(|c| c.artifact_cards = true);
                one_or_both(d, graveyard_cards(true, Controller::You), art);
            },
        ),
        // As Galvanic Iteration, without flashback.
        "Doublecast" => s(
            &["When you next cast an instant or sorcery spell this turn, copy that spell. You may choose new targets for the copy."],
            |d, _| {
                on(d, When::Never, vec![], vec![Effect::CopySpellNewTargets]);
                spell(d, vec![], vec![Effect::CopyNextInstantOrSorceryThisTurn(0)]);
            },
        ),
        // As Scatter the Seeds' convoke and Darkness.
        "Pause for Reflection" => s(&["Convoke", "Prevent all combat damage that would be dealt this turn."], |d, _| {
            d.mana_ext.convoke = true;
            spell(d, vec![], vec![Effect::PreventAllCombatDamageThisTurn]);
        }),
        // As Relic Golem's.
        "Millstone" => s(&["{2}, {T}: Target player mills two cards."], |d, _| {
            activated(d, "{2}", true, vec![Filter::PLAYER], vec![Effect::Mill { who: Who::TargetPlayer(0), n: 2 }]);
        }),
        "Fortuitous Find" => s(
            &[
                "Choose one or both \u{2014}",
                "\u{2022} Return target artifact card from your graveyard to your hand.",
                "\u{2022} Return target creature card from your graveyard to your hand.",
            ],
            |d, _| {
                let art = card_of(|c| c.artifact_cards = true);
                one_or_both(d, art, graveyard_cards(true, Controller::You));
            },
        ),
        // As Felling Blow and Roxxon Brutes' landcycling.
        "Colossal Collision" => s(
            &[
                "Put a +1/+1 counter on target creature you control. Then that creature deals damage equal to its power to target creature an opponent controls.",
                "Basic landcycling {2}",
            ],
            |d, _| {
                let effects = vec![Effect::Counters { slot: 0, n: 1 }, Effect::Bite { from: 0, to: 1 }];
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], effects);
                let n = activated(d, "{2}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
                d.activated[n].from_hand_discard = true;
            },
        ),
        // As Expedite.
        "Accelerate" => s(&["Target creature gains haste until end of turn.", "Draw a card."], |d, _| {
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::HASTE }, draw(1)]);
        }),
        // As Offer Immortality.
        "Battle-Rage Blessing" => s(&["Target creature gains deathtouch and indestructible until end of turn."], |d, _| {
            let k = Keywords::DEATHTOUCH.with(Keywords::INDESTRUCTIBLE);
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: k }]);
        }),
        // As Worn Powerstone, Tea, Earl Grey, Hot and Letter of Acceptance.
        "Spare Supplies" => s(
            &["This artifact enters tapped.", "When this artifact enters, draw a card.", "{2}, {T}, Sacrifice this artifact: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                on(d, When::Enters, vec![], vec![draw(1)]);
                let n = activated(d, "{2}", true, vec![], vec![draw(1)]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As Reverse Engineer's improvise; hexproof from the keywords.
        "Bastion Inventor" => s(&["Improvise"], |d, _| {
            d.mana_ext.improvise = true;
        }),
        // As Krosan Warchief's.
        "Black Poplar Shaman" => s(&["{2}{B}: Regenerate target Treefolk."], |d, _| {
            let treefolk = Filter { subtype: Some("Treefolk"), ..CREATURE };
            activated(d, "{2}{B}", false, vec![treefolk], vec![Effect::Regenerate(0)]);
        }),
        "Skywhaler's Shot" => s(&["Destroy target creature with power 3 or greater. Scry 1."], |d, _| {
            let big = Filter { creature_min_power: Some(3), ..CREATURE };
            spell(d, vec![big], vec![Effect::Destroy(0), Effect::Scry { n: 1 }]);
        }),
        // As Grim Guardian.
        "Thoughtrender Lamia" => s(
            &["Constellation \u{2014} Whenever this creature or another enchantment you control enters, each opponent discards a card."],
            |d, _| on(d, When::EnchantmentYouControlEnters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]),
        ),
        // As Rakshasa's Bargain, three cards.
        "Dark Bargain" => s(
            &["Look at the top three cards of your library. Put two of them into your hand and the other into your graveyard. Dark Bargain deals 2 damage to you."],
            |d, _| {
                let look = Effect::LookAtTop { n: 3, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeTwo };
                spell(d, vec![], vec![look, damage(2, Recipient::You)]);
            },
        ),
        // As Intimidation Campaign's trigger, with a MayPay.
        "Marchesa, Dealer of Death" => s(
            &["Whenever you commit a crime, you may pay {1}. If you do, look at the top two cards of your library. Put one of them into your hand and the other into your graveyard."],
            |d, _| {
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                let look = Effect::LookAtTop { n: 2, pick: Pick::Any, chosen_to: LookTo::Hand, rest_to: LookRest::GraveyardTakeOne };
                on(d, When::YouCommitCrime, vec![], vec![pay, look]);
            },
        ),
        // Double strike from the keywords.
        "Blade-Blizzard Kitsune" => s(&["Ninjutsu {3}{W}"], |d, _| ninjutsu(d, "{3}{W}")),
        "Terminal Moraine" => s(
            &["{T}: Add {C}.", "{2}, {T}, Sacrifice this land: Search your library for a basic land card, put that card onto the battlefield tapped, then shuffle."],
            |d, _| {
                d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
                tap_sac(d, "{2}", vec![], vec![search(SearchFor::BasicLand, SearchTo::Battlefield { tapped: true })]);
            },
        ),
        // As Seascape Aerialist's trigger (this one or another Ally).
        "Kazandu Blademaster" => s(
            &["Whenever this creature or another Ally you control enters, you may put a +1/+1 counter on this creature."],
            |d, _| may(d, When::SubtypeYouControlEnters("Ally"), vec![], vec![Effect::CountersSelf { n: 1 }]),
        ),
        // As End-Raze Forerunners.
        "Earthshaker Giant" => s(
            &["When this creature enters, other creatures you control get +3/+3 and gain trample until end of turn."],
            |d, _| on(d, When::Enters, vec![], vec![Effect::PumpOthersAndGrant { power: 3, toughness: 3, keywords: Keywords::TRAMPLE }]),
        ),
        // Yours, then not yours: the slots can't overlap.
        "Nature's Way" => s(
            &["Target creature you control gains vigilance and trample until end of turn. It deals damage equal to its power to target creature you don't control."],
            |d, _| {
                let grant = Effect::Grant { slot: 0, keywords: Keywords::VIGILANCE.with(Keywords::TRAMPLE) };
                spell(d, vec![YOUR_CREATURE, OPP_CREATURE], vec![grant, Effect::Bite { from: 0, to: 1 }]);
            },
        ),
        // As Sosuke, Son of Seshiro's lord.
        "Kobold Taskmaster" => s(&["Other Kobold creatures you control get +1/+0."], |d, _| {
            lord(d, "Kobold");
            d.statics.last_mut().expect("just added").toughness = 0;
        }),
        // As Hero of Iroas and Cathars' Crusade.
        "Phalanx Leader" => s(
            &["Heroic \u{2014} Whenever you cast a spell that targets this creature, put a +1/+1 counter on each creature you control."],
            |d, _| on(d, When::YouCastSpellTargetingThis, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }]),
        ),
        "Executioner's Hood" => s(&["Equipped creature has intimidate.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::INTIMIDATE);
            equip(d, "{2}");
        }),
        "Bladed Pinions" => s(&["Equipped creature has flying and first strike.", "Equip {2}"], |d, _| {
            attached(d, false, 0, 0, Keywords::FLYING.with(Keywords::FIRST_STRIKE));
            equip(d, "{2}");
        }),
        "Protective Bubble" => s(&["Enchant creature", "Enchanted creature can't be blocked and has shroud."], |d, _| {
            enchant_creature(d);
            attached(d, false, 0, 0, Keywords::UNBLOCKABLE.with(Keywords::SHROUD));
        }),
        // As Merfolk Skydiver's proliferate.
        "Copper Longlegs" => s(&["{1}{G}, Sacrifice this creature: Proliferate."], |d, _| {
            let n = activated(d, "{1}{G}", false, vec![], vec![Effect::Proliferate]);
            d.activated[n].sacrifice_self = true;
        }),
        // Yours with a counter vs an opponent's: the slots can't overlap.
        "Mutant's Prey" => s(
            &["Target creature you control with a +1/+1 counter on it fights target creature an opponent controls."],
            |d, _| {
                let yours = Filter { plus_counter: true, ..YOUR_CREATURE };
                spell(d, vec![yours, OPP_CREATURE], vec![Effect::FightBetween { a: 0, b: 1 }]);
            },
        ),
        // As Starscape Cleric's offspring and Utrom Scientists.
        "Splash Lasher" => s(
            &["Offspring {1}{U}", "When this creature enters, tap up to one target creature and put a stun counter on it."],
            |d, _| {
                d.offspring = ManaCost::parse("{1}{U}");
                d.triggers.push(Trigger { when: When::Enters, ability: up_to(vec![CREATURE], vec![Effect::TapAndStun(0)]) });
            },
        ),
        "Daughter of the Deep" => s(
            &["Whenever you draw your second card each turn, create a 1/1 blue Merfolk creature token.", "{U}, {T}: Target Merfolk can't be blocked this turn."],
            |d, t| {
                on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("merfolk_1_1_blue"), n: 1 }]);
                let merfolk = Filter { subtype: Some("Merfolk"), ..CREATURE };
                activated(d, "{U}", true, vec![merfolk], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }]);
            },
        ),
        // Firebending as Zhao, Ruthless Admiral's.
        "Loyal Fire Sage" => s(&["Firebending 1", "{5}: Create a 1/1 white Ally creature token."], |d, t| {
            on(d, When::Attacks, vec![], vec![Effect::AddMana { color: Color::Red, n: 1 }]);
            activated(d, "{5}", false, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("ally_1_1_white"), n: 1 }]);
        }),
        "Hive Stirrings" => s(&["Create two 1/1 colorless Sliver creature tokens."], |d, t| {
            spell(d, vec![], vec![Effect::CreateToken { who: Who::You, def: t.grown("sliver_1_1_colorless"), n: 2 }]);
        }),
        "Mad Ratter" => s(&["Whenever you draw your second card each turn, create two 1/1 black Rat creature tokens."], |d, t| {
            on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.rat, n: 2 }]);
        }),
        // Same-filter slots can't take the same creature; investigate as Root Out.
        "Expose Evil" => s(&["Tap up to two target creatures.", "Investigate."], |d, t| {
            let effects = vec![Effect::Tap(0), Effect::Tap(1), Effect::Investigate { def: t.clue, n: 1 }];
            d.spell = Some(up_to(vec![CREATURE, CREATURE], effects));
        }),
        "Dauthi Trapper" => s(&["{T}: Target creature gains shadow until end of turn."], |d, _| {
            activated(d, "", true, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::SHADOW }]);
        }),
        // As Empyrial Plate.
        "Empyrial Armor" => s(&["Enchant creature", "Enchanted creature gets +1/+1 for each card in your hand."], |d, _| {
            enchant_creature(d);
            per(d, Scope::Attached, 1, 1, N::Hand(W::You));
        }),
        // One stun counter on each of two different creatures.
        "Out Cold" => s(
            &["This spell can't be countered.", "Tap up to two target creatures and put a stun counter on each of them. Investigate."],
            |d, t| {
                d.uncounterable = true;
                let effects = vec![Effect::TapAndStun(0), Effect::TapAndStun(1), Effect::Investigate { def: t.clue, n: 1 }];
                d.spell = Some(up_to(vec![CREATURE, CREATURE], effects));
            },
        ),
        "Archaeomender" => s(&["When this creature enters, return target artifact card from your graveyard to your hand."], |d, _| {
            on(d, When::Enters, vec![card_of(|c| c.artifact_cards = true)], vec![Effect::Bounce(0)]);
        }),
        "Jayemdae Tome" => s(&["{4}, {T}: Draw a card."], |d, _| {
            activated(d, "{4}", true, vec![], vec![draw(1)]);
        }),
        "Tramway Station" => s(
            &["This land enters tapped.", "{T}: Add {B} or {R}.", "{2}{B}{R}, {T}, Sacrifice this land: Draw a card."],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Black, Color::Red]));
                tap_sac(d, "{2}{B}{R}", vec![], vec![draw(1)]);
            },
        ),
        "Azorius Cluestone" => s(&["{T}: Add {W} or {U}.", "{W}{U}, {T}, Sacrifice this artifact: Draw a card."], |d, _| {
            d.mana = Some(ManaSource::of(&[Color::White, Color::Blue]));
            tap_sac(d, "{W}{U}", vec![], vec![draw(1)]);
        }),
        // As Flickering Ward's return.
        "Conviction" => s(&["Enchant creature", "Enchanted creature gets +1/+3.", "{W}: Return this Aura to its owner's hand."], |d, _| {
            enchant_creature(d);
            attached(d, false, 1, 3, Keywords::NONE);
            activated(d, "{W}", false, vec![], vec![Effect::BounceSelf]);
        }),
        "Shimmering Wings" => s(&["Enchant creature", "Enchanted creature has flying.", "{U}: Return this Aura to its owner's hand."], |d, _| {
            enchant_creature(d);
            attached(d, false, 0, 0, Keywords::FLYING);
            activated(d, "{U}", false, vec![], vec![Effect::BounceSelf]);
        }),
        // The reveal isn't modelled.
        "Recruitment Officer" => s(
            &["{3}{W}: Look at the top four cards of your library. You may reveal a creature card with mana value 3 or less from among them and put it into your hand. Put the rest on the bottom of your library in a random order."],
            |d, _| {
                let look = Effect::LookAtTop {
                    n: 4,
                    pick: Pick::CreatureManaValueAtMost(3),
                    chosen_to: LookTo::Hand,
                    rest_to: LookRest::BottomRandom,
                };
                activated(d, "{3}{W}", false, vec![], vec![look]);
            },
        ),
        // As Lion's Eye Diamond, with the tap.
        "Diamond Lion" => s(
            &["{T}, Discard your hand, Sacrifice this creature: Add three mana of any one color. Activate only as an instant."],
            |d, _| {
                let n = activated(d, "", true, vec![], vec![Effect::AddManaOneColor(3)]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].discard_hand = true;
            },
        ),
        // As Cathars' Crusade and Elspeth Tirel's +2.
        "Pledge of Unity" => s(
            &["Put a +1/+1 counter on each creature you control. You gain 1 life for each creature you control."],
            |d, _| spell(d, vec![], vec![Effect::CountersAll { who: Who::You, n: 1 }, Effect::GainLifePerCreatureYouControl]),
        ),
        "Bountiful Harvest" => s(&["You gain 1 life for each land you control."], |d, _| {
            spell(d, vec![], vec![run(N::Permanents(W::You, What::LAND), Do::GainLife(W::You))]);
        }),
        "Seismic Strike" => s(&["Seismic Strike deals damage to target creature equal to the number of Mountains you control."], |d, _| {
            spell(d, vec![CREATURE], vec![run(N::Permanents(W::You, What::sub(&["Mountain"])), Do::Damage(To::Slot(0)))]);
        }),
        // Flying from the keywords.
        "Battle Squadron" => s(&["Battle Squadron's power and toughness are each equal to the number of creatures you control."], |d, _| {
            const MINE: N = N::Permanents(W::You, What::CREATURE);
            d.subsystems.w3c_a.cda = Some((Some(MINE), Some(MINE)));
        }),
        "Pestilence Rats" => s(
            &["Pestilence Rats's power is equal to the number of other Rats on the battlefield."],
            |d, _| {
                const RATS: N = N::Permanents(W::Everyone, What { other: true, ..What::sub(&["Rat"]) });
                d.subsystems.w3c_a.cda = Some((Some(RATS), None));
            },
        ),
        "Armored Armadillo" => s(&["Ward {1}", "{3}{W}: This creature gets +X/+0 until end of turn, where X is its toughness."], |d, _| {
            d.ward = ManaCost::parse("{1}");
            activated(d, "{3}{W}", false, vec![], vec![run(N::Source(Stat::Toughness), Do::Pump { on: On::Source, power: 1, toughness: 0 })]);
        }),
        // As Nasty Little Rabbit's intervening if, and Railway Brawler's plot.
        "Beastbond Outcaster" => s(
            &["When this creature enters, if you control a creature with power 4 or greater, draw a card.", "Plot {1}{G}"],
            |d, _| {
                conditional(d, When::Enters, Condition::ControlPowerAtLeast(4), vec![], vec![draw(1)]);
                plot(d, "{1}{G}");
            },
        ),
        // Buyback as Reiterate's (lane A).
        "Mind Games" => s(&["Buyback {2}{U}", "Tap target artifact, creature, or land."], |d, _| {
            d.kicker = ManaCost::parse("{2}{U}");
            d.zones.buyback_mana = true;
            spell(d, vec![ARTIFACT_CREATURE_OR_LAND], vec![Effect::Tap(0)]);
        }),
        // As Twin Bolt.
        "Forked Bolt" => s(&["Forked Bolt deals 2 damage divided as you choose among one or two targets."], |d, _| {
            let mut a = up_to(vec![Filter::ANY, Filter::ANY], vec![Effect::DividedDamage]);
            a.min_targets = Some(1);
            a.divide = 2;
            d.spell = Some(a);
        }),
        // As Nadaar, Selfless Paladin's venture and static.
        "Cloister Gargoyle" => s(
            &["When this creature enters, venture into the dungeon.", "As long as you've completed a dungeon, this creature gets +3/+0 and has flying."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Subsystem(SubsystemEffect::Venture)]);
                static_on(d, Scope::This, false, Keywords::FLYING);
                let st = d.statics.last_mut().expect("just added");
                (st.power, st.condition) = (3, Some(StaticCondition::CompletedDungeon));
            },
        ),
        // As Golgari Charm's first mode, and Curate's surveil.
        "Mephitic Vapors" => s(&["All creatures get -1/-1 until end of turn.", "Surveil 2."], |d, _| {
            let all = vec![
                Effect::PumpAll { who: Who::You, power: -1, toughness: -1 },
                Effect::PumpAll { who: Who::EachOpponent, power: -1, toughness: -1 },
                Effect::Surveil { n: 2 },
            ];
            spell(d, vec![], all);
        }),
        // As Epic Fight's first mode.
        "Choose Your Weapon" => s(
            &[
                "Choose one \u{2014}",
                "\u{2022} Two-Weapon Fighting \u{2014} Double target creature's power and toughness until end of turn.",
                "\u{2022} Archery \u{2014} This spell deals 5 damage to target creature with flying.",
            ],
            |d, _| {
                let flier = Filter { creature_needs_flying: true, ..CREATURE };
                modes(
                    d,
                    vec![
                        Ability::new(vec![CREATURE], vec![Effect::DoublePowerToughness(0)]),
                        Ability::new(vec![flier], vec![damage(5, Recipient::Target(0))]),
                    ],
                );
            },
        ),
        // As Den of the Bugbear's animation.
        "Ghitu Encampment" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {R}.",
                "{1}{R}: This land becomes a 2/1 red Warrior creature with first strike until end of turn. It's still a land.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Red]));
                let animate = Effect::BecomeCreatureUntilEotWith {
                    power: 2,
                    toughness: 1,
                    subtypes: &["Warrior"],
                    keywords: Keywords::FIRST_STRIKE,
                    colors: Some([false, false, false, true, false]),
                    artifact: false,
                    all_creature_types: false,
                };
                activated(d, "{1}{R}", false, vec![], vec![animate]);
            },
        ),
        // As Shredder, Shadow Master's; deathtouch from the keywords.
        "Radioactive Man" => s(
            &["Whenever Radioactive Man deals combat damage to a player, that player loses half their life, rounded up."],
            |d, _| {
                let half = Effect::LaneLpPb(LpPbEffect::GrowLoseHalfLife(Who::OpponentThatPlayer));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![half]);
            },
        ),
        // As Audacity's trigger.
        "Mantle of the Wolf" => s(
            &[
                "Enchant creature",
                "Enchanted creature gets +4/+4.",
                "When this Aura is put into a graveyard from the battlefield, create two 2/2 green Wolf creature tokens.",
            ],
            |d, t| {
                enchant_creature(d);
                attached(d, false, 4, 4, Keywords::NONE);
                let wolves = Effect::CreateToken { who: Who::You, def: t.wolf_green, n: 2 };
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![wolves]);
            },
        ),
        // As Claustrophobia, with Audacity's trigger and a MayPay.
        "Bitter Chill" => s(
            &[
                "Enchant creature",
                "When this Aura enters, tap enchanted creature.",
                "Enchanted creature doesn't untap during its controller's untap step.",
                "When this Aura is put into a graveyard from the battlefield, you may pay {1}. If you do, scry 1, then draw a card.",
            ],
            |d, _| {
                enchant_creature(d);
                on(d, When::Enters, vec![], vec![Effect::TapAttached]);
                d.enchanted_doesnt_untap = true;
                let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
                on(d, When::ThisPutIntoGraveyardFromBattlefield, vec![], vec![pay, Effect::Scry { n: 1 }, draw(1)]);
            },
        ),
        // Nissa, Vastwood Seer's basic Forest.
        "Neverwinter Dryad" => s(
            &["{2}, Sacrifice this creature: Search your library for a basic Forest card, put it onto the battlefield tapped, then shuffle."],
            |d, _| {
                let forest = SearchFor::LandTypes { types: [false, false, false, false, true], basic: true };
                let n = activated(d, "{2}", false, vec![], vec![search(forest, SearchTo::Battlefield { tapped: true })]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        "Cinder Pyromancer" => s(
            &["{T}: This creature deals 1 damage to target player or planeswalker.", "Whenever you cast a red spell, you may untap this creature."],
            |d, _| {
                let f = Filter { creatures: false, ..Filter::ANY };
                activated(d, "", true, vec![f], vec![damage(1, Recipient::Target(0))]);
                may(d, When::YouCastColor(3), vec![], vec![Effect::UntapSelf]);
            },
        ),
        // As War Effort's anthem and Moria Marauder's per-creature trigger, with Savra's MayPayLife.
        "Raiders' Spoils" => s(
            &[
                "Creatures you control get +1/+0.",
                "Whenever a Warrior you control deals combat damage to a player, you may pay 1 life. If you do, draw a card.",
            ],
            |d, _| {
                static_on(d, Scope::YourCreatures, false, Keywords::NONE);
                d.statics.last_mut().expect("just added").power = 1;
                let when = When::YourCreatureOfSubtypesDealsCombatDamageToPlayer(&["Warrior"]);
                on(d, when, vec![], vec![Effect::MayPayLife(1), draw(1)]);
            },
        ),
        // Pattern of Rebirth's trigger; X is the creature's last-known power.
        "Murder Investigation" => s(
            &["Enchant creature you control", "When enchanted creature dies, create X 1/1 white Soldier creature tokens, where X is its power."],
            |d, t| {
                d.aura = true;
                d.spell = Some(Ability::new(vec![YOUR_CREATURE], vec![]));
                let them = run(N::Extra(Stat::Power), Do::Tokens { who: W::You, def: t.grown("soldier_1_1_white") });
                on(d, When::EnchantedCreatureDies, vec![], vec![them]);
            },
        ),
        // As Bespoke Battlewagon's CrewedSelf; trample and haste from the keywords.
        "Fleetwheel Cruiser" => s(&["When this Vehicle enters, it becomes an artifact creature until end of turn.", "Crew 2"], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::CrewedSelf]);
            let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
            d.activated[n].crew = 2;
        }),
        // As Otherworld Atlas's counter.
        "Grindclock" => s(
            &["{T}: Put a charge counter on this artifact.", "{T}: Target player mills X cards, where X is the number of charge counters on this artifact."],
            |d, _| {
                activated(d, "", true, vec![], vec![Effect::KindCounterSelf(1)]);
                activated(d, "", true, vec![Filter::PLAYER], vec![run(N::Source(Stat::KindCounters), Do::Mill(W::Slot(0)))]);
            },
        ),
        // As Banishing Stroke's.
        "Tel-Jilad Stylus" => s(&["{T}: Put target permanent you own on the bottom of your library."], |d, _| {
            let yours = Filter { players: false, creatures: false, planeswalkers: false, any_permanent: true, owned_by_you: true, ..Filter::ANY };
            activated(d, "", true, vec![yours], vec![Effect::ToLibrary(0, false)]);
        }),
        "Primal Order" => s(
            &["At the beginning of each player's upkeep, this enchantment deals damage to that player equal to the number of nonbasic lands they control."],
            |d, _| {
                const NONBASICS: N = N::Permanents(W::Active, What { nonbasic: true, ..What::LAND });
                on(d, When::Upkeep { your_turn_only: false }, vec![], vec![run(NONBASICS, Do::Damage(To::Players(W::Active)))]);
            },
        ),
        // Disturb as Katilda's; double strike from the keywords.
        "Twinblade Geist // Twinblade Invocation" => s(
            &[
                "Disturb {2}{W}",
                "Back: Enchant creature",
                "Back: Enchanted creature has double strike.",
                "Back: If Twinblade Invocation would be put into a graveyard from anywhere, exile it instead.",
            ],
            |d, _| {
                d.lp_dk.disturb = ManaCost::parse("{2}{W}");
                let b = d.back.as_mut().expect("Twinblade Invocation");
                b.aura = true;
                b.spell = Some(Ability::new(vec![CREATURE], vec![]));
                attached(b, false, 0, 0, Keywords::DOUBLE_STRIKE);
                b.lp_dk.exile_instead_of_graveyard = true;
            },
        ),
        // Strive as Solidarity of Heroes (capped at five targets).
        "Ajani's Presence" => s(
            &[
                "Strive \u{2014} This spell costs {2}{W} more to cast for each target beyond the first.",
                "Any number of target creatures each get +1/+1 and gain indestructible until end of turn.",
            ],
            |d, _| {
                d.modes = (1..=5u8)
                    .map(|k| {
                        let effects = (0..k)
                            .flat_map(|i| {
                                [
                                    Effect::Pump { slot: i, power: 1, toughness: 1 },
                                    Effect::Grant { slot: i, keywords: Keywords::INDESTRUCTIBLE },
                                ]
                            })
                            .collect();
                        Ability::new(vec![CREATURE; k as usize], effects)
                    })
                    .collect();
                d.mode_costs = ["{0}", "{2}{W}", "{4}{W}{W}", "{6}{W}{W}{W}", "{8}{W}{W}{W}{W}"]
                    .map(|c| ManaCost::parse(c).expect("cost"))
                    .to_vec();
            },
        ),
        // Its last-known power; trample from the keywords.
        "Bottle Golems" => s(&["When this creature dies, you gain life equal to its power."], |d, _| {
            on(d, When::Dies, vec![], vec![run(N::Source(Stat::Power), Do::GainLife(W::You))]);
        }),
        // As Yawgmoth's discard cost.
        "Plague Witch" => s(&["{B}, {T}, Discard a card: Target creature gets -1/-1 until end of turn."], |d, _| {
            let n = activated(d, "{B}", true, vec![CREATURE], vec![Effect::Pump { slot: 0, power: -1, toughness: -1 }]);
            d.activated[n].discard_cost = true;
        }),
        // Renegade Tactics' grant; blitz as Jaxis (trigger 0 is the granted draw).
        "Plasma Jockey" => s(
            &[
                "Whenever this creature attacks, target creature an opponent controls can't block this turn.",
                "Blitz {2}{R}",
            ],
            |d, _| {
                on(d, When::Never, vec![], vec![draw(1)]);
                on(d, When::Attacks, vec![OPP_CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::CANT_BLOCK }]);
                d.alt_cost = Some((ManaCost::parse("{2}{R}").expect("cost"), 0));
                d.blitz = Some(0);
            },
        ),
        // The Aura's own {T}.
        "Second Wind" => s(&["Enchant creature", "{T}: Tap enchanted creature.", "{T}: Untap enchanted creature."], |d, _| {
            enchant_creature(d);
            activated(d, "", true, vec![], vec![Effect::TapAttached]);
            activated(d, "", true, vec![], vec![Effect::UntapAttached]);
        }),
        // Flayer of Loyalties' base P/T.
        "Taranika, Akroan Veteran" => s(
            &["Whenever Taranika attacks, untap another target creature you control. Until end of turn, that creature has base power and toughness 4/4 and gains indestructible."],
            |d, _| {
                let other = Filter { other: true, ..YOUR_CREATURE };
                let effects = vec![
                    Effect::UntapTarget(0),
                    Effect::BasePtEot { slot: 0, power: 4, toughness: 4 },
                    Effect::Grant { slot: 0, keywords: Keywords::INDESTRUCTIBLE },
                ];
                on(d, When::Attacks, vec![other], effects);
            },
        ),
        // As Steal Enchantment.
        "Annex" => s(&["Enchant land", "You control enchanted land."], |d, _| {
            d.aura = true;
            d.spell = Some(Ability::new(vec![Filter { players: false, creatures: false, planeswalkers: false, lands: true, ..Filter::ANY }], vec![]));
            d.controls_enchanted = true;
        }),
        "Twisted Embrace" => s(
            &[
                "Enchant artifact or creature you control",
                "When this Aura enters, destroy target creature or planeswalker an opponent controls.",
                "As long as enchanted permanent is a creature, it gets +1/+1.",
            ],
            |d, _| {
                d.aura = true;
                let yours = Filter { artifacts: true, ..YOUR_CREATURE };
                d.spell = Some(Ability::new(vec![yours], vec![]));
                on(d, When::Enters, vec![CREATURE_OR_PLANESWALKER.controlled_by(Controller::Opponent)], vec![Effect::Destroy(0)]);
                attached(d, false, 1, 1, Keywords::NONE);
            },
        ),
        // Haunted Fengraf's random pick, Oversold Cemetery's intervening condition.
        "Viconia, Drow Apostate" => s(
            &["At the beginning of your upkeep, if there are four or more creature cards in your graveyard, return a creature card at random from your graveyard to your hand.", "Choose a Background"],
            |d, _| {
                let one = Effect::LaneW3cG(bolt_core::game::w3c_g::W3cGEffect::PickRandom {
                    pool: bolt_core::game::w3c_g::W3cGPool::YourGraveyard(bolt_core::game::w3c_g::W3cGCard::Creature),
                    n: 1,
                    at: 0,
                });
                let mut a = Ability::new(vec![], vec![one, Effect::Bounce(0)]);
                a.condition = Some(Condition::GrPdCreatureCardsInYourGraveyardAtLeast(4));
                d.triggers.push(Trigger { when: When::Upkeep { your_turn_only: true }, ability: a });
            },
        ),
        _ => None,
    }
}

pub const W5_AB_SCRIPTED: &[&str] = &[
    "Shuko",
    "Nikko-Onna",
    "Akrasan Squire",
    "Consign // Oblivion",
    "Midnight Recovery",
    "Season of Renewal",
    "Spellgorger Weird",
    "Spore Swarm",
    "Lost Leonin",
    "Jewel-Eyed Cobra",
    "Hidden Footblade",
    "Aether Figment",
    "Imposing Sovereign",
    "Phantom Warrior",
    "Archivist",
    "Insatiable Gorgers",
    "Recollect",
    "Swift Response",
    "Claustrophobia",
    "Last Thoughts",
    "Logic Knot",
    "Remember the Fallen",
    "Doublecast",
    "Pause for Reflection",
    "Millstone",
    "Fortuitous Find",
    "Colossal Collision",
    "Accelerate",
    "Battle-Rage Blessing",
    "Spare Supplies",
    "Bastion Inventor",
    "Black Poplar Shaman",
    "Skywhaler's Shot",
    "Thoughtrender Lamia",
    "Dark Bargain",
    "Marchesa, Dealer of Death",
    "Blade-Blizzard Kitsune",
    "Terminal Moraine",
    "Kazandu Blademaster",
    "Earthshaker Giant",
    "Nature's Way",
    "Kobold Taskmaster",
    "Phalanx Leader",
    "Executioner's Hood",
    "Bladed Pinions",
    "Protective Bubble",
    "Copper Longlegs",
    "Mutant's Prey",
    "Splash Lasher",
    "Daughter of the Deep",
    "Loyal Fire Sage",
    "Hive Stirrings",
    "Mad Ratter",
    "Expose Evil",
    "Dauthi Trapper",
    "Empyrial Armor",
    "Out Cold",
    "Archaeomender",
    "Jayemdae Tome",
    "Tramway Station",
    "Azorius Cluestone",
    "Conviction",
    "Shimmering Wings",
    "Recruitment Officer",
    "Diamond Lion",
    "Pledge of Unity",
    "Bountiful Harvest",
    "Seismic Strike",
    "Battle Squadron",
    "Pestilence Rats",
    "Armored Armadillo",
    "Beastbond Outcaster",
    "Mind Games",
    "Forked Bolt",
    "Cloister Gargoyle",
    "Mephitic Vapors",
    "Choose Your Weapon",
    "Ghitu Encampment",
    "Radioactive Man",
    "Mantle of the Wolf",
    "Bitter Chill",
    "Neverwinter Dryad",
    "Cinder Pyromancer",
    "Raiders' Spoils",
    "Murder Investigation",
    "Fleetwheel Cruiser",
    "Grindclock",
    "Tel-Jilad Stylus",
    "Primal Order",
    "Twinblade Geist // Twinblade Invocation",
    "Ajani's Presence",
    "Bottle Golems",
    "Plague Witch",
    "Plasma Jockey",
    "Second Wind",
    "Taranika, Akroan Veteran",
    "Annex",
    "Twisted Embrace",
    "Viconia, Drow Apostate",
];
