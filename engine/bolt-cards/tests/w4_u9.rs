//! Cards push 4, lane U9. Scripts in src/scripts/w4_u9.rs. Helpers: handoff/push4/test_helpers.rs.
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

/// Declares `attackers` (every seat's default target is the next player) in this turn's combat.
fn attack(g: &mut Game, attackers: &[ObjId]) {
    advance(g, |g| matches!(g.pending, Pending::DeclareAttackers(_)));
    for &a in attackers {
        act(g, Action::Attack(a));
    }
    act(g, Action::FinishAttacks);
}

fn activate_with(g: &mut Game, id: ObjId, n: usize, f: impl FnMut(&Game) -> Action) {
    act(g, Action::Activate(id, n));
    run(g, f);
}

fn can(g: &Game, a: Action) -> bool {
    g.legal_actions().contains(&a)
}

fn hand_len(g: &Game, p: usize) -> usize {
    g.players[p].hand.len()
}

/// `name` on top of `p`'s library.
fn on_top(g: &mut Game, p: usize, name: &str) -> ObjId {
    let c = g.add_card(p, cid(name), Zone::Library);
    assert_eq!(g.players[p].library.last(), Some(&c));
    c
}

fn tapped_lands(g: &Game, p: usize) -> usize {
    g.permanents(p)
        .filter(|&x| g.types_of(x).land && g.obj(x).tapped)
        .count()
}

/// Passes until a free cast is offered, then casts the card offered (or declines) and resolves.
fn free_cast(g: &mut Game, take: bool, f: impl FnMut(&Game) -> Action) {
    let mut guard = 0;
    while !matches!(g.pending, Pending::FreeCast(_)) {
        guard += 1;
        assert!(guard < 50, "no free cast: {:?}", g.pending);
        let a = if matches!(g.pending, Pending::Priority(_)) {
            Action::PassPriority
        } else {
            yes_or_first(g)
        };
        act(g, a);
    }
    let cast = g
        .legal_actions()
        .into_iter()
        .find(|&a| a != Action::PassPriority)
        .expect("a card to cast");
    act(g, if take { cast } else { Action::PassPriority });
    run(g, f);
}

#[test]
fn every_lane_w4_u9_card_is_supported() {
    // Rumor Gatherer: [needs:branch] "If this is the second time this ability has resolved this turn, draw a card instead": an effect that scries 1, or draws instead on the second resolution (DrawIfSecondResolutionThisTurn only adds the draw)
    // Grim Servant: [needs:count] "a card with mana value less than or equal to your devotion to black": a SearchFor whose mana value cap is devotion to a color, counted on resolution (as ManaValueAtMostLands)
    // Kardur, Doomscourge: [needs:multiplayer][needs:keyword-trigger] "until your next turn, creatures your opponents control attack each combat if able and attack a player other than you if able" as a rule that also covers creatures entering later (goad marks only those there now); and a "Whenever an attacking creature dies" trigger, anyone's
    // Thranduil, Sindarin Liege // Silvan Rally: already scripted on p4
    // Grave Venerations: [needs:branch] "At the beginning of your end step, if you're the monarch": a Condition::YouAreMonarch for triggers
    // Full Throttle: [needs:other] "After this main phase, there are two additional combat phases" from either main phase with no main phase after (AdditionalCombatAfterThisPhase is only read as a combat ends), and "At the beginning of each combat this turn, untap all creatures that attacked this turn" as a delayed trigger (delayed_this_turn isn't fired for BeginCombatEachTurn)
    // The Eldest Reborn: [needs:other] "Put target creature or planeswalker card from a graveyard": a graveyard Filter for creature-or-planeswalker cards (Some(true) is creatures only)
    // Drown in the Loch: [needs:count] "with mana value less than or equal to the number of cards in its controller's graveyard": that check in Filter, for spells and for creatures
    // River Kelpie: [needs:keyword-trigger] "Whenever this creature or another permanent enters from a graveyard" (anyone's, each one) and "Whenever a player casts a spell from a graveyard"
    // Combat Research: [needs:branch] "As long as enchanted creature is legendary": a StaticCondition::AttachedIsLegendary for +1/+1 and ward {1} on the enchanted creature
    // Firebender Ascension: [needs:copy][needs:keyword-trigger][needs:token=2/2 red Soldier with firebending 1] "Whenever a creature you control attacking causes a triggered ability of that creature to trigger": that trigger, and copying the ability with new targets; firebending mana
    // Sphinx of the Second Sun: [needs:other] "there is an additional beginning phase after this phase" (untap, upkeep, draw after the postcombat main phase)
    // Impulsive Pilferer: already scripted on core-f
    // Study Hall: [needs:count] "When you spend this mana to cast your commander, scry X, where X is the number of times it's been cast from the command zone this game": a spend trigger for your commander (LpPbSpend has none), and scry by that count
    // Insight Engine: already scripted on core-a
    // Sunforger: [needs:cost][needs:zone-cast] "{R}{W}, Unattach this Equipment" as a cost; and "Search your library for a red or white instant card with mana value 4 or less and cast that card" free from the library, then shuffle
    // Ultimate Magic: Holy: [needs:branch] "If this spell was cast from exile": a Condition on Object::from_exile that StopUnlessCondition can read (the rest is ready: foretell, GrantAllPermanentsYouControl, PreventAllDamageToYouThisTurn)
    // Silkguard: [needs:other] "Auras, Equipment, and modified creatures you control gain hexproof until end of turn": a grant to that group
    // Spider-Sense: [needs:cost][needs:choice] "Web-slinging {U}" as a card's own alternative cost; and "target ... triggered ability" (the engine takes a source's topmost ability instead of asking)
    // Repulsive Mutation: already scripted on core-b
    // Lulu, Stern Guardian: [needs:counters][needs:keyword-trigger] "Put a stun counter on that creature": an effect that doesn't also tap it (TapAndStun taps); and a plain "Whenever an opponent attacks you" trigger, once per attack on you, targeting a creature attacking you
    // Gwenom, Remorseless: [needs:zone-cast] "until end of turn ... you may play cards from the top of your library. If you cast a spell this way, pay life equal to its mana value rather than pay its mana cost" (Bolas's Citadel as an until-end-of-turn effect)
    // Keeper of Fables: [needs:keyword-trigger] "Whenever one or more non-Human creatures you control deal combat damage to a player": a When for creatures without a subtype, once per player damaged
    // Memnarch, the Warden: already scripted on core-a
    // Óin the Brave: [needs:keyword-trigger] storied: "If you control three or more artifacts, legendaries, and/or Sagas, you have an enduring story for the rest of the game", and a StaticCondition for it
    // Immoral Bargain: [needs:cost] "As an additional cost to cast this spell, sacrifice X creatures": an ExtraCost with X, the player picking them, and exactly X targets
    // Fallen Shinobi: [needs:zone-cast] "that player exiles the top two cards of their library. Until end of turn, you may play those cards without paying their mana costs": free plays, lands too, from the damaged player's exiled cards for the turn (ninjutsu is ready)
    // Blacksmith's Talent: [needs:token=Sword, a colorless Equipment artifact with "Equipped creature gets +1/+1" and equip {2}] the token only; the attach trigger (Iron Hills Stalwart) and the level 3 static (Firion's scope, your turn, ClassLevelAtLeast 3) exist
    // Diamond City: already scripted on core-h
    // Eldrazi Confluence: [needs:other] "Exile target nonland permanent, then return it to the battlefield tapped under its owner's control": an immediate blink that returns it tapped (BlinkSlotToOwner returns it untapped); the choose-three modes and the Scion exist
    // Summon: Primal Odin: already scripted on p2
    // Magmaquake: [needs:other] "X damage to each creature without flying and each planeswalker": a Recipient for that group (EachCreatureAndPlaneswalker includes fliers), for DamageX
    // Lord of the Undead: [needs:other] "Other Zombie creatures get +1/+1", anyone's: a Scope for every other creature of a subtype (LpJSubtypeCreatures includes the source, OtherYourSubtype only yours)
    // Crowded Crypt: already scripted on core-a
    // Ribtruss Roaster: [needs:count][needs:token=1/1 black and green Pest with "When this token dies, you gain 1 life."] tokens "equal to the number of +1/+1 counters on this creature" (TokensPerCounterOnSource counts every kind of counter); the shared t.pest is colorless; devour is ready
    // Crimson Wisps: [needs:other] "Target creature becomes red ... until end of turn": a fixed color set until end of turn (ColorsOfChoiceEot asks, BecomeAllColorsEot sets all five)
    // Extinction Event: [needs:choice] "Choose odd or even. Exile each creature with mana value of the chosen quality": a mass exile by mana value parity (two modes of it would do)
    // Thraben Watcher: [needs:other] "Other nontoken creatures you control get +1/+1 and have vigilance": a Scope for other nontoken creatures you control
    // Indulgent Tormentor: already scripted on core-b
    // Aurora Phoenix: [needs:keyword-trigger] "Whenever you cast a spell with cascade, return this card from your graveyard": that trigger, working from the graveyard
    // Tendrils of Corruption: already scripted on core-a
    // Vines of Vastwood: [needs:other] "Target creature can't be the target of spells or abilities your opponents control this turn": an untargetable-by-your-opponents mark (hexproof differs: it goes by the creature's controller and can be lost)
    // Gleaming Overseer: [needs:choice] "amass Zombies 1": the engine picks the Army
    // Estrid's Invocation: already scripted on core-c
    // Sword of Wealth and Power: already scripted on core-c
    // Indomitable Might: [needs:choice] "Enchanted creature's controller may have it assign its combat damage as though it weren't blocked": AssignAsThoughUnblocked for the creature an Aura is on
    // Squee, Dubious Monarch: already scripted on core-e
    // Call to the Netherworld: already scripted on d5
    // Owlbear Cub: [needs:branch] "Whenever this creature attacks a player who controls eight or more lands": that check on the player attacked, and a LookTo onto the battlefield tapped and attacking that player that stays (Arthur's returns to hand)
    // Skyclave Relic: already scripted on core-c
    // Lindblum, Industrial Regency // Mage Siege: already scripted on s10
    // Rampaging Brontodon: already scripted on core-a
    // Arabella, Abandoned Doll: already scripted on core-a
    // Generator Servant: [needs:other] "Add {C}{C}. If any of that mana is spent on a creature spell, it gains haste until end of turn": the haste mark for two colorless mana (ExertSelfHasteRed is {R}{R} and exerts)
    // Linden, the Steadfast Queen: already scripted on p910
    // Belonging: already scripted on core-f
    // Éomer, King of Rohan: [needs:count][needs:multiplayer] "enters with a +1/+1 counter on it for each other Human you control": enters-with counters per other subtype; and "target player becomes the monarch" (BecomeMonarch is only you)
    // Volcanic Vision: already scripted on core-a
    // Haunted One: [needs:keyword-trigger] "Commander creatures you own have 'Whenever this creature becomes tapped, it and other creatures you control that share a creature type with it each get +2/+0 and gain undying until end of turn'": a pump of creatures sharing a type with the trigger's source, and undying until end of turn
    // Elementalist's Palette: [needs:keyword-trigger][needs:count] "Whenever you cast a spell with {X} in its mana cost" and "{T}: Add {C} for each charge counter on this artifact. Spend this mana only on costs that contain {X}": the trigger, and mana restricted to {X} costs
    // Command Bridge: [needs:cost] "sacrifice it unless you tap an untapped permanent you control": an effect asking which permanent to tap, or No to sacrifice the source
    // Combat Calligrapher: [needs:multiplayer][needs:token=2/1 white and black Inkling with flying] "Inklings can't attack you or planeswalkers you control" (an attack ban by subtype), and "that attacking player creates a tapped ... token ... that's attacking that opponent" for any attacking player, you included
    // Rite of Oblivion: [needs:cost] "As an additional cost to cast this spell, sacrifice a nonland permanent": that ExtraCost, paid for the flashback cast too
    // Shepherd of Rot: already scripted on core-a
    // Erratic Portal: already scripted on core-b
    // Reverse the Sands: [needs:choice] "Redistribute any number of players' life totals": the choice of which player gets which total
    // Will of the Temur: [needs:copy][needs:count] "a token that's a copy of target permanent, except it's a 4/4 Dragon creature with flying in addition to its other types"; and "Target player draws cards equal to the greatest mana value among permanents you control"
    // The Frightful Four: [needs:count] "that player loses life equal to that spell's mana value": LoseLifeCastSpellManaValue for "that player", the caster (it hits only you); the trigger, OpponentCastsFirstNoncreature, exists
    // Jace, Architect of Thought: [needs:other] "Until your next turn, whenever a creature an opponent controls attacks, it gets -1/-0"; "An opponent separates those cards into two piles" for the top three; and "For each player, search that player's library for a nonland card and exile it ... You may cast those cards"
    // Delete: [needs:other] "X damage to each nonartifact creature and each player": a Recipient for that group, for DamageX
    // Hibernation Sliver: [needs:other] "All Slivers have 'Pay 2 life: Return this permanent to its owner's hand.'": a static that grants an activated ability to every permanent of a subtype, anyone's
    // Moxite Refinery: [needs:cost][needs:counters] "Remove X counters from an artifact or creature you control" as a cost, with X and the kinds chosen; and "Put X charge counters on target artifact" / X +1/+1 counters
    // Summon: Shiva: [needs:count] "Draw a card for each tapped creature your opponents control": that count for a draw (TapAndStun covers I and II)
    // Esix, Fractal Bloom: [needs:copy] "The first time you would create one or more tokens during each of your turns, you may instead choose a creature other than Esix and create that many tokens that are copies of that creature": a token replacement with a choice
    // Feline Sovereign: [needs:other][needs:keyword-trigger] "Other Cats you control ... have protection from Dogs" (protection from a subtype granted to a group), and "one or more Cats you control deal combat damage to a player" once per player damaged, targeting what "that player controls"
    // Green Goblin, Revenant: already scripted on s10
    // Spawning Kraken: [needs:token=9/9 blue Kraken] the token only (kraken_8 is 8/8); YourCreatureOfSubtypesDealsCombatDamageToPlayer covers the four types
    // Virtue of Strength // Garenbrig Growth: [needs:count] "If you tap a basic land for mana, it produces three times as much of that mana instead": triples_mana_tapped for basic lands only
    // Arcane Adaptation: [needs:other] "Creatures you control are the chosen type in addition to their other types. The same is true for creature spells you control and creature cards you own that aren't on the battlefield": your_creatures_every_creature_type for one chosen type
    // Whiptongue Hydra: already scripted on core-a
    // Endless Ranks of HYDRA: [needs:keyword-trigger] "Whenever your commander enters or attacks, you may pay {1}{B}. If you do, return this card from your graveyard": LpAYourCommanderEntersOrAttacks firing for a card in the graveyard (tokens and TokensPerOpponent are ready)
    // Tectonic Reformation: [needs:cost] "Each land card in your hand has cycling {R}": a static granting cycling to cards in hand
    // Aetherflux Conduit: [needs:count] "you get an amount of {E} equal to the amount of mana spent to cast that spell": an energy effect by mana spent (lppa_energy: 50 and MayCastAnyFromHandFree look ready)
    // Blast-Furnace Hellkite: already scripted on core-f
    // Chaos Dragon: already scripted on core-g
    // Vastlands Scavenger // Bind to Life: [needs:choice] "Then put a creature card from among them onto the battlefield" is mandatory: MillPutCreatures lets the player decline (up to), so it needs a must-pick form
    // Lord of Atlantis: [needs:other] "Other Merfolk get +1/+1 and have islandwalk", anyone's: a Scope for every other creature of a subtype (LpJSubtypeCreatures includes the source)
    // Surly Badgersaur: [needs:branch] "Whenever you discard a creature card / a land card / a noncreature, nonland card": YouDiscard by card type, read as it is discarded, so a madness card or one that leaves the graveyard in response still counts
    // Reunion of the House: [needs:count] "any number of target creature cards with total power 10 or less from your graveyard": targets limited by their total power
    // Bad Moon: [needs:other] "Black creatures get +1/+1", anyone's: a Scope for every creature of a fixed color (CreaturesOfChosenColor needs a choice, LpPaYourCreaturesOfColor is only yours)
    // Essenceknit Scholar: already scripted on s15
    // Thunder Magic: already scripted on s10
    // Wondrous Crucible: [needs:random][needs:zone-cast] "exile a nonland card at random from your graveyard. Copy it. You may cast the copy without paying its mana cost"; and "Permanents you control have ward {2}" for every permanent
    // Cavern Whisperer: [needs:keyword-trigger] mutate, and "Whenever this creature mutates"
    // Yuna, Hope of Spira: already scripted on p5
    // Curse of Fool's Wisdom: [needs:madness] "Madness {3}{B}" (parked for the madness fix); also a "Whenever enchanted player draws a card" trigger for an Aura on a player
    // Green Sun's Twilight: [needs:branch] "Reveal the top X plus one cards ... a creature card and/or a land card ... into your hand. If X is 5 or more, instead ... onto the battlefield or into your hand": the X+1 reveal with that pick and destination (RevealAmountPutCreatureAndLand is battlefield only)
    // Boggart Shenanigans: [needs:keyword-trigger] "Whenever another Goblin you control is put into a graveyard from the battlefield": a When for any permanent type of a subtype under your last control (LpPbAnotherSubtypeDies is creatures only, SubtypeToGraveyardFromBattlefield is anyone's)
    // Victory Chimes: [needs:choice][needs:multiplayer] "{T}: A player of your choice adds {C}": a mana ability that asks which player gets the mana (untaps_self_on_others_untap covers the untap)
    // Shipbreaker Kraken: [needs:counters][needs:other] "Monstrosity 4" with a fixed number (MonstrosityX uses the ability's X); and "Those creatures don't untap during their controllers' untap steps for as long as you control this creature"
    // Confiscation Coup: already scripted on core-h
    // Summon: Brynhildr: [needs:zone-cast] "During any turn you put a lore counter on this Saga, you may play that card"; and "When you next cast a creature spell this turn, it gains haste until end of turn" on that spell's creature
    // Decree of Justice: [needs:token=soldier_1_1_white][needs:cost] "When you cycle this card, you may pay {X}. If you do, create X 1/1 white Soldier creature tokens": a pay-any-{X} choice in a trigger that sets X for CreateTokensX (the 4/4 Angels are ready)
    // Brazen Borrower // Petty Theft: [needs:other] "This creature can block only creatures with flying": no such blocking restriction
    // Enhanced Surveillance: [needs:choice] "You may look at an additional two cards each time you surveil": a surveil replacement, with the surveil order choice
    // Scrap Mastery: [needs:other] "Each player exiles all artifact cards from their graveyard, then sacrifices all artifacts they control, then puts all cards they exiled this way onto the battlefield": LivingDeath for artifacts
    // Eusocial Engineering: already scripted on y4
    // Shang-Chi and the Ten Rings: [needs:counters] "When the tenth +1/+1 counter is put on Shang-Chi": KindCountersReachOnThis for +1/+1 counters
    // Goblin Archaeologist: already scripted on core-g
    // Joo Dee, One of Many: [needs:choice] "then sacrifice an artifact or creature", mandatory: an effect that makes you sacrifice an artifact or creature of your choice (MaySacrificeArtifactOrCreature allows No)
    // Life of the Party: [needs:count][needs:copy][needs:multiplayer] "it gets +X/+0 ... X is the number of creatures you control" (PumpPerCreatures is +X/+X); and "each opponent creates a token that's a copy of it. The tokens are goaded for the rest of the game"
    for name in bolt_cards::scripts::W4_U9_SCRIPTED {
        supported(name);
    }
}

#[test]
fn fog_stops_combat_damage_this_turn_only() {
    let mut g = game2();
    let bears = put(&mut g, 0, "Grizzly Bears");
    let fog = hand(&mut g, 0, "Fog");
    cast_with(&mut g, fog, first);
    attack(&mut g, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 40]);
    turn_of(&mut g, 5, 0);
    attack(&mut g, &[bears]);
    advance(&mut g, |g| g.step == Step::Main2);
    assert_eq!(life(&g), [40, 38], "the next turn's combat isn't prevented");
}

#[test]
fn mishras_bauble_four_seats_targets_any_player_and_you_draw_next_upkeep() {
    let mut g = multi(4);
    let b = put(&mut g, 0, "Mishra's Bauble");
    // Below the maximum hand size, so the cleanup step's discard doesn't hide the draw.
    for c in g.players[0].hand.clone().into_iter().skip(3) {
        g.move_card(c, Zone::Library);
    }
    let hands: Vec<usize> = (0..4).map(|p| hand_len(&g, p)).collect();
    act(&mut g, Action::Activate(b, 0));
    for p in 0..4 {
        assert!(can(&g, Action::Target(Target::Player(p))), "seat {p}");
    }
    run(&mut g, pick(vec![Target::Player(2)]));
    assert_eq!(g.obj(b).zone, Zone::Graveyard);
    assert_eq!(hand_len(&g, 0), hands[0], "no draw yet");
    // Seat 1's turn is the next one: the draw comes in its upkeep, before its own draw step.
    advance(&mut g, |g| (g.turn, g.step) == (4, Step::Draw));
    assert_eq!(hand_len(&g, 0), hands[0] + 1, "you draw");
    assert_eq!(hand_len(&g, 2), hands[2], "the target doesn't");
    assert_eq!(hand_len(&g, 3), hands[3]);
    turn_of(&mut g, 5, 2);
    assert_eq!(hand_len(&g, 0), hands[0] + 1, "once");
}

#[test]
fn world_shaper_may_mill_three_and_returns_your_lands_as_it_dies() {
    for mill in [true, false] {
        let mut g = game2();
        let w = put(&mut g, 0, "World Shaper");
        let theirs = graveyard(&mut g, 1, "Forest");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let forest = graveyard(&mut g, 0, "Forest");
        let before = g.players[0].graveyard.len();
        attack(&mut g, &[w]);
        run(&mut g, if mill { yes_or_first } else { no_or_first });
        let milled = if mill { 3 } else { 0 };
        assert_eq!(g.players[0].graveyard.len(), before + milled);
        advance(&mut g, |g| g.step == Step::Main2);
        let lands = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, pick(vec![obj(w)]));
        assert_eq!(g.obj(w).zone, Zone::Graveyard);
        let after = g.permanents(0).filter(|&x| g.types_of(x).land).count();
        assert_eq!(after, lands + 1 + milled, "the Forest and the milled Plains");
        assert!(g.obj(forest).zone == Zone::Battlefield && g.obj(forest).tapped);
        assert_eq!(g.obj(bears).zone, Zone::Graveyard, "lands only");
        assert_eq!(g.obj(theirs).zone, Zone::Graveyard, "your graveyard only");
    }
}

#[test]
fn sea_gate_wreckage_draws_only_with_an_empty_hand_and_colorless_mana() {
    let mut g = game2();
    let w = put(&mut g, 0, "Sea Gate Wreckage");
    for c in g.players[0].hand.clone() {
        g.move_card(c, Zone::Library);
    }
    assert!(!can(&g, Action::Activate(w, 0)), "no source of {{C}} but itself");
    put(&mut g, 0, "Sol Ring");
    assert!(can(&g, Action::Activate(w, 0)));
    let card = hand(&mut g, 0, "Grizzly Bears");
    assert!(!can(&g, Action::Activate(w, 0)), "a card in hand");
    g.move_card(card, Zone::Library);
    activate_with(&mut g, w, 0, first);
    assert_eq!(hand_len(&g, 0), 1);
    assert!(g.obj(w).tapped);
}

#[test]
fn metamorphosis_fanatic_returns_a_creature_with_a_lifelink_counter() {
    for take in [true, false] {
        let mut g = game_with(2, 6);
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Llanowar Elves");
        let fog = graveyard(&mut g, 0, "Fog");
        let m = hand(&mut g, 0, "Metamorphosis Fanatic");
        let mut offered = Vec::new();
        cast_with(&mut g, m, |g| {
            offered.extend(object_targets(g));
            if take {
                Action::Target(obj(bears))
            } else {
                Action::No
            }
        });
        assert_eq!(g.obj(m).zone, Zone::Battlefield);
        assert!(offered.contains(&bears) && !offered.contains(&theirs) && !offered.contains(&fog));
        if take {
            assert_eq!(g.obj(bears).zone, Zone::Battlefield);
            assert!(g.obj(bears).keyword_counters.has(Keywords::LIFELINK));
            assert!(g.keywords(bears).has(Keywords::LIFELINK));
            turn_of(&mut g, 5, 0);
            assert!(
                g.keywords(bears).has(Keywords::LIFELINK),
                "a counter, not until end of turn"
            );
        } else {
            assert_eq!(g.obj(bears).zone, Zone::Graveyard);
        }
    }
}

#[test]
fn metamorphosis_fanatic_miracle_on_the_first_draw() {
    let mut g = game2();
    let bears = graveyard(&mut g, 0, "Grizzly Bears");
    turn_of(&mut g, 4, 1);
    let m = on_top(&mut g, 0, "Metamorphosis Fanatic");
    advance(&mut g, |g| matches!(g.pending, Pending::Decide(_)));
    assert_eq!(g.decision, Some(Decision::LpNsMiracleReveal { card: m }));
    free_cast(&mut g, true, pick(vec![obj(bears)]));
    assert_eq!(g.obj(m).zone, Zone::Battlefield);
    assert_eq!(tapped_lands(&g, 0), 2, "{{1}}{{B}}");
    assert!(
        g.keywords(bears).has(Keywords::LIFELINK),
        "it entered, so its trigger resolved"
    );
}

#[test]
fn horde_of_notions_casts_an_elemental_from_your_graveyard_free() {
    for take in [true, false] {
        let mut g = game2();
        let h = put(&mut g, 0, "Horde of Notions");
        let mine = graveyard(&mut g, 0, "Soulbright Flamekin");
        let bears = graveyard(&mut g, 0, "Grizzly Bears");
        let theirs = graveyard(&mut g, 1, "Soulbright Flamekin");
        act(&mut g, Action::Activate(h, 0));
        let offered = object_targets(&g);
        assert_eq!(offered, [mine], "not {bears:?} or {theirs:?}");
        act(&mut g, Action::Target(obj(mine)));
        free_cast(&mut g, take, first);
        let want = if take { Zone::Battlefield } else { Zone::Graveyard };
        assert_eq!(g.obj(mine).zone, want);
        assert_eq!(tapped_lands(&g, 0), 5, "only the ability's cost");
    }
}

#[test]
fn soulbright_flamekin_third_time_may_add_eight_red() {
    for take in [true, false] {
        let mut g = game2();
        let s = put(&mut g, 0, "Soulbright Flamekin");
        let bears = put(&mut g, 1, "Grizzly Bears");
        for time in 1..=4 {
            let mut asked = 0;
            activate_with(&mut g, s, 0, |g| {
                if g.legal_actions().contains(&Action::Yes) {
                    asked += 1;
                    return if take { Action::Yes } else { Action::No };
                }
                Action::Target(obj(bears))
            });
            assert!(g.keywords(bears).has(Keywords::TRAMPLE));
            assert_eq!(asked, usize::from(time == 3), "time {time}");
            if time == 3 {
                let red = g.players[0]
                    .pool
                    .iter()
                    .filter(|m| m.colors == [false, false, false, true, false])
                    .count();
                assert_eq!(red, if take { 8 } else { 0 });
            }
        }
        turn_of(&mut g, 4, 1);
        assert!(!g.keywords(bears).has(Keywords::TRAMPLE), "until end of turn");
    }
}

#[test]
fn matter_reshaper_puts_a_cheap_permanent_down_or_takes_the_card() {
    // (the top card, put it down?, where it ends up)
    let cases = [
        ("Grizzly Bears", true, Zone::Battlefield),
        ("Grizzly Bears", false, Zone::Hand),
        ("Forest", true, Zone::Battlefield),
        ("Colossal Dreadmaw", true, Zone::Hand),
        ("Fog", true, Zone::Hand),
    ];
    for (name, take, want) in cases {
        let mut g = game2();
        let m = put(&mut g, 0, "Matter Reshaper");
        let top = on_top(&mut g, 0, name);
        let murder = hand(&mut g, 0, "Murder");
        cast_with(&mut g, murder, |g| {
            let l = g.legal_actions();
            if l.contains(&Action::Target(obj(m))) {
                Action::Target(obj(m))
            } else if take && l.contains(&Action::Pick(top)) {
                Action::Pick(top)
            } else {
                Action::No
            }
        });
        assert_eq!(g.obj(m).zone, Zone::Graveyard);
        assert_eq!(g.obj(top).zone, want, "{name}, {take}");
        assert!(!g.obj(top).tapped);
    }
}

#[test]
fn glimmer_lens_brings_a_rebel_and_draws_when_two_attack() {
    for two in [true, false] {
        let mut g = game2();
        let lens = hand(&mut g, 0, "Glimmer Lens");
        cast_with(&mut g, lens, first);
        let rebel = tokens(&g, 0, "Rebel");
        assert_eq!(rebel.len(), 1);
        assert_eq!((g.power(rebel[0]), g.toughness(rebel[0])), (2, 2));
        assert_eq!(g.obj(lens).attached_to.map(|a| a.0), Some(rebel[0]));
        let bears = put(&mut g, 0, "Grizzly Bears");
        let elves = put(&mut g, 0, "Llanowar Elves");
        activate_with(&mut g, lens, 0, pick(vec![obj(bears)]));
        assert_eq!(g.obj(lens).attached_to.map(|a| a.0), Some(bears), "equip");
        let h = hand_len(&g, 0);
        let attackers = [bears, elves];
        attack(&mut g, &attackers[..if two { 2 } else { 1 }]);
        settle(&mut g);
        assert_eq!(hand_len(&g, 0), h + usize::from(two));
    }
}

#[test]
fn glimmer_lens_needs_the_equipped_creature_to_attack() {
    let mut g = game2();
    let lens = put(&mut g, 0, "Glimmer Lens");
    let bears = put(&mut g, 0, "Grizzly Bears");
    let elves = put(&mut g, 0, "Llanowar Elves");
    let wearer = put(&mut g, 0, "Colossal Dreadmaw");
    activate_with(&mut g, lens, 0, pick(vec![obj(wearer)]));
    let h = hand_len(&g, 0);
    attack(&mut g, &[bears, elves]);
    settle(&mut g);
    assert_eq!(hand_len(&g, 0), h);
}
