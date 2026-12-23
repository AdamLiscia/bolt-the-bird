//! Cards push 4, lane U12: cards in Nerd Leagues decks that Bolt doesn't support yet, card-only (no engine-core changes).
//! Card text: assets/CMD_oracle_ext.json. Tests: tests/w4_u12.rs.
#![allow(unused_imports)]

use super::*;
use bolt_core::SubsystemEffect;

const OPPONENT: Filter = Filter {
    controller: Controller::Opponent,
    ..Filter::PLAYER
};

/// "{T}: Add {C}." and "{1}, {T}: Add one mana of any color.", as Painted Bluffs.
fn colorless_or_filter(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
    let any = ManaSource::of(&Color::ALL);
    d.paid_mana = Some((
        ManaCost::parse("{1}").expect("a mana cost"),
        [any, ManaSource::default()],
    ));
}

fn gain(n: i32) -> Effect {
    Effect::GainLife { who: Who::You, n }
}

fn make(def: usize, n: u8) -> Effect {
    Effect::CreateToken {
        who: Who::You,
        def,
        n,
    }
}

/// `keywords` and +P/+T for the permanents in `scope` while `condition` holds.
fn boost(d: &mut CardDef, scope: Scope, power: i32, toughness: i32, condition: Option<StaticCondition>) {
    static_on(d, scope, false, Keywords::NONE);
    let s = d.statics.last_mut().expect("just added");
    (s.power, s.toughness, s.condition) = (power, toughness, condition);
}

fn enters_up_to(d: &mut CardDef, targets: Vec<Filter>, effects: Vec<Effect>) {
    d.triggers.push(Trigger {
        when: When::Enters,
        ability: up_to(targets, effects),
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        "Thran Power Suit" => s(&["Equipped creature gets +1/+1 for each Aura and Equipment attached to it and has ward {2}.", "Equip {2}"], |d, _| {
attached(d, false, 1, 1, Keywords::NONE);
d.statics.last_mut().expect("just added").scale = Some(Scale::PerAuraOrEquipmentAttachedToIt);
d.enchanted_ward = ManaCost::parse("{2}");
equip(d, "{2}");
        }),
        "Brotherhood Regalia" => s(&["Equipped creature has ward {2}, is an Assassin in addition to its other types, and can't be blocked.", "Equip legendary creature {1}", "Equip {3}"], |d, _| {
attached(d, false, 0, 0, Keywords::UNBLOCKABLE);
d.enchanted_ward = ManaCost::parse("{2}");
d.lp_b.equipped_subtype = Some("Assassin");
let legendary = Filter { legendary_only: true, ..YOUR_CREATURE };
let n = activated(d, "{1}", false, vec![legendary], vec![Effect::Attach { slot: 0 }]);
d.activated[n].sorcery = true;
equip(d, "{3}");
        }),
        // "Triggers only once each turn" is checked as the trigger resolves (accepted cap).
        "Glóin, Dwarf Emissary" => s(&["Whenever you cast a historic spell, create a Treasure token. This ability triggers only once each turn.", "{T}, Sacrifice a Treasure: Goad target creature."], |d, t| {
on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::OnlyOnceEachTurn, make(t.treasure, 1)]);
let n = activated(d, "", true, vec![CREATURE], vec![Effect::Goad(0)]);
d.activated[n].sacrifice_subtype = Some("Treasure");
        }),
        "Tyvar, Jubilant Brawler" => s(&["You may activate abilities of creatures you control as though those creatures had haste.", "+1: Untap up to one target creature.", "−2: Mill three cards, then you may return a creature card with mana value 2 or less from your graveyard to the battlefield."], |d, _| {
d.creatures_abilities_haste = true;
loyalty(d, 1, up_to(vec![CREATURE], vec![Effect::UntapTarget(0)]));
let back = Effect::ReturnCreatureMvAtMostToBattlefield(2);
loyalty(d, -2, Ability::new(vec![], vec![Effect::Mill { who: Who::You, n: 3 }, back]));
        }),
        // The untap as Frantic Search's: lands you control only (its cap).
        "Unwind" => s(&["Counter target noncreature spell. Untap up to three lands."], |d, _| {
let noncreature = Filter { spell_creature: Some(false), ..SPELL };
spell(d, vec![noncreature], vec![Effect::Counter(0), Effect::UntapLandsUpToChosen(3)]);
        }),
        "Ruin Crab" => s(&["Landfall — Whenever a land you control enters, each opponent mills three cards."], |d, _| {
on(d, When::LandYouControlEnters, vec![], vec![Effect::Mill { who: Who::EachOpponent, n: 3 }]);
        }),
        // "Choose a Background" is deck building.
        "Ganax, Astral Hunter" => s(&["Whenever Ganax or another Dragon you control enters, create a Treasure token.", "Choose a Background"], |d, t| {
on(d, When::SubtypeYouControlEnters("Dragon"), vec![], vec![make(t.treasure, 1)]);
        }),
        "Sejiri Shelter // Sejiri Glacier" => s(&["Target creature you control gains protection from the color of your choice until end of turn.", "Back: This land enters tapped.", "Back: {T}: Add {W}."], |d, _| {
spell(d, vec![YOUR_CREATURE], vec![Effect::ProtectionChosenColorEot(Some(0))]);
d.modal_back = true;
let b = d.back.as_mut().expect("Sejiri Glacier");
b.enters_tapped = true;
b.mana = Some(ManaSource::of(&[Color::White]));
        }),
        "Crystal Grotto" => s(&["When this land enters, scry 1.", "{T}: Add {C}.", "{1}, {T}: Add one mana of any color."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Scry { n: 1 }]);
colorless_or_filter(d);
        }),
        "Touch the Spirit Realm" => s(&["When this enchantment enters, exile up to one target artifact or creature until this enchantment leaves the battlefield.", "Channel — {1}{W}, Discard this card: Exile target artifact or creature. Return it to the battlefield under its owner's control at the beginning of the next end step."], |d, _| {
let artifact_or_creature = Filter { creatures: true, ..ARTIFACT };
enters_up_to(d, vec![artifact_or_creature], vec![Effect::ExileUntilSourceLeaves(0)]);
let n = activated(d, "{1}{W}", false, vec![artifact_or_creature], vec![Effect::Flicker(0)]);
d.activated[n].from_hand_discard = true;
        }),
        "Efficient Construction" => s(&["Whenever you cast an artifact spell, create a 1/1 colorless Thopter artifact creature token with flying."], |d, t| {
on(d, When::YouCastArtifact, vec![], vec![make(t.thopter, 1)]);
        }),
        // "Triggers only once each turn" is checked as the trigger resolves (accepted cap).
        "Dusk Legion Duelist" => s(&["Whenever one or more +1/+1 counters are put on this creature, draw a card. This ability triggers only once each turn."], |d, _| {
on(d, When::PlusCountersPutOnThis, vec![], vec![Effect::OnlyOnceEachTurn, draw(1)]);
        }),
        "Tyvar, the Pummeler" => s(&["Tap another untapped creature you control: Tyvar gains indestructible until end of turn. Tap it.", "{3}{G}{G}: Creatures you control get +X/+X until end of turn, where X is the greatest power among creatures you control."], |d, _| {
let n = activated(d, "", false, vec![], vec![Effect::GrantSelf { keywords: Keywords::INDESTRUCTIBLE }, Effect::TapSelf]);
d.activated[n].tap_named_permanent = Some(YOUR_CREATURE); // another one: the source is left out
activated(d, "{3}{G}{G}", false, vec![], vec![Effect::PumpAllGreatestPowerGrant(Keywords::NONE)]);
        }),
        "Captivating Cave" => s(&["{T}: Add {C}.", "{1}, {T}: Add one mana of any color.", "{4}, {T}, Sacrifice this land: Put two +1/+1 counters on target creature. Activate only as a sorcery."], |d, _| {
colorless_or_filter(d);
let n = activated(d, "{4}", true, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 2 }]);
d.activated[n].sacrifice_self = true;
d.activated[n].sorcery = true;
        }),
        "Royal Assassin" => s(&["{T}: Destroy target tapped creature."], |d, _| {
activated(d, "", true, vec![Filter { tapped_only: true, ..CREATURE }], vec![Effect::Destroy(0)]);
        }),
        "Gift of the Viper" => s(&["Put a +1/+1 counter, a reach counter, and a deathtouch counter on target creature. Untap it."], |d, _| {
let effects = vec![
Effect::Counters { slot: 0, n: 1 },
Effect::KeywordCounter { slot: 0, keywords: Keywords::REACH },
Effect::KeywordCounter { slot: 0, keywords: Keywords::DEATHTOUCH },
Effect::UntapTarget(0),
];
spell(d, vec![CREATURE], effects);
        }),
        "Traveler's Amulet" => s(&["{1}, Sacrifice this artifact: Search your library for a basic land card, reveal it, put it into your hand, then shuffle."], |d, _| {
let n = activated(d, "{1}", false, vec![], vec![search(SearchFor::BasicLand, SearchTo::Hand)]);
d.activated[n].sacrifice_self = true;
        }),
        "Trail of Crumbs" => s(&["When this enchantment enters, create a Food token.", "Whenever you sacrifice a Food, you may pay {1}. If you do, look at the top two cards of your library. You may reveal a permanent card from among them and put it into your hand. Put the rest on the bottom of your library in any order."], |d, t| {
on(d, When::Enters, vec![], vec![make(t.food, 1)]);
let look = Effect::LookAtTop { n: 2, pick: Pick::Permanent, chosen_to: LookTo::Hand, rest_to: LookRest::LpGuBottomAnyOrder };
let pay = Effect::MayPay(ManaCost::parse("{1}").expect("cost"));
on(d, When::YouSacrificeSubtype("Food"), vec![], vec![pay, look]);
        }),
        "Mist-Cloaked Herald" => s(&["This creature can't be blocked."], |d, _| {
d.keywords = d.keywords.with(Keywords::UNBLOCKABLE);
        }),
        "Artificer's Assistant" => s(&["Whenever you cast a historic spell, scry 1."], |d, _| {
on(d, When::LpPcYouCastHistoric, vec![], vec![Effect::Scry { n: 1 }]);
        }),
        "Your Temple Is Under Attack" => s(&["Choose one —", "• Pray for Protection — Creatures you control gain indestructible until end of turn.", "• Strike a Deal — You and target opponent each draw two cards."], |d, _| {
let protect = Effect::GrantAll { who: Who::You, keywords: Keywords::INDESTRUCTIBLE };
let deal = vec![draw(2), Effect::Draw { who: Who::TargetPlayer(0), n: 2 }];
modes(d, vec![Ability::new(vec![], vec![protect]), Ability::new(vec![OPPONENT], deal)]);
        }),
        "Envoy of the Ancestors" => s(&["Outlast {W}", "Modified creatures you control have lifelink."], |d, _| {
let n = activated(d, "{W}", true, vec![], vec![Effect::CountersSelf { n: 1 }]); // outlast
d.activated[n].sorcery = true;
static_on(d, Scope::LpHModifiedYourCreatures, false, Keywords::LIFELINK);
        }),
        "Sam's Desperate Rescue" => s(&["Return target creature card from your graveyard to your hand. The Ring tempts you."], |d, _| {
let tempts = Effect::Subsystem(SubsystemEffect::RingTempts);
spell(d, vec![graveyard_cards(true, Controller::You)], vec![Effect::Bounce(0), tempts]);
        }),
        // The granted trigger as Herd Heirloom's: the Treasure goes to that creature's controller.
        "Dragon-Cursed Halls" => s(&["{T}: Add {C}.", "{1}, {T}: Until end of turn, target creature gains \"Whenever this creature deals combat damage to a player, create a Treasure token.\""], |d, t| {
d.mana = Some(ManaSource { colorless: true, ..ManaSource::default() });
on(d, When::Never, vec![], vec![make(t.treasure, 1)]);
activated(d, "{1}", true, vec![CREATURE], vec![Effect::GrantCombatDamageTrigger { slot: 0, trigger: 0 }]);
        }),
        "Ajani's Welcome" => s(&["Whenever a creature you control enters, you gain 1 life."], |d, _| {
on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
        }),
        "Collector's Vault" => s(&["{2}, {T}: Draw a card, then discard a card. Create a Treasure token."], |d, t| {
activated(d, "{2}", true, vec![], vec![draw(1), discard(1), make(t.treasure, 1)]);
        }),
        // As Sage of the Fang's renew.
        "Invigorating Surge" => s(&["Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters on that creature."], |d, _| {
spell(d, vec![YOUR_CREATURE], vec![Effect::Counters { slot: 0, n: 1 }, Effect::DoubleCounters(0)]);
        }),
        "Young Necromancer" => s(&["When this creature enters, you may exile two cards from your graveyard. When you do, return target creature card from your graveyard to the battlefield."], |d, _| {
let exile = Effect::MayExileFromGraveyard { n: 2, creature_only: false };
on(d, When::Enters, vec![], vec![exile, Effect::Reflexive(1)]);
on(d, When::Never, vec![graveyard_cards(true, Controller::You)], vec![Effect::Reanimate(0)]);
        }),
        "Leyline of Hope" => s(&["If this card is in your opening hand, you may begin the game with it on the battlefield.", "If you would gain life, you gain that much life plus 1 instead.", "As long as you have at least 7 life more than your starting life total, creatures you control get +2/+2."], |d, _| {
d.leyline = true;
d.lp_a.life_gain_plus_one = true;
boost(d, Scope::YourCreatures, 2, 2, Some(StaticCondition::LpALifeAtLeastStartingPlus(7)));
        }),
        "Lyla, Holographic Assistant" => s(&["Whenever you draw a card, put a +1/+1 counter on target creature."], |d, _| {
on(d, When::YouDraw, vec![CREATURE], vec![Effect::Counters { slot: 0, n: 1 }]);
        }),
        "Inherited Envelope" => s(&["When this artifact enters, the Ring tempts you.", "{T}: Add one mana of any color."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Subsystem(SubsystemEffect::RingTempts)]);
d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Siege Smash" => s(&["Split second", "Choose one —", "• Destroy target artifact.", "• Target creature gets +3/+2 and gains trample until end of turn."], |d, _| {
d.split_second = true;
let smash = vec![Effect::Pump { slot: 0, power: 3, toughness: 2 }, Effect::Grant { slot: 0, keywords: Keywords::TRAMPLE }];
modes(d, vec![Ability::new(vec![ARTIFACT], vec![Effect::Destroy(0)]), Ability::new(vec![CREATURE], smash)]);
        }),
        "Funeral Room // Awakening Hall" => s(&["Whenever a creature you control dies, each opponent loses 1 life and you gain 1 life.", "Split: When you unlock this door, return all creature cards from your graveyard to the battlefield."], |d, _| {
d.zones.room = true;
omen(d, Ability::new(vec![], vec![]));
let drain = vec![Effect::LoseLife { who: Who::EachOpponent, n: 1 }, gain(1)];
conditional(d, When::CreatureYouControlDies, Condition::LpBDoorUnlocked(0), vec![], drain);
let all = Effect::ReanimateAll { all_graveyards: false, max_mana_value: None };
on(d, When::UnlockThisDoor(1), vec![], vec![all]);
        }),
        "Elderfang Disciple" => s(&["When this creature enters, each opponent discards a card."], |d, _| {
on(d, When::Enters, vec![], vec![Effect::Discard { who: Who::EachOpponent, n: 1 }]);
        }),
        "Murderous Redcap" => s(&["When this creature enters, it deals damage equal to its power to any target.", "Persist"], |d, _| {
on(d, When::Enters, vec![Filter::ANY], vec![Effect::LaneLpPa(bolt_core::LpPaEffect::DamageSourcePowerAnyTarget(0))]);
on(d, When::Dies, vec![], vec![Effect::Persist]);
        }),
        "Sling-Gang Lieutenant" => s(&["When this creature enters, create two 1/1 red Goblin creature tokens.", "Sacrifice a Goblin: Target player loses 1 life and you gain 1 life."], |d, t| {
on(d, When::Enters, vec![], vec![make(t.grown("goblin_1_1_red"), 2)]);
let drain = vec![Effect::LoseLife { who: Who::TargetPlayer(0), n: 1 }, gain(1)];
let n = activated(d, "", false, vec![Filter::PLAYER], drain);
d.activated[n].sacrifice_subtype = Some("Goblin");
        }),
        "Lifecreed Duo" => s(&["Whenever another creature you control enters, you gain 1 life."], |d, _| {
on(d, When::AnotherCreatureYouControlEnters, vec![], vec![gain(1)]);
        }),
        "Elvish Harbinger" => s(&["When this creature enters, you may search your library for an Elf card, reveal it, then shuffle and put that card on top.", "{T}: Add one mana of any color."], |d, _| {
may(d, When::Enters, vec![], vec![search(SearchFor::Subtype("Elf"), SearchTo::Top)]);
d.mana = Some(ManaSource::of(&Color::ALL));
        }),
        "Mindwhisker" => s(&["At the beginning of your upkeep, surveil 1.", "Threshold — As long as there are seven or more cards in your graveyard, creatures your opponents control get -1/-0."], |d, _| {
on(d, When::Upkeep { your_turn_only: true }, vec![], vec![Effect::Surveil { n: 1 }]);
boost(d, Scope::OpponentsCreatures, -1, 0, Some(StaticCondition::Threshold));
        }),
        "Heartless Summoning" => s(&["Creature spells you cast cost {2} less to cast.", "Creatures you control get -1/-1."], |d, _| {
d.creature_spell_discount = 2;
boost(d, Scope::YourCreatures, -1, -1, None);
        }),
        _ => None,
    }
}

pub const W4_U12_SCRIPTED: &[&str] = &[
    "Thran Power Suit",
    "Brotherhood Regalia",
    "Glóin, Dwarf Emissary",
    "Tyvar, Jubilant Brawler",
    "Unwind",
    "Ruin Crab",
    "Ganax, Astral Hunter",
    "Sejiri Shelter // Sejiri Glacier",
    "Crystal Grotto",
    "Touch the Spirit Realm",
    "Efficient Construction",
    "Dusk Legion Duelist",
    "Tyvar, the Pummeler",
    "Captivating Cave",
    "Royal Assassin",
    "Gift of the Viper",
    "Traveler's Amulet",
    "Trail of Crumbs",
    "Mist-Cloaked Herald",
    "Artificer's Assistant",
    "Your Temple Is Under Attack",
    "Envoy of the Ancestors",
    "Sam's Desperate Rescue",
    "Dragon-Cursed Halls",
    "Ajani's Welcome",
    "Collector's Vault",
    "Invigorating Surge",
    "Young Necromancer",
    "Leyline of Hope",
    "Lyla, Holographic Assistant",
    "Inherited Envelope",
    "Siege Smash",
    "Funeral Room // Awakening Hall",
    "Elderfang Disciple",
    "Murderous Redcap",
    "Sling-Gang Lieutenant",
    "Lifecreed Duo",
    "Elvish Harbinger",
    "Mindwhisker",
    "Heartless Summoning",
];
