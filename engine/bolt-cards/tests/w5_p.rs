//! Cards push 5, lane P. Scripts in src/scripts/w5_p.rs. Helpers copied from handoff/push4/test_helpers.rs.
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

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// One step with no choice of ours: pass, no attacks, no blocks, the first legal answer.
fn step(g: &mut Game) {
    let a = match g.pending {
        Pending::Priority(_) => Action::PassPriority,
        Pending::DeclareAttackers(_) => Action::FinishAttacks,
        Pending::DeclareBlockers(_) => Action::FinishBlocks,
        _ => first(g),
    };
    act(g, a);
}

/// Steps until attackers are declared, then declares `attackers` at seat 1; the attack triggers wait.
fn declare(g: &mut Game, attackers: &[ObjId]) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        let action = if g.multi_combat {
            Action::AttackPlayer(a, 1)
        } else {
            Action::Attack(a)
        };
        act(g, action);
    }
    act(g, Action::FinishAttacks);
}

/// Attacks seat 1 with `attackers`, unblocked, through combat, with the first legal answers.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    declare(g, attackers);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Seat 0 attacks seat `q` with `attackers`, unblocked, through combat, with the first legal answers.
fn attack_seat(g: &mut Game, attackers: &[ObjId], q: usize) {
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(g);
    }
    for &a in attackers {
        act(g, Action::AttackPlayer(a, q));
    }
    act(g, Action::FinishAttacks);
    while g.step != Step::Main2 {
        step(g);
    }
}

/// Puts a card on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    g.add_card(p, cid(name), Zone::Library)
}

/// Player 0 casts Lightning Bolt at seat `q` and holds priority with it on the stack.
fn bolt_at(g: &mut Game, q: usize) -> ObjId {
    let b = hand(g, 0, "Lightning Bolt");
    act(g, Action::Cast(b));
    act(g, Action::Target(Target::Player(q)));
    b
}

/// Passes priority until seat `q` has it, with whatever is on the stack still there.
fn priority_to(g: &mut Game, q: usize) {
    let mut guard = 0;
    while g.pending != Pending::Priority(q) {
        guard += 1;
        assert!(guard < 20, "stuck at {:?}", g.pending);
        act(g, Action::PassPriority);
    }
}

fn libs(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].library.len()).collect()
}

fn hands(g: &Game) -> Vec<usize> {
    (0..g.n_players()).map(|p| g.players[p].hand.len()).collect()
}

fn tap(g: &mut Game, x: ObjId) {
    g.objects[x.0 as usize].tapped = true;
}

#[test]
fn every_lane_w5_p_card_is_supported() {
    // Parked:
    // Dwarven Bloodboiler: [needs:cost] "Tap an untapped Dwarf you control" as a cost (the player's pick of Dwarf).
    // Lavinia of the Tenth: [needs:other] protection from red; detain opponents' nonland permanents with mana value 4 or less.
    // Mnemonic Deluge: [needs:copy][needs:zone-cast] copy a graveyard instant/sorcery three times, cast the copies free.
    // Mirran Safehouse: [needs:other] has the activated abilities of land cards in all graveyards.
    // Creative Outburst: [needs:other] look at five, one to hand, rest bottom random; "{U/R}{U/R}, Discard this card: Treasure".
    // General Ferrous Rokiric: [needs:token=4/4 red and white Golem artifact creature][needs:other] hexproof from monocolored.
    // Arbaaz Mir: [needs:other] "this or another nontoken historic permanent you control enters" trigger.
    // Iron Man, Futurist Paragon: [needs:other] target artifact or creature permanently becomes a 5/5 artifact creature with flying.
    // Back for Seconds: [needs:cost][needs:branch] bargain; one returned card onto the battlefield instead if bargained.
    // Meneldor, Swift Savior: [needs:other] flicker up to one target creature you own on combat damage to a player.
    // Candlestick: [needs:other] equipment granting "Whenever this creature attacks, surveil 2".
    // Wall of Shards: [needs:other] cumulative upkeep paid as "an opponent gains 1 life".
    // Lion Umbra: [needs:other] enchant modified creature.
    // Hand of the Praetors: [needs:other] "other creatures you control with infect get +1/+1"; cast-a-creature-with-infect trigger.
    // Hixus, Prison Warden: [needs:other] exile a creature that dealt combat damage to you until Hixus leaves, if Hixus entered this turn.
    // Casal, Lurkwood Pathfinder // Casal, Pathbreaker Owlbear: [needs:branch] pay to transform on attack; back-face transform trigger.
    // Let's Play a Game: [needs:branch] delirium "choose one or more".
    // Quintorius Kand: [needs:zone-cast][needs:token=3/2 red and white Spirit] discover 4; cast-from-exile trigger.
    // Tezzeret, Agent of Bolas: [needs:count] -4 X twice your artifacts; -1 permanent 5/5 artifact creature.
    // Noble's Purse: [needs:counters] coin counters as a cost.
    // Pelt Collector: [needs:other] compares the entering/dying creature's power with its own.
    // Karn, Living Legacy: [needs:other] pay any amount of mana; artifact-tapping emblem.
    // Unstable Frontier: [needs:choice] basic land type of your choice.
    // Step Between Worlds: [needs:zone-cast] plot; each player may shuffle hand and graveyard in.
    // Burning Earth: [needs:other] trigger on a player tapping a nonbasic land for mana.
    // Lantern of Insight: [needs:other] players play with the top card revealed.
    // Brazen Cannonade: [needs:zone-cast] raid exile-top playable until end of next combat.
    // Aragorn, Company Leader: [needs:counters] Ring-bearer choice; keyword counters copied to another creature.
    // Inferno of the Star Mounts: [needs:other] "when its power becomes 20 this way" trigger.
    // Lightning Crafter: [needs:other] champion a Goblin or Shaman.
    // Path of Bravery: [needs:count] gain life per attacking creature; life-at-least-starting static.
    // Reverent Silence: [needs:cost] alternative cost "each other player gains 6 life".
    // Fable of the Mirror-Breaker // Reflection of Kiki-Jiki: [needs:token=2/2 red Goblin Shaman with "Whenever this token attacks, create a Treasure token."]
    // Lofty Denial: [needs:branch] counter unless pays {1}, {4} if you control a flier.
    // Pithing Needle: [needs:choice] choose a card name.
    // Sphere of Resistance: [needs:cost] every spell costs {1} more (only the noncreature tax exists).
    // Crackdown: [needs:other] nonwhite creatures with power 3 or greater don't untap.
    // Matt Murdock, Justice Seeker: [needs:other] reflexive pay {1}; ward {1} for your creatures with counters.
    // Myr Turbine: [needs:choice][needs:token=1/1 colorless Myr artifact creature] "Tap five untapped Myr you control" cost.
    // Delirium: [needs:other] cast only on an opponent's turn; tapped creature damages its controller.
    // Colfenor, the Last Yew: [needs:other] return a creature card with lesser toughness.
    // Chef's Kiss: [needs:random][needs:copy] steal and copy a spell, random new targets.
    // Hawkeye, Trick Shot: [needs:count] the entering Hero deals damage equal to the Heroes you control.
    // Grist, Voracious Larva // Grist, the Plague Swarm: [needs:other] entered-from-graveyard condition; planeswalker back.
    // Undercover Operative: [needs:copy][needs:counters] clone that enters with a shield counter.
    // Last One Standing: [needs:random] a creature chosen at random.
    // Energy Chamber: [needs:counters] charge counters on noncreature artifacts.
    // Extraction Specialist: [needs:other] returned creature can't attack or block while you control this.
    // Witness the Future: [needs:other] up to four target graveyard cards shuffled in; look at four.
    // Pir, Imaginative Rascal: [needs:counters] partner with; counters on your team's permanents plus one.
    // Glasses of Urza: [needs:other] look at target player's hand.
    // Sorin the Mirthless: [needs:token=2/3 black Vampire with flying and lifelink][needs:branch] +1 may reveal, lose life.
    // Ambush Commander: [needs:other] Forests are 1/1 green Elves; "Sacrifice an Elf" cost.
    // Nova Chaser: [needs:other] champion an Elemental.
    // Ring of Evos Isle: [needs:other] equipped creature hexproof; upkeep counter if equipped creature is blue.
    // Vorrac Battlehorns: [needs:other] equipped creature can't be blocked by more than one creature.
    // Geological Appraiser: [needs:zone-cast] discover 3 if cast.
    // Wolverine, Claws Out: [needs:other] assign combat damage as though unblocked; double a Mutant's power.
    // Chance for Glory: [needs:other] extra turn, lose the game at its end step.
    // Geistwave: [needs:branch] draw if you controlled the bounced permanent.
    // Last Laugh: [needs:other] permanent-to-graveyard trigger; sacrifice when no creatures.
    // Return of the Mole Man: [needs:count][needs:token=1/1 green Minion named Moloid with "Whenever this token attacks, you may mill a card."]
    // Tavern Swindler: [needs:random] coin flip.
    // Emerge Unscathed: [needs:choice] protection from a chosen color; rebound.
    // Syr Gwyn, Hero of Ashvale: [needs:other] equipped-creature-attacks trigger; equip Knight {0}.
    // Dreamdew Entrancer: [needs:counters][needs:branch] stun counters, draw if you control it.
    // The Everflowing Well // The Myriad Pools: [needs:other] descend 8 transform; back face copies a permanent spell.
    // Gandalf, White Rider: [needs:other] dies: may put it into its library fifth from the top.
    // Elminster: [needs:cost][needs:token=1/1 blue Faerie Dragon with flying] scry-based cost reduction.
    // The Temporal Anchor: [needs:zone-cast] exile the scry-bottomed cards, play them.
    // Siani, Eye of the Storm: [needs:count] scry X attacking fliers.
    // Jackdaw Savior: [needs:other] return a creature card with lesser mana value.
    // Penance: [needs:choice] prevent damage from a chosen black or red source.
    // Vhal, Candlekeep Researcher: [needs:other] mana equal to toughness, not for spells from hand.
    // The Fantastic Four: [needs:other] modes "not chosen this turn"; power/toughness/mana value 4 spell trigger.
    // Sixth Sense: [needs:other] aura granting a may-draw combat damage trigger.
    // Draining Whelk: [needs:count] counters equal to the countered spell's mana value.
    // Restless Vinestalk: [needs:other] up to one other target creature has base power and toughness 3/3 until end of turn.
    // Kamahl's Will: [needs:other] target lands become creatures; each creature you control deals damage.
    // Thieves' Guild Enforcer: [needs:other] static while an opponent has eight or more cards in their graveyard.
    // Eddymurk Crab: [needs:other] "up to two target creatures" slots can overlap; enters tapped if not your turn.
    // Lost in the Maze: [needs:counters] X targets with stun counters.
    // Carrion: [needs:count] Insects equal to the sacrificed creature's power.
    // Valley Rally: [needs:other] gift a Food.
    // Urdnan, Dromoka Warrior: [needs:branch] first strike or double strike by counters.
    // Jaya, Fiery Negotiator: [needs:zone-cast][needs:token=1/1 red Monk with prowess] exile two, choose one to play.
    // Thrun, Breaker of Silence: [needs:other] can't be the target of nongreen spells/abilities opponents control.
    // Return to the Ranks: [needs:cost] convoke with X targets.
    // Reap: [needs:count] X from black permanents target opponent controls.
    // Drag to the Underworld: [needs:cost] costs {X} less, X your devotion to black.
    // War Elemental: [needs:other] opponent-dealt-damage trigger; sacrifice unless.
    // Alluring Siren: [needs:other] target creature attacks you if able.
    // Reveille Squad: [needs:other] creatures-attack-you trigger, untap all yours.
    // Weatherlight Compleated: [needs:counters] phyresis counters.
    // Haytham Kenway: [needs:other] protection from Assassins; per-opponent exile-until targets.
    // Storm King's Thunder: [needs:copy] copy the next instant or sorcery X times.
    // Lava Dart: [needs:cost] flashback by sacrificing a Mountain.
    // Urborg Lhurgoyf: [needs:count] kicker-count mill.
    // Katara's Reversal: [needs:other] counter up to four spells and/or abilities.
    // Gruesome Slaughter: [needs:other] grant an activated ability to colorless creatures.
    // Repair and Recharge: [needs:other] artifact, enchantment or planeswalker card target in your graveyard.
    // Idol of Endurance: [needs:zone-cast] cast an exiled creature free.
    // Batwing Brume: [needs:other] effects by color of mana spent.
    // Tainted Adversary: [needs:count] pay any number of times.
    // Kappa Tech-Wrecker: [needs:counters] deathtouch counter.
    // Aid the Fallen: [needs:other] target planeswalker card in your graveyard.
    // Quarantine Field: [needs:counters] isolation counters, X targets.
    // Guildmages' Forum: [needs:counters] mana spent on a multicolored creature adds a counter.
    // Pestilent Haze: [needs:counters] remove two loyalty counters from each planeswalker.
    // Illusionary Terrain: [needs:choice] cumulative upkeep; choose two basic land types.
    // Dream Halls: [needs:cost] alternative cost discarding a card sharing a color.
    // Knight of Dusk: [needs:other] target creature blocking this creature.
    // Prophet of Kruphix: [needs:other] untap during other players' untap steps; creature flash.
    // Sinister Concoction: [needs:cost] pay 1 life, mill, discard and sacrifice as one cost.
    // Tsagan, Raider Warlord: [needs:other] start your engines / max speed.
    // Nessian Boar: [needs:other] all able creatures block it; becomes-blocked draw for the blocker's controller.
    // Coronation of Chaos: [needs:other] "up to three target creatures" slots can overlap.
    // Old Man Willow: [needs:cost] sacrifice another creature or a token, reflexive.
    // Sauron, the Necromancer: [needs:copy] token copy of a graveyard card as a 3/3 Wraith; Ring-bearer.
    // Glorious Gale: [needs:other] the Ring tempts you if legendary.
    // Wurmcoil Larva: [needs:token=1/2 black Phyrexian Wurm artifact creature with deathtouch][needs:token=2/1 black Phyrexian Wurm artifact creature with lifelink]
    // Gumdrop Poisoner // Tempt with Treats: [needs:count] -X/-X, X life gained this turn.
    // Geralf, the Fleshwright: [needs:token=2/2 blue and black Zombie Rogue][needs:count] spell-other-than-first trigger.
    // Bladehold War-Whip: [needs:other] For Mirrodin!; equip cost reduction for other Equipment.
    // Invasion of New Capenna // Holy Frazzle-Cannon: [needs:cost] reflexive sacrifice; shares-a-creature-type counters.
    // Lash of the Balrog: [needs:cost] sacrifice a creature or pay {4}.
    // Mirrormere Guardian: [needs:other] the Ring tempts you.
    // Mirror Image: [needs:copy] enter as a copy of a creature you control.
    // Repudiate // Replicate: [needs:other] counter target activated or triggered ability.
    // Sakashima's Student: [needs:copy] clone plus Ninja; ninjutsu.
    // Pia's Revolution: [needs:branch] unless target opponent takes 3.
    // Suspend: [needs:counters] time counters and suspend.
    // Become Anonymous: [needs:other] cloak.
    // Ixidor, Reality Sculptor: [needs:other] face-down creatures.
    // Animal Attendant: [needs:counters] mana-spent counter rider.
    // Arwen Undómiel: [needs:other] "whenever you scry" (only scry-or-surveil exists).
    // The Hunger Tide Rises: [needs:count] IV sacrifice any number, search library and/or graveyard.
    // Hulk, Strongest There Is: [needs:counters] double counters on each Gamma creature.
    // Abomination, Irradiated Brute: [needs:count] Gamma or Villain combat damage amount.
    // Death Match: [needs:choice] the entering creature's controller targets.
    // Legolas, Counter of Kills: [needs:other] whenever you scry, untap once each turn.
    // Lobelia Sackville-Baggins: [needs:count] Treasures equal to the exiled card's power.
    // Unbounded Potential: [needs:other] "each of up to two target creatures" slots can overlap; entwine.
    // Seluma, Light of Aysen: [needs:other] rulebreaker deck construction line.
    // Prahv, Spires of Order: [needs:choice] prevent damage from a source of your choice.
    // Black Panther, Most Dangerous: [needs:other] dealt-damage redirect; power-up.
    // Cecily, Haunted Mage: [needs:zone-cast] free cast at eleven cards; partner friends forever.
    // Angrath, Captain of Chaos: [needs:choice] amass Zombies 2 (which Army).
    // Rodeo Pyromancers: [needs:other] "first spell each turn" mana trigger.
    // Duelist's Flame: [needs:zone-cast] granted look-and-cast-free trigger.
    // Lotus Vale: [needs:cost] sacrifice two untapped lands as it would enter.
    // Llanowar Mentor: [needs:token=1/1 green Elf Druid named Llanowar Elves with "{T}: Add {G}."]
    // Krenko, Baron of Tin Street: [needs:other] artifact-to-graveyard pay {R} Goblin with haste.
    // Ghost Lantern // Bind Spirit: [needs:other] creature-you-control-dies counter on equipped creature.
    // Gorbag of Minas Morgul: [needs:other] reflexive sacrifice of the Goblin or Orc that dealt damage.
    // Su-Chi Cave Guard: [needs:other] mana that doesn't empty this turn.
    // Vindictive Flamestoker: [needs:counters] oil counters cost reduction.
    // Welcome to Sweettooth: [needs:count] counters per Food.
    // Cursed Windbreaker: [needs:other] manifest dread then attach.
    // Krosan Drover: [needs:cost] creature spells with mana value 6 or greater cost {2} less.
    // Zask, Skittering Swarmlord: [needs:zone-cast] lands and Insects from your graveyard.
    // Flaming Fist: [needs:other] background grant to commanders.
    // Circle of Flame: [needs:other] creature-without-flying-attacks-you trigger.
    // Angelic Intervention: [needs:choice] protection from colorless or a chosen color.
    // Mirror Room // Fractured Realm: [needs:copy] Room door unlock; trigger-doubling half.
    // Caltrops: [needs:other] whenever any creature attacks, damage to it.
    // Skullport Merchant: [needs:cost] "Sacrifice another creature or a Treasure".
    // Deity of Scars: [needs:counters] -1/-1 counters, remove one as a cost.
    // Neyith of the Dire Hunt: [needs:other] fight/becomes-blocked trigger; double power, must be blocked.
    // Wall of Souls: [needs:count] dealt-combat-damage amount trigger.
    // Underworld Hermit: [needs:count] Squirrels equal to your devotion to black.
    // Evereth, Viceroy of Plunder: [needs:branch] lifelink if the sacrificed permanent was a Treasure; reflexive pay.
    // Spiteful Repossession: [needs:count] per-opponent land difference.
    // Gut, True Soul Zealot: [needs:token=4/1 black Skeleton with menace] sacrifice another creature or artifact on attack.
    // Princess Yue: [needs:other] returns as a land named Moon.
    // Serum Sovereign: [needs:counters] oil counters.
    // Grasping Tentacles: [needs:other] put an artifact card from that player's graveyard onto the battlefield.
    // Hypersonic Dragon: [needs:other] sorceries as though they had flash (static).
    // Mai and Zuko: [needs:other] firebending; Ally/artifact flash.
    // Ayesha Tanaka, Armorer: [needs:other] look at four, any number of artifacts onto the battlefield.
    // Hylda's Crown of Winter: [needs:cost] costs {1} less during your turn; draw per tapped opponents' creature.
    // Sorcerer's Wand: [needs:branch] granted ping, 2 if the creature is a Wizard.
    // Kwende, Pride of Femeref: [needs:other] creatures you control with first strike have double strike.
    // Orcish Medicine: [needs:choice] lifelink or indestructible; amass Orcs.
    // Slave of Bolas: [needs:other] gain control permanently, sacrifice at the next end step.
    // Experimental Synthesizer: [needs:zone-cast][needs:token=2/2 white Samurai with vigilance] impulse on enter/leave.
    // Agent of the Shadow Thieves: [needs:other] background grant to commanders.
    // Shrouded Lore: [needs:choice] opponent chooses repeatedly.
    // Search for Dagger: [needs:other] commander enters or attacks, look at six for a legendary creature.
    // Sleeper Agent: [needs:other] target opponent gains control of it.
    // The Stasis Coffin: [needs:other] you gain protection from everything.
    // Kamahl, Heart of Krosa: [needs:other] target land you control becomes a 1/1 Elemental until end of turn.
    // Tale of Katara and Toph: [needs:other] granted first-tap-each-turn counter trigger.
    // Boxing Ring: [needs:other] fight up to one creature with the same mana value; fought-this-turn condition.
    // Awakening of Vitu-Ghazi: [needs:other] land becomes a legendary 0/0 Elemental named Vitu-Ghazi.
    // Garruk, Unleashed: [needs:branch] loyalty counter if an opponent controls more creatures; emblem.
    // Study the Classics: [needs:counters] double counters, gain per counter.
    // Command the Dreadhorde: [needs:count] any number of graveyard targets, damage by total mana value.
    // Slip On the Ring: [needs:other] the Ring tempts you.
    // Fear of Impostors: [needs:other] manifest dread for the countered spell's controller.
    // Dazzling Denial: [needs:branch] counter unless pays {2}, {4} if you control a Bird.
    // Gudul Lurker: [needs:other] megamorph.
    // Repel the Abominable: [needs:other] prevent damage by non-Human sources.
    // Book of Mazarbul: [needs:choice] amass Orcs.
    // Smite the Deathless: [needs:other] loses indestructible until end of turn.
    // Mordor Trebuchet: [needs:token=2/1 colorless Construct artifact creature with flying named Ballistic Boulder] attack with Goblins/Orcs.
    // Furnace Reins: [needs:other] granted combat-damage Treasure trigger.
    // Iron Man, Modern Marvel: [needs:other] attack trigger "if you control another artifact creature".
    // Moon-Circuit Hacker: [needs:branch] discard unless it entered this turn.
    // Stitcher's Graft: [needs:other] doesn't untap after attacking; sacrifice on unattach.
    // Spectral Adversary: [needs:count] pay any number of times; phase out.
    // Jon Irenicus, Shattered One: [needs:other] donate and goad; owned-but-not-controlled attack trigger.
    // The Destined Thief: [needs:other] full party; another target creature can't be blocked.
    // Abnormal Endurance: [needs:other] granted dies-return trigger.
    // Footsteps of the Goryo: [needs:other] reanimate, sacrifice at the next end step.
    // Blitzwing, Cruel Tormentor // Blitzwing, Adaptive Assailant: [needs:random] convert; random keyword.
    // Cryptolith Fragment // Aurora of Emrakul: [needs:other] each-player-at-10-or-less transform.
    // Labyrinth Raptor: [needs:other] menace-creature becomes-blocked edict; pump creatures with menace.
    // Talent of the Telepath: [needs:zone-cast] cast from an opponent's revealed cards.
    // Cemetery Illuminator: [needs:zone-cast] exile from a graveyard, cast from the top of your library.
    // Warbeast of Gorgoroth: [needs:choice] amass Orcs.
    // Easterling Vanguard: [needs:choice] amass Orcs.
    for name in bolt_cards::scripts::W5_P_SCRIPTED {
        supported(name);
    }
    // Already supported (keywords only, new pool rows).
    supported("Blood Glutton");
}

#[test]
fn lightning_helix_deals_three_and_gains_three() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Lightning Helix");
    cast_with(&mut g, h, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![43, 37]);
}

#[test]
fn glimpse_the_unthinkable_mills_the_target_player_ten() {
    let mut g = game_n(4);
    let before = libs(&g);
    let c = hand(&mut g, 0, "Glimpse the Unthinkable");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] - 10, before[3]]);
}

#[test]
fn take_vengeance_destroys_only_a_tapped_creature() {
    let mut g = game2();
    let tapped = put(&mut g, 1, "Grizzly Bears");
    tap(&mut g, tapped);
    let untapped = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Take Vengeance");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(offered.contains(&tapped));
    assert!(!offered.contains(&untapped));
    run(&mut g, pick(vec![Target::Object(tapped)]));
    assert_eq!(g.obj(tapped).zone, Zone::Graveyard);
    assert_eq!(g.obj(untapped).zone, Zone::Battlefield);
}

#[test]
fn ardent_elementalist_returns_an_instant() {
    let mut g = game2();
    let bolt = graveyard(&mut g, 0, "Lightning Bolt");
    let e = hand(&mut g, 0, "Ardent Elementalist");
    cast_with(&mut g, e, pick(vec![Target::Object(bolt)]));
    assert_eq!(g.obj(bolt).zone, Zone::Hand);
}

#[test]
fn filigree_familiar_gains_two_and_draws_on_death() {
    let mut g = game2();
    let f = hand(&mut g, 0, "Filigree Familiar");
    cast_with(&mut g, f, first);
    assert_eq!(life(&g)[0], 42);
    let before = hand_len(&g, 0);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    cast_with(&mut g, bolt, pick(vec![Target::Object(f)]));
    assert_eq!(g.obj(f).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn corpse_dance_returns_the_top_creature_with_buyback() {
    let mut g = game2();
    graveyard(&mut g, 0, "Grizzly Bears");
    let top = graveyard(&mut g, 0, "Llanowar Elves");
    let c = hand(&mut g, 0, "Corpse Dance");
    act(&mut g, Action::CastKicked(c));
    run(&mut g, first);
    assert_eq!(g.obj(c).zone, Zone::Hand, "bought back");
    let back = named(&g, 0, "Llanowar Elves");
    assert_eq!(back.len(), 1);
    assert!(g.keywords(back[0]).has(Keywords::HASTE));
    assert!(named(&g, 0, "Grizzly Bears").is_empty());
    let _ = top;
    turn_of(&mut g, 4, 1);
    assert!(
        named(&g, 0, "Llanowar Elves").is_empty(),
        "exiled at the end step"
    );
}

#[test]
fn treasured_find_returns_a_card_and_exiles_itself() {
    let mut g = game2();
    let land = graveyard(&mut g, 0, "Forest");
    let c = hand(&mut g, 0, "Treasured Find");
    cast_with(&mut g, c, pick(vec![Target::Object(land)]));
    assert_eq!(g.obj(land).zone, Zone::Hand);
    assert_eq!(g.obj(c).zone, Zone::Exile);
}

#[test]
fn wylie_duke_gains_and_draws_when_tapped() {
    let mut g = game2();
    let w = put(&mut g, 0, "Wylie Duke, Atiin Hero");
    let tapper = put(&mut g, 0, "Arashin Sunshield");
    let before = hand_len(&g, 0);
    act(&mut g, Action::Activate(tapper, 0));
    run(&mut g, pick(vec![Target::Object(w)]));
    assert!(g.obj(w).tapped);
    assert_eq!(life(&g)[0], 41);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn titanic_ultimatum_pumps_and_grants_until_end_of_turn() {
    let mut g = game_with(2, 7);
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Titanic Ultimatum");
    cast_with(&mut g, c, first);
    assert_eq!((g.power(b), g.toughness(b)), (7, 7));
    for k in [Keywords::FIRST_STRIKE, Keywords::TRAMPLE, Keywords::LIFELINK] {
        assert!(g.keywords(b).has(k));
    }
    assert_eq!(g.power(theirs), 2);
    turn_of(&mut g, 4, 1);
    assert_eq!(g.power(b), 2);
}

#[test]
fn adeliz_pumps_wizards_on_instants() {
    let mut g = game2();
    let a = put(&mut g, 0, "Adeliz, the Cinder Wind");
    let bears = put(&mut g, 0, "Grizzly Bears");
    bolt_at(&mut g, 1);
    settle(&mut g);
    assert_eq!((g.power(a), g.toughness(a)), (3, 3));
    assert_eq!(g.power(bears), 2, "not a Wizard");
}

#[test]
fn precinct_captain_makes_a_soldier_on_combat_damage_at_four_seats() {
    let mut g = multi(4);
    let c = put(&mut g, 0, "Precinct Captain");
    attack_seat(&mut g, &[c], 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let s = tokens(&g, 0, "Soldier");
    assert_eq!(s.len(), 1);
    assert_eq!((g.power(s[0]), g.toughness(s[0])), (1, 1));
}

#[test]
fn winds_of_rebuke_bounces_and_each_player_mills_two() {
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    let before = libs(&g);
    let c = hand(&mut g, 0, "Winds of Rebuke");
    cast_with(&mut g, c, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Hand);
    assert_eq!(g.obj(bears).owner, 2);
    let want: Vec<usize> = before.iter().map(|n| n - 2).collect();
    assert_eq!(libs(&g), want);
}

#[test]
fn splinter_destroys_a_tapped_creature_and_draws_with_another_player() {
    let mut g = game_n(4);
    let bears = put(&mut g, 2, "Grizzly Bears");
    tap(&mut g, bears);
    let s = hand(&mut g, 0, "Splinter, Aging Champion");
    cast_with(&mut g, s, pick(vec![Target::Object(bears)]));
    assert_eq!(g.obj(bears).zone, Zone::Graveyard);
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    let before = hands(&g);
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(s)));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(s).zone, Zone::Graveyard);
    assert_eq!(hands(&g), vec![before[0], before[1], before[2] + 1, before[3]]);
}

#[test]
fn high_noon_allows_one_spell_and_sacrifices_for_five() {
    let mut g = game_with(2, 7);
    let h = put(&mut g, 0, "High Noon");
    bolt_at(&mut g, 1);
    settle(&mut g);
    let second = hand(&mut g, 0, "Lightning Bolt");
    assert!(!g.legal_actions().contains(&Action::Cast(second)));
    act(&mut g, Action::Activate(h, 0));
    run(&mut g, pick(vec![Target::Player(1)]));
    assert_eq!(life(&g), vec![40, 32]);
    assert_eq!(g.obj(h).zone, Zone::Graveyard);
}

fn bolt_obj(g: &mut Game, x: ObjId) {
    let bolt = hand(g, 0, "Lightning Bolt");
    cast_with(g, bolt, pick(vec![Target::Object(x)]));
}

#[test]
fn dragon_egg_leaves_a_firebreathing_dragon() {
    let mut g = game2();
    let egg = put(&mut g, 0, "Dragon Egg");
    bolt_obj(&mut g, egg);
    let d = tokens(&g, 0, "Dragon");
    assert_eq!(d.len(), 1);
    assert_eq!((g.power(d[0]), g.toughness(d[0])), (2, 2));
    assert!(g.keywords(d[0]).has(Keywords::FLYING));
}

#[test]
fn benalish_marshal_pumps_the_others() {
    let mut g = game2();
    let m = put(&mut g, 0, "Benalish Marshal");
    let b = put(&mut g, 0, "Grizzly Bears");
    let theirs = put(&mut g, 1, "Grizzly Bears");
    assert_eq!(g.power(m), 3);
    assert_eq!((g.power(b), g.toughness(b)), (3, 3));
    assert_eq!(g.power(theirs), 2);
}

#[test]
fn relic_barrier_taps_an_artifact() {
    let mut g = game2();
    let r = put(&mut g, 0, "Relic Barrier");
    let ring = put(&mut g, 1, "Sol Ring");
    act(&mut g, Action::Activate(r, 0));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert!(g.obj(ring).tapped);
}

#[test]
fn ghoulcallers_bell_mills_each_player_one() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Ghoulcaller's Bell");
    let before = libs(&g);
    act(&mut g, Action::Activate(b, 0));
    settle(&mut g);
    let want: Vec<usize> = before.iter().map(|n| n - 1).collect();
    assert_eq!(libs(&g), want);
}

#[test]
fn intrepid_hero_destroys_only_power_four_or_more() {
    let mut g = game2();
    let h = put(&mut g, 0, "Intrepid Hero");
    let big = put(&mut g, 1, "Colossal Dreadmaw");
    let small = put(&mut g, 1, "Grizzly Bears");
    act(&mut g, Action::Activate(h, 0));
    let offered = object_targets(&g);
    assert!(offered.contains(&big));
    assert!(!offered.contains(&small));
    run(&mut g, pick(vec![Target::Object(big)]));
    assert_eq!(g.obj(big).zone, Zone::Graveyard);
}

#[test]
fn clattering_augur_draws_and_returns_from_the_graveyard() {
    let mut g = game2();
    let c = hand(&mut g, 0, "Clattering Augur");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, first);
    assert_eq!(hand_len(&g, 0), before);
    assert_eq!(life(&g)[0], 39);
    bolt_obj(&mut g, c);
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    act(&mut g, Action::Activate(c, 0));
    settle(&mut g);
    assert_eq!(g.obj(c).zone, Zone::Hand);
}

#[test]
fn lore_broker_loots_every_player() {
    let mut g = game_n(4);
    let l = put(&mut g, 0, "Lore Broker");
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let before = hands(&g);
    let graves: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    act(&mut g, Action::Activate(l, 0));
    settle(&mut g);
    assert_eq!(hands(&g), before);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(now, graves.iter().map(|n| n + 1).collect::<Vec<_>>());
}

#[test]
fn goggles_of_night_scry_and_draw_on_combat_damage_at_four_seats() {
    let mut g = multi(4);
    let goggles = put(&mut g, 0, "Goggles of Night");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(goggles, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    let before = hand_len(&g, 0);
    attack_seat(&mut g, &[b], 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    assert_eq!(hand_len(&g, 0), before + 1);
}

#[test]
fn restless_vents_animates_and_loots_on_attack() {
    let mut g = game2();
    let v = put(&mut g, 0, "Restless Vents");
    act(&mut g, Action::Activate(v, 0));
    settle(&mut g);
    assert!(g.types_of(v).creature);
    assert!(g.has_subtype(v, "Insect"));
    assert_eq!((g.power(v), g.toughness(v)), (2, 3));
    assert!(g.keywords(v).has(Keywords::MENACE));
    hand(&mut g, 0, "Plains");
    let before = hand_len(&g, 0);
    let grave = g.players[0].graveyard.len();
    declare(&mut g, &[v]);
    run(&mut g, yes_or_first);
    assert_eq!(hand_len(&g, 0), before);
    assert_eq!(g.players[0].graveyard.len(), grave + 1, "discarded one, drew one");
}

#[test]
fn hagra_constrictor_enters_with_counters_and_gives_menace() {
    let mut g = game2();
    let h = hand(&mut g, 0, "Hagra Constrictor");
    cast_with(&mut g, h, first);
    assert_eq!(g.obj(h).counters, 2);
    assert!(g.keywords(h).has(Keywords::MENACE));
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!g.keywords(b).has(Keywords::MENACE));
    g.objects[b.0 as usize].counters = 1;
    assert!(g.keywords(b).has(Keywords::MENACE));
}

#[test]
fn shrine_steward_finds_an_aura() {
    let mut g = game2();
    let aura = on_top(&mut g, 0, "Pacifism");
    let s = hand(&mut g, 0, "Shrine Steward");
    cast_with(&mut g, s, yes_or_first);
    assert_eq!(g.obj(aura).zone, Zone::Hand);
}

#[test]
fn captain_america_makes_soldiers_and_heroes_indestructible() {
    let mut g = game2();
    let soldier = put(&mut g, 0, "Precinct Captain");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Captain America, Unbowed");
    cast_with(&mut g, c, first);
    assert!(g.keywords(c).has(Keywords::INDESTRUCTIBLE));
    assert!(g.keywords(soldier).has(Keywords::INDESTRUCTIBLE));
    assert!(!g.keywords(bears).has(Keywords::INDESTRUCTIBLE));
}

#[test]
fn kessig_malcontents_deals_damage_per_human_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Precinct Captain");
    put(&mut g, 2, "Precinct Captain");
    let k = hand(&mut g, 0, "Kessig Malcontents");
    cast_with(&mut g, k, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
}

#[test]
fn ghost_lit_redeemer_gains_life_and_channels() {
    let mut g = game2();
    let r = put(&mut g, 0, "Ghost-Lit Redeemer");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!(life(&g)[0], 42);
    let other = hand(&mut g, 0, "Ghost-Lit Redeemer");
    act(&mut g, Action::Activate(other, 1));
    settle(&mut g);
    assert_eq!(life(&g)[0], 46);
    assert_eq!(g.obj(other).zone, Zone::Graveyard);
}

#[test]
fn assault_strobe_grants_double_strike() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Assault Strobe");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::DOUBLE_STRIKE));
    attack(&mut g, &[b]);
    assert_eq!(life(&g)[1], 36);
}

#[test]
fn roast_hits_only_creatures_without_flying() {
    let mut g = game2();
    let flier = put(&mut g, 1, "Serra Angel");
    let ground = put(&mut g, 1, "Colossal Dreadmaw");
    let c = hand(&mut g, 0, "Roast");
    act(&mut g, Action::Cast(c));
    let offered = object_targets(&g);
    assert!(!offered.contains(&flier));
    run(&mut g, pick(vec![Target::Object(ground)]));
    assert_eq!(g.obj(ground).damage, 5);
}

#[test]
fn bloodlust_inciter_grants_haste() {
    let mut g = game2();
    let i = put(&mut g, 0, "Bloodlust Inciter");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(i, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::HASTE));
}

#[test]
fn will_o_the_wisp_regenerates() {
    let mut g = game2();
    let w = put(&mut g, 0, "Will-o'-the-Wisp");
    act(&mut g, Action::Activate(w, 0));
    settle(&mut g);
    bolt_obj(&mut g, w);
    assert_eq!(g.obj(w).zone, Zone::Battlefield);
    assert!(g.obj(w).tapped);
}

#[test]
fn noose_constrictor_discards_to_grow() {
    let mut g = game2();
    let n = put(&mut g, 0, "Noose Constrictor");
    let card = hand(&mut g, 0, "Plains");
    act(&mut g, Action::ActivateWith(n, 0, card));
    settle(&mut g);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
    assert_eq!((g.power(n), g.toughness(n)), (3, 3));
}

#[test]
fn seedcradle_witch_pumps_and_untaps() {
    let mut g = game2();
    let w = put(&mut g, 0, "Seedcradle Witch");
    let b = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, b);
    act(&mut g, Action::Activate(w, 0));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 5);
    assert!(!g.obj(b).tapped);
}

#[test]
fn acrobatic_leap_pumps_flies_and_untaps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, b);
    let c = hand(&mut g, 0, "Acrobatic Leap");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 5));
    assert!(g.keywords(b).has(Keywords::FLYING));
    assert!(!g.obj(b).tapped);
}

#[test]
fn thwart_the_enemy_prevents_opponents_creature_damage() {
    let mut g = game2();
    let theirs = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Thwart the Enemy");
    turn_of(&mut g, 4, 1);
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    act(&mut g, Action::Attack(theirs));
    act(&mut g, Action::FinishAttacks);
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(c));
    settle(&mut g);
    while g.step != Step::Main2 {
        step(&mut g);
    }
    assert_eq!(life(&g), vec![40, 40]);
}

#[test]
fn firemane_avenger_battalion_burns_and_gains() {
    let mut g = multi(4);
    let f = put(&mut g, 0, "Firemane Avenger");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Grizzly Bears");
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        step(&mut g);
    }
    for x in [f, a, b] {
        act(&mut g, Action::AttackPlayer(x, 2));
    }
    act(&mut g, Action::FinishAttacks);
    run(&mut g, pick(vec![Target::Player(3)]));
    assert_eq!(life(&g)[3], 37);
    assert_eq!(life(&g)[0], 43);
}

#[test]
fn destructive_tampering_destroys_an_artifact() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let c = hand(&mut g, 0, "Destructive Tampering");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(ring))) {
            Action::Target(Target::Object(ring))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
}

#[test]
fn jeskai_charm_puts_a_creature_on_top_of_its_library() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Jeskai Charm");
    act(&mut g, Action::CastModal(c, 0));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(b).zone, Zone::Library);
    assert_eq!(*g.players[1].library.last().unwrap(), b);
}

#[test]
fn jeskai_charm_burns_an_opponent_or_pumps_the_team_at_four_seats() {
    let mut g = game_n(4);
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Jeskai Charm");
    act(&mut g, Action::CastModal(c, 1));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 36, 40]);
    let c = hand(&mut g, 0, "Jeskai Charm");
    act(&mut g, Action::CastModal(c, 3));
    settle(&mut g);
    assert_eq!(g.power(b), 3);
    assert!(g.keywords(b).has(Keywords::LIFELINK));
}

#[test]
fn destructive_tampering_stops_ground_blockers() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Destructive Tampering");
    act(&mut g, Action::CastModal(c, 1));
    settle(&mut g);
    declare(&mut g, &[mine]);
    while !matches!(g.pending, Pending::DeclareBlockers(_)) && g.step != Step::Main2 {
        step(&mut g);
    }
    if matches!(g.pending, Pending::DeclareBlockers(_)) {
        assert!(!g
            .legal_actions()
            .iter()
            .any(|a| matches!(a, Action::Block { .. })));
    }
}

#[test]
fn glimmerlight_makes_a_glimmer_and_equips() {
    let mut g = game2();
    let e = hand(&mut g, 0, "Glimmerlight");
    cast_with(&mut g, e, first);
    let gl = tokens(&g, 0, "Glimmer");
    assert_eq!(gl.len(), 1);
    act(&mut g, Action::Activate(e, 0));
    run(&mut g, pick(vec![Target::Object(gl[0])]));
    assert_eq!((g.power(gl[0]), g.toughness(gl[0])), (2, 2));
}

#[test]
fn burning_tree_emissary_adds_red_and_green() {
    let mut g = game2();
    let b = hand(&mut g, 0, "Burning-Tree Emissary");
    cast_with(&mut g, b, first);
    assert_eq!(g.players[0].pool.len(), 2, "{{R}}{{G}}");
}

#[test]
fn flip_the_switch_counters_and_makes_a_zombie() {
    let mut g = game_with(2, 1);
    let theirs = hand(&mut g, 1, "Lightning Bolt");
    turn_of(&mut g, 4, 1);
    // Seat 1 taps out first so it can't pay {4}.
    let others: Vec<ObjId> = g
        .permanents(1)
        .filter(|&x| g.def_of(x).name != "Mountain")
        .collect();
    for x in others {
        tap(&mut g, x);
    }
    act(&mut g, Action::Cast(theirs));
    act(&mut g, Action::Target(Target::Player(0)));
    priority_to(&mut g, 0);
    let f = hand(&mut g, 0, "Flip the Switch");
    act(&mut g, Action::Cast(f));
    run(&mut g, pick(vec![Target::Object(theirs)]));
    assert_eq!(life(&g)[0], 40);
    assert_eq!(tokens(&g, 0, "Zombie").len(), 1);
}

#[test]
fn wort_returns_a_goblin_card_on_upkeep() {
    let mut g = game2();
    put(&mut g, 0, "Wort, Boggart Auntie");
    let goblin = graveyard(&mut g, 0, "Wort, Boggart Auntie");
    turn_of(&mut g, 4, 1);
    advance(&mut g, |g| {
        g.turn == 5 && !g.triggered.is_empty()
            || g.turn == 5 && matches!(g.pending, Pending::ChooseTarget(_) | Pending::Decide(_))
    });
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(goblin))) {
            Action::Target(Target::Object(goblin))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(goblin).zone, Zone::Hand);
}

#[test]
fn restless_ridgeline_animates_and_pumps_another_attacker() {
    let mut g = game2();
    let r = put(&mut g, 0, "Restless Ridgeline");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::Activate(r, 0));
    settle(&mut g);
    assert_eq!((g.power(r), g.toughness(r)), (3, 4));
    assert!(g.has_subtype(r, "Dinosaur"));
    declare(&mut g, &[r, b]);
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 4);
    assert!(!g.obj(b).tapped);
}

#[test]
fn reaper_king_pumps_scarecrows_and_destroys_on_another() {
    let mut g = game_with(2, 7);
    let k = put(&mut g, 0, "Reaper King");
    let ring = put(&mut g, 1, "Sol Ring");
    let other = hand(&mut g, 0, "Reaper King");
    act(&mut g, Action::Cast(other));
    run(&mut g, pick(vec![Target::Object(ring)]));
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    let _ = k;
}

#[test]
fn filter_out_returns_noncreature_nonland_permanents() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let bears = put(&mut g, 1, "Grizzly Bears");
    let land = put(&mut g, 1, "Island");
    let c = hand(&mut g, 0, "Filter Out");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(ring).zone, Zone::Hand);
    assert_eq!(g.obj(bears).zone, Zone::Battlefield);
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
}

#[test]
fn boil_destroys_all_islands() {
    let mut g = game2();
    let island = put(&mut g, 1, "Island");
    let forest = put(&mut g, 1, "Forest");
    let c = hand(&mut g, 0, "Boil");
    cast_with(&mut g, c, first);
    assert_eq!(g.obj(island).zone, Zone::Graveyard);
    assert_eq!(g.obj(forest).zone, Zone::Battlefield);
}

#[test]
fn displacement_wave_returns_permanents_up_to_x() {
    let mut g = game2();
    let small = put(&mut g, 1, "Grizzly Bears");
    let big = put(&mut g, 1, "Serra Angel");
    let land = put(&mut g, 1, "Island");
    let c = hand(&mut g, 0, "Displacement Wave");
    act(&mut g, Action::CastX(c, 2));
    settle(&mut g);
    assert_eq!(g.obj(small).zone, Zone::Hand);
    assert_eq!(g.obj(big).zone, Zone::Battlefield);
    assert_eq!(g.obj(land).zone, Zone::Battlefield);
}

#[test]
fn meltdown_destroys_artifacts_up_to_x() {
    let mut g = game2();
    let ring = put(&mut g, 1, "Sol Ring");
    let barrier = put(&mut g, 1, "Relic Barrier");
    let c = hand(&mut g, 0, "Meltdown");
    act(&mut g, Action::CastX(c, 1));
    settle(&mut g);
    assert_eq!(g.obj(ring).zone, Zone::Graveyard);
    assert_eq!(g.obj(barrier).zone, Zone::Battlefield);
}

#[test]
fn vengeful_possession_steals_untaps_hastes_and_loots() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    tap(&mut g, b);
    let c = hand(&mut g, 0, "Vengeful Possession");
    hand(&mut g, 0, "Plains");
    let grave = g.players[0].graveyard.len();
    cast_with(&mut g, c, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            yes_or_first(g)
        }
    });
    assert_eq!(g.obj(b).controller, 0);
    assert!(!g.obj(b).tapped);
    assert!(g.keywords(b).has(Keywords::HASTE));
    assert_eq!(
        g.players[0].graveyard.len(),
        grave + 2,
        "the spell and the discard"
    );
    turn_of(&mut g, 4, 1);
    assert_eq!(g.obj(b).controller, 1);
}

#[test]
fn serum_visionary_draws_and_scries() {
    let mut g = game2();
    let s = hand(&mut g, 0, "Serum Visionary");
    let before = hand_len(&g, 0);
    cast_with(&mut g, s, first);
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn ichorspit_basilisk_gives_poison() {
    let mut g = game2();
    let b = put(&mut g, 0, "Ichorspit Basilisk");
    attack(&mut g, &[b]);
    assert_eq!(g.players[1].poison, 1);
}

#[test]
fn burst_of_strength_counters_and_untaps() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    tap(&mut g, b);
    let c = hand(&mut g, 0, "Burst of Strength");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).counters, 1);
    assert!(!g.obj(b).tapped);
}

#[test]
fn stun_stops_a_blocker_and_draws() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let c = hand(&mut g, 0, "Stun");
    let before = hand_len(&g, 0);
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert!(g.keywords(b).has(Keywords::CANT_BLOCK));
    assert_eq!(hand_len(&g, 0), before);
}

#[test]
fn smashing_spree_pumps_an_attacker() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let idle = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Smashing Spree");
    declare(&mut g, &[b]);
    priority_to(&mut g, 0);
    act(&mut g, Action::Cast(c));
    assert!(!object_targets(&g).contains(&idle));
    run(&mut g, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 5);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}

#[test]
fn lothlorien_lookout_scries_on_attack() {
    let mut g = game2();
    let l = put(&mut g, 0, "Lothl\u{f3}rien Lookout");
    declare(&mut g, &[l]);
    let mut decided = false;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::Decide(_)) {
            decided = true;
        }
        first(g)
    });
    assert!(decided, "the scry asked");
}

#[test]
fn shelobs_ambush_pumps_and_makes_food() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Shelob's Ambush");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (3, 4));
    assert!(g.keywords(b).has(Keywords::DEATHTOUCH));
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn stew_the_coneys_bites_and_makes_food() {
    let mut g = game2();
    let mine = put(&mut g, 0, "Colossal Dreadmaw");
    let theirs = put(&mut g, 1, "Serra Angel");
    let c = hand(&mut g, 0, "Stew the Coneys");
    act(&mut g, Action::Cast(c));
    run(&mut g, pick(vec![Target::Object(mine), Target::Object(theirs)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(mine).damage, 0);
    assert_eq!(tokens(&g, 0, "Food").len(), 1);
}

#[test]
fn galadriel_counters_on_entering_and_treasure_on_attack() {
    let mut g = game_with(2, 7);
    let b = put(&mut g, 0, "Grizzly Bears");
    let gal = hand(&mut g, 0, "Galadriel, Gift-Giver");
    act(&mut g, Action::Cast(gal));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        if l.contains(&Action::Target(Target::Object(b))) {
            Action::Target(Target::Object(b))
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(b).counters, 1);
    assert_eq!(g.obj(gal).counters, 0);
    g.objects[gal.0 as usize].since_turn = 0;
    declare(&mut g, &[gal]);
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        *l.iter().find(|a| matches!(a, Action::Mode(2))).unwrap_or(&l[0])
    });
    assert_eq!(tokens(&g, 0, "Treasure").len(), 1);
}

#[test]
fn cunning_lethemancer_makes_each_player_discard_at_four_seats() {
    let mut g = game_n(4);
    put(&mut g, 0, "Cunning Lethemancer");
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    // Measured at seat 0's upkeep: cleanup discards of other turns don't count.
    advance(&mut g, |g| g.turn == 7 && g.step == Step::Upkeep);
    let graves: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    turn_of(&mut g, 7, 0);
    let now: Vec<usize> = (0..4).map(|p| g.players[p].graveyard.len()).collect();
    assert_eq!(now, graves.iter().map(|n| n + 1).collect::<Vec<_>>());
}

#[test]
fn tome_scour_mills_the_target_player_five_at_four_seats() {
    let mut g = game_n(4);
    let before = libs(&g);
    let c = hand(&mut g, 0, "Tome Scour");
    cast_with(&mut g, c, pick(vec![Target::Player(2)]));
    assert_eq!(libs(&g), vec![before[0], before[1], before[2] - 5, before[3]]);
}

#[test]
fn mental_note_mills_two_and_draws() {
    let mut g = game2();
    let before = g.players[0].library.len();
    let c = hand(&mut g, 0, "Mental Note");
    cast_with(&mut g, c, first);
    assert_eq!(g.players[0].library.len(), before - 3);
}

#[test]
fn nezumi_informant_makes_each_opponent_discard_at_four_seats() {
    let mut g = game_n(4);
    for p in 0..4 {
        hand(&mut g, p, "Plains");
    }
    let n = hand(&mut g, 0, "Nezumi Informant");
    let before = hands(&g);
    cast_with(&mut g, n, first);
    assert_eq!(
        hands(&g),
        vec![before[0] - 1, before[1] - 1, before[2] - 1, before[3] - 1]
    );
}

#[test]
fn gulping_scraptrap_proliferates_on_entering() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let s = hand(&mut g, 0, "Gulping Scraptrap");
    cast_with(&mut g, s, |g: &Game| {
        let l = g.legal_actions();
        let chosen = matches!(&g.decision, Some(Decision::Proliferate { picked, .. }) if picked.contains(&b));
        if !chosen && l.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn moonfolk_puzzlemaker_scries_when_tapped() {
    let mut g = game2();
    let m = put(&mut g, 0, "Moonfolk Puzzlemaker");
    let tapper = put(&mut g, 0, "Arashin Sunshield");
    act(&mut g, Action::Activate(tapper, 0));
    let mut decided = false;
    run(&mut g, |g: &Game| {
        if matches!(g.pending, Pending::Decide(_)) {
            decided = true;
        }
        pick(vec![Target::Object(m)])(g)
    });
    assert!(g.obj(m).tapped);
    assert!(decided, "the scry asked");
}

#[test]
fn archive_dragon_has_ward_and_enters() {
    let mut g = game_with(2, 7);
    let a = hand(&mut g, 0, "Archive Dragon");
    cast_with(&mut g, a, first);
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
    assert!(g.def_of(a).ward.is_some());
}

#[test]
fn jeskai_banner_and_dimir_cluestone_sacrifice_to_draw() {
    let mut g = game2();
    for name in ["Jeskai Banner", "Dimir Cluestone"] {
        let x = put(&mut g, 0, name);
        let before = hand_len(&g, 0);
        let n = g.def_of(x).activated.len() - 1;
        act(&mut g, Action::Activate(x, n));
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), before + 1, "{name}");
        assert_eq!(g.obj(x).zone, Zone::Graveyard, "{name}");
    }
}

#[test]
fn tormented_soul_cant_block_and_cant_be_blocked() {
    let mut g = game2();
    let s = put(&mut g, 0, "Tormented Soul");
    assert!(g.keywords(s).has(Keywords::CANT_BLOCK));
    assert!(g.keywords(s).has(Keywords::UNBLOCKABLE));
}

/// The sacrifice victims offered for ability `n` of `src`.
fn victims(g: &Game, src: ObjId, n: usize) -> Vec<ObjId> {
    g.legal_actions()
        .into_iter()
        .filter_map(|a| match a {
            Action::ActivateWith(x, k, v) if x == src && k == n => Some(v),
            _ => None,
        })
        .collect()
}

#[test]
fn crawling_chorus_leaves_a_mite() {
    let mut g = game2();
    let c = put(&mut g, 0, "Crawling Chorus");
    assert_eq!(g.def_of(c).toxic, 1);
    bolt_obj(&mut g, c);
    assert_eq!(tokens(&g, 0, "Phyrexian Mite").len(), 1);
}

#[test]
fn mirran_banesplitter_attaches_on_entering() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let m = hand(&mut g, 0, "Mirran Banesplitter");
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (4, 2));
}

#[test]
fn moonsnare_specialist_bounces_up_to_one_creature() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let m = hand(&mut g, 0, "Moonsnare Specialist");
    cast_with(&mut g, m, pick(vec![Target::Object(b)]));
    assert_eq!(g.obj(b).zone, Zone::Hand);
}

#[test]
fn tibalt_makes_a_devil_and_stops_opponents_gaining_life() {
    let mut g = game2();
    let t = put(&mut g, 0, "Tibalt, Rakish Instigator");
    g.objects[t.0 as usize].loyalty = 5;
    assert!(g.def_of(t).opponents_cant_gain_life);
    act(&mut g, Action::Loyalty(t, 0));
    settle(&mut g);
    let devils = tokens(&g, 0, "Devil");
    assert_eq!(devils.len(), 1);
    assert_eq!((g.power(devils[0]), g.toughness(devils[0])), (1, 1));
}

#[test]
fn trial_of_ambition_edicts_the_target_opponent_at_four_seats() {
    let mut g = game_n(4);
    let theirs = put(&mut g, 2, "Grizzly Bears");
    let other = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Trial of Ambition");
    cast_with(&mut g, t, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(theirs).zone, Zone::Graveyard);
    assert_eq!(g.obj(other).zone, Zone::Battlefield);
}

#[test]
fn restart_sequence_reanimates() {
    let mut g = game2();
    let a = graveyard(&mut g, 0, "Serra Angel");
    let r = hand(&mut g, 0, "Restart Sequence");
    cast_with(&mut g, r, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).zone, Zone::Battlefield);
}

#[test]
fn acolyte_of_aclazotz_drains_each_opponent_at_four_seats() {
    let mut g = game_n(4);
    let a = put(&mut g, 0, "Acolyte of Aclazotz");
    let b = put(&mut g, 0, "Grizzly Bears");
    let v = victims(&g, a, 0);
    assert!(v.contains(&b));
    assert!(!v.contains(&a), "another");
    act(&mut g, Action::ActivateWith(a, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(life(&g), vec![41, 39, 39, 39]);
}

#[test]
fn malevolent_awakening_trades_a_creature_for_a_creature_card() {
    let mut g = game2();
    let m = put(&mut g, 0, "Malevolent Awakening");
    let angel = graveyard(&mut g, 0, "Serra Angel");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(victims(&g, m, 0).contains(&b));
    act(&mut g, Action::ActivateWith(m, 0, b));
    run(&mut g, pick(vec![Target::Object(angel)]));
    assert_eq!(g.obj(angel).zone, Zone::Hand);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
}

#[test]
fn tymaret_sacrifices_to_burn_and_returns_from_the_graveyard_at_four_seats() {
    let mut g = game_n(4);
    let t = put(&mut g, 0, "Tymaret, the Murder King");
    let b = put(&mut g, 0, "Grizzly Bears");
    assert!(!victims(&g, t, 0).contains(&t), "another");
    act(&mut g, Action::ActivateWith(t, 0, b));
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    bolt_obj(&mut g, t);
    assert_eq!(g.obj(t).zone, Zone::Graveyard);
    let b2 = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(t, 1, b2));
    settle(&mut g);
    assert_eq!(g.obj(t).zone, Zone::Hand);
    assert_eq!(g.obj(b2).zone, Zone::Graveyard);
}

#[test]
fn primal_bellow_pumps_per_forest() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Primal Bellow");
    cast_with(&mut g, c, pick(vec![Target::Object(b)]));
    assert_eq!((g.power(b), g.toughness(b)), (7, 7), "five Forests");
}

#[test]
fn core_prowler_has_infect_and_proliferates_on_death() {
    let mut g = game2();
    let c = put(&mut g, 0, "Core Prowler");
    assert!(g.def_of(c).infect);
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let bolt = hand(&mut g, 0, "Lightning Bolt");
    act(&mut g, Action::Cast(bolt));
    act(&mut g, Action::Target(Target::Object(c)));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        let chosen = matches!(&g.decision, Some(Decision::Proliferate { picked, .. }) if picked.contains(&b));
        if !chosen && l.contains(&Action::Pick(b)) {
            Action::Pick(b)
        } else if l.contains(&Action::Yes) {
            Action::Yes
        } else {
            l[0]
        }
    });
    assert_eq!(g.obj(c).zone, Zone::Graveyard);
    assert_eq!(g.obj(b).counters, 2);
}

#[test]
fn dimir_house_guard_regenerates_and_transmutes() {
    let mut g = game2();
    let h = put(&mut g, 0, "Dimir House Guard");
    let b = put(&mut g, 0, "Grizzly Bears");
    act(&mut g, Action::ActivateWith(h, 0, b));
    settle(&mut g);
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    bolt_obj(&mut g, h);
    assert_eq!(g.obj(h).zone, Zone::Battlefield, "regenerated");
    let four = on_top(&mut g, 0, "Ardent Elementalist");
    let card = hand(&mut g, 0, "Dimir House Guard");
    act(&mut g, Action::Activate(card, 1));
    run(&mut g, |g: &Game| {
        let l = g.legal_actions();
        *l.iter().find(|a| **a == Action::Pick(four)).unwrap_or(&l[0])
    });
    assert_eq!(g.obj(four).zone, Zone::Hand);
    assert_eq!(g.obj(card).zone, Zone::Graveyard);
}

#[test]
fn phyrexian_awakening_incubates_four() {
    let mut g = game2();
    let p = hand(&mut g, 0, "Phyrexian Awakening");
    cast_with(&mut g, p, first);
    let inc = tokens(&g, 0, "Incubator");
    assert_eq!(inc.len(), 1);
    assert_eq!(g.obj(inc[0]).counters, 4);
}

#[test]
fn crystalline_armor_pumps_per_land_and_gives_trample() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let a = hand(&mut g, 0, "Crystalline Armor");
    cast_with(&mut g, a, pick(vec![Target::Object(b)]));
    assert_eq!(g.power(b), 2 + 25);
    assert!(g.keywords(b).has(Keywords::TRAMPLE));
}
