//! Push 4 core, lane grants3: cards that turn or put permanents face down, Cybermen among them, and
//! cards that give abilities to groups (engine: game/w4c_grants3.rs, game/w4c_p2.rs,
//! game/w4c_facedown.rs). Card text: assets/CMD_oracle.json, assets/CMD_oracle_ext.json. Tests:
//! tests/w4_c_grants3.rs.

use std::sync::Arc;

use super::*;
use bolt_core::game::w3c_a::{W3cACount, W3cAWhat, W3cAWho};
use bolt_core::game::w3c_d::{W3cDAmount, W3cDSpellCost, W3cDSpells};
use bolt_core::{
    W4cCycleWhen, W4cFacedownEffect, W4cFacedownWho, W4cGrants3Effect, W4cGrants3When, W4cP1Event, W4cP1Was,
    W4cP1When, W4cP1Who, W4cP1Whose, W4cP2Effect, W4cP2Gives, W4cP2To, W4cP2Until, W4cP2Who,
};

fn e(effect: W4cGrants3Effect) -> Effect {
    Effect::LaneW4cGrants3(effect)
}

/// A card that needs this lane's hooks.
fn lane(d: &mut CardDef) {
    d.mana_ext.w4c_grants3.card = true;
}

/// "Manifest the top card of your library." (lane facedown's hooks too)
fn manifest_top(d: &mut CardDef) -> Effect {
    d.mana_ext.w4c_facedown.card = true;
    Effect::LaneW4cFacedown(W4cFacedownEffect::ManifestTop(W4cFacedownWho::You))
}

/// "[These] gain [ability]", as an effect of this card (`key`: the card's name).
fn gain(d: &mut CardDef, key: &'static str, g: Arc<W4cP2Gives>, to: W4cP2To, until: W4cP2Until) -> Effect {
    d.mana_ext.w4c_p2.gifts.push((key, g));
    Effect::LaneW4cP2(W4cP2Effect::Give { to, gift: key, until })
}

/// "Crew N" (as The Regalia, pg_grow_r2_pc).
fn crew(d: &mut CardDef, power: u8) {
    let n = activated(d, "", false, vec![], vec![Effect::CrewedSelf]);
    d.activated[n].crew = power;
}

/// The card that died, for a trigger that returns it.
const THAT_CARD: Filter = Filter {
    triggering: true,
    ..graveyard_cards(false, Controller::Any)
};

pub fn script(name: &str) -> Option<Script> {
    let s = |lines, build| Some(Script { lines, build });
    match name {
        // ---- Abilities given to groups ----
        "Dead Before Sunrise" => s(
            &["Until end of turn, outlaw creatures you control get +1/+0 and gain \"{T}: This creature deals damage equal to its power to target creature.\""],
            |d, _| {
                let to = W4cP2To::Each(W4cP2Who { outlaw: true, ..W4cP2Who::YOUR_CREATURES });
                let shoot = W4cP2Gives::activated(Activated {
                    tap: true,
                    ability: Ability::new(vec![CREATURE], vec![Effect::DamageEqualSourcePower(0)]),
                    ..Activated::default()
                });
                let grow = W4cP2Effect::Pump { to, power: 1, toughness: 0, keywords: Keywords::NONE };
                let shoot = gain(d, "Dead Before Sunrise", shoot, to, W4cP2Until::EndOfTurn);
                spell(d, vec![], vec![Effect::LaneW4cP2(grow), shoot]);
            },
        ),
        "Jo Grant" => s(
            &[
                "Each historic card in your hand has cycling {2}{W}.",
                "Whenever you cycle a card, put a +1/+1 counter on Jo Grant.",
                "Doctor's companion",
            ],
            |d, _| {
                let historic = W4cP2Who { creature: false, historic: true, ..W4cP2Who::CREATURE_CARDS_IN_YOUR_HAND };
                let cycling = W4cP2Gives::activated(Activated {
                    mana: ManaCost::parse("{2}{W}").expect("cost"),
                    from_hand_discard: true,
                    ability: Ability::new(vec![], vec![draw(1)]),
                    ..Activated::default()
                });
                d.mana_ext.w4c_p2.grant(historic, cycling);
                on(d, When::W4cCycle(W4cCycleWhen::You), vec![], vec![Effect::CountersSelf { n: 1 }]);
            },
        ),
        "Karvanista, Loyal Lupari // Lupari Shield" => s(
            &[
                "Whenever Karvanista attacks, put a +1/+1 counter on each Human you control.",
                "Omen: Humans you control gain indestructible until your next turn.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Attacks, vec![], vec![e(W4cGrants3Effect::CounterOnEachYour("Human"))]);
                let mut own = CardDef::default();
                static_on(&mut own, Scope::This, false, Keywords::INDESTRUCTIBLE);
                let shield = Arc::new(W4cP2Gives::Static(own.statics[0]));
                let humans = W4cP2To::Each(W4cP2Who::yours("Human"));
                let gives = gain(d, "Lupari Shield", shield, humans, W4cP2Until::YourNextTurn);
                omen(d, Ability::new(vec![], vec![gives]));
                d.adventure = true;
            },
        ),
        "Summoning Materia" => s(
            &[
                "You may look at the top card of your library any time.",
                "As long as this Equipment is attached to a creature, you may cast creature spells from the top of your library.",
                "Equipped creature gets +2/+2 and has vigilance and \"{T}: Add {G}.\"",
                "Equip {2}",
            ],
            |d, _| {
                d.mana_ext.w4c_grants3.top_creatures_while_attached = true;
                attached(d, false, 2, 2, Keywords::VIGILANCE);
                let green = W4cP2Gives::Mana { source: ManaSource::of(&[Color::Green]), amount: 1 };
                d.mana_ext.w4c_p2.grant(W4cP2Who::ATTACHED, Arc::new(green));
                equip(d, "{2}");
            },
        ),
        // ---- Mass effects ----
        "Swift Demise" => s(
            &["Swift Demise deals 1 damage to target creature. Then destroy each creature you don't control that was dealt damage this turn."],
            |d, _| {
                lane(d);
                let destroy = e(W4cGrants3Effect::DestroyDamagedYouDontControl);
                spell(d, vec![CREATURE], vec![damage(1, Recipient::Target(0)), destroy]);
            },
        ),
        "Leonin Bladetrap" => s(
            &["{2}, Sacrifice this artifact: It deals 2 damage to each attacking creature without flying."],
            |d, _| {
                lane(d);
                let hit = e(W4cGrants3Effect::DamageAttackersWithoutFlying(2));
                let n = activated(d, "{2}", false, vec![], vec![hit]);
                d.activated[n].sacrifice_self = true;
            },
        ),
        // ---- Face down ----
        "Obscuring Aether" => s(
            &[
                "Face-down creature spells you cast cost {1} less to cast.",
                "{1}{G}: Turn this enchantment face down.",
            ],
            |d, _| {
                lane(d);
                let less = W3cDSpellCost::less(W3cDSpells::FaceDownCreature, W3cDAmount::Flat(1));
                d.mana_ext.w3c_d.spell_costs.push(less);
                activated(d, "{1}{G}", false, vec![], vec![e(W4cGrants3Effect::TurnSourceFaceDown)]);
            },
        ),
        "Primordial Mist" => s(
            &[
                "At the beginning of your end step, you may manifest the top card of your library.",
                "Exile a face-down permanent you control face up: You may play that card this turn.",
            ],
            |d, _| {
                lane(d);
                let top = manifest_top(d);
                may(d, When::EndStep { your_turn_only: true }, vec![], vec![top]);
                let n = activated(d, "", false, vec![], vec![e(W4cGrants3Effect::MayPlayExiledForCost)]);
                d.activated[n].w4g3_exile_face_down = true;
                d.activated[n].victim_in_extra = true;
            },
        ),
        "Ixidron" => s(
            &[
                "As this creature enters, turn all other nontoken creatures face down.",
                "Ixidron's power and toughness are each equal to the number of face-down creatures on the battlefield.",
            ],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_grants3.turns_others_face_down = true;
                let down = W3cAWhat { creature: true, face_down: true, ..W3cAWhat::ANY };
                let n = Some(W3cACount::Permanents(W3cAWho::Everyone, down));
                d.subsystems.w3c_a.cda = Some((n, n));
            },
        ),
        "Ashcloud Phoenix" => s(
            &[
                "When this creature dies, return it to the battlefield face down under your control.",
                "Morph {4}{R}{R}",
                "When this creature is turned face up, it deals 2 damage to each player.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Dies, vec![], vec![e(W4cGrants3Effect::ReturnSourceFaceDown)]);
                d.morph = ManaCost::parse("{4}{R}{R}");
                on(d, When::TurnedFaceUp, vec![], vec![damage(2, Recipient::EachPlayer)]);
            },
        ),
        "Ugin's Mastery" => s(
            &[
                "Whenever you cast a colorless creature spell, manifest the top card of your library.",
                "Whenever you attack with creatures with total power 6 or greater, you may turn a face-down creature you control face up.",
            ],
            |d, _| {
                lane(d);
                let top = manifest_top(d);
                on(d, When::W4cGrants3(W4cGrants3When::YouCastColorlessCreature), vec![], vec![top]);
                let up = e(W4cGrants3Effect::MayTurnCreatureFaceUp);
                on(d, When::W4cGrants3(W4cGrants3When::YouAttackWithTotalPower(6)), vec![], vec![up]);
            },
        ),
        "Unexplained Absence" => s(
            &["For each player, exile up to one target nonland permanent that player controls. For each permanent exiled this way, its controller cloaks the top card of their library."],
            |d, _| {
                lane(d);
                d.mana_ext.w4c_facedown.card = true;
                let each = per_player(Filter { controller: Controller::Any, ..OPP_NONLAND }, bolt_core::LpPdSlot::EachUpTo);
                d.spell = Some(up_to(each, vec![e(W4cGrants3Effect::ExileTargetsControllersCloak)]));
            },
        ),
        // ---- Cybermen ----
        "The Cyber-Controller" => s(
            &[
                "When The Cyber-Controller enters, each opponent mills X cards. Put all creature cards milled this way onto the battlefield face down under your control. They're 2/2 Cyberman artifact creatures.",
                "Other artifact creatures you control get +1/+1.",
            ],
            |d, _| {
                lane(d);
                on(d, When::Enters, vec![], vec![e(W4cGrants3Effect::OpponentsMillXToCybermen)]);
                static_on(d, Scope::OtherYourArtifactCreatures, false, Keywords::NONE);
                let up = d.statics.last_mut().expect("just pushed");
                (up.power, up.toughness) = (1, 1);
            },
        ),
        "Cyber Conversion" => s(
            &["Turn target creature face down. It's a 2/2 Cyberman artifact creature."],
            |d, _| {
                lane(d);
                spell(d, vec![CREATURE], vec![e(W4cGrants3Effect::SlotToCyberman(0))]);
            },
        ),
        "Cybership" => s(
            &[
                "Whenever this Vehicle deals combat damage to a player, put the top two cards of that player's library onto the battlefield face down under your control. They're 2/2 Cyberman artifact creatures.",
                "Crew 4",
            ],
            |d, _| {
                lane(d);
                let two = e(W4cGrants3Effect::DamagedPlayersTopToCybermen(2));
                on(d, When::DealsCombatDamageToPlayer, vec![], vec![two]);
                crew(d, 4);
            },
        ),
        "Death in Heaven" => s(
            &[
                "I, II — Target player mills two cards, then exiles their graveyard.",
                "III — Put all creature cards exiled with this enchantment onto the battlefield face down under your control. They're 2/2 Cyberman artifact creatures.",
            ],
            |d, _| {
                lane(d);
                for n in [1, 2] {
                    let mill = Effect::Mill { who: Who::TargetPlayer(0), n: 2 };
                    let exile = e(W4cGrants3Effect::ExileGraveyardWithSource(0));
                    chapter(d, n, Ability::new(vec![Filter::PLAYER], vec![mill, exile]));
                }
                chapter(d, 3, Ability::new(vec![], vec![e(W4cGrants3Effect::ExiledWithSourceToCybermen)]));
            },
        ),
        "Missy" => s(
            &[
                "Whenever another nonartifact creature dies, return it to the battlefield under your control face down and tapped. It's a 2/2 Cyberman artifact creature.",
                "At the beginning of your end step, each opponent faces a villainous choice — Each artifact creature you control deals 1 damage to that opponent, or you draw a card and chaos ensues.",
            ],
            |d, _| {
                lane(d);
                const WAS: &[W4cP1Was] = &[W4cP1Was::Creature, W4cP1Was::Nonartifact];
                let dies = W4cP1When::new(W4cP1Event::Dies, W4cP1Who::Another, W4cP1Whose::Anyone, WAS);
                let back = e(W4cGrants3Effect::ThatCardToTappedCyberman);
                on(d, When::LaneW4cP1(dies), vec![THAT_CARD], vec![back]);
                let choice = e(W4cGrants3Effect::VillainousArtifactCreaturesOrDraw);
                on(d, When::EndStep { your_turn_only: true }, vec![], vec![choice]);
            },
        ),
        _ => None,
    }
}

pub const W4_C_GRANTS3_SCRIPTED: &[&str] = &[
    "Dead Before Sunrise",
    "Jo Grant",
    "Karvanista, Loyal Lupari // Lupari Shield",
    "Summoning Materia",
    "Swift Demise",
    "Leonin Bladetrap",
    "Obscuring Aether",
    "Primordial Mist",
    "Ixidron",
    "Ashcloud Phoenix",
    "Ugin's Mastery",
    "Unexplained Absence",
    "The Cyber-Controller",
    "Cyber Conversion",
    "Cybership",
    "Death in Heaven",
    "Missy",
];
