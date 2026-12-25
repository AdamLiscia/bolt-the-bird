//! Cards push 5, lane SE (post-rotation Standard). Scripts in src/scripts/w5_se.rs. Helpers from handoff/push4/test_helpers.rs.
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

/// Declares `attackers` (at seat `q` in a multi-combat game) and resolves the triggers with `f`.
fn attack(g: &mut Game, attackers: &[ObjId], q: usize, f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::DeclareAttackers(_)) {
        guard += 1;
        assert!(guard < 200, "no attack: {:?} {:?}", g.step, g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            first(g)
        };
        act(g, a);
    }
    for &a in attackers {
        if g.multi_combat {
            act(g, Action::AttackPlayer(a, q));
        } else {
            act(g, Action::Attack(a));
        }
    }
    act(g, Action::FinishAttacks);
    run(g, f);
}

fn zone(g: &Game, x: ObjId) -> Zone {
    g.obj(x).zone
}

fn murder(g: &mut Game, p: usize, x: ObjId) {
    let m = hand(g, p, "Murder");
    cast_with(g, m, pick(vec![Target::Object(x)]));
}

#[test]
fn every_lane_w5_se_card_is_supported() {
    // Parked, one line each (newest sets first, as the list).
    // Dragonfly Swarm: [needs:branch] intervening-if "a Lesson card in your graveyard" (no Condition)
    // Walltop Sentries: [needs:branch] intervening-if "a Lesson card in your graveyard" (no Condition)
    // Zuko, Conflicted: [needs:other] needs return under an opponent's control — exile and return only goes to the owner
    // Air Nomad Legacy: [needs:other] its +1/+1 ignores flying granted by other static abilities
    // Azula, On the Hunt: [needs:other] needs firebending — mana that lasts until end of combat
    // Benevolent River Spirit: [needs:cost] needs waterbend — no waterbend spell cost
    // Bitter Work: [needs:other] needs "whenever you attack a player with a creature with power 4 or greater" trigger — no attack trigger filtered by power
    // Boomerang Basics: [needs:branch] draw if you controlled the returned permanent: no W3cBCond on who controlled the target
    // Bumi, King of Three Trials: [needs:count] "choose up to X" modes, X the Lesson cards in your graveyard
    // Buzzard-Wasp Colony: [needs:counters] "put its counters on this creature": PutDeadCountersOn needs a target slot and CreatureDiesWith includes the source (the ETB sacrifice exists: MaySacrificeArtifactOrCreature)
    // Combustion Man: [needs:branch] needs "unless its controller has it deal damage to them" — no Decision for the target's controller to take the damage instead
    // Crashing Wave: [needs:cost] needs waterbend {X} as an additional cost — no such cost
    // Cruel Administrator: [needs:token=2/2 red Soldier with firebending 1][needs:other] firebending mana that lasts until end of combat
    // Dai Li Agents: [needs:other] "earthbend 1, then earthbend 1" may pick the same land twice, but two identical target slots are kept distinct (the drain count exists now: W3cA plus_counter)
    // Earth Kingdom General: [needs:counters] needs "you put +1/+1 counters on a creature" with the number — the trigger there counts any counters on anything
    // Energybending: [needs:other] lands you control gain all basic land types until end of turn
    // Fire Nation Attacks: [needs:token=2/2 red Soldier with firebending 1][needs:other] firebending mana that lasts until end of combat
    // Fire Sages: [needs:other] needs firebending — mana that lasts until end of combat (the pool empties each step)
    // Flopsie, Bumi's Buddy: [needs:other] needs can't be blocked by more than one creature for your creatures with power 4 or greater — also power-filtered scope
    // Hama, the Bloodbender: [needs:cost][needs:zone-cast] waterbend in a spell's cost: only ward's cost can be paid by tapping artifacts and creatures; and casting the exiled card while you control Hama.
    // Hei Bai, Spirit of Balance: [needs:counters] its counters move as it leaves the battlefield; also "sacrifice another" creature or artifact
    // Hermitic Herbalist: [needs:cost] needs Lesson-only mana — mana can be limited to creature spells, not to Lesson spells
    // Honest Work: [needs:other] needs Aura that renames the creature and gives it a mana ability — no name change or granted {T}: Add {C}
    // Invasion Submersible: [needs:cost] needs waterbend activation cost — artifacts and creatures tapped to help pay
    // Jeong Jeong, the Deserter: [needs:keyword-trigger][needs:copy] firebending mana: nothing adds mana that lasts until end of combat; and copying your next Lesson spell this turn.
    // Joo Dee, One of Many: [needs:choice] "sacrifice an artifact or creature" as an effect: only the "you may" form exists.
    // June, Bounty Hunter: [needs:other] can't be blocked as long as you've drawn two or more cards this turn
    // Katara, Bending Prodigy: [needs:cost] waterbend in an activation cost: only ward's cost can be paid by tapping artifacts and creatures.
    // Kyoshi Island Plaza: [needs:count] search for up to X basic lands, X the Shrines you control
    // Lo and Li, Twin Tutors: [needs:other] needs lifelink for spells you control — a static reaches permanents only, not Lesson spells
    // Long Feng, Grand Secretariat: [needs:other] needs one trigger for a creature or land you control dying — a land creature would trigger both halves
    // North Pole Patrol: [needs:cost] waterbend on an activated ability
    // Ruinous Waterbending: [needs:cost][needs:branch] optional waterbend additional cost, and a rider if it was paid
    // Seismic Sense: [needs:count] needs look at the top X — X the lands you control
    // Serpent of the Pass: [needs:cost] needs a reduction by noncreature, nonland cards in your graveyard and flash with Lessons — neither exists
    // Sokka, Lateral Strategist: [needs:other] needs attack trigger that counts other attackers as they are declared — GateAttackingAtLeast counts again on resolution
    // Solstice Revelations: [needs:zone-cast] exile until nonland, free cast if its mana value is less than the Mountains you control
    // Sparring Dummy: [needs:other] mill a card, may take a milled land, gain life if a Lesson was milled
    // Sun Warriors: [needs:keyword-trigger] firebending mana: nothing adds mana that lasts until end of combat.
    // Teo, Spirited Glider: [needs:other] needs "one or more of your fliers attack" trigger — with a rider on discarding a nonland card
    // The Boulder, Ready to Rumble: [needs:count] needs earthbend X — earthbend takes a fixed number, not the creatures with power 4 or greater
    // Tiger-Dillo: [needs:other] needs "can't attack or block unless you control another creature with power 4 or greater" — no such flag
    // Tundra Tank: [needs:other] needs firebending — mana that lasts until end of combat (the pool empties each step)
    // Uncle Iroh: [needs:other] needs firebending — no mana that lasts until end of combat
    // Unlucky Cabbage Merchant: [needs:branch] "if you search your library this way": nothing puts the source on the bottom of the library only after the search is made.
    // Water Tribe Rallier: [needs:cost] needs waterbend on an activated ability
    // White Lotus Hideout: [needs:cost] needs mana restricted to two card types — only one subtype (Lesson or Shrine) can be named
    // Wolfbat: [needs:counters] needs second-draw trigger from the graveyard — returning with a finality counter
    // Zuko, Exiled Prince: [needs:keyword-trigger] firebending mana: nothing adds mana that lasts until end of combat.
    // Beetle-Headed Merchants: [needs:choice] needs "you may sacrifice another creature or artifact" — the effect there allows the source
    // Bumi Bash: [needs:other] target "land creature or nonbasic land": no union filter (the damage count exists now: W3cA lands you control)
    // Deadly Precision: [needs:cost] pay {4} or sacrifice an artifact or creature — only creature-or-pay exists
    // Earth Rumble Wrestlers: [needs:branch] a "you control a land creature or a land entered this turn" static condition.
    // Fire Nation Cadets: [needs:branch] needs "as long as a Lesson card is in your graveyard" — no such condition
    // First-Time Flyer: [needs:branch] needs static on a subtype card in your graveyard — no Lesson-in-graveyard condition
    // Flexible Waterbender: [needs:cost] needs waterbend activation cost — artifacts and creatures tapped to help pay
    // Foggy Swamp Hunters: [needs:count] needs "drawn two or more cards this turn" static condition — the count exists, no StaticCondition reads it
    // Foggy Swamp Vinebender: [needs:cost] waterbend cost on an activated ability — only ward-waterbend (The Unagi) exists
    // Geyser Leaper: [needs:cost] needs waterbend on an activated ability
    // Giant Koi: [needs:cost] needs waterbend — no waterbend activation cost
    // Messenger Hawk: [needs:count] needs "drawn two or more cards this turn" static condition — the count exists, no StaticCondition reads it
    // Path to Redemption: [needs:other] "exile enchanted creature" after the Aura is sacrificed as a cost: ExileEnchanted needs the Aura on the battlefield.
    // Platypus-Bear: [needs:other] "attack as though it didn't have defender" condition — no static checks for a Lesson card in your graveyard
    // Razor Rings: [needs:count] needs life gain equal to excess damage — excess damage is only counted for tokens
    // Rough Rhino Cavalry: [needs:other] needs firebending — mana that lasts until end of combat
    // Sold Out: [needs:branch] effect if the target was dealt damage this turn — only a target filter exists
    // Swampsnare Trap: [needs:cost] needs cost reduction for targeting a creature with flying — no such CostReduction
    // Turtle-Duck: [needs:count] needs base power alone until end of turn — the effect sets toughness too
    // Vindictive Warden: [needs:other] firebending mana that lasts until end of combat
    // Waterbending Lesson: [needs:cost] needs waterbend — discard unless you waterbend {2}
    // Watery Grasp: [needs:cost] needs waterbend — no waterbend activation cost; also no "its owner shuffles it into their library" for the enchanted creature
    // Anti-Venom, Horrifying Healer: [needs:counters] damage to itself replaced by +1/+1 counters — no static prevents it and puts that many counters
    // Behold the Sinister Six!: [needs:other] targets with different names — no up-to-six different-name graveyard target slots
    // Eddie Brock // Venom, Lethal Protector: [needs:count] needs sacrifice with X = its mana value — Venom's draw X, then a permanent of mana value X or less
    // Gwen Stacy // Ghost-Spider: [needs:zone-cast] play the exiled card for as long as you control the source; also a two-counter cost on the back
    // Gwenom, Remorseless: [needs:zone-cast][needs:cost] playing from the top of your library until end of turn, paying life for the mana cost.
    // Miles Morales // Ultimate Spider-Man: [needs:counters] doubling each kind of counter on several creatures — DoubleCounters takes only target slots, and becoming colorless has no effect
    // Mister Negative: [needs:other] needs exchange of life totals between players — and "life lost this way"
    // Norman Osborn // Green Goblin: [needs:zone-cast] granted mayhem for graveyard cards, and a discount for spells cast from your graveyard
    // Spider-Verse: [needs:copy] needs a copy of a permanent spell you cast from outside your hand — no such trigger-and-copy, and the legend rule is off only for all your permanents, not for Spiders
    // Arachne, Psionic Weaver: [needs:cost][needs:choice] web-slinging on the card itself; and a card type chosen after looking at an opponent's hand.
    // Black Cat, Cunning Thief: [needs:zone-cast] look at an opponent's top nine, exile two face down, play them with any mana
    // Carnage, Crimson Chaos: [needs:other] needs lasting granted abilities on the returned creature — must attack, and sacrifice on combat damage
    // Cheering Crowd: [needs:choice][needs:counters] a trigger on each player's first main phase in which that player chooses.
    // Electro, Assaulting Battery: [needs:cost] needs unspent red mana kept between steps — only green can be kept; also no "you may pay {X}. When you do" on leaving
    // Friendly Neighborhood: [needs:other] an ability granted to an enchanted land ignores "Activate only as a sorcery" (human_citizen_1_1_green_white exists)
    // Hydro-Man, Fluid Felon: [needs:other] a creature that becomes a land until your next turn.
    // Interdimensional Web Watch: [needs:cost] mana spendable only on spells cast from exile
    // Iron Spider, Stark Upgrade: [needs:counters][needs:cost] +1/+1 counter on each artifact creature and/or Vehicle — also removing counters from among artifacts as a cost
    // J. Jonah Jameson: [needs:other] attack trigger filtered by keyword — no When for your creature with menace attacking
    // Kraven the Hunter: [needs:other] needs "a creature with the greatest power among its controller's dies" trigger — no dies trigger compares power
    // Lady Octopus, Inspired Inventor: [needs:zone-cast] cast an artifact from hand free by its counters; also a first-or-second-draw trigger
    // Maximum Carnage: [needs:other] needs "attack each combat if able, other than you" — no such requirement
    // Morlun, Devourer of Spiders: [needs:count] needs enters-trigger damage equal to the X it was cast with — DamageX reads the trigger's own X, which is 0
    // Mysterio, Master of Illusion: [needs:token=3/3 blue Illusion Villain] needs new token: a 3/3 blue Illusion Villain creature token — also needs exiling those tokens when the source leaves
    // Origin of Spider-Man: [needs:other] needs a permanent type change on a target ("becomes a legendary Spider Hero") — chapter II
    // Oscorp Industries: [needs:zone-cast] mayhem on a land; also an enters-from-a-graveyard trigger
    // Parker Luck: [needs:other] two target players who each lose life by the other's revealed card.
    // Radioactive Spider: [needs:other] search for a card that's both a Spider and a Hero
    // Rent Is Due: [needs:choice] choice of untapped creatures and/or Treasures to tap on resolution — no such Decision
    // Rocket-Powered Goblin Glider: [needs:zone-cast][needs:branch] an "if it was cast from your graveyard" condition for an enters trigger.
    // Scarlet Spider, Ben Reilly: [needs:cost] needs web-slinging as a cost with the returned creature's mana value — only granted web-slinging exists
    // Shadow of the Goblin: [needs:other] trigger on a land played or a spell cast from anywhere other than your hand
    // Silk, Web Weaver: [needs:cost] web-slinging as the card's own alternative cost (human_citizen_1_1_green_white exists)
    // Spider-Ham, Peter Porker: [needs:other] lord scope over several subtypes — Scope::OtherYourSubtype takes one, and stacking it counts a creature with two types twice
    // Spider-Man 2099: [needs:branch] cast restriction by turn number — also needs "played a land or cast a spell from outside your hand this turn"
    // Spider-Sense: [needs:cost] web-slinging — no alternative cost returns a tapped creature you control
    // Superior Spider-Man: [needs:copy] enters as a copy of a graveyard creature card with its own name and a 4/4 Spider Human Hero body, then exiles it (only token copies of graveyard cards exist)
    // Symbiote Spider-Man: [needs:other] needs giving a target this card's other abilities for good — Find New Host
    // The Clone Saga: [needs:choice] surveil 3 keeps the cards in their original order without asking — also a delayed copy of the next creature spell, and a chosen card name trigger
    // The Spot, Living Portal: [needs:other] exile linked to the source from the battlefield and a graveyard, returned to hands after it goes to the library's bottom.
    // Urban Retreat: [needs:cost] needs "return a tapped creature you control" as an activation cost — also no "put this card from your hand onto the battlefield"
    // With Great Power . . .: [needs:other] "enchant creature you control" rechecked as a state-based action; damage to you redirected
    // Alien Symbiosis: [needs:zone-cast] casting from the graveyard by discarding any card: retrace takes a land card only.
    // Costume Closet: [needs:other] needs "a modified creature you control leaves the battlefield" — no such trigger
    // Damage Control Crew: [needs:other] needs a graveyard target with mana value 4 or greater — graveyard filters have only a maximum
    // Madame Web, Clairvoyant: [needs:zone-cast] casting only Spider and noncreature spells from the top of your library — no such top-of-library permission
    // Pictures of Spider-Man: [needs:other] look at the top cards and take up to two of a type — LookAtTop takes one
    // Rhino, Barreling Brute: [needs:branch] condition on casting a spell with mana value 4 or greater this turn — no such condition
    // Sandman's Quicksand: [needs:branch] another effect if the mayhem cost was paid
    // Secret Identity: [needs:other] becomes a creature type with base power and toughness until end of turn, keeping its colours — BecomeBaseEot sets colours
    // Silver Sable, Mercenary Leader: [needs:other] target filter for modified creatures — only a static scope exists
    // Spider-Man India: [needs:cost] web-slinging — no alternative cost returns a tapped creature you control
    // Spider-Man Noir: [needs:count] surveil X, X the counters on the lone attacker: surveil takes a fixed number (AttacksAlone now knows the attacker)
    // Spider-Slayer, Hatred Honed: [needs:other][needs:token=1/1 colorless Robot artifact creature with flying, two tapped] trigger: this deals damage to a Spider (that creature is destroyed)
    // Spider-UK: [needs:cost] needs web-slinging as the card's own cost — only granted to other spells
    // Spiders-Man, Heroic Horde: [needs:cost] needs web-slinging as the card's own cost — and "cast using web-slinging"
    // Superior Foes of Spider-Man: [needs:zone-cast] needs playable until you exile another card with the source — exiled cards are playable for fixed durations only
    // Terrific Team-Up: [needs:cost] {2} less if you control a permanent with mana value 4 or greater
    // Wall Crawl: [needs:other] needs "can't be blocked by creatures with defender" — no evasion against a keyword
    // Wisecrack: [needs:branch] "if that creature is attacking" rider with damage to its controller — no such condition or effect
    // Doc Ock, Sinister Scientist: [needs:branch] static on the number of cards in your graveyard — only threshold (seven) exists; also base power and toughness while true
    // Eerie Gravestone: [needs:choice] needs "mill four, you may take a creature card" — the return there is not optional
    // Grow Extra Arms: [needs:cost] cost reduction by the target's subtype — Reduction has no such case
    // Pumpkin Bombardment: [needs:cost] additional cost: discard a card or pay {2}
    // Skyward Spider: [needs:branch] needs "as long as it's modified" static condition — modified is only a scope for your creatures
    // Spider-Man, Brooklyn Visionary: [needs:cost] web-slinging as a card's own alternative cost — only the granted one exists (GrPdExt::legendary_web_slinging).
    // Spider-Man, Web-Slinger: [needs:cost] web-slinging — an alternative cost that also returns a tapped creature you control to hand
    // Stegron the Dinosaur Man: [needs:other] needs a target that gains a creature type until end of turn — only the source can
    // Adagia, Windswept Bastion: [needs:copy] needs a token copy "except it's legendary" — token copies can only drop legendary
    // Alpharael, Stonechosen: [needs:keyword-trigger] void — nothing records a nonland permanent leaving or a spell warped this turn
    // Famished Worldsire: [needs:other] devour land — devour takes creatures only; also look at X cards by power and put lands onto the battlefield.
    // Quantum Riddler: [needs:other] draw replacement: with one or fewer cards in hand, draw that many plus one
    // Sami, Wildcat Captain: [needs:cost] affinity for artifacts on your spells — no granted affinity
    // Sothera, the Supervoid: [needs:other] needs the death trigger where each opponent chooses a creature to exile, and the return when it's sacrificed — neither exists
    // The Dominion Bracelet: [needs:other][needs:cost] control target opponent during their next turn, for {X} less by the equipped creature's power
    // The Endstone: [needs:count] your life total becomes half your starting life total, rounded up
    // Uthros, Titanic Godcore: [needs:other][needs:counters] station (charge counters from tapping another creature, its power in counters) and the ability unlocked at 12+
    // Weftwalking: [needs:cost] needs "the first spell each player casts during each of their turns may be cast free" — no such alternative cost
    // Archenemy's Charm: [needs:other] creature-or-planeswalker card graveyard filter — Filter has none
    // Astelli Reclaimer: [needs:count] mana spent to cast it as a target's mana value cap — no such filter on an enters trigger.
    // Bioengineered Future: [needs:counters] needs "enters with an additional +1/+1 counter for each land that entered this turn" — no count of lands that entered under your control this turn
    // Chorale of the Void: [needs:keyword-trigger] needs void — a nonland permanent left the battlefield or a spell was warped this turn
    // Consult the Star Charts: [needs:count] needs look at the top X — X the lands you control
    // Dyadrine, Synthesis Amalgam: [needs:counters] remove a +1/+1 counter from each of two creatures of your choice, "if you do" (robot_2_2_artifact exists)
    // Elegy Acolyte: [needs:keyword-trigger][needs:token=2/2 C Robot artifact creature] void — no "a nonland permanent left the battlefield or a spell was warped this turn" condition; also a new token, "2/2 colorless Robot artifact creature token".
    // Infinite Guideline Station: [needs:count] for each multicolored permanent you control (robot_2_2_artifact exists)
    // Loading Zone: [needs:counters] counter doubler for creatures, Spacecraft and Planets — no static doubles every kind of counter
    // Memorial Vault: [needs:zone-cast] needs "exile the top X cards, X one plus the sacrificed artifact's mana value" — no exile-to-play by a sacrificed card's mana value
    // Mm'menon, the Right Hand: [needs:zone-cast] mana spendable only on spells from outside your hand — also granted to your artifacts
    // Moonlit Meditation: [needs:copy] needs first-token-creation replacement — tokens that copy the enchanted permanent
    // Pain for All: [needs:other] needs "enchanted creature deals damage equal to its power" and "is dealt damage" — neither exists for an Aura
    // Pinnacle Emissary: [needs:token=1/1 colorless Drone artifact with flying and "This token can block only creatures with flying.] needs new token: a 1/1 colorless Drone artifact creature token with flying and "This token can block only creatures with flying."
    // Pinnacle Starcage: [needs:other] exile all artifacts and creatures with mana value 2 or less until this leaves, then put those cards into graveyards (robot_2_2_artifact exists)
    // Possibility Technician: [needs:zone-cast] an exiled card playable while you control a Kavu — no condition on the permission to play.
    // Requiem Monolith: [needs:other] granted dealt-damage trigger — also that creature's controller's may choice
    // Rust Harvester: [needs:cost] exile an artifact card from your graveyard as a cost — only any card or a creature card
    // Secluded Starforge: [needs:cost] tap X untapped artifacts you control (robot_2_2_artifact exists)
    // Syr Vondam, Sunstar Exemplar: [needs:other] trigger on another creature dying or being exiled — no "put into exile" trigger
    // Terminal Velocity: [needs:other] needs granted leaves-the-battlefield and end-step triggers — on a permanent put in from hand
    // The Seriema: [needs:other] needs a static on other tapped legendary creatures — the tapped scope has no legendary filter
    // Weapons Manufacturing: [needs:other] the Munitions leaves trigger goes to the owner, not the last controller.
    // Xu-Ifit, Osteoharmonist: [needs:other] reanimate as a Skeleton in addition to its other types with no abilities
    // Zero Point Ballad: [needs:branch] destroy all creatures with toughness X or less; if X is 6 or more, return a creature card put into a graveyard this way
    // Alpharael, Dreaming Acolyte: [needs:branch] discard two cards unless you discard an artifact card (only the creature-card version exists)
    // Blade of the Swarm: [needs:other] filter: target exiled card with warp
    for name in bolt_cards::scripts::W5_SE_SCRIPTED {
        supported(name);
    }
}

#[test]
fn master_pakku_mills_the_chosen_player_at_four_seats() {
    let mut g = multi(4);
    let p = put(&mut g, 0, "Master Pakku");
    graveyard(&mut g, 0, "Lost Days");
    graveyard(&mut g, 0, "Yip Yip!");
    graveyard(&mut g, 1, "Lost Days");
    let libs: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    attack(&mut g, &[p], 1, pick(vec![Target::Player(2)]));
    let now: Vec<usize> = (0..4).map(|q| g.players[q].library.len()).collect();
    assert_eq!(
        now,
        vec![libs[0], libs[1], libs[2] - 2, libs[3]],
        "seat 2 mills two"
    );
}

#[test]
fn master_pakku_has_prowess() {
    let mut g = game2();
    let p = put(&mut g, 0, "Master Pakku");
    let o = hand(&mut g, 0, "Opt");
    cast_with(&mut g, o, first);
    assert_eq!((g.power(p), g.toughness(p)), (2, 4));
}

#[test]
fn lost_days_tucks_and_investigates() {
    let mut g = game2();
    let b = put(&mut g, 1, "Grizzly Bears");
    let l = hand(&mut g, 0, "Lost Days");
    cast_with(&mut g, l, pick(vec![Target::Object(b)]));
    assert_eq!(zone(&g, b), Zone::Library);
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    assert_eq!(tokens(&g, 1, "Clue").len(), 0);
}

#[test]
fn lost_days_the_owner_chooses_at_four_seats() {
    let mut g = multi(4);
    // Owned by seat 2, controlled by seat 3: seat 2 decides.
    let b = put(&mut g, 2, "Grizzly Bears");
    g.objects[b.0 as usize].controller = 3;
    let l = hand(&mut g, 0, "Lost Days");
    let mut who = Vec::new();
    cast_with(&mut g, l, |g: &Game| {
        if let Pending::Decide(q) = g.pending {
            who.push(q);
            if g.legal_actions().contains(&Action::Yes) {
                return Action::Yes;
            }
        }
        pick(vec![Target::Object(b)])(g)
    });
    assert_eq!(who, vec![2], "the owner, not the controller or the caster");
    assert_eq!(zone(&g, b), Zone::Library);
    let lib = &g.players[2].library;
    assert_eq!(
        lib[lib.len() - 2],
        b,
        "second from the top of the owner's library"
    );
    assert!(!g.players[3].library.contains(&b));
    assert_eq!(tokens(&g, 0, "Clue").len(), 1);
    // An enchantment, put on the bottom.
    let e = put(&mut g, 2, "Glorious Anthem");
    let l = hand(&mut g, 0, "Lost Days");
    let mut who = Vec::new();
    cast_with(&mut g, l, |g: &Game| {
        if let Pending::Decide(q) = g.pending {
            who.push(q);
            if g.legal_actions().contains(&Action::No) {
                return Action::No;
            }
        }
        pick(vec![Target::Object(e)])(g)
    });
    assert_eq!(who, vec![2]);
    assert_eq!(g.players[2].library[0], e, "the bottom");
    assert_eq!(tokens(&g, 0, "Clue").len(), 2);
}

#[test]
fn yip_yip_gives_flying_only_to_an_ally() {
    let mut g = game2();
    let w = put(&mut g, 0, "Walltop Sentries");
    let b = put(&mut g, 0, "Grizzly Bears");
    let y = hand(&mut g, 0, "Yip Yip!");
    cast_with(&mut g, y, pick(vec![Target::Object(w)]));
    assert_eq!(
        (g.power(w), g.toughness(w), g.keywords(w).has(Keywords::FLYING)),
        (4, 5, true)
    );
    let y = hand(&mut g, 0, "Yip Yip!");
    cast_with(&mut g, y, pick(vec![Target::Object(b)]));
    assert_eq!(
        (g.power(b), g.toughness(b), g.keywords(b).has(Keywords::FLYING)),
        (4, 4, false)
    );
}

#[test]
fn web_warriors_counters_each_other_creature_you_control() {
    let mut g = game2();
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    let o = put(&mut g, 1, "Grizzly Bears");
    let w = hand(&mut g, 0, "Web-Warriors");
    cast_with(&mut g, w, first);
    let w = named(&g, 0, "Web-Warriors")[0];
    assert_eq!((g.power(a), g.power(b), g.power(o), g.power(w)), (3, 3, 2, 4));
}

#[test]
fn cosmogoyf_counts_cards_you_own_in_exile() {
    let mut g = game2();
    let c = put(&mut g, 0, "Cosmogoyf");
    assert_eq!((g.power(c), g.toughness(c)), (0, 1));
    g.add_card(0, cid("Plains"), Zone::Exile);
    g.add_card(0, cid("Sol Ring"), Zone::Exile);
    g.add_card(1, cid("Sol Ring"), Zone::Exile);
    assert_eq!((g.power(c), g.toughness(c)), (2, 3));
}

#[test]
fn thwip_pumps_and_gains_life_for_a_spider() {
    let mut g = game2();
    let w = put(&mut g, 0, "Web-Warriors");
    let b = put(&mut g, 1, "Grizzly Bears");
    let t = hand(&mut g, 0, "Thwip!");
    cast_with(&mut g, t, pick(vec![Target::Object(w)]));
    assert_eq!(
        (g.power(w), g.keywords(w).has(Keywords::FLYING), life(&g)[0]),
        (6, true, 42)
    );
    let t = hand(&mut g, 0, "Thwip!");
    cast_with(&mut g, t, pick(vec![Target::Object(b)]));
    assert_eq!(
        (g.power(b), g.keywords(b).has(Keywords::FLYING), life(&g)[0]),
        (4, true, 42)
    );
}

#[test]
fn team_avatar_pumps_a_lone_attacker_and_burns_from_hand() {
    let mut g = game2();
    put(&mut g, 0, "Team Avatar");
    let a = put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Savannah Lions");
    put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[a], 1, first);
    assert_eq!((g.power(a), g.toughness(a)), (5, 5));
    let mut g = game2();
    put(&mut g, 0, "Team Avatar");
    let a = put(&mut g, 0, "Grizzly Bears");
    let b = put(&mut g, 0, "Savannah Lions");
    attack(&mut g, &[a, b], 1, first);
    assert_eq!(g.power(a), 2, "not alone");
}

#[test]
fn team_avatar_discards_to_deal_damage() {
    let mut g = game2();
    put(&mut g, 0, "Grizzly Bears");
    put(&mut g, 0, "Grizzly Bears");
    let o = put(&mut g, 1, "Serra Angel");
    let t = hand(&mut g, 0, "Team Avatar");
    act(&mut g, Action::Activate(t, 0));
    run(&mut g, pick(vec![Target::Object(o)]));
    assert_eq!(zone(&g, t), Zone::Graveyard);
    assert_eq!(g.obj(o).damage, 2);
}

#[test]
fn aunt_may_gains_life_and_grows_spiders() {
    let mut g = game2();
    put(&mut g, 0, "Aunt May");
    let b = hand(&mut g, 0, "Grizzly Bears");
    cast_with(&mut g, b, first);
    let b = named(&g, 0, "Grizzly Bears")[0];
    assert_eq!((life(&g)[0], g.power(b)), (41, 2));
    let w = hand(&mut g, 0, "Web-Warriors");
    cast_with(&mut g, w, first);
    let w = named(&g, 0, "Web-Warriors")[0];
    assert_eq!((life(&g)[0], g.power(w)), (42, 5));
}

#[test]
fn shocker_hits_the_creature_and_its_controller_at_four_seats() {
    let mut g = multi(4);
    let a = put(&mut g, 2, "Serra Angel");
    let s = hand(&mut g, 0, "Shocker, Unshakable");
    cast_with(&mut g, s, pick(vec![Target::Object(a)]));
    assert_eq!(g.obj(a).damage, 2);
    assert_eq!(life(&g), vec![40, 40, 38, 40]);
    let s = named(&g, 0, "Shocker, Unshakable")[0];
    assert!(g.keywords(s).has(Keywords::FIRST_STRIKE), "during your turn");
    turn_of(&mut g, 4, 1);
    assert!(
        !g.keywords(s).has(Keywords::FIRST_STRIKE),
        "not on another player's turn"
    );
}

#[test]
fn selfless_police_captain_passes_its_counters_on() {
    let mut g = game2();
    let b = put(&mut g, 0, "Grizzly Bears");
    let c = hand(&mut g, 0, "Selfless Police Captain");
    cast_with(&mut g, c, first);
    let c = named(&g, 0, "Selfless Police Captain")[0];
    assert_eq!(g.power(c), 2);
    g.objects[c.0 as usize].counters = 3;
    murder(&mut g, 0, c);
    assert_eq!((g.power(b), g.obj(b).counters), (5, 3));
}

#[test]
fn sunstar_chaplain_needs_two_tapped_creatures() {
    for tapped in [1, 2] {
        let mut g = game2();
        let c = put(&mut g, 0, "Sunstar Chaplain");
        let a = put(&mut g, 0, "Grizzly Bears");
        let b = put(&mut g, 0, "Grizzly Bears");
        g.objects[a.0 as usize].tapped = true;
        if tapped == 2 {
            g.objects[b.0 as usize].tapped = true;
        }
        turn_of(&mut g, 4, 1);
        let total: i32 = [c, a, b].iter().map(|&x| g.obj(x).counters).sum();
        assert_eq!(total, tapped - 1, "{tapped} tapped");
    }
}

#[test]
fn sunstar_chaplain_removes_a_counter_to_tap() {
    let mut g = game2();
    let c = put(&mut g, 0, "Sunstar Chaplain");
    let b = put(&mut g, 0, "Grizzly Bears");
    g.objects[b.0 as usize].counters = 1;
    let o = put(&mut g, 1, "Sol Ring");
    assert!(
        !g.legal_actions().contains(&Action::ActivateWith(c, 0, c)),
        "no counter on it"
    );
    act(&mut g, Action::ActivateWith(c, 0, b));
    run(&mut g, pick(vec![Target::Object(o)]));
    assert!(g.obj(o).tapped);
    assert_eq!(g.obj(b).counters, 0);
}

#[test]
fn kravens_last_hunt_mills_then_fights_with_the_biggest_card() {
    let mut g = game2();
    let o = put(&mut g, 1, "Serra Angel");
    let mine = put(&mut g, 0, "Grizzly Bears");
    for _ in 0..5 {
        g.add_card(0, cid("Shivan Dragon"), Zone::Library);
    }
    let k = hand(&mut g, 0, "Kraven's Last Hunt");
    let gy = g.players[0].graveyard.len();
    cast_with(&mut g, k, pick(vec![Target::Object(o)]));
    assert_eq!(g.players[0].graveyard.len(), gy + 5);
    assert_eq!(
        zone(&g, o),
        Zone::Graveyard,
        "5 damage from a milled Shivan Dragon"
    );
    turn_of(&mut g, 5, 0);
    settle(&mut g);
    assert_eq!(g.power(mine), 4, "chapter II");
    turn_of(&mut g, 7, 0);
    run(&mut g, first);
    assert!(
        g.players[0]
            .hand
            .iter()
            .any(|&c| g.def_of(c).name == "Shivan Dragon"),
        "chapter III"
    );
}

#[test]
fn invasion_tactics_pumps_and_draws_once_for_each_player_the_allies_hit() {
    let mut g = multi(4);
    let a = put(&mut g, 0, "Walltop Sentries");
    let b = put(&mut g, 0, "Walltop Sentries");
    let c = put(&mut g, 0, "Grizzly Bears");
    let t = hand(&mut g, 0, "Invasion Tactics");
    cast_with(&mut g, t, first);
    assert_eq!((g.power(a), g.power(c)), (4, 4));
    let n = g.players[0].hand.len();
    advance(&mut g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    act(&mut g, Action::AttackPlayer(a, 2));
    act(&mut g, Action::AttackPlayer(b, 3));
    act(&mut g, Action::AttackPlayer(c, 1));
    act(&mut g, Action::FinishAttacks);
    advance(&mut g, |g| {
        g.step == Step::Main2 && g.items.is_empty() && g.triggered.is_empty()
    });
    assert_eq!(life(&g), vec![40, 36, 36, 36]);
    assert_eq!(g.players[0].hand.len(), n + 2, "seats 2 and 3 were hit by Allies");
}
