//! Cards push 4, lane PC14. Scripts in src/scripts/w4_pc14.rs. Helpers from handoff/push4/test_helpers.rs.
#![allow(
    dead_code,
    unused_imports,
    clippy::needless_range_loop,
    clippy::nonminimal_bool
)]

mod common;

use bolt_cards::set;
use bolt_core::game::MAX_SEATS;
use bolt_core::{Action, CommanderOptions, Decision, Game, Keywords, ObjId, Pending, Step, Target, Zone};
use common::{act, obj, resolve_all};

fn cid(name: &str) -> usize {
    set("CMD")
        .unwrap()
        .index_of(name)
        .unwrap_or_else(|| panic!("{name} is not in the CMD pool"))
}

fn supported(name: &str) {
    assert!(set("CMD").unwrap().supported[cid(name)], "{name}");
}

/// An `n`-seat Commander game on the CMD pool (99 Plains each), at player 0's first main phase on
/// turn 3, every player with five of each basic land. Every priority stop is visible.
fn game_n(n: usize) -> Game {
    game_with(n, 5)
}

/// `game_n` with `k` of each basic land per player.
fn game_with(n: usize, k: usize) -> Game {
    let plains = vec![cid("Plains"); 99];
    let decks: Vec<&[usize]> = (0..n).map(|_| plains.as_slice()).collect();
    let names = ["Bello, Bard of the Brambles", "Ms. Bumbleflower"];
    let cmd: Vec<Vec<usize>> = (0..n).map(|p| vec![cid(names[p % 2])]).collect();
    let cmd: Vec<&[usize]> = cmd.iter().map(|c| c.as_slice()).collect();
    let options = CommanderOptions {
        starting_life: 40,
        auto_command_zone: [false; MAX_SEATS],
    };
    let mut g = Game::new_commander_seats(set("CMD").unwrap().defs.clone(), &decks, &cmd, options, 7, 0);
    g.auto_pass = false;
    for p in 0..n {
        for land in ["Plains", "Island", "Swamp", "Mountain", "Forest"] {
            for _ in 0..k {
                put(&mut g, p, land);
            }
        }
    }
    g.start_turn(3, 0);
    while g.step != Step::Main1 {
        act(&mut g, Action::PassPriority);
    }
    g
}

fn game2() -> Game {
    game_n(2)
}

fn multi(n: usize) -> Game {
    let mut g = game_n(n);
    if n > 2 {
        g.multi_combat = true;
    }
    g
}

/// A permanent for `p`, there since before this turn (no summoning sickness).
fn put(g: &mut Game, p: usize, name: &str) -> ObjId {
    let id = g.add_card(p, cid(name), Zone::Battlefield);
    g.objects[id.0 as usize].since_turn = 0;
    id
}

fn hand(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Hand)
}

fn graveyard(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Graveyard)
}

fn life(g: &Game) -> Vec<i32> {
    (0..g.n_players()).map(|p| g.players[p].life).collect()
}

fn tokens(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p)
        .filter(|&x| g.is_token(x) && g.def_of(x).name == name)
        .collect()
}

fn named(g: &Game, p: usize, name: &str) -> Vec<ObjId> {
    g.permanents(p).filter(|&x| g.def_of(x).name == name).collect()
}

/// Resolves everything on the stack, answering targets and decisions with `f`.
fn run(g: &mut Game, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !g.items.is_empty()
        || !g.triggered.is_empty()
        || matches!(
            g.pending,
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_)
        )
    {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.decision);
        let a = match g.pending {
            Pending::ChooseTarget(_) | Pending::Decide(_) | Pending::Divide(_) => f(g),
            _ => Action::PassPriority,
        };
        act(g, a);
    }
}

fn first(g: &Game) -> Action {
    g.legal_actions()[0]
}

fn yes_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::Yes) {
        Action::Yes
    } else {
        l[0]
    }
}

fn no_or_first(g: &Game) -> Action {
    let l = g.legal_actions();
    if l.contains(&Action::No) {
        Action::No
    } else {
        l[0]
    }
}

fn settle(g: &mut Game) {
    run(g, first);
}

/// The objects offered as targets now.
fn object_targets(g: &Game) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::Target(Target::Object(x)) => Some(x),
            _ => None,
        })
        .collect()
}

/// Passes until `done` (no attacks or blocks; the first legal answer to anything else).
fn advance(g: &mut Game, done: impl Fn(&Game) -> bool) {
    let mut guard = 0;
    while !done(g) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let a = match g.pending {
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Priority(_) => Action::PassPriority,
            _ => first(g),
        };
        act(g, a);
    }
}

/// Seat `q`'s turn `turn`, at its first main phase with priority.
fn turn_of(g: &mut Game, turn: u32, q: usize) {
    // Played through, not `start_turn`, which skips the cleanup step's "until end of turn".
    advance(g, |g| {
        assert!(g.turn <= turn, "turn {turn} isn't seat {q}'s");
        (g.turn, g.active, g.step) == (turn, q, Step::Main1)
            && g.items.is_empty()
            && g.pending == Pending::Priority(q)
    });
}

/// Casts `card` from hand, answering targets and decisions with `f`, and resolves everything.
fn cast_with(g: &mut Game, card: ObjId, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Cast(card));
    run(g, f);
}

/// Answers the first target offered of `want` (else the first legal action).
fn pick(want: Vec<Target>) -> impl FnMut(&Game) -> Action {
    move |g: &Game| {
        let l = g.legal_actions();
        want.iter()
            .map(|&t| Action::Target(t))
            .find(|a| l.contains(a))
            .unwrap_or(l[0])
    }
}

fn at(id: ObjId) -> Target {
    Target::Object(id)
}

fn o(g: &Game, id: ObjId) -> &bolt_core::game::Object {
    g.obj(id)
}

fn pt(g: &Game, id: ObjId) -> (i32, i32) {
    (g.power(id), g.toughness(id))
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && o(g, x).tapped)
        .count()
}

/// Activates ability `n` of `id` with this X; its targets are still to be chosen.
fn activate_x(g: &mut Game, id: ObjId, n: usize, x: u8) {
    let a = Action::ActivateX {
        id,
        n,
        victim: None,
        x,
    };
    assert!(g.legal_actions().contains(&a), "the ability with that X");
    act(g, a);
}

/// Seat 0 attacks seat `q` with `who`, and the turn goes on to the second main phase with no blocks,
/// answering everything else with `f`.
fn attack(g: &mut Game, who: ObjId, q: usize, mut f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while g.step != Step::Main2 {
        guard += 1;
        assert!(guard < 500, "stuck at {:?} {:?}", g.pending, g.step);
        let attack = if g.multi_combat {
            Action::AttackPlayer(who, q)
        } else {
            Action::Attack(who)
        };
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) if g.legal_actions().contains(&attack) => attack,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            _ => f(g),
        };
        act(g, a);
    }
}

#[test]
fn every_lane_w4_pc14_card_is_supported() {
    for name in bolt_cards::scripts::W4_PC14_SCRIPTED {
        supported(name);
    }
    // Ready once a core branch is merged:
    // Serpent's Soul-Jar: [needs:keyword-trigger] ready once merged: lane dietrig. "Whenever an Elf you control dies, exile it": the trigger has to know the card (`W4cP1When`); the rest is in the base (`ExileCardWithSource`, `W3cEEffect::PlayExiledWithSource` with `one`)
    // Bounty of Skemfar: [needs:choice] ready once merged: lane p4. "up to one land card ... onto the battlefield tapped and up to one Elf card ... into your hand" (`W4cP4Look` with two takes)
    // Elderfang Venom: [needs:other] ready once merged: lane p5. "Attacking Elves you control have deathtouch" (`P5Is::Attacking` with `Subtype("Elf")`)
    // Decree of Justice: [needs:cost] ready once merged: lane actcost. "When you cycle this card, you may pay {X}. If you do" (`W4cActcostEffect::MayPayX`)
    // Robe of Stars: [needs:other] ready once merged: lane phases. "Equipped creature phases out" (`W4cPhasesEffect::PhaseOutAttached`)
    // Thraben Doomsayer: [needs:branch] ready once merged: lane cond. "As long as you have 5 or less life" (`W4cCond::AtMost(You, Life, 5)` as a static's condition)
    // Fractal Harness: [needs:count] ready once merged: lane count2. "Put X +1/+1 counters on it" in an enters trigger, X as the Equipment was cast (`W4cCount2Ext::enters_x`); then `AttachToCreated`
    // Parked:
    // Clay Golem: [needs:cost][needs:random] actcost2: "{6}, Roll a d8: Monstrosity X" a die rolled as a cost, whose result is X
    // Gluttonous Troll: [needs:cost] actcost2: "Sacrifice another nonland permanent" as a cost, the player naming which
    // Netherborn Altar: [needs:choice] zonecast2: "Put your commander into your hand from the command zone" `CommanderFromCommandZoneToHand` takes the first of two partners instead of asking
    // Tayam, Luminous Enigma: [needs:counters][needs:cost] counters2: "Each other creature you control enters with an additional vigilance counter on it"
    // Tivash, Gloom Summoner: [needs:cost] actcost2: "you may pay X life, where X is the amount of life you gained this turn" a life payment that is a count
    // Component Pouch: [needs:choice] mana: "Add two mana of different colors"
    // Elementalist's Palette: [needs:other] mana: "Spend this mana only on costs that contain {X}" (lane casttrig has the trigger on a spell with {X})
    // Spectral Searchlight: [needs:multiplayer] mana: "Choose a player. That player adds one mana of any color they choose"
    // Death Tyrant: [needs:keyword-trigger] dietrig: "a blocking creature an opponent controls dies" (lane dietrig has attacking, not blocking)
    // Lorcan, Warlock Collector: [needs:keyword-trigger] dietrig: "Whenever a creature card is put into an opponent's graveyard from anywhere, you may pay life equal to its mana value"
    // Soulherder: [needs:keyword-trigger] dietrig: "Whenever a creature is exiled from the battlefield"
    // Hero of Bretagard: [needs:keyword-trigger] dietrig: "Whenever one or more cards are put into exile from your hand or a spell or ability you control exiles one or more permanents"
    // Tiana, Ship's Caretaker: [needs:keyword-trigger] delay: "you may return that card to its owner's hand at the beginning of the next end step" the card kept from an Aura or Equipment's trigger to the end step
    // Dead Man's Chest: [needs:keyword-trigger][needs:zone-cast] zonecast2: "exile cards equal to its power from the top of its owner's library" the trigger knows only the creature's controller, and `W3cEEffect::ExileTop` can't name an owner or count the power
    // Author of Shadows: [needs:zone-cast][needs:choice] zonecast2: "Choose a nonland card exiled this way. You may cast that card for as long as it remains exiled"
    // Living Lore: [needs:zone-cast][needs:choice] zonecast2: "exile an instant or sorcery card from your graveyard" as it enters, its power and toughness and a free cast from that card
    // Muse Vortex: [needs:zone-cast] zonecast2: "Then put the exiled instant and sorcery cards that weren't cast this way into your hand and the rest on the bottom" after one free cast
    // Rod of Absorption: [needs:zone-cast][needs:other] replace: "exile it instead of putting it into a graveyard as it resolves", then free casts "with total mana value X or less"
    // Surge to Victory: [needs:copy][needs:zone-cast] copy2: "copy the exiled card. You may cast the copy without paying its mana cost" each time a creature of yours connects this turn
    // Melek, Izzet Paragon: [needs:keyword-trigger][needs:copy] casttrig: "Whenever you cast an instant or sorcery spell from your library, copy it"
    // Djinn Illuminatus: [needs:copy][needs:cost] copy2: "Each instant and sorcery spell you cast has replicate. The replicate cost is equal to its mana cost" (lane copy2 grants replicate to artifact spells at a fixed cost)
    // Arcane Artisan: [needs:copy][needs:choice] copy2: "exiles a card from their hand. If a creature card is exiled this way, that player creates a token that's a copy of that card", and exiling those tokens later
    // Honor Troll: [needs:other] replace: "you gain that much life plus 1 instead" is always applied before a doubler, an order that is the player's to choose (CR 616.1); Angel of Vitality has the same limit
    // Cosmic Intervention: [needs:other] replace: "If a permanent you control would be put into a graveyard from the battlefield this turn, exile it instead. Return it ... at the beginning of the next end step"
    // Day of the Dragons: [needs:other] replace: "exile all creatures you control. Then create that many ... tokens" and "sacrifice all Dragons you control. Then return the exiled cards"
    // Trove Warden: [needs:zone-cast] oneoff: "put each permanent card exiled with it onto the battlefield under the control of that card's owner" `W3cGEffect::ExiledWithSourceOntoBattlefield` puts them under yours
    // Endless Sands: [needs:zone-cast] oneoff: "Return each creature card exiled with this land to the battlefield under its owner's control" `LpHEffect::ORingReturn` also returns a card that was a creature only on the battlefield
    // Fated Return: [needs:other] oneoff: "under your control. It gains indestructible" with no duration; `Effect::ReturnWith` has the keyword but returns under the owner's control
    // Brago, King Eternal: [needs:other] oneoff: "exile any number of target nonland permanents you control, then return those cards" all out and then all back under their owners' control; `BlinkSlot` goes one at a time, under yours
    // Holy Avenger: [needs:choice] oneoff: "put an Aura card from your hand onto the battlefield attached to it", it being the equipped creature
    // Relic Seeker: [needs:keyword-trigger] oneoff: "Renown 1" and "When this creature becomes renowned"
    // Revival Experiment: [needs:choice] oneoff: "For each permanent type, return up to one card of that type from your graveyard to the battlefield"
    // Niko Defies Destiny: [needs:count][needs:other] oneoff: "each foretold card you own in exile" and "Spend this mana only to foretell cards or cast spells that have foretell"
    // Capricopian: [needs:multiplayer] oneoff: "you may reselect which player this creature is attacking. Only the player this creature is attacking may activate this ability"
    // Guardian Archon: [needs:choice][needs:multiplayer] prot: "secretly choose an opponent", then "protection from the chosen player" for you and a permanent
    // Sanctuary Blade: [needs:choice] prot: "As this Equipment becomes attached to a creature, choose a color", and protection from "the last chosen color"
    // Nimble Obstructionist: [needs:choice] targets: "counter target activated or triggered ability you don't control" the target is the ability's source, so of two abilities of one source the player can't say which, and one whose source has left isn't offered
    // Herald of the Forgotten: [needs:other] targets: "permanent cards with cycling abilities" `W3cECards::Cycling` also accepts cards with channel (anything discarded from hand to activate)
    // Blazing Sunsteel: [needs:keyword-trigger] dmgtrig: "it deals that much damage to any target" by the equipped creature, even when that damage killed it (lane dmgtrig has the trigger, lane delay the damage but only to a creature)
    // Hellish Rebuke: [needs:keyword-trigger][needs:other] dmgtrig: "permanents your opponents control gain \"When this permanent deals damage to the player who cast Hellish Rebuke, sacrifice this permanent. You lose 2 life.\""
    // Sword of Hours: [needs:random] dmgtrig: "If the result is greater than the damage dealt or the result is 12, double the number of +1/+1 counters"
    // Ebony Fly: [needs:random] type: "you may have this artifact become an X/X Insect artifact creature with flying, where X is the result"
    // Gideon, Champion of Justice: [needs:count][needs:other] type: "Gideon becomes a Human Soldier creature with power and toughness each equal to the number of loyalty counters on him"
    // Stormtide Leviathan: [needs:other] type: "All lands are Islands in addition to their other types" (lane restrict2 has the attack ban)
    // Immovable Rod: [needs:choice][needs:other] hold: "You may choose not to untap", "becomes untapped", and "For as long as this artifact remains tapped, another target permanent loses all abilities and can't attack or block"
    // Shipbreaker Kraken: [needs:other] hold: "Those creatures don't untap during their controllers' untap steps for as long as you control this creature"
    // Ring of Thune: [needs:branch] cond: "put a +1/+1 counter on equipped creature if it's white"
    // Ring of Valkas: [needs:branch] cond: "put a +1/+1 counter on equipped creature if it's red"
    // Mortality Spear: [needs:cost] castcost: "This spell costs {2} less to cast if you gained life this turn"
    // Combat Calligrapher: [needs:multiplayer][needs:token=2/1 white and black Inkling with flying] atktrig: "Whenever a player attacks one of your opponents, that attacking player creates a tapped ... token ... that's attacking that opponent"
    // Nils, Discipline Enforcer: [needs:multiplayer][needs:counters] restrict2: "can't attack you ... unless its controller pays {X}, where X is the number of counters on that creature"
    // Trench Behemoth: [needs:other] restrict2: "attacks during its controller's next combat phase if able"
    // Master Warcraft: [needs:choice][needs:other] restrict2: "You choose which creatures attack this turn" and which block, and "Cast this spell only before attackers are declared"
    // Archon of Valor's Reach: [needs:choice] restrict2: "choose artifact, enchantment, instant, sorcery, or planeswalker" and "Players can't cast spells of the chosen type"
    // Gyome, Master Chef: [needs:count] count2: "the number of nontoken creatures you had enter the battlefield under your control this turn" the ones gone since included
    // Skemfar Shadowsage: [needs:count] count2: "the greatest number of creatures you control that have a creature type in common"
    // Notorious Throng: [needs:count][needs:cost] count2: "X is the damage dealt to your opponents this turn", and an extra turn "If this spell's prowl cost was paid"
    // Numa, Joraga Chieftain: [needs:counters][needs:cost] counters2: "you may pay {X}{X}. When you do, distribute X +1/+1 counters among any number of target Elves"
    // Stumpsquall Hydra: [needs:counters] counters2: "distribute X +1/+1 counters among it and any number of commanders"
    // Vastwood Hydra: [needs:counters] counters2: "distribute a number of +1/+1 counters equal to the number of +1/+1 counters on this creature" as it last was: the count needs `W3cHExt::on`, which tests/w3_c_h.rs allows only that lane's cards, and `DistributeCounters` puts them on one at a time (Hardened Scales would add one for each)
    // Ruxa, Patient Professor: [needs:other] scope: "creature card with no abilities" and "Creatures you control with no abilities"
    // Sapling of Colfenor: [needs:branch] reveal: "If it's a creature card, you gain life equal to that card's toughness, lose life equal to its power, then put it into your hand"
    // Infernal Offering: [needs:multiplayer][needs:choice] group: "Choose an opponent. You and that player each sacrifice a creature. Each player who sacrificed a creature this way draws two cards"
    // Astral Drift: [needs:keyword-trigger] acttrig: "Whenever you cycle this card or cycle another card while this enchantment is on the battlefield"
    // Lightning Rift: [needs:keyword-trigger] acttrig: "Whenever a player cycles a card"
    // Valiant Rescuer: [needs:keyword-trigger] acttrig: "Whenever you cycle another card for the first time each turn"
}

#[test]
fn arashi_shoots_one_flier_or_channels_at_all_of_them() {
    let mut g = multi(4);
    let arashi = put(&mut g, 0, "Arashi, the Sky Asunder");
    let angel = put(&mut g, 2, "Serra Angel"); // 4/4 flying
    let dino = put(&mut g, 2, "Colossal Dreadmaw");
    let hawk = put(&mut g, 3, "Healer's Hawk"); // 1/1 flying
    activate_x(&mut g, arashi, 0, 4);
    let targets = object_targets(&g);
    assert!(targets.contains(&angel) && targets.contains(&hawk));
    assert!(
        !targets.contains(&dino) && !targets.contains(&arashi),
        "no flying"
    );
    run(&mut g, pick(vec![at(angel)]));
    assert!(o(&g, arashi).tapped);
    assert_eq!(tapped_lands(&g, 0), 5, "four and a green");
    assert_eq!(o(&g, angel).zone, Zone::Graveyard);
    assert_eq!((o(&g, hawk).zone, o(&g, dino).damage), (Zone::Battlefield, 0));

    let mut g = multi(4);
    let arashi = hand(&mut g, 0, "Arashi, the Sky Asunder");
    let mine = put(&mut g, 0, "Healer's Hawk");
    let angel = put(&mut g, 2, "Serra Angel");
    let dino = put(&mut g, 2, "Colossal Dreadmaw");
    let hawk = put(&mut g, 3, "Healer's Hawk");
    activate_x(&mut g, arashi, 1, 1);
    assert_eq!(o(&g, arashi).zone, Zone::Graveyard, "discarded as a cost");
    settle(&mut g);
    assert_eq!(tapped_lands(&g, 0), 3);
    for h in [mine, hawk] {
        assert_eq!(
            o(&g, h).zone,
            Zone::Graveyard,
            "each creature with flying, yours too"
        );
    }
    assert_eq!((o(&g, angel).damage, o(&g, dino).damage), (1, 0));
    assert_eq!(life(&g), [40; 4]);
}

#[test]
fn dire_tactics_costs_life_without_a_human() {
    // A Human of yours; whose creature is exiled; your life afterwards.
    for (human, victim, left) in [(false, 2, 34), (true, 2, 40), (true, 0, 39)] {
        let mut g = multi(4);
        let monk = human.then(|| put(&mut g, 0, "Mother of Runes")); // 1/1 Human
        put(&mut g, 2, "Mother of Runes"); // someone else's doesn't count
        let dino = put(&mut g, 2, "Colossal Dreadmaw"); // 6/6
        let target = if victim == 0 { monk.unwrap() } else { dino };
        let tactics = hand(&mut g, 0, "Dire Tactics");
        cast_with(&mut g, tactics, pick(vec![at(target)]));
        assert_eq!(o(&g, target).zone, Zone::Exile);
        assert_eq!(
            life(&g),
            [left, 40, 40, 40],
            "human {human}, seat {victim}'s creature"
        );
    }
}

#[test]
fn essence_pulse_counts_all_the_life_gained_this_turn() {
    let mut g = multi(4);
    let big = put(&mut g, 2, "Gigantosaurus"); // 10/10
    let dino = put(&mut g, 2, "Colossal Dreadmaw"); // 6/6
    let bears = put(&mut g, 3, "Grizzly Bears");
    let mine = put(&mut g, 0, "Healer's Hawk");
    let first_one = hand(&mut g, 0, "Essence Pulse");
    cast_with(&mut g, first_one, first);
    assert_eq!(life(&g), [42, 40, 40, 40]);
    assert_eq!((pt(&g, big), pt(&g, dino)), ((8, 8), (4, 4)));
    for x in [bears, mine] {
        assert_eq!(o(&g, x).zone, Zone::Graveyard, "every creature shrinks");
    }
    // The second one's X is 4: both gains.
    let second = hand(&mut g, 0, "Essence Pulse");
    cast_with(&mut g, second, first);
    assert_eq!(life(&g)[0], 44);
    assert_eq!(o(&g, dino).zone, Zone::Graveyard);
    assert_eq!(pt(&g, big), (4, 4));
    turn_of(&mut g, 4, 1);
    assert_eq!(pt(&g, big), (10, 10), "only until end of turn");
}

#[test]
fn novijen_grows_every_creature_that_entered_this_turn() {
    let mut g = multi(4);
    let old = put(&mut g, 0, "Runeclaw Bear");
    let theirs = put(&mut g, 2, "Colossal Dreadmaw");
    let turn = g.turn;
    g.objects[theirs.0 as usize].entered_turn = turn; // it entered this turn, at seat 2
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    let novijen = put(&mut g, 0, "Novijen, Heart of Progress");
    act(&mut g, Action::Activate(novijen, 0));
    settle(&mut g);
    assert!(o(&g, novijen).tapped);
    assert_eq!(pt(&g, bears), (3, 3));
    assert_eq!(pt(&g, theirs), (7, 7), "anyone's");
    assert_eq!(pt(&g, old), (2, 2), "it was there already");
    let late = hand(&mut g, 0, "Bear Cub");
    cast_with(&mut g, late, first);
    assert_eq!(pt(&g, late), (2, 2), "it entered after the ability resolved");
}

#[test]
fn paradox_zone_doubles_its_counters_and_makes_a_bigger_fractal_each_turn() {
    let mut g = multi(4);
    let zone = hand(&mut g, 0, "Paradox Zone");
    cast_with(&mut g, zone, first);
    assert_eq!(o(&g, zone).kind_counters, 1);
    turn_of(&mut g, 4, 1);
    assert_eq!(o(&g, zone).kind_counters, 2);
    let one = tokens(&g, 0, "Fractal");
    assert_eq!(one.len(), 1);
    assert_eq!((o(&g, one[0]).counters, pt(&g, one[0])), (2, (2, 2)));
    // Only at the end of your own turns.
    turn_of(&mut g, 7, 0);
    assert_eq!(o(&g, zone).kind_counters, 2);
    turn_of(&mut g, 8, 1);
    assert_eq!(o(&g, zone).kind_counters, 4);
    let mut sizes: Vec<(i32, i32)> = tokens(&g, 0, "Fractal").iter().map(|&f| pt(&g, f)).collect();
    sizes.sort();
    assert_eq!(sizes, [(2, 2), (4, 4)]);
}

#[test]
fn sun_droplet_stores_damage_and_pays_it_back_each_upkeep() {
    let mut g = multi(4);
    let droplet = put(&mut g, 0, "Sun Droplet");
    let shock = hand(&mut g, 0, "Shock");
    cast_with(&mut g, shock, pick(vec![Target::Player(2)]));
    assert_eq!(o(&g, droplet).kind_counters, 0, "someone else was dealt damage");
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Player(0)]));
    assert_eq!((life(&g)[0], o(&g, droplet).kind_counters), (37, 3));
    // Each player's upkeep; seat 0 says no in seat 2's.
    let mut asked = Vec::new();
    let mut guard = 0;
    while !(g.turn == 8 && g.step == Step::Main1) {
        guard += 1;
        assert!(guard < 2000, "stuck at {:?}", g.pending);
        let legal = g.legal_actions();
        let a = match g.pending {
            Pending::Priority(_) => Action::PassPriority,
            Pending::DeclareAttackers(_) => Action::FinishAttacks,
            Pending::DeclareBlockers(_) => Action::FinishBlocks,
            Pending::Decide(0) if legal.contains(&Action::Yes) => {
                assert_eq!(g.step, Step::Upkeep);
                asked.push(g.active);
                if g.active == 2 {
                    Action::No
                } else {
                    Action::Yes
                }
            }
            _ => legal[0],
        };
        act(&mut g, a);
    }
    assert_eq!(asked, [1, 2, 3, 0], "nothing to remove in the last one");
    assert_eq!((life(&g)[0], o(&g, droplet).kind_counters), (40, 0));
}

#[test]
fn surtland_elementalist_reveals_a_giant_or_pays_two_more() {
    for giant in [false, true] {
        let mut g = game2();
        put(&mut g, 0, "Inferno Titan"); // a Giant on the battlefield can't be revealed
        if giant {
            hand(&mut g, 0, "Inferno Titan");
        }
        let s = hand(&mut g, 0, "Surtland Elementalist");
        let reveal = Action::CastKicked(s);
        assert_eq!(g.legal_actions().contains(&reveal), giant);
        act(&mut g, if giant { reveal } else { Action::Cast(s) });
        settle(&mut g);
        assert_eq!(o(&g, s).zone, Zone::Battlefield);
        assert_eq!(tapped_lands(&g, 0), if giant { 7 } else { 9 });
    }
}

#[test]
fn surtland_elementalist_casts_a_spell_free_as_it_attacks() {
    for cast in [true, false] {
        let mut g = multi(4);
        let s = put(&mut g, 0, "Surtland Elementalist");
        let spell = hand(&mut g, 0, "Divination");
        let bears = hand(&mut g, 0, "Grizzly Bears");
        let before = g.players[0].hand.len();
        let mut offered = 0;
        attack(&mut g, s, 2, |g| {
            let legal = g.legal_actions();
            if g.pending != Pending::FreeCast(0) {
                return legal[0];
            }
            offered += 1;
            assert!(legal.contains(&Action::Cast(spell)));
            assert!(
                !legal.contains(&Action::Cast(bears)),
                "an instant or sorcery only"
            );
            if cast {
                Action::Cast(spell)
            } else {
                Action::PassPriority
            }
        });
        assert_eq!(offered, 1, "one spell");
        assert_eq!(tapped_lands(&g, 0), 0, "without paying its mana cost");
        assert_eq!(life(&g), [40, 40, 32, 40]);
        let (zone, cards) = if cast {
            (Zone::Graveyard, before + 1) // Divination went, two cards came
        } else {
            (Zone::Hand, before)
        };
        assert_eq!((o(&g, spell).zone, g.players[0].hand.len()), (zone, cards));
    }
}
