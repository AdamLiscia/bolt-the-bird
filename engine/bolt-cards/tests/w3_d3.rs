//! Cards push 3, desktop lane D3. Scripts in src/scripts/w3_d3.rs. Helpers copied from
//! tests/w2_l8.rs.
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
    g.start_turn(turn, q);
    advance(g, |g| {
        g.step == Step::Main1 && g.items.is_empty() && g.pending == Pending::Priority(q)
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// A card on top of `p`'s library.
fn top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Attacks with `who` (and nothing else), then resolves what triggers, answering with `f`.
fn attack_with(g: &mut Game, who: &[ObjId], f: impl FnMut(&Game) -> Action) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in who {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

#[test]
fn every_lane_w3_d3_card_is_supported() {
    // Parked, each with what it's missing:
    // Dack Fayden, Helping Hand: no reveal-until-X-creatures onto the battlefield goaded for good, each then given to a different opponent.
    // Loot Dispute: no "attack the player who has the initiative" trigger.
    // Winter, Cynical Opportunist: no exile-any-number-from-your-graveyard with four card types, then one of them onto the battlefield.
    // Captain Kirk, Boldly Going: no Spacecraft-creatures scope and no library-and/or-graveyard search for a basic land or a named card.
    // Ruhan of the Fomori: no random opponent that a creature must attack this combat.
    // Ginger, Queen of Sweets: no "if you're the monarch" condition; token "Gingerbrute, a {1} 1/1 colorless Food Golem artifact creature with haste, '{1}: This token can't be blocked this turn except by creatures with haste' and '{2}, {T}, Sacrifice this token: You gain 3 life.'".
    // Skemfar Shadowsage: no drain or life gain by the greatest number of your creatures sharing a type (only damage to one target).
    // Chaos Defiler: no choose-a-permanent-per-opponent, then destroy one at random.
    // Colossal Plow: no mana of a colour other than red that lasts until end of turn.
    // Banquet Guests: no enters with twice X +1/+1 counters.
    // Jhoira, Weatherlight Corsair: no reveal-until-historic-permanent from an opponent's library, put under your control.
    // Maddening Hex: no die roll dealing its result as damage, and no Aura moving to a random opponent.
    // Revival Experiment: no up-to-one-card-of-each-permanent-type return from the graveyard with 3 life lost for each.
    // Magus of the Abyss: no target chosen by the active player ("of their choice") for your triggered ability.
    // Clot Sliver: no "All Slivers have" for a non-mana activated ability (only your own creatures of a subtype, or every other creature).
    // Noble Quarry: no "all creatures able to block it do so".
    // Gandalf, Westward Voyager: no each-opponent reveal compared with the cast spell's card types.
    // Unholy Heat: no spell damage that changes with delirium.
    // Bebop, Skull & Crossbones: no draw X and lose X by the number of counters on the source; and needs target-player choice for Partner with (no hard-wired "you").
    // Final-Word Phantom: no flash grant limited to opponents' end steps.
    // Varchild, Betrayer of Kjeldor: no tokens for the damaged player equal to the damage, no Survivor block/attack limits; token "Survivor, 1/1 red creature".
    // Special Move: no "damage equal to its power to any other target" (the two targets can overlap), then sacrifice it.
    // Industrial Advancement: no look at the top X cards by the sacrificed creature's mana value, putting a creature onto the battlefield.
    // Fall from Favor: no "doesn't untap during its controller's untap step unless that player is the monarch".
    // Sarkhan the Masterless: no "each Dragon you control deals 1 damage to the attacking creature", and no "your planeswalkers become 4/4 Dragons".
    // We Ride at Dawn: no convoke grant to legendary creature spells; token "Mercenary, 1/1 red creature with '{T}: Target creature you control gets +1/+0 until end of turn. Activate only as a sorcery.'".
    // Contaminated Drink: no rad counters equal to half X, rounded up.
    // Inversion Behemoth: no switching a creature's power and toughness.
    // Heroic Sacrifice: no redirect of all damage to you and your creatures to one creature, nor its death moving its counters.
    // The Goose Mother: no Food tokens equal to half X, rounded up.
    // Paladin Danse, Steel Maverick: no "exile this permanent" granting to your artifact-or-Human creatures.
    // Chance Encounter: no "whenever you win a coin flip" trigger.
    // Goblin Razerunners: no damage equal to the number of +1/+1 counters on the source to a target.
    // Sire of Stagnation: no "that player exiles the top two cards" for the land's controller (only each opponent, or you).
    // U.S.S. Farragut, Bold Explorer: no creature from hand with haste put on the library's bottom at end, drawing when you do.
    // Cryptek: the "when it dies this turn" return can be tapped or under your control, not both (a stolen creature would go to its owner).
    // Numa, Joraga Chieftain: no "you may pay {X}{X}; when you do" distribution of X counters.
    // Ultron, Unlimited: no "whenever a creature you control connives" trigger; token "Robot Villain, 2/2 colorless artifact creature".
    // The Ruinous Powers: no exile from a random opponent's library to play with any mana, its owner losing life as it's cast.
    // Eye of Doom: no doom counters chosen by each player, nor destroying the permanents with them.
    // White Glove Gourmand: token "Human Soldier, 1/1 white creature" (the shared one is colourless); the rest is card-only.
    // Drawn from Dreams: no "put two into your hand, the rest on the bottom in a random order" (only in any order).
    // Auntie Ool, Cursewretch: no ward—blight, and no "-1/-1 counters are put on a creature" trigger.
    // Tokka & Rahzar, Unsupervised: no "another nontoken creature you control leaves the battlefield" trigger (Rat King's includes its own leaving).
    // Erestor of the Council: no "whenever players finish voting" trigger.
    // First Responder: no return of another creature, then counters equal to its power on the source.
    // Sidar Jabari of Zhalfir: no eminence attack-with-Knights trigger from the command zone.
    // Towashi Guide-Bot: no activation cost reduced for each modified creature you control.
    // Mr. House, President and CEO: no die-roll result triggers, nor dice for mana from Treasures.
    // Summon: Valefor: no each-opponent-chooses-their-greatest-mana-value-creature bounce.
    // Council's Judgment: no vote for a permanent.
    // Road of Return: the command-zone return takes the first commander; with two (partners) which one is the player's choice.
    // Charred Graverobber: printed escape exiles the engine's choice of other cards; needs the player's (as Underworld Breach's `EscapeExile`).
    // Identity Thief: no exile-another-creature "if you do" that copies it until end of turn and returns the card at the next end step.
    // Corrupted Crossroads: no mana spendable only on spells with devoid.
    // Witch Hunt: no random opponent gaining control of the source.
    // Dinosaurs on a Spaceship: no "time counter is removed from this card while it's exiled" trigger; token "Dinosaur, 2/2 red and white creature with flying and haste".
    // Chainer, Nightmare Adept: no "you may cast a creature spell from your graveyard this turn", nor haste for creatures not cast from your hand.
    // Storm, Queen of Wakanda: no "creature with flying attacks you" trigger dealing damage equal to the source's power to it.
    // Faramir, Steward of Gondor: no "if you're the monarch" condition on a trigger.
    // Poxwalkers: no graveyard trigger on casting a spell from anywhere other than your hand.
    // Cyan, Vengeful Samurai: no "one or more creature cards leave your graveyard" batch (only one trigger per card).
    // Victory's Envoy: no +1/+1 counter on each other creature you control (only all of them, or a subtype).
    // Breeches, Brazen Plunderer: no playing (lands included) of the cards exiled from each damaged opponent's library.
    // Disa the Restless: no "Lhurgoyf permanent card put into your graveyard from elsewhere" trigger; token "Tarmogoyf".
    // Last Night Together: no additional combat in which only the chosen creatures can attack.
    // The Fantasticar: no "fourth noncreature spell each turn" trigger; token "Construct, 4/4 colorless artifact creature with flying and haste".
    // Profane Transfusion: no two target players exchanging life totals; token "Horror, X/X colorless artifact creature" with X their difference.
    // Gigantoplasm: no copy exception adding "{X}: This creature has base power and toughness X/X."
    // Conformer Shuriken: no equipped creature's attack trigger tapping a target and adding counters by the power difference.
    // Body Count: no draw for each creature that died under your control this turn.
    // Three Dog, Galaxy News DJ: no token copies of a sacrificed Aura attached to each other attacking creature.
    // Motivated Pony: no "a Food entered under your control this turn" condition, nor a pump and untap of the attacking creatures.
    // Breya, Etherium Shaper: no "sacrifice two artifacts" cost, the player's choice, on more than one ability of a card (its three modes).
    // Gallifrey Falls // No More: no "exile it instead if it would die this turn" for each creature a sweep damages.
    // Kes, Evolving Telepath: no "then if nine or more time counters, sacrifice her" checked mid-resolution without becoming a trigger condition.
    // Violent Eruption: core bug, a madness cast also pays 2 life (it falls through to the "Phyrexian pips / Defiler" branch where a spell's costs are paid); card-only once fixed.
    // PARKS-END
    for name in bolt_cards::scripts::W3_D3_SCRIPTED {
        supported(name);
    }
}

#[test]
fn inquisitor_greyfax_leads_the_others_and_taps_an_opposing_creature() {
    let mut g = game2();
    let i = put(&mut g, 0, "Inquisitor Greyfax");
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!((g.power(mine), g.toughness(mine)), (3, 2));
    assert!(g.keywords(mine).has(Keywords::VIGILANCE));
    assert_eq!(g.power(i), 3, "other creatures only");
    assert_eq!(g.power(theirs), 2);
    assert!(!g.keywords(theirs).has(Keywords::VIGILANCE));
    act(&mut g, Action::Activate(i, 0));
    assert_eq!(object_targets(&g), vec![theirs]);
    run(&mut g, first);
    assert!(g.obj(theirs).tapped && g.obj(i).tapped);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
}

#[test]
fn whitewater_naiads_make_a_creature_unblockable_for_each_enchantment() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let n = hand(&mut g, 0, "Whitewater Naiads");
    cast_with(&mut g, n, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE), "it triggers for itself");
    assert!(!g.keywords(n).has(Keywords::UNBLOCKABLE));
    let other = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, other, first);
    assert!(!g.keywords(n).has(Keywords::UNBLOCKABLE), "not an enchantment");
    let m = hand(&mut g, 0, "Mass Hysteria");
    cast_with(&mut g, m, pick(vec![Target::Object(n)]));
    assert!(g.keywords(n).has(Keywords::UNBLOCKABLE));
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(b).has(Keywords::UNBLOCKABLE), "this turn only");
}

#[test]
fn virtue_of_persistence_scorns_a_creature_then_reanimates_each_upkeep() {
    let mut g = game2();
    let x = put(&mut g, 1, "Serra Angel"); // 4/4
    let bears = put(&mut g, 1, "Grizzly Bears");
    let v = hand(&mut g, 0, "Virtue of Persistence // Locthwain Scorn");
    act(&mut g, Action::CastOmen(v));
    run(&mut g, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!((g.power(x), g.toughness(x)), (4, 4));
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!(g.obj(v).zone, Zone::Exile, "on an adventure");
    turn_of(&mut g, 5, 0);
    act(&mut g, Action::Cast(v));
    settle(&mut g);
    assert_eq!(g.obj(v).zone, Zone::Battlefield);
    turn_of(&mut g, 6, 1);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard, "not in an opponent's upkeep");
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(bears).controller, 0, "under your control");
}

#[test]
fn gingerbread_cabin_bakes_a_food_only_when_it_enters_untapped() {
    let mut g = game_with(2, 2); // two Forests
    let l = hand(&mut g, 0, "Gingerbread Cabin");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(g.obj(l).tapped);
    assert!(tokens(&g, 0, "Food").is_empty());
    let mut g = game_with(2, 3);
    let l = hand(&mut g, 0, "Gingerbread Cabin");
    act(&mut g, Action::PlayLand(l));
    settle(&mut g);
    assert!(!g.obj(l).tapped, "three other Forests");
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn scuttling_doom_engine_slips_past_small_creatures_and_deals_six_as_it_dies() {
    let mut g = game2();
    let e = put(&mut g, 0, "Scuttling Doom Engine");
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(e));
    act(&mut g, Action::FinishAttacks);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let l = g.legal_actions();
    assert!(!l.contains(&Action::Block {
        blocker: small,
        attacker: e
    }));
    assert!(l.contains(&Action::Block {
        blocker: big,
        attacker: e
    }));
    act(&mut g, Action::FinishBlocks);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), vec![40, 34]);
    let k = hand(&mut g, 0, "Murder");
    cast_with(&mut g, k, pick(vec![Target::Object(e), Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 28]);
    // Any planeswalker, even yours; never you.
    let mut g = game2();
    let e = put(&mut g, 0, "Scuttling Doom Engine");
    let mine = put(&mut g, 0, "Vivien Reid");
    let theirs = put(&mut g, 1, "Vivien Reid");
    g.objects[mine.0 as usize].loyalty = 5;
    g.objects[theirs.0 as usize].loyalty = 5;
    let k = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(k));
    act(&mut g, Action::Target(Target::Object(e)));
    let mut offered = Vec::new();
    run(&mut g, |g| {
        let l = g.legal_actions();
        assert!(!l.contains(&Action::Target(Target::Player(0))));
        offered.extend(object_targets(g));
        if l.contains(&Action::Mode(1)) {
            Action::Mode(1)
        } else {
            Action::Target(Target::Object(mine))
        }
    });
    assert_eq!(offered, vec![mine, theirs]);
    assert_eq!(g.obj(mine).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn ur_golems_eye_taps_for_two_colorless() {
    let mut g = game_with(2, 0);
    put(&mut g, 0, "Ur-Golem's Eye");
    let two = hand(&mut g, 0, "Mind Stone");
    let three = hand(&mut g, 0, "Manalith");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(two)), "{{2}} from one artifact");
    assert!(!l.contains(&Action::Cast(three)));
    assert!(!l.contains(&Action::Cast(bears)), "no green");
}

#[test]
fn biogenic_upgrade_distributes_three_counters_then_doubles_them() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = put(&mut g, 0, "Grizzly Bears");
    g.objects[a.0 as usize].counters = 1;
    g.objects[c.0 as usize].counters = 1;
    let u = hand(&mut g, 0, "Biogenic Upgrade");
    act(&mut g, Action::Cast(u));
    assert!(!g.legal_actions().contains(&Action::No), "at least one target");
    act(&mut g, Action::Target(Target::Object(a)));
    assert!(
        !object_targets(&g).contains(&a),
        "one creature can't be chosen twice"
    );
    act(&mut g, Action::Target(Target::Object(b)));
    act(&mut g, Action::No);
    assert!(matches!(g.pending, Pending::Divide(_)));
    act(&mut g, Action::Amount(2));
    settle(&mut g);
    assert_eq!(g.obj(a).counters, 6, "(1 + 2) doubled");
    assert_eq!(g.obj(b).counters, 2, "1 doubled");
    assert_eq!(g.obj(c).counters, 1, "not a target");
}

#[test]
fn frogtosser_banneret_discounts_goblins_and_rogues() {
    let mut g = game_with(2, 0);
    let f = put(&mut g, 0, "Frogtosser Banneret");
    assert!(g.keywords(f).has(Keywords::HASTE));
    for _ in 0..3 {
        put(&mut g, 0, "Mountain");
    }
    let goblin = hand(&mut g, 0, "Goblin Trashmaster"); // {2}{R}{R}
    let other = hand(&mut g, 0, "Pia and Kiran Nalaar"); // {2}{R}{R}, no Goblin
    let l = g.legal_actions();
    assert!(l.contains(&Action::Cast(goblin)), "{{1}} less");
    assert!(!l.contains(&Action::Cast(other)));
    act(&mut g, Action::Cast(goblin));
    settle(&mut g);
    assert_eq!(g.obj(goblin).zone, Zone::Battlefield);
}

#[test]
fn glacial_floodplain_is_a_snow_dual_that_enters_tapped() {
    let mut g = game_with(2, 0);
    let l = hand(&mut g, 0, "Glacial Floodplain");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    assert!(g.types_of(l).snow);
    assert!(g.has_subtype(l, "Plains") && g.has_subtype(l, "Island"));
    turn_of(&mut g, 5, 0);
    g.manual_mana[0] = true;
    let l2 = g.legal_actions();
    assert!(l2.contains(&Action::TapForMana(l, 0)) && l2.contains(&Action::TapForMana(l, 1)));
    assert!(!l2.contains(&Action::TapForMana(l, 2)));
}

#[test]
fn pip_boy_3000_offers_three_things_when_the_equipped_creature_attacks() {
    let setup = || {
        let mut g = game2();
        let b = put(&mut g, 0, "Grizzly Bears");
        let other = put(&mut g, 0, "Grizzly Bears");
        let p = put(&mut g, 0, "Pip-Boy 3000");
        act(&mut g, Action::Activate(p, 0));
        run(&mut g, pick(vec![Target::Object(b)]));
        assert_eq!(g.obj(p).attached_to.map(|a| a.0), Some(b));
        (g, b, other)
    };
    let mode = |m: u8| {
        move |g: &Game| {
            let l = g.legal_actions();
            if l.contains(&Action::Mode(m)) {
                Action::Mode(m)
            } else {
                l[0]
            }
        }
    };
    let (mut g, b, other) = setup();
    attack_with(&mut g, &[b, other], mode(1));
    assert_eq!((g.obj(b).counters, g.obj(other).counters), (1, 0));
    let (mut g, b, _) = setup();
    let (h, y) = (hand_len(&g, 0), g.players[0].graveyard.len());
    attack_with(&mut g, &[b], mode(0));
    assert_eq!(hand_len(&g, 0), h, "a card drawn, a card discarded");
    assert_eq!(g.players[0].graveyard.len(), y + 1);
    let (mut g, b, _) = setup();
    let tapped = |g: &Game| {
        g.permanents(0)
            .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
            .count()
    };
    assert_eq!(tapped(&g), 2, "equip {{2}}");
    let lands: Vec<Target> = g
        .permanents(0)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .map(Target::Object)
        .collect();
    attack_with(&mut g, &[b], |g| {
        let l = g.legal_actions();
        let t = lands.iter().map(|&t| Action::Target(t)).find(|a| l.contains(a));
        t.unwrap_or(if l.contains(&Action::Mode(2)) {
            Action::Mode(2)
        } else {
            l[0]
        })
    });
    assert_eq!(tapped(&g), 0, "both untapped");
    // Another creature attacking doesn't trigger it.
    let (mut g, _, other) = setup();
    attack_with(&mut g, &[other], first);
    assert_eq!(g.obj(other).counters, 0);
    assert_eq!(tapped(&g), 2);
}

#[test]
fn corsair_captain_brings_a_treasure_and_leads_the_other_pirates() {
    let mut g = game2();
    let pirate = put(&mut g, 0, "Captain Lannery Storm"); // 2/2 Pirate
    let bears = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Captain Lannery Storm");
    let c = hand(&mut g, 0, "Corsair Captain");
    cast_with(&mut g, c, first);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
    assert_eq!((g.power(pirate), g.toughness(pirate)), (3, 3));
    assert_eq!(g.power(c), 2, "other Pirates");
    assert_eq!((g.power(bears), g.power(theirs)), (2, 2));
}

#[test]
fn icefeather_aven_turned_face_up_may_bounce_another_creature() {
    let setup = || {
        let mut g = game2();
        let theirs = put(&mut g, 1, "Grizzly Bears");
        let a = hand(&mut g, 0, "Icefeather Aven");
        act(&mut g, Action::CastAlternative(a)); // face down for {3}
        run(&mut g, first);
        assert_eq!((g.power(a), g.toughness(a)), (2, 2));
        assert!(!g.keywords(a).has(Keywords::FLYING), "face down");
        act(&mut g, Action::Activate(a, 0)); // {1}{G}{U}
        (g, a, theirs)
    };
    let (mut g, a, theirs) = setup();
    let mut offered = Vec::new();
    run(&mut g, |g| {
        offered.extend(object_targets(g));
        yes_or_first(g)
    });
    assert_eq!(offered, vec![theirs], "another creature");
    assert!(g.keywords(a).has(Keywords::FLYING));
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
    let (mut g, _, theirs) = setup();
    run(&mut g, no_or_first);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield, "you may");
    // Cast face up, it doesn't trigger.
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let a = hand(&mut g, 0, "Icefeather Aven");
    cast_with(&mut g, a, yes_or_first);
    assert_eq!(g.obj(theirs).zone, Zone::Battlefield);
}

#[test]
fn incremental_blight_puts_one_two_and_three_counters_on_three_creatures() {
    let mut g = game2();
    let a = put(&mut g, 1, "Serra Angel"); // 4/4
    let b = put(&mut g, 1, "Serra Angel");
    let i = hand(&mut g, 0, "Incremental Blight");
    assert!(
        !g.legal_actions().contains(&Action::Cast(i)),
        "it needs three creatures"
    );
    let c = put(&mut g, 1, "Serra Angel");
    act(&mut g, Action::Cast(i));
    act(&mut g, Action::Target(Target::Object(a)));
    assert_eq!(object_targets(&g), vec![b, c], "another target creature");
    act(&mut g, Action::Target(Target::Object(b)));
    assert_eq!(object_targets(&g), vec![c], "a third");
    act(&mut g, Action::Target(Target::Object(c)));
    settle(&mut g);
    let pt = |x| (g.power(x), g.toughness(x));
    assert_eq!((pt(a), pt(b), pt(c)), ((3, 3), (2, 2), (1, 1)));
}

#[test]
fn smugglers_copter_loots_when_it_attacks_if_you_want() {
    let setup = || {
        let mut g = game2();
        let c = put(&mut g, 0, "Smuggler's Copter");
        let b = put(&mut g, 0, "Grizzly Bears");
        assert!(!g.types_of(c).creature);
        act(&mut g, Action::ActivateWith(c, 0, b));
        run(&mut g, first);
        assert!(
            g.types_of(c).creature && g.keywords(c).has(Keywords::FLYING),
            "crewed"
        );
        (g, c)
    };
    let (mut g, c) = setup();
    let (h, y) = (hand_len(&g, 0), g.players[0].graveyard.len());
    attack_with(&mut g, &[c], yes_or_first);
    assert_eq!(hand_len(&g, 0), h);
    assert_eq!(g.players[0].graveyard.len(), y + 1, "drew, then discarded");
    let (mut g, c) = setup();
    attack_with(&mut g, &[c], no_or_first);
    assert_eq!(g.players[0].graveyard.len(), y);
}

#[test]
fn smugglers_copter_loots_when_it_blocks() {
    let mut g = game2();
    let c = put(&mut g, 1, "Smuggler's Copter");
    let b = put(&mut g, 1, "Grizzly Bears");
    let a = put(&mut g, 0, "Serra Angel");
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::Attack(a));
    act(&mut g, Action::FinishAttacks);
    while g.pending != Pending::Priority(1) {
        act(&mut g, Action::PassPriority);
    }
    act(&mut g, Action::ActivateWith(c, 0, b));
    while !matches!(g.pending, Pending::DeclareBlockers(_)) {
        act(&mut g, Action::PassPriority);
    }
    let y = g.players[1].graveyard.len();
    act(
        &mut g,
        Action::Block {
            blocker: c,
            attacker: a,
        },
    );
    act(&mut g, Action::FinishBlocks);
    run(&mut g, yes_or_first);
    assert_eq!(g.players[1].graveyard.len(), y + 1);
}

#[test]
fn elvish_warmaster_makes_one_elf_a_turn_and_pumps_elves() {
    let mut g = game2();
    let w = put(&mut g, 0, "Elvish Warmaster");
    let bears = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, bears, first);
    assert!(tokens(&g, 0, "Elf Warrior").is_empty(), "not an Elf");
    for _ in 0..2 {
        let e = hand(&mut g, 0, "Llanowar Elves");
        cast_with(&mut g, e, first);
        assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 1, "once each turn");
    }
    let theirs = put(&mut g, 1, "Llanowar Elves");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    let e = tokens(&g, 0, "Elf Warrior")[0];
    assert_eq!(g.colors_of(e), [false, false, false, false, true], "green");
    for (x, p) in [(w, 4), (e, 3)] {
        assert_eq!((g.power(x), g.toughness(x)), (p, p));
        assert!(g.keywords(x).has(Keywords::DEATHTOUCH));
    }
    assert_eq!((g.power(bears), g.power(theirs)), (2, 1));
    turn_of(&mut g, 5, 0);
    let e = hand(&mut g, 0, "Llanowar Elves");
    cast_with(&mut g, e, first);
    assert_eq!(tokens(&g, 0, "Elf Warrior").len(), 2, "again on another turn");
}

#[test]
fn momentary_blink_blinks_your_creature_twice() {
    let mut g = game2();
    let c = put(&mut g, 0, "Corsair Captain");
    put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Momentary Blink");
    act(&mut g, Action::Cast(m));
    assert_eq!(object_targets(&g), vec![c], "a creature you control");
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Battlefield);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1, "it entered again");
    act(&mut g, Action::CastFlashback(m));
    settle(&mut g);
    assert_eq!(tokens(&g, 0, "Treasure").len(), 2);
    assert_eq!(g.obj(m).zone, Zone::Exile);
}

/// The number of Unite the Coalition's mode for this sorted choice of five.
fn unite_mode(want: [usize; 5]) -> u8 {
    let mut k = 0;
    for a in 0..5 {
        for b in a..5 {
            for c in b..5 {
                for d in c..5 {
                    for e in d..5 {
                        if [a, b, c, d, e] == want {
                            return k;
                        }
                        k += 1;
                    }
                }
            }
        }
    }
    panic!("not a sorted choice: {want:?}");
}

#[test]
fn unite_the_coalition_does_each_of_five_things_or_one_five_times() {
    let mut g = game2();
    let bears = put(&mut g, 1, "Grizzly Bears");
    let angel = put(&mut g, 1, "Serra Angel");
    let rock = put(&mut g, 1, "Manalith");
    let y = graveyard(&mut g, 1, "Plains");
    let h = hand_len(&g, 0);
    let u = hand(&mut g, 0, "Unite the Coalition");
    act(&mut g, Action::CastModal(u, unite_mode([0, 1, 2, 3, 4])));
    for t in [
        Target::Object(angel),
        Target::Player(0),
        Target::Player(1),
        Target::Object(bears),
        Target::Object(rock),
    ] {
        act(&mut g, Action::Target(t));
    }
    settle(&mut g);
    assert!(!g.permanents(1).any(|x| x == angel), "phased out");
    assert_eq!(hand_len(&g, 0), h + 1);
    assert_eq!(g.obj(y).zone, Zone::Exile);
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    assert_eq!(g.obj(rock).zone, Zone::Graveyard);
    // The same mode five times, all at one player.
    let mut g = game2();
    let u = hand(&mut g, 0, "Unite the Coalition");
    act(&mut g, Action::CastModal(u, unite_mode([3; 5])));
    for _ in 0..5 {
        act(&mut g, Action::Target(Target::Player(1)));
    }
    settle(&mut g);
    assert_eq!(life(&g), vec![40, 30]);
}

#[test]
fn gates_of_istfell_enters_tapped_and_cashes_in() {
    let mut g = game2();
    let l = hand(&mut g, 0, "Gates of Istfell");
    act(&mut g, Action::PlayLand(l));
    assert!(g.obj(l).tapped);
    assert!(!g.legal_actions().contains(&Action::Activate(l, 0)), "tapped");
    let l = put(&mut g, 0, "Gates of Istfell");
    let h = hand_len(&g, 0);
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(g.obj(l).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![42, 40]);
    assert_eq!(hand_len(&g, 0), h + 2);
}

#[test]
fn silver_shroud_costume_shrouds_and_hides_your_creature() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Serra Angel");
    put(&mut g, 1, "Grizzly Bears");
    let s = hand(&mut g, 0, "Silver Shroud Costume");
    assert!(g.defs[cid("Silver Shroud Costume")].keywords.has(Keywords::FLASH));
    act(&mut g, Action::Cast(s));
    while !matches!(g.pending, Pending::ChooseTarget(_)) {
        act(&mut g, Action::PassPriority);
    }
    assert_eq!(object_targets(&g), vec![b, other], "creatures you control");
    act(&mut g, Action::Target(Target::Object(b)));
    settle(&mut g);
    assert_eq!(g.obj(s).attached_to.map(|a| a.0), Some(b));
    assert!(g.keywords(b).has(Keywords::SHROUD) && g.keywords(b).has(Keywords::UNBLOCKABLE));
    assert!(!g.keywords(other).has(Keywords::UNBLOCKABLE));
    let m = hand(&mut g, 0, "Murder");
    act(&mut g, Action::Cast(m));
    assert!(!object_targets(&g).contains(&b), "shroud, even from you");
    act(&mut g, Action::Target(Target::Object(other)));
    settle(&mut g);
    advance(&mut g, |g| g.active == 1);
    assert!(!g.keywords(b).has(Keywords::SHROUD), "until end of turn");
    assert!(g.keywords(b).has(Keywords::UNBLOCKABLE), "while equipped");
}

#[test]
fn phyrexian_scriptures_perfects_one_creature_and_destroys_the_flesh() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    let other = put(&mut g, 0, "Serra Angel");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let own = graveyard(&mut g, 0, "Plains");
    let s = hand(&mut g, 0, "Phyrexian Scriptures");
    cast_with(&mut g, s, pick(vec![Target::Object(mine)]));
    assert_eq!((g.obj(s).lore, g.obj(mine).counters), (1, 1));
    assert!(g.types_of(mine).artifact && g.types_of(mine).creature);
    assert!(!g.types_of(other).artifact);
    turn_of(&mut g, 5, 0);
    assert_eq!(g.obj(s).lore, 2);
    assert_eq!(g.obj(mine).zone, Zone::Battlefield, "still an artifact");
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    turn_of(&mut g, 7, 0);
    assert_eq!(g.obj(theirs).zone, Zone::Exile);
    assert_eq!(g.obj(own).zone, Zone::Graveyard, "opponents' graveyards only");
    assert_eq!(g.obj(s).zone, Zone::Graveyard, "sacrificed after III");
}

#[test]
fn warhorn_blast_pumps_your_creatures_and_can_be_foretold() {
    let mut g = game_with(2, 1); // five lands
    let mine = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Warhorn Blast");
    cast_with(&mut g, w, first);
    assert_eq!((g.power(mine), g.toughness(mine)), (4, 3));
    assert_eq!((g.power(theirs), g.toughness(theirs)), (2, 2));
    let mut g = game_with(2, 1);
    let w = hand(&mut g, 0, "Warhorn Blast");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    assert_eq!(g.obj(w).zone, Zone::Exile);
    assert!(!g.legal_actions().contains(&Action::Cast(w)), "on a later turn");
    turn_of(&mut g, 5, 0);
    let mine = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Cast(w));
    settle(&mut g);
    assert_eq!(g.power(mine), 4);
    let tapped = g.permanents(0).filter(|&x| g.obj(x).tapped).count();
    assert_eq!(tapped, 3, "{{2}}{{W}}");
}

#[test]
fn obelisk_of_grixis_taps_for_three_colors() {
    let mut g = game2();
    let o = put(&mut g, 0, "Obelisk of Grixis");
    g.manual_mana[0] = true;
    let l = g.legal_actions();
    let taps: Vec<bool> = (0..5).map(|c| l.contains(&Action::TapForMana(o, c))).collect();
    assert_eq!(taps, vec![false, true, true, true, false]);
    act(&mut g, Action::TapForMana(o, 2));
    assert!(g.obj(o).tapped && g.players[0].pool[0].colors[2]);
}

#[test]
fn gontis_aether_heart_gathers_energy_for_an_extra_turn() {
    let mut g = game_with(2, 10);
    let h = hand(&mut g, 0, "Gonti's Aether Heart");
    cast_with(&mut g, h, first);
    assert_eq!(g.players[0].energy, 2, "it triggers for itself");
    let theirs = hand(&mut g, 1, "Manalith");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].energy, 2, "not an artifact");
    for k in 2..=4 {
        assert!(
            !g.legal_actions().contains(&Action::Activate(h, 0)),
            "eight needed"
        );
        let m = hand(&mut g, 0, "Manalith");
        cast_with(&mut g, m, first);
        assert_eq!(g.players[0].energy, 2 * k);
    }
    act(&mut g, Action::Activate(h, 0));
    settle(&mut g);
    assert_eq!(g.players[0].energy, 0);
    assert_eq!(g.obj(h).zone, Zone::Exile);
    let turn = g.turn;
    advance(&mut g, |g| g.turn > turn);
    assert_eq!(g.active, 0, "an extra turn");
    let turn = g.turn;
    advance(&mut g, |g| g.turn > turn);
    assert_eq!(g.active, 1);
    assert_eq!(g.obj(theirs).zone, Zone::Hand);
}

#[test]
fn a_little_chat_takes_one_of_two_and_casualty_copies_it() {
    let setup = || {
        let mut g = game2();
        let under = top(&mut g, 0, "Serra Angel");
        let below = top(&mut g, 0, "Murder");
        let a = top(&mut g, 0, "Grizzly Bears");
        let b = top(&mut g, 0, "Mind Stone");
        let c = hand(&mut g, 0, "A Little Chat");
        (g, c, [a, b, below, under])
    };
    let take = |want: Vec<ObjId>| {
        move |g: &Game| {
            let l = g.legal_actions();
            want.iter()
                .map(|&x| Action::Pick(x))
                .find(|a| l.contains(a))
                .unwrap_or(l[0])
        }
    };
    let (mut g, c, [a, b, below, _]) = setup();
    act(&mut g, Action::Cast(c));
    let mut could_decline = false;
    let f = take(vec![a]);
    run(&mut g, |g| {
        could_decline |= g.legal_actions().contains(&Action::No);
        f(g)
    });
    assert!(!could_decline, "one must be taken");
    assert_eq!(g.obj(a).zone, Zone::Hand);
    assert_eq!(g.players[0].library.first(), Some(&b), "the other on the bottom");
    assert_eq!(g.players[0].library.last(), Some(&below));
    let (mut g, c, [a, b, below, under]) = setup();
    let small = put(&mut g, 0, "Llanowar Elves");
    act(&mut g, Action::CastWith(c, small));
    run(&mut g, take(vec![a, under]));
    assert_eq!(g.obj(small).zone, Zone::Graveyard);
    assert_eq!((g.obj(a).zone, g.obj(under).zone), (Zone::Hand, Zone::Hand));
    assert_eq!((g.obj(b).zone, g.obj(below).zone), (Zone::Library, Zone::Library));
}

#[test]
fn voq_torchbearer_enters_as_a_menacing_klingon_spy_copy() {
    let mut g = game2();
    let angel = graveyard(&mut g, 1, "Serra Angel");
    let v = hand(&mut g, 0, "Voq, Torchbearer");
    cast_with(&mut g, v, |g| {
        let l = g.legal_actions();
        if l.contains(&Action::Pick(angel)) {
            Action::Pick(angel)
        } else {
            l[0]
        }
    });
    assert_eq!(g.name_of(v), "Serra Angel");
    assert_eq!((g.power(v), g.toughness(v)), (4, 4));
    for s in ["Angel", "Klingon", "Spy"] {
        assert!(g.has_subtype(v, s), "{s}");
    }
    assert!(g.keywords(v).has(Keywords::FLYING) && g.keywords(v).has(Keywords::MENACE));
    assert_eq!(g.obj(angel).zone, Zone::Graveyard);
    // Declined, he's himself.
    let mut g = game2();
    graveyard(&mut g, 1, "Serra Angel");
    let v = hand(&mut g, 0, "Voq, Torchbearer");
    cast_with(&mut g, v, no_or_first);
    assert_eq!((g.power(v), g.toughness(v)), (4, 3));
    assert_eq!(g.name_of(v), "Voq, Torchbearer");
    assert!(g.keywords(v).has(Keywords::MENACE));
}
