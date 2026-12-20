//! Cards push 2, lane L2: missing cards of NL precons and league decks, card-only (no
//! engine-core changes). Card text: assets/CMD_oracle_ext.json. Tests: tests/w2_l2.rs.
#![allow(unused_imports)]

use super::*;

const OPPONENT: Filter = Filter::PLAYER.controlled_by(Controller::Opponent);

const PERMANENT: Filter = Filter {
    players: false,
    creatures: false,
    planeswalkers: false,
    any_permanent: true,
    ..Filter::ANY
};

fn colorless(d: &mut CardDef) {
    d.mana = Some(ManaSource {
        colorless: true,
        ..ManaSource::default()
    });
}

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // As Blighted Agent.
        "Slither Blade" => s(&["This creature can't be blocked."], |d, _| {
            static_on(d, Scope::This, false, Keywords::UNBLOCKABLE);
        }),
        "Bottle Gnomes" => s(&["Sacrifice this creature: You gain 3 life."], |d, _| {
            let n = activated(d, "", false, vec![], vec![Effect::GainLife { who: Who::You, n: 3 }]);
            d.activated[n].sacrifice_self = true;
        }),
        // As Thrór's Map.
        "Jalum Tome" => s(&["{2}, {T}: Draw a card, then discard a card."], |d, _| {
            activated(d, "{2}", true, vec![], vec![draw(1), discard(1)]);
        }),
        // Cycling as Migration Path's.
        "Blasted Landscape" => s(&["{T}: Add {C}.", "Cycling {2}"], |d, _| {
            colorless(d);
            let n = activated(d, "{2}", false, vec![], vec![draw(1)]);
            d.activated[n].from_hand_discard = true;
        }),
        "Village Bell-Ringer" => s(&["When this creature enters, untap all creatures you control."], |d, _| {
            on(d, When::Enters, vec![], vec![Effect::UntapCreaturesYouControl]);
        }),
        // Myriad as Battle Angels'.
        "Herald of the Host" | "Warchief Giant" => s(&["Myriad"], |d, _| d.mana_ext.myriad = 1),
        // As Keeper of Secrets' trigger.
        "Vega, the Watcher" => s(&["Whenever you cast a spell from anywhere other than your hand, draw a card."], |d, _| {
            on(d, When::LpPbYouCastNotFromHand, vec![], vec![draw(1)]);
        }),
        // The draw as Loran of the Third Path's.
        "Flumph" => s(&["Whenever this creature is dealt damage, you and target opponent each draw a card."], |d, _| {
            on(d, When::DealtDamage, vec![OPPONENT], vec![draw(1), Effect::Draw { who: Who::TargetPlayer(0), n: 1 }]);
        }),
        // P/T as Adeline's power.
        "Geist-Honored Monk" => s(
            &[
                "Geist-Honored Monk's power and toughness are each equal to the number of creatures you control.",
                "When this creature enters, create two 1/1 white Spirit creature tokens with flying.",
            ],
            |d, t| {
                static_on(d, Scope::This, false, Keywords::NONE);
                let st = d.statics.last_mut().expect("just added");
                st.power = 1;
                st.toughness = 1;
                st.scale = Some(Scale::PerCreatureYouControl);
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.spirit, n: 2 }]);
            },
        ),
        // The random discard as Gamble's.
        "Desperate Ravings" => s(&["Draw two cards, then discard a card at random.", "Flashback {2}{U}"], |d, _| {
            d.flashback = ManaCost::parse("{2}{U}");
            spell(d, vec![], vec![draw(2), Effect::DiscardAtRandom { who: Who::You, n: 1 }]);
        }),
        "Foundry of the Consuls" => s(
            &["{T}: Add {C}.", "{5}, {T}, Sacrifice this land: Create two 1/1 colorless Thopter artifact creature tokens with flying."],
            |d, t| {
                colorless(d);
                let n = activated(d, "{5}", true, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 2 }]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // As an Elvish Archdruid count, anyone's Goblins.
        "Brightstone Ritual" => s(&["Add {R} for each Goblin on the battlefield."], |d, _| {
            let count = bolt_core::effect::ManaCount::OnBattlefieldSubtype("Goblin");
            spell(d, vec![], vec![Effect::AddManaPerCount { color: Color::Red, count }]);
        }),
        // Keywords only (islandwalk).
        "River Bear" => s(&[], |_, _| {}),
        // As Arahbo's lord, +2/+1.
        "King of the Pride" => s(&["Other Cats you control get +2/+1."], |d, _| {
            static_on(d, Scope::OtherYourSubtype("Cat"), false, Keywords::NONE);
            let st = d.statics.last_mut().expect("just added");
            st.power = 2;
            st.toughness = 1;
        }),
        // As Enter the Enigma; devoid as Snapping Voidcraw.
        "Slip Through Space" => s(&["Devoid", "Target creature can't be blocked this turn.", "Draw a card."], |d, _| {
            d.colors = [false; 5]; // Devoid (CR 702.114a)
            spell(d, vec![CREATURE], vec![Effect::Grant { slot: 0, keywords: Keywords::UNBLOCKABLE }, draw(1)]);
        }),
        // As Meticulous Archive's surveil and The Mycosynth Gardens' paid mana.
        "Hidden Grotto" => s(
            &["When this land enters, surveil 1.", "{T}: Add {C}.", "{1}, {T}: Add one mana of any color."],
            |d, _| {
                on(d, When::Enters, vec![], vec![Effect::Surveil { n: 1 }]);
                colorless(d);
                let any = ManaSource::of(&Color::ALL);
                d.paid_mana = Some((ManaCost::parse("{1}").expect("a mana cost"), [any, ManaSource::default()]));
            },
        ),
        // Living weapon as Scytheclaw.
        "Batterbone" => s(
            &["Living weapon", "Equipped creature gets +1/+1 and has vigilance and lifelink.", "Equip {5}"],
            |d, t| {
                on(d, When::Enters, vec![], vec![Effect::CreateToken { who: Who::You, def: t.germ, n: 1 }, Effect::AttachToCreated]);
                attached(d, false, 1, 1, Keywords::VIGILANCE.with(Keywords::LIFELINK));
                equip(d, "{5}");
            },
        ),
        // As Feign Death.
        "Undying Malice" => s(
            &["Until end of turn, target creature gains \"When this creature dies, return it to the battlefield tapped under its owner's control with a +1/+1 counter on it.\""],
            |d, _| {
                spell(d, vec![CREATURE], vec![Effect::GrantDiesTrigger { slot: 0, trigger: 0 }]);
                let back = Effect::GrowPc(bolt_core::GrowPcEffect::ReturnTappedWithCounter(0));
                on(d, When::Never, vec![graveyard_cards(true, Controller::Any)], vec![back]);
            },
        ),
        // As Mischievous Mystic; crew as Cryptcaller Chariot.
        "Thopter Fabricator" => s(
            &["Whenever you draw your second card each turn, create a 1/1 colorless Thopter artifact creature token with flying.", "Crew 2"],
            |d, t| {
                on(d, When::YouDrawSecond, vec![], vec![Effect::CreateToken { who: Who::You, def: t.thopter, n: 1 }]);
                let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
                d.activated[n].crew = 2;
            },
        ),
        "Meteor Sword" => s(
            &["When this Equipment enters, destroy target permanent.", "Equipped creature gets +3/+3.", "Equip {3}"],
            |d, _| {
                on(d, When::Enters, vec![PERMANENT], vec![Effect::Destroy(0)]);
                attached(d, false, 3, 3, Keywords::NONE);
                equip(d, "{3}");
            },
        ),
        "Elvenking's Halls" => s(
            &[
                "This land enters tapped.",
                "{T}: Add {G} or {U}.",
                "{2}{G}{U}, {T}, Sacrifice this land: Put two +1/+1 counters on target Elf you control. Activate only as a sorcery.",
            ],
            |d, _| {
                d.enters_tapped = true;
                d.mana = Some(ManaSource::of(&[Color::Green, Color::Blue]));
                let elf = Filter { subtype: Some("Elf"), ..YOUR_CREATURE };
                let n = activated(d, "{2}{G}{U}", true, vec![elf], vec![Effect::Counters { slot: 0, n: 2 }]);
                d.activated[n].sacrifice_self = true;
                d.activated[n].sorcery = true;
            },
        ),
        _ => None,
    }
}

pub const W2_L2_SCRIPTED: &[&str] = &[
    "Slither Blade",
    "Bottle Gnomes",
    "Jalum Tome",
    "Blasted Landscape",
    "Village Bell-Ringer",
    "Herald of the Host",
    "Warchief Giant",
    "Vega, the Watcher",
    "Flumph",
    "Geist-Honored Monk",
    "Desperate Ravings",
    "Foundry of the Consuls",
    "Brightstone Ritual",
    "River Bear",
    "King of the Pride",
    "Slip Through Space",
    "Hidden Grotto",
    "Batterbone",
    "Undying Malice",
    "Thopter Fabricator",
    "Meteor Sword",
    "Elvenking's Halls",
];
