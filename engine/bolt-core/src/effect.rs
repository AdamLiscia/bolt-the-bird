//! The effect language: what spells and abilities do, as data (CR 608, 609).
//!
//! Most cards are a list of target slots plus a list of effects that refer to those slots. Cards
//! that don't fit get hand-written behavior later; until then they are unsupported, never faked.

use crate::card::Keywords;

/// Whose permanent or which player a target or effect may refer to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Controller {
    #[default]
    Any,
    You,
    Opponent,
}

/// What a target slot accepts (CR 115). A permanent qualifies if it has one of the allowed types
/// and passes that type's restriction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub players: bool,
    pub creatures: bool,
    pub planeswalkers: bool,
    pub artifacts: bool,
    pub enchantments: bool,
    /// Any nonland permanent.
    pub nonland_permanents: bool,
    /// Spells on the stack. With `spell_creature`, only creature (true) or noncreature (false) spells.
    pub spells: bool,
    pub spell_creature: Option<bool>,
    /// Cards in graveyards instead of permanents: `Some(true)` for creature cards only. The
    /// controller restriction then means the graveyard's owner.
    pub graveyard: Option<bool>,
    /// "other": not the source of the ability.
    pub other: bool,
    /// Cards with at most this mana value (graveyard targets).
    pub max_mana_value: Option<u32>,
    /// Permanent cards only, lands included (graveyard targets).
    pub permanent_cards: bool,
    /// Not a target: the object that caused the trigger ("that creature"). Filled in when the
    /// ability triggers; hexproof doesn't apply.
    pub triggering: bool,
    /// Only cards or permanents with this subtype, or without it.
    pub subtype: Option<&'static str>,
    pub not_subtype: Option<&'static str>,
    /// Cards with mana value at most the source's power (last known if it left).
    pub mana_value_at_most_source_power: bool,
    /// Any permanent, lands included.
    pub any_permanent: bool,
    /// Graveyard cards put there this turn.
    pub put_there_this_turn: bool,
    /// Instant and sorcery cards only (graveyard targets).
    pub instant_or_sorcery: bool,
    pub controller: Controller,
    /// Creatures only if they have flying ("creature with flying").
    pub creature_needs_flying: bool,
    /// Creatures only if their power is at least this.
    pub creature_min_power: Option<i32>,
    /// Creatures with at most this power ("with power 2 or less").
    pub creature_max_power: Option<i32>,
    /// Creatures without flying.
    pub creature_without_flying: bool,
    /// Permanents with at least this mana value.
    pub min_mana_value: Option<u32>,
    /// Graveyard cards that are neither creatures nor lands.
    pub noncreature_nonland: bool,
    /// Creatures only if attacking or blocking.
    pub in_combat: bool,
    /// Only a permanent attached to the object in the first target slot ("Equipment attached to
    /// that creature").
    pub attached_to_first_target: bool,
    /// Lands.
    pub lands: bool,
    /// Creatures that were dealt damage this turn.
    pub was_dealt_damage: bool,
    /// Noncreature permanents only ("noncreature artifact").
    pub noncreature: bool,
    /// Nonbasic permanents only ("nonbasic land").
    pub nonbasic: bool,
    /// Cards whose mana value is the ability's X.
    pub mana_value_is_x: bool,
    /// Permanents that are one or more colors.
    pub colored: bool,
    /// Creature or land cards only (graveyard targets).
    pub creature_or_land: bool,
    /// Nonland cards (graveyard targets).
    pub nonland_cards: bool,
    /// Tokens only.
    pub tokens_only: bool,
    /// Nonlegendary permanents only.
    pub nonlegendary: bool,
    /// Nontoken permanents only.
    pub nontoken: bool,
    /// Permanents that entered the battlefield this turn.
    pub entered_this_turn: bool,
    /// Abilities on the stack too ("target spell or ability"): an activated or triggered ability is
    /// targeted as its source object (the topmost of that source's abilities).
    pub abilities: bool,
    /// With `spells`: only enchantment, instant or sorcery spells (Swan Song).
    pub spells_enchantment_instant_sorcery: bool,
    /// Legendary permanents only.
    pub legendary_only: bool,
    /// Artifact or creature spells only (Scatter Ray), with `spells`.
    pub spell_artifact_or_creature: bool,
    /// Nonartifact permanents or spells only (Go for the Throat).
    pub nonartifact: bool,
    /// Only permanents or spells of this color, WUBRG index (Red Elemental Blast: blue).
    pub color: Option<u8>,
    /// Only permanents or spells that aren't this color (Doom Blade: nonblack).
    pub not_color: Option<u8>,
    /// Monocolored permanents or spells only (Sultai Charm).
    pub monocolored: bool,
    /// Spells with at least this mana value, X included (Disdainful Stroke).
    pub spell_min_mana_value: Option<u32>,
    /// Artifact, creature or planeswalker spells only (Strix Serenade), with `spells`.
    pub spell_artifact_creature_or_planeswalker: bool,
    /// Spells or abilities that target you or a creature you control (Siren Stormtamer).
    pub targets_you_or_your_creature: bool,
    /// Pool-grow round 12 (lane PD): spells that target you (Psychic Rebuttal).
    pub grpd_targets_you: bool,
    /// Pool-grow round 12 (lane PD): a creature card with power at most the source's (Body
    /// Launderer; its last-known power off the battlefield).
    pub grpd_power_at_most_source_power: bool,
    /// Pool-grow round 12 (lane PD): a card with mana value at most your energy (Chthonian
    /// Nightmare's X).
    pub grpd_mana_value_at_most_energy: bool,
    /// Spells with a single target only (Imp's Mischief).
    pub single_target: bool,
    /// Core lane C: spells whose one target is a permanent or player (Radiate).
    pub w3cc_one_target: bool,
    /// Core lane C: a target only like this.
    pub w3cc: W3cOnly,
    /// Only while it's your main phase (Return to Dust's second target: "If you cast this spell
    /// during your main phase").
    pub only_in_your_main_phase: bool,
    /// Attacking creatures only (Reconnaissance).
    pub attacking: bool,
    /// Instant and sorcery spells only (Flusterstorm), with `spells`.
    pub spell_instant_or_sorcery: bool,
    /// Creatures with defender only (Smash to Dust).
    pub creature_needs_defender: bool,
    /// Artifact cards only (graveyard targets: Buried Ruin).
    pub artifact_cards: bool,
    /// Creatures with power or toughness at most this (Warping Wail: 1).
    pub creature_power_or_toughness_at_most: Option<i32>,
    /// Sorcery spells only (Warping Wail), with `spells`.
    pub spell_sorcery: bool,
    /// Only objects with an even mana value; zero is even (Desecrate Reality).
    pub mana_value_even: bool,
    /// Cards or permanents with mana value at most the ability's X (Kozilek's Command: "target
    /// creature with mana value X or less").
    pub mana_value_at_most_x: bool,
    /// pool-grow: cards or permanents with power at most the ability's X (Ruthless
    /// Technomancer: "target creature card with power X or less").
    pub grow_power_at_most_x: bool,
    /// pool-grow round 5 (Lay Down Arms): mana value at most the number of Plains you control.
    pub g5_mv_at_most_plains: bool,
    /// One of "up to X targets" (Kozilek's Command: "up to X target cards from graveyards"): repeat
    /// the filter in as many slots as X can reach, with `min_targets: Some(0)`; a slot is only
    /// legal while fewer than X other targets are chosen, so no more than X are.
    pub up_to_x: bool,
    /// Tapped permanents only (Far Traveler: "up to one target tapped creature you control").
    pub tapped_only: bool,
    /// Only permanents with one of these subtypes (Seasoned Dungeoneer: "Cleric, Rogue, Warrior, or
    /// Wizard"); empty: no restriction.
    pub subtypes_any: &'static [&'static str],
    /// Spells not cast from their owner's hand only, unless this spell was cast for its alternative
    /// cost (Wash Away uncleaved: "target spell that wasn't cast from its owner's hand").
    pub spell_not_from_hand_unless_alt: bool,
    /// Land cards or permanents only (Deathrite Shaman: "target land card from a graveyard").
    pub land_cards: bool,
    /// Basic permanents only (Earthcraft: "target basic land").
    pub basic_only: bool,
    /// A permanent with an Aura attached to it (Daybreak Coronet: "enchant creature with another
    /// Aura attached to it"; the Aura spell isn't attached yet, and the state-based check leaves
    /// itself out).
    pub with_another_aura: bool,
    /// Enchantment cards or permanents only (Heliod, the Radiant Dawn: "target enchantment card").
    pub enchantment_cards: bool,
    /// Spells or abilities that target a permanent the filter's controller controls (Not of This
    /// World).
    pub targets_your_permanent: bool,
    /// Permanents the ability's controller owns, whoever controls them (Sword of Hearth and Home:
    /// "target creature you own").
    pub owned_by_you: bool,
    /// Graveyard cards put there from the battlefield this turn (Brought Back).
    pub from_battlefield_this_turn: bool,
    /// Cards or permanents of the source's chosen creature type (`Object::chosen_type`, else as it
    /// last left: Dawn-Blessed Pennant).
    pub of_source_chosen_type: bool,
    /// Permanents with a +1/+1 counter on them only (Vigean Graftmage: "target creature with a
    /// +1/+1 counter on it").
    pub plus_counter: bool,
    /// Cards with mana value at most the number of permanent cards in the ability's controller's
    /// graveyard (Squirming Emergence's fathomless descent; lane S).
    pub mana_value_at_most_your_graveyard_permanents: bool,
    /// Creatures with power less than the source's ("target attacking creature with lesser
    /// power": mentor, CR 702.134a; lane S).
    pub power_less_than_source: bool,
    /// Lane S (Light-Paws): a commander only, unless it's the ability's controller's main phase
    /// with nothing else on the stack (Timely Ward's "as though it had flash if it targets a
    /// commander": cast at instant speed, it must target one).
    pub commander_unless_sorcery_timing: bool,
    /// Lane W: one of "any number of target cards that each have a different mana value" (Agadeem's
    /// Awakening): a card is legal only while no other target of a slot with this flag has its mana
    /// value (game/lp_w.rs).
    pub different_mana_value: bool,
    /// Lane W: "target loyalty ability of a planeswalker" (Verdant Command, with `abilities`): the
    /// source's topmost ability on the stack must be a loyalty ability (game/lp_w.rs).
    pub loyalty_ability: bool,
    /// Lane PC: with `abilities`, the source's topmost ability on the stack must be one its
    /// controller controls (CR 113.8) and, with `lppc_triggered_only`, a triggered ability (Strionic
    /// Resonator), with `lppc_enchantment_source`, from an enchantment source (Weaver of Harmony).
    /// Checked in `Game::lppc_ability_target_ok` (game/lp_pc.rs).
    pub lppc_ability_you_control: bool,
    pub lppc_triggered_only: bool,
    pub lppc_enchantment_source: bool,
    /// Lane R: artifact or creature cards only (Geth, Lord of the Vault's graveyard target), in
    /// `Game::slot_ok`.
    pub artifact_or_creature_card: bool,
    /// Lane P: graveyard artifact or creature cards put there from their owner's library this turn
    /// (Captain N'ghathrod; `Game::lpp_milled_artifact_or_creature`, game/lp_p.rs).
    pub milled_artifact_or_creature_this_turn: bool,
    /// Lane F: an Aura or Equipment attached to a creature the ability's controller controls
    /// (Halvar, God of Battle's "target Aura or Equipment attached to a creature you control"), in
    /// `Game::lpf_target_ok` (game/lp_f.rs).
    pub lpf_attached_to_your_creature: bool,
    /// Lane A: with `graveyard: Some(true)`, a creature on the battlefield is a legal target too
    /// ("target creatures from the battlefield and/or creature cards from graveyards": Angel of
    /// Serenity), checked as a battlefield creature by the rest of the filter.
    pub lpa_or_battlefield_creature: bool,
    /// Lane O: attacking or blocking creatures only (Labyrinth of Skophos), `Game::lpo_target_ok`.
    pub lpo_attacking_or_blocking: bool,
    /// "Target creature it's blocking" (Tinder Wall; game/gr_pc.rs).
    pub grpc_blocked_by_source: bool,
    /// Creatures with toxic only (Necrogen Rotpriest; game/gr_pd.rs).
    pub grpd_with_toxic: bool,
    /// Pool-grow round 6 (Agonasaur Rex): "target creature or Vehicle" (with `artifacts`).
    pub grpc_creature_or_vehicle: bool,
    /// Pool-grow round 6 (Finale of Promise): an instant or sorcery card of a different card type
    /// than the object in the first target slot, if one is chosen ("up to one target instant card
    /// and/or up to one target sorcery card").
    pub grpc_other_spell_type: bool,
    /// Pool-grow round 8 (lane PD): a historic card (artifact, legendary or Saga; CR 700.6)
    /// (Samwise Gamgee).
    pub grpd_historic_cards: bool,
    /// Pool-grow round 8 (lane PD): a permanent that doesn't have the same name as another
    /// permanent its controller controls (Yenna, Redtooth Regent).
    pub grpd_unique_name: bool,
    /// Lane PB: with `graveyard`, enchantment cards only (Go-Shintai of Life's Origin).
    pub lppb_enchantment_cards: bool,
    /// Lane PB: with `graveyard`, artifact and/or non-Aura enchantment cards only (Dance of the
    /// Manse).
    pub lppb_artifact_or_nonaura_enchantment_cards: bool,
    /// Lane O: creatures that dealt damage to you this turn only (Otherworldly Escort),
    /// `Game::lpo_target_ok`.
    pub lpo_dealt_damage_to_you_this_turn: bool,
    /// Lane PB, more than two players: only permanents the active player controls ("target
    /// creature that player controls" in an each-opponent's-turn trigger: Citadel Siege), in
    /// `Game::slot_ok`. Two players: ignored.
    pub mppb_active_player: bool,
    /// Lane PB, more than two players: only creatures attacking the ability's controller
    /// themselves, not another player or a planeswalker (Stalking Leonin), in `Game::slot_ok`.
    /// Two players: ignored.
    pub mppb_attacking_you: bool,
    /// Lane PB, more than two players: only permanents "that player" (`StackItem::about`)
    /// controls (Grenzo, Havoc Raiser), in `Game::slot_ok`. Two players: ignored.
    pub mppb_about_player: bool,
    /// Lane O: creatures attacking the ability's controller themself, not a planeswalker or battle
    /// (Stalking Leonin's "creature that's attacking you", CR 506.2, 508.1b), `Game::lpo_target_ok`.
    pub lpo_attacking_you: bool,
    /// Lane U: creatures with toughness at most the ability's X (Finale of Eternity), in
    /// `Game::slot_ok`.
    pub lpu_toughness_at_most_x: bool,
    /// Lane PD (multiplayer): a permanent "that player" / "defending player" controls (the
    /// trigger's player, as `Who::OpponentThatPlayer`), in `Game::slot_ok`. Two players: no extra check
    /// (the filter's `Controller::Opponent` is that player).
    pub mp_that_player: bool,
    /// Lane PD: a target that must pair with another target of the same ability (game/lp_pd.rs,
    /// `Game::lppd_pair_ok`). Low bits, the relation: 1 shares a permanent type (CR 110.4), 2 shares
    /// artifact or creature with an artifact or creature, 3 controlled by a different player, 4 mana
    /// value at most the first's (Puca's Mischief), 5 shares a card type and is controlled by
    /// another player (Confusion in the Ranks). 0x10
    /// set: the first of the pair (it needs a partner among the second slot's candidates); clear:
    /// the second (checked against the first chosen target). 0: no pairing.
    pub lp_pd_pair: u8,
    /// Lane PD: one more target restriction (`Game::lppd_target_ok`, game/lp_pd.rs).
    pub lp_pd_check: LpPdCheck,
    /// Lane PD: a per-player target slot (game/lp_pd.rs, "Per-player target slots"). The script
    /// repeats the filter once per possible player (`MAX_SEATS`, or one fewer for opponents) as
    /// the ability's last target slots.
    pub lp_pd_slot: LpPdSlot,
    /// Lane PA: a 1/1 creature only (The Seedcore), in `Game::target_ok`.
    pub lppa_one_one: bool,
    /// Lane PA: only objects "that player" controls, the trigger's `about` player when it has one
    /// (Soltari Visionary, more than two players), in `Game::slot_ok`.
    pub lppa_about_controls: bool,
    /// Lane PA: creatures with power at most the number of creatures the ability's controller
    /// controls (Beguiler of Wills), in `Game::slot_ok`.
    pub lppa_power_at_most_your_creatures: bool,
    /// Lane PA: creatures with power at most the first target's (Spawnbroker), in `Game::slot_ok`.
    pub lppa_power_at_most_first_target: bool,
    /// 12-14 wanted batch (Geth's Summons' corrupted): only cards whose owner has at least this many
    /// poison counters (0: no check), in `Game::filter_extras_ok`.
    pub lppa_owner_poison_at_least: i32,
    /// pool-grow round 4 (The Lord of Pain): "another target player", a player other than the
    /// trigger's `about` player (the caster), in `Game::slot_ok`.
    pub lppa_not_about: bool,
    /// Core lane H: a permanent with a counter of this kind on it (Liliana, Death Wielder).
    pub w3ch_counter: Option<W3cHKinds>,
    /// pool-grow round 4 (Lozhan, Dragons' Legacy): "any target that isn't a commander", in
    /// `Game::slot_ok`.
    pub lppa_not_commander: bool,
    /// Push 3 core, lane E: with `graveyard`, only these cards (game/w3c_e.rs).
    pub w3ce: crate::game::w3c_e::W3cECards,
    /// Cards push 4, core lane p910: only a card in the graveyard of the player in the first target
    /// slot (Gaea's Blessing), in `Game::slot_ok`.
    pub w4c_p910_first_targets_graveyard: bool,
    /// Push 5 core, lane meta5: a mana value restriction against a count, in `Game::slot_ok`
    /// (game/w5c_meta5.rs).
    pub w5c_meta5: crate::game::w5c_meta5::W5cMeta5Target,
    /// Push 5 core, lane meta3: one more restriction (game/w5c_meta3.rs), in `Game::filter_extras_ok`.
    pub w5c_meta3: crate::game::w5c_meta3::W5cMeta3Only,
    /// Push 5 core, lane cond: one more check on the object, in `Game::filter_extras_ok`
    /// (game/w5c_cond.rs).
    pub w5c_cond: crate::game::w5c_cond::W5cCondCheck,
    /// Push 5 core, lane mod1: one more check on the object, in `Game::filter_extras_ok`
    /// (game/w5c_mod1.rs).
    pub w5c_mod1: crate::game::w5c_mod1::W5cMod1Check,
    /// Push 5 core, lane mod2: "any other target": not the object chosen for the first target
    /// (Burn Together), in `Game::slot_ok`.
    pub w5c_mod2_other_than_first: bool,
    /// Push 5 core, lane mod3: one more check on the object, in `Game::filter_extras_ok`
    /// (game/w5c_mod3.rs).
    pub w5c_mod3: crate::game::w5c_mod3::W5cMod3Check,
    /// Push 5 core, round 2 lane stdm2: one more restriction, in `Game::filter_extras_ok`
    /// (game/w5c_stdm2.rs).
    pub w5c_stdm2: crate::game::w5c_stdm2::W5cStdm2Only,
    /// Push 5 core, lane attack: a further restriction (graveyard card kinds, basic land cards, dealt
    /// damage this turn), in `Game::target_ok` (game/w5c_attack.rs).
    pub w5c_attack: crate::game::w5c_attack::W5cAttackOnly,
    /// Push 5 core round 2, lane oth2: "creature or Spacecraft", "creature or enchantment card" ...,
    /// in `Game::filter_extras_ok` (game/w5c_oth2.rs).
    pub w5c_oth2: crate::game::w5c_oth2::W5cOth2Only,
    /// Push 5 core, lane oth3: one more check on the object, in `Game::filter_extras_ok`
    /// (game/w5c_oth3.rs).
    pub w5c_oth3: crate::game::w5c_oth3::W5cOth3Only,
    /// Push 5 core, round 2, lane oth4: a further check on the target (game/w5c_oth4.rs).
    pub w5c_oth4: crate::game::w5c_oth4::W5cOth4Check,
    /// Push 5 core, lane copy: one more check (an ability's source), in `Game::filter_extras_ok`
    /// (game/w5c_copy.rs).
    pub w5c_copy: crate::game::w5c_copy::W5cCopyOnly,
}

/// Per-player target slots (`Filter::lp_pd_slot`): "for each opponent, (up to) one target ... that
/// player controls" (or "from that player's graveyard"), and "any number of target opponents /
/// players". The filter's `controller` names whose (opponents, or any player); every chosen target
/// belongs to a different player (its controller; a card's owner; a player itself). A player
/// chooses each target in turn (CR 601.2c) and may stop with `Action::No` once the slots allow it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LpPdSlot {
    #[default]
    None,
    /// "up to one target ... for each" / "any number of target ...": every slot optional.
    EachUpTo,
    /// "for each [player], target ...": choosing can't stop while another player still has a
    /// legal target (one target for each player who has one).
    Each,
}

/// Lane PD target restrictions (`Filter::lp_pd_check`). Spell checks apply only to spells on the
/// stack; permanent checks only to permanents.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LpPdCheck {
    #[default]
    None,
    /// "non-outlaw creature" (Assassins, Mercenaries, Pirates, Rogues and Warlocks are outlaws).
    NonOutlaw,
    /// "non-Angel, non-Demon, non-Devil, non-Dragon creature" (Power Word Kill).
    NotAngelDemonDevilDragon,
    /// "non-Vampire, non-Werewolf, non-Zombie creature" (Victim of Night).
    NotVampireWerewolfZombie,
    /// "creature with total power and toughness 5 or less" (Cut Down).
    TotalPowerToughnessAtMost5,
    /// "if its toughness is less than or equal to the number of cards in your graveyard" (Ghastly
    /// Demise; checked as a target restriction, so on cast and on resolution).
    ToughnessAtMostYourGraveyard,
    /// "creature with power or toughness 4 or greater" (Repel Calamity).
    PowerOrToughnessAtLeast4,
    /// Also a battle (Atraxa's Fall: "artifact, battle, enchantment, or creature with flying").
    OrBattle,
    /// "instant spell" (Dispel; Guttural Response with `color`).
    InstantSpell,
    /// "creature spell with power or toughness 2 or less" (Stern Scolding).
    CreatureSpellPowerOrToughnessAtMost2,
    /// "instant or Aura spell" (Avoid Fate).
    InstantOrAuraSpell,
    /// "artifact or enchantment spell" (Annul).
    ArtifactOrEnchantmentSpell,
    /// "legendary spell" (Tale's End; abilities pass).
    LegendarySpell,
    /// "multicolored spell" (Neutralizing Blast).
    Multicolored,
    /// "red or green spell" (Flashfreeze).
    RedOrGreen,
    /// "permanent you neither own nor control" (Conjured Currency).
    NeitherOwnNorControl,
    /// "creature that has an activated ability with {T} in its cost" (Magewright's Stone): its
    /// printed activated abilities, mana abilities included.
    HasTapActivatedAbility,
    /// "spell with {X} in its mana cost" (Frontline Medic; core push 3, lane F).
    W3cFSpellWithX,
    /// A permanent that isn't an enchantment (lane zonecast2: Audacious Swap).
    W4zc2Nonenchantment,
    /// "target triggered ability or colorless spell" (with `abilities`; push 5 core, lane meta6).
    W5cM6TriggeredOrColorlessSpell,
    /// "creature with no counters on it" (push 5 core, lane meta6).
    W5cM6NoCounters,
    /// Push 5 core, lane stdm1 (game/w5c_stdm1.rs).
    W5cStdm1(crate::game::w5c_stdm1::W5cStdm1Check),
    /// "land creature or nonbasic land" (on a land filter; push 5 core, lane cnt2).
    W5cCnt2LandCreatureOrNonbasicLand,
}

impl Filter {
    /// "any target": a creature, player, planeswalker or battle (CR 115.4).
    pub const ANY: Filter = Filter {
        players: true,
        creatures: true,
        planeswalkers: true,
        artifacts: false,
        enchantments: false,
        nonland_permanents: false,
        spells: false,
        spell_creature: None,
        graveyard: None,
        other: false,
        max_mana_value: None,
        permanent_cards: false,
        triggering: false,
        subtype: None,
        not_subtype: None,
        mana_value_at_most_source_power: false,
        any_permanent: false,
        put_there_this_turn: false,
        instant_or_sorcery: false,
        controller: Controller::Any,
        creature_needs_flying: false,
        creature_min_power: None,
        creature_max_power: None,
        creature_without_flying: false,
        min_mana_value: None,
        noncreature_nonland: false,
        in_combat: false,
        attached_to_first_target: false,
        lands: false,
        was_dealt_damage: false,
        noncreature: false,
        nonbasic: false,
        mana_value_is_x: false,
        colored: false,
        creature_or_land: false,
        nonland_cards: false,
        tokens_only: false,
        nonlegendary: false,
        nontoken: false,
        entered_this_turn: false,
        abilities: false,
        spells_enchantment_instant_sorcery: false,
        legendary_only: false,
        spell_artifact_or_creature: false,
        nonartifact: false,
        color: None,
        not_color: None,
        monocolored: false,
        spell_min_mana_value: None,
        spell_artifact_creature_or_planeswalker: false,
        targets_you_or_your_creature: false,
        grpd_targets_you: false,
        grpd_power_at_most_source_power: false,
        grpd_mana_value_at_most_energy: false,
        single_target: false,
        w3cc_one_target: false,
        w3cc: W3cOnly::Any,
        only_in_your_main_phase: false,
        attacking: false,
        spell_instant_or_sorcery: false,
        creature_needs_defender: false,
        artifact_cards: false,
        creature_power_or_toughness_at_most: None,
        spell_sorcery: false,
        mana_value_even: false,
        mana_value_at_most_x: false,
        grow_power_at_most_x: false,
        g5_mv_at_most_plains: false,
        up_to_x: false,
        tapped_only: false,
        subtypes_any: &[],
        spell_not_from_hand_unless_alt: false,
        land_cards: false,
        basic_only: false,
        with_another_aura: false,
        enchantment_cards: false,
        targets_your_permanent: false,
        owned_by_you: false,
        from_battlefield_this_turn: false,
        of_source_chosen_type: false,
        plus_counter: false,
        mana_value_at_most_your_graveyard_permanents: false,
        power_less_than_source: false,
        commander_unless_sorcery_timing: false,
        different_mana_value: false,
        loyalty_ability: false,
        lppc_ability_you_control: false,
        lppc_triggered_only: false,
        lppc_enchantment_source: false,
        artifact_or_creature_card: false,
        milled_artifact_or_creature_this_turn: false,
        lpf_attached_to_your_creature: false,
        lpa_or_battlefield_creature: false,
        lpo_attacking_or_blocking: false,
        grpc_blocked_by_source: false,
        grpd_with_toxic: false,
        grpc_creature_or_vehicle: false,
        grpc_other_spell_type: false,
        grpd_historic_cards: false,
        grpd_unique_name: false,
        lppb_enchantment_cards: false,
        lppb_artifact_or_nonaura_enchantment_cards: false,
        lpo_dealt_damage_to_you_this_turn: false,
        mppb_active_player: false,
        mppb_attacking_you: false,
        mppb_about_player: false,
        lpo_attacking_you: false,
        lpu_toughness_at_most_x: false,
        mp_that_player: false,
        lp_pd_pair: 0,
        lp_pd_check: LpPdCheck::None,
        lp_pd_slot: LpPdSlot::None,
        lppa_one_one: false,
        lppa_about_controls: false,
        lppa_power_at_most_your_creatures: false,
        lppa_power_at_most_first_target: false,
        lppa_owner_poison_at_least: 0,
        lppa_not_about: false,
        w3ch_counter: None,
        lppa_not_commander: false,
        w3ce: crate::game::w3c_e::W3cECards::Any,
        w5c_meta3: crate::game::w5c_meta3::W5cMeta3Only::Any,
        w4c_p910_first_targets_graveyard: false,
        w5c_meta5: crate::game::w5c_meta5::W5cMeta5Target::None,
        w5c_cond: crate::game::w5c_cond::W5cCondCheck::None,
        w5c_mod1: crate::game::w5c_mod1::W5cMod1Check::None,
        w5c_mod2_other_than_first: false,
        w5c_mod3: crate::game::w5c_mod3::W5cMod3Check::None,
        w5c_stdm2: crate::game::w5c_stdm2::W5cStdm2Only::Any,
        w5c_attack: crate::game::w5c_attack::W5cAttackOnly::Any,
        w5c_oth2: crate::game::w5c_oth2::W5cOth2Only::Any,
        w5c_oth3: crate::game::w5c_oth3::W5cOth3Only::Any,
        w5c_oth4: crate::game::w5c_oth4::W5cOth4Check::None,
        w5c_copy: crate::game::w5c_copy::W5cCopyOnly::None,
    };

    pub const CREATURE: Filter = Filter {
        players: false,
        planeswalkers: false,
        ..Filter::ANY
    };

    pub const PLAYER: Filter = Filter {
        creatures: false,
        planeswalkers: false,
        ..Filter::ANY
    };

    pub const fn controlled_by(self, c: Controller) -> Filter {
        Filter {
            controller: c,
            ..self
        }
    }
}

/// Who an effect applies to, relative to the ability's controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    You,
    EachOpponent,
    /// The player in target slot `n`.
    TargetPlayer(u8),
    /// The controller of the permanent in target slot `n`.
    ControllerOf(u8),
    /// The active player ("that player" in an each-upkeep trigger, Seizan).
    ActivePlayer,
    /// Multiplayer, core only (never scripted): this one seat. An "each opponent" effect that asks
    /// each of them something is run once per opponent with it (game/seats.rs).
    Seat(u8),
    /// "That player" / "defending player" of a triggered ability (lane PD, game/mp_pd.rs): the
    /// player the trigger is about (`StackItem::about`), else the defending player of the
    /// attacking source (or of the creature it's attached to). Two players: exactly
    /// `Who::EachOpponent` (the one opponent). (Named so the frozen effect tags read it as an
    /// opponent, as they read `EachOpponent`.)
    OpponentThatPlayer,
    /// "That player" of a trigger about an opponent's action ("whenever an opponent casts / draws
    /// / ..., that player ..."): `StackItem::about`; two players: the opponent (game/mp_pa.rs).
    ThatPlayer,
    /// The defending player of the attacking source, or the player a combat damage trigger is
    /// about (annihilator's "defending player"); two players: the opponent (game/mp_pa.rs).
    DefendingPlayer,
    /// The player chosen as the source entered ("As Saskia enters, choose a player"); two players
    /// (no player is stored): the opponent (game/mp_pa.rs).
    ChosenPlayer,
    /// Each player other than the active player, in turn order: with `ActivePlayer` before it,
    /// "each player" choices made in APNAP order (CR 101.4).
    NonActivePlayers,
}

/// Where damage goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recipient {
    Target(u8),
    EachOpponent,
    EachPlayer,
    /// Each creature, optionally only those without flying.
    EachCreature {
        without_flying: bool,
    },
    /// Each creature and each planeswalker.
    EachCreatureAndPlaneswalker,
    /// The ability's controller ("deals 1 damage to you": City of Brass).
    You,
    /// Each creature with flying and each player (Squall Line).
    FliersAndEachPlayer,
    /// "That player" of a triggered ability, as `Who::OpponentThatPlayer` (lane PD, game/mp_pd.rs). Two
    /// players: exactly `Recipient::EachOpponent`.
    OpponentThatPlayer,
    /// Multiplayer, core only (never scripted): this one seat ("that player", game/mp_pb.rs).
    Seat(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// The source deals damage (CR 120). With kicker paid, `kicked` replaces `amount`.
    Damage {
        amount: i32,
        kicked: Option<i32>,
        to: Recipient,
    },
    /// Damage only if the targeted player has exactly `life` life (Hidetsugu's Second Rite).
    DamageIfLifeIs {
        slot: u8,
        life: i32,
        amount: i32,
    },
    Destroy(u8),
    Draw {
        who: Who,
        n: u8,
    },
    GainLife {
        who: Who,
        n: i32,
    },
    LoseLife {
        who: Who,
        n: i32,
    },
    /// +P/+T until end of turn (CR 611.2, layer 7c).
    Pump {
        slot: u8,
        power: i32,
        toughness: i32,
    },
    /// Grants keywords until end of turn (layer 6).
    Grant {
        slot: u8,
        keywords: Keywords,
    },
    /// The source gets +P/+T until end of turn.
    PumpSelf {
        power: i32,
        toughness: i32,
    },
    /// +1/+1 counters (CR 122.1a).
    Counters {
        slot: u8,
        n: i32,
    },
    /// If the source has this subtype, it becomes stage `to` (Kellan).
    AdvanceStage {
        if_subtype: &'static str,
        to: u8,
    },
    /// The source becomes a creature with this base power and toughness, vigilance and every
    /// creature type, and stays one (Soulstone Sanctuary). It's still a land.
    BecomeCreatureSelf {
        power: i32,
        toughness: i32,
    },
    /// Exile the top card of each player's library; you may cast any number of spells from among
    /// them without paying their mana costs (Etali).
    ExileTopOfEachCastFree,
    /// Copy the triggering spell once per the trigger's amount, with the same targets (CR 707.10).
    CopySpellPerAmount,
    /// "that many" +1/+1 counters on the object in `slot`: the trigger's amount.
    CountersAmount(u8),
    /// Create `n` tokens of definition `def` for `who` (CR 111).
    CreateToken {
        who: Who,
        def: usize,
        n: u8,
    },
    /// Mobilize (Tarkir: Dragonstorm): create this many 1/1 red Warrior tokens (`def`) tapped and
    /// attacking; sacrifice them at the beginning of the next end step. `None`: X, the number of
    /// creature cards in your graveyard.
    Mobilize {
        def: usize,
        n: Option<u8>,
    },
    /// One token for each other creature you control with the source's name (Hare Apparent).
    CreateTokenPerNamesake {
        def: usize,
    },
    /// `who` discards `n` cards of their choice (CR 701.9).
    Discard {
        who: Who,
        n: u8,
    },
    /// "You may discard a card. If you do, draw a card."
    MayDiscardToDraw,
    /// "Discard a card. If you do, draw N cards."
    DiscardThenDraw(u8),
    /// The ability's controller chooses a nonland card from the hand of the player in `slot`, who
    /// discards it.
    ChooseDiscard {
        slot: u8,
    },
    /// Look at the top `n` cards; put any number into the graveyard, the rest back on top in any
    /// order (CR 701.25a: `Decision::ScryOrder` when two or more are kept, game/w3c_k.rs).
    Surveil {
        n: u8,
    },
    /// Scry: look at the top `n`; put any number on the bottom, the rest back on top in any order
    /// (CR 701.22a: `Decision::ScryOrder` when two or more are kept).
    Scry {
        n: u8,
    },
    /// "It endures N" (Tarkir: Dragonstorm): its controller puts N +1/+1 counters on the source, or
    /// creates an N/N white Spirit token (`spirit`, a 0/0 given N counters) (CR 701.62).
    Endure {
        n: u8,
        spirit: usize,
    },
    /// Search your library, then shuffle (CR 701.19). With kicker paid, `kicked_n` replaces `n`.
    Search {
        what: SearchFor,
        to: SearchTo,
        n: u8,
        kicked_n: Option<u8>,
    },
    /// Counter the spell in `slot` (CR 701.5).
    Counter(u8),
    /// Put `n` +1/+1 counters on the source.
    CountersSelf {
        n: i32,
    },
    /// Creatures `who` controls get +P/+T until end of turn.
    PumpAll {
        who: Who,
        power: i32,
        toughness: i32,
    },
    /// Creatures `who` controls gain keywords until end of turn.
    GrantAll {
        who: Who,
        keywords: Keywords,
    },
    /// Put the top `n` cards of `who`'s library into their graveyard (CR 701.13).
    Mill {
        who: Who,
        n: u8,
    },
    /// The creature the source is attached to gets +P/+T until end of turn.
    PumpAttached {
        power: i32,
        toughness: i32,
    },
    /// Attach the source (an Equipment or Aura) to the creature in `slot` (CR 701.3).
    Attach {
        slot: u8,
    },
    /// The creatures in slots `a` and `b` fight (CR 701.12).
    FightBetween {
        a: u8,
        b: u8,
    },
    /// The source gains keywords until end of turn.
    GrantSelf {
        keywords: Keywords,
    },
    /// Return the card in `slot` from a graveyard to the battlefield under your control.
    Reanimate(u8),
    /// Exile the permanent or card in `slot`.
    Exile(u8),
    /// Exile it until the source leaves the battlefield (CR 610.3).
    ExileUntilSourceLeaves(u8),
    /// If a creature card was among the cards exiled from the target slots, each opponent loses
    /// `n` life and you gain `n` life.
    DrainIfCreatureExiled {
        n: i32,
    },
    Tap(u8),
    /// Untap the source.
    UntapSelf,
    /// Destroy all creatures (CR 701.8).
    DestroyAllCreatures,
    /// The source deals damage equal to its power to the target in `slot`, using its last known
    /// power if it has left the battlefield (CR 608.2h).
    DamageEqualSourcePower(u8),
    /// Put the creature in `slot` on the bottom of its owner's library; its controller gains life
    /// equal to its toughness (Condemn).
    BottomAndGainToughness(u8),
    /// Return all attacking creatures to their owners' hands.
    BounceAttackers,
    /// Put creature cards from graveyards onto the battlefield under your control: yours only, or
    /// all graveyards; optionally only those with mana value at most `max_mana_value`.
    ReanimateAll {
        all_graveyards: bool,
        max_mana_value: Option<u32>,
    },
    /// Double the +1/+1 counters on the source.
    DoubleCountersSelf,
    /// The creature in `slot` gets +X/+0 until end of turn, where X is its power (doubling it).
    DoublePower(u8),
    /// "Double the power and toughness of" the creature in `slot` until end of turn.
    DoublePowerToughness(u8),
    /// "You may sacrifice another creature. If you do, ..." — the rest of the effects happen only
    /// if a creature is sacrificed.
    MaySacrificeAnother,
    /// Return the source from your graveyard to the battlefield tapped.
    ReturnSelfTapped,
    /// Return the source from your graveyard to your hand.
    ReturnSelfToHand,
    /// Remove all counters from the creature in `slot` (+1/+1, stun and keyword counters).
    RemoveAllCounters(u8),
    /// "Double the power and toughness of each creature you control until end of turn."
    DoublePowerToughnessAll,
    /// +1/+1 counters divided among its targets as chosen when it went on the stack (`Ability::divide`).
    DividedCounters,
    /// Return the source from the battlefield to its owner's hand.
    BounceSelf,
    /// The tokens just created gain these keywords until end of turn ("They gain menace and haste").
    GrantCreated(crate::Keywords),
    /// An X/X Spirit (`spirit`, given X counters), X the greatest toughness among your creatures.
    SpiritGreatestToughness {
        spirit: usize,
    },
    /// Keyword counters on the creature in `slot` (CR 122.1b): it has these keywords for good.
    KeywordCounter {
        slot: u8,
        keywords: crate::Keywords,
    },
    /// Look at the top `n` cards of your library; you may pick one that matches `pick` and put it
    /// `chosen_to`; the rest go `rest_to`.
    LookAtTop {
        n: u8,
        pick: Pick,
        chosen_to: LookTo,
        rest_to: LookRest,
    },
    /// Choose a card matching `pick` in your graveyard (not targeted) and return it to your hand.
    ReturnFromGraveyard {
        pick: Pick,
    },
    /// If the card in slot 0 was a creature card and is now exiled, put a +1/+1 counter on the source
    /// and gain `life` (Scavenging Ooze).
    CounterAndGainIfCreatureExiled {
        life: i32,
    },
    /// Tap the creature in `slot` and put a stun counter on it (CR 122.1d).
    TapAndStun(u8),
    /// Stop here unless you control a creature with at least this power.
    GateControlPowerAtLeast(i32),
    /// "You may pay {cost}. If you do, ..." — the rest happens only if paid.
    MayPay(crate::mana::ManaCost),
    /// "Counter target spell unless its controller pays {n}" ({m} instead if the spell was kicked or
    /// a Dragon was beheld): (slot, n, m).
    CounterUnlessPays(u8, u8, u8),
    /// Each opponent loses `n` life unless they discard a card (their choice).
    LoseUnlessDiscard {
        n: i32,
    },
    /// Each opponent loses `n` life unless they sacrifice a nonland permanent or discard a card.
    LoseUnlessSacrificeOrDiscard {
        n: i32,
    },
    /// Reveal cards from the top until a creature card; put it in your hand and the rest on the
    /// bottom in a random order.
    RevealUntilCreature,
    /// Double the +1/+1 counters on the permanent in `slot`.
    DoubleCounters(u8),
    /// You gain life equal to the trigger's amount.
    GainLifeAmount,
    /// You draw cards equal to the trigger's amount.
    DrawAmount,
    /// Create tokens equal to the trigger's amount.
    CreateTokensAmount {
        def: usize,
    },
    /// Put incubation counters on the source equal to the trigger's amount.
    IncubationAmount,
    /// Each opponent reveals cards from the top until a land and puts them all into their graveyard.
    OpponentsMillUntilLand,
    /// Return a card from the graveyard to the battlefield under its owner's control with `counters`
    /// +1/+1 counters, an extra creature type and keywords: the card in `slot`, or the source.
    ReturnWith {
        slot: Option<u8>,
        counters: i32,
        subtype: Option<&'static str>,
        keywords: Keywords,
    },
    /// The source's creature types become just this one.
    BecomeSubtype(&'static str),
    /// `who` sacrifices `n` creatures of their choice (all of them if they have `n` or fewer).
    SacrificeCreatures {
        who: Who,
        n: u8,
    },
    /// The instant or sorcery card in `slot` gains flashback until end of turn, for its mana cost.
    GrantFlashback(u8),
    /// Put a soul counter on the source.
    SoulCounterSelf,
    /// Each opponent loses life equal to the source's soul counters (last known).
    OpponentsLoseSoul,
    /// Exile the creature in `slot`; return it under its owner's control at the beginning of the
    /// next end step.
    Flicker(u8),
    /// Return the source at the beginning of the next end step with one fewer revival counter.
    ReturnNextEndStepWithFewerRevival,
    /// End the turn (CR 724).
    EndTheTurn,
    /// Exile the top `n` cards of your library; choose one, which you may play until the end of
    /// your next turn.
    ExileTopChooseOneToPlay {
        n: u8,
        /// Playable only this turn, instead of until the end of your next turn.
        this_turn: bool,
    },
    /// Gain control of the permanent in `slot` until end of turn (CR 613.1b).
    GainControlUntilEot(u8),
    /// Untap the permanent in `slot`.
    UntapTarget(u8),
    /// "If that creature would die this turn, exile it instead" for the creature in `slot`.
    ExileIfDiesThisTurn(u8),
    /// You may cast the card in `slot` (in your graveyard) this turn.
    PlayableThisTurn(u8),
    /// Add `n` mana of one color to your mana pool (CR 106.4).
    AddMana {
        color: crate::Color,
        n: u8,
    },
    /// Deal the damage divided as the ability was put on the stack to each of its targets (CR
    /// 601.2d); see [`Ability::divide`].
    DividedDamage,
    /// Look at (or reveal) the top `n` cards and split them into two piles; an opponent chooses one for
    /// your hand, and the other goes to your graveyard. `face_down`: looked at, into a face-up and a
    /// face-down pile (Curator of Destinies); otherwise revealed (Steam Augury).
    Piles {
        n: u8,
        face_down: bool,
    },
    /// The player in `slot` mills two; repeat while two nonland cards sharing a color were milled.
    TutelageMill(u8),
    /// Put a bait counter on the source.
    BaitCounterSelf,
    /// Remove a bait counter from the source; if you do, create a token.
    RemoveBaitForToken {
        def: usize,
    },
    /// Exile the card in `slot` from a graveyard with a stash counter on it.
    ExileWithStash(u8),
    /// Prevent all combat damage that would be dealt to the creature in `slot` this turn.
    PreventCombatDamageTo(u8),
    /// +P/+T until end of turn, or the morbid amounts if a creature died this turn.
    PumpMorbid {
        slot: u8,
        power: i32,
        toughness: i32,
        morbid_power: i32,
        morbid_toughness: i32,
    },
    /// Gain 1 life for each attacking creature you control with this subtype.
    GainLifePerAttacking(&'static str),
    /// Create a token for each permanent you control with this subtype.
    CreateTokensPerYouControl {
        def: usize,
        sub: &'static str,
    },
    /// Create a token (tapped or not) for each creature card in your graveyard.
    CreateTokensPerGraveyardCreature {
        def: usize,
        tapped: bool,
    },
    /// Create a token for each land you control.
    CreateTokensPerLand {
        def: usize,
    },
    /// Draw a card for each different mana value among nonland permanents you control.
    DrawPerDistinctManaValue,
    /// Draw a card for each creature you control with a +1/+1 counter; those gain indestructible.
    InspiringCall,
    /// The player in `slot` loses life equal to the life you gained this turn.
    LoseLifeEqualGainedThisTurn(u8),
    /// Take an extra turn after this one (CR 500.7).
    ExtraTurn,
    /// The creature in `slot` gets +X/+X until end of turn, X the source's power.
    PumpBySourcePower(u8),
    /// The source deals X damage (CR 107.3).
    DamageX {
        to: Recipient,
    },
    /// Each opponent loses X life; you gain life equal to the life lost.
    DrainX,
    /// X damage to the creature in `slot`, then a token for each point of excess damage
    /// (CR 120.10).
    DamageXExcessTokens {
        slot: u8,
        def: usize,
    },
    /// Reveal the top X cards; put any number of permanent cards with mana value X or less onto the
    /// battlefield and the rest into your graveyard.
    GenesisWave,
    /// Create a token that's a copy of the permanent or card in `slot` (or the source), optionally
    /// with haste and "sacrifice it at the beginning of the end step", or an extra creature type
    /// (CR 707.2, 111.10).
    CopyToken {
        slot: Option<u8>,
        haste_and_sacrifice: bool,
        extra_subtype: Option<&'static str>,
    },
    /// Exile all other tokens you control with this subtype (other than the one just created).
    ExileOtherTokensWithSubtype(&'static str),
    /// Put loyalty counters on the source.
    LoyaltySelf(i32),
    /// Create a token for each point of your life total.
    CreateTokensPerLife {
        def: usize,
    },
    /// Each opponent keeps one permanent of each permanent type and sacrifices the rest.
    KeepOneOfEachType,
    /// You get an emblem (CR 114).
    Emblem(EmblemKind),
    /// "When you do": trigger number `n` of the source triggers now (CR 603.12).
    Reflexive(usize),
    /// Until end of turn, the creature in `slot` gains the source's trigger number `trigger` as a
    /// dies trigger, controlled by this ability's controller.
    GrantDiesTrigger {
        slot: u8,
        trigger: usize,
    },
    /// Return the card in `slot` from a graveyard to the battlefield tapped, under its owner's control.
    ReturnTapped(u8),
    /// Return the permanent in `slot` to its owner's hand.
    Bounce(u8),
    /// The source creature fights the creature in `slot` (CR 701.12).
    Fight(u8),
    /// The owner of the creature in `slot` puts it on the top or bottom of their library.
    Tuck(u8),
    /// Put the card in `slot` on top of (`true`) or at the bottom of its owner's library.
    ToLibrary(u8, bool),
    /// The creature in slot `from` deals damage equal to its power to the one in slot `to`.
    Bite {
        from: u8,
        to: u8,
    },
    /// Exile a player's graveyard.
    ExileGraveyard {
        who: Who,
    },
    /// The creature in `slot` gets +X/+X until end of turn, X the number of creatures you control
    /// (or, with `attacking`, the number of attacking creatures), counted on resolution.
    PumpPerCreatures {
        slot: u8,
        attacking: bool,
    },
    /// The source deals damage equal to the number of creatures you control to the target in `slot`.
    DamagePerCreatures(u8),
    /// Creatures you control get +X/+X until end of turn, X the number of creatures you control
    /// (Craterhoof Behemoth), counted once on resolution (CR 608.2h).
    PumpYoursPerCreatures,
    /// The creature the source is attached to gains keywords until end of turn (an Aura's enters
    /// trigger: "enchanted creature gains first strike until end of turn").
    GrantAttached(Keywords),
    /// The source can attack this turn as though it didn't have defender.
    AttackDespiteDefenderSelf,
    /// Put `n` +1/+1 counters on each creature `who` controls.
    CountersAll {
        who: Who,
        n: i32,
    },
    /// "Draw a card if you control a creature with a counter on it. If you don't draw a card this
    /// way, put a +1/+1 counter on this creature." (Trade Route Envoy)
    DrawIfCounterElseCounterSelf,
    /// "The next spell you cast this turn can't be countered." (Mistrise Village)
    NextSpellUncounterable,
    /// Tap the source ("Tap it.").
    TapSelf,
    /// The player in `slot` exiles a creature they control of their choice (Strategic Betrayal).
    PlayerExilesCreature(u8),
    /// The source deals damage equal to the power of the card in slot `card` to the target in slot
    /// `to` (Lie in Wait); nothing if that card's target became illegal.
    DamageEqualCardPower {
        card: u8,
        to: u8,
    },
    /// Destroy all nonland permanents your opponents control.
    DestroyOpponentsNonland,
    /// Destroy all creatures and enchantments, then draw a card for each permanent destroyed.
    DestroyCreaturesAndEnchantmentsDraw,
    /// Exile the top `n` cards of your library; until the end of your next turn, you may play them.
    ExileTopToPlayAll(u8),
    /// The tokens just created are sacrificed at the beginning of the next end step.
    SacrificeCreatedAtEnd,
    /// If the target in `slot` is a player (who was just dealt damage this way), they discard a card.
    DiscardIfPlayerTarget(u8),
    /// Put `n` stun counters on the source.
    StunSelf(u8),
    /// "Whenever you attack this turn, ...": the source's trigger number `trigger` triggers whenever
    /// you attack for the rest of this turn (a delayed triggered ability, CR 603.7).
    DelayedOnAttackThisTurn(usize),
    /// The ability's controller chooses a nonland card from the hand of the player in `slot`, and
    /// exiles it (Aggressive Negotiations).
    ChooseExileFromHand {
        slot: u8,
    },
    /// Return the permanent in `slot` to its owner's hand; if it was a token, draw a card.
    BounceDrawIfToken(u8),
    /// The player in `slot` mills cards equal to the source's power (last known if it left).
    MillSourcePower(u8),
    /// "You may exile `n` [creature] cards from your graveyard. If you do, ..." — the rest of the
    /// effects happen only if they are exiled.
    MayExileFromGraveyard {
        n: u8,
        creature_only: bool,
    },
    /// Stop here unless you control at least this many attacking creatures.
    GateAttackingAtLeast(u8),
    /// Tap the creature the source (an Aura) is attached to.
    TapAttached,
    /// Untap the creature in the stack item's `extra` (a granted "{cost}: Untap this creature").
    UntapExtra,
    /// "When it dies under your control this turn, ...": the source's trigger number `trigger`.
    GrantDiesUnderYourControl {
        slot: u8,
        trigger: usize,
    },
    /// Put the counters the creature in the stack item's `extra` had when it died on the creature
    /// in `slot` (Host of the Hereafter).
    PutDeadCountersOn(u8),
    /// Until end of turn, the creature in `slot` gains "Whenever this creature deals combat damage to
    /// a player, ..." (the source's trigger number `trigger`, controlled by that creature's
    /// controller).
    GrantCombatDamageTrigger {
        slot: u8,
        trigger: usize,
    },
    /// Return the spell or permanent in `slot` to its owner's hand.
    BounceSpellOrPermanent(u8),
    /// "You may sacrifice a nonland permanent. When you do, ...": the rest only if one is sacrificed.
    MaySacrificeNonland,
    /// Discard your hand, then draw a card for each spell you've cast this turn (Narset).
    DiscardHandDrawPerSpells,
    /// Betor: draw a card; then if creatures you control have total toughness 20 or greater, untap
    /// them; then if 40 or greater, each opponent loses half their life, rounded up.
    BetorEndStep,
    /// Look at the top `n` cards; put up to `up_to` (0: any number) permanent cards from among them
    /// onto the battlefield (only noncreature, nonland ones with mana value at most `max_mv`, if set);
    /// the rest go to your hand, or to the bottom of your library in a random order.
    TopCardsOntoBattlefield {
        n: u8,
        up_to: u8,
        noncreature_nonland: bool,
        max_mv: Option<u32>,
        rest_to_hand: bool,
    },
    /// Exile this spell as it resolves (instead of putting it into the graveyard).
    ExileSourceSpell,
    /// Return any number of permanent cards with different names from your graveyard to the
    /// battlefield.
    ReturnPermanentsDifferentNames,
    /// Discard up to `n` cards, then draw that many.
    DiscardUpToThenDrawThatMany(u8),
    /// Exile a card at random from your graveyard; you may play it this turn.
    ExileRandomFromGraveyardPlayable,
    /// Exile the top X cards of the damaged opponent's library (X: the trigger's amount, the combat
    /// damage dealt); you may cast spells with mana value X or less from among them free.
    ExileTopOfDamagedCastFree,
    /// "Target opponent reveals their hand. You may choose a nonland card from it. If you do, exile
    /// that card": the card is linked to the source (Severance Priest).
    ChooseExileFromHandLinked {
        slot: u8,
    },
    /// The owner of the card linked to the source creates an X/X Spirit (`spirit`, a 0/0 given X
    /// counters), X that card's mana value.
    LinkedOwnerCreatesSpirit {
        spirit: usize,
    },
    /// Copy the source spell (from its snapshot as it was cast): once, or with `storm`, once for each
    /// other spell cast before it this turn. A copy of a permanent spell becomes a token.
    CopySourceSpell {
        storm: bool,
    },
    /// Destroy the land in `slot`; its controller searches for a basic land card and puts it onto
    /// the battlefield tapped with a stun counter (Magmatic Hellkite).
    DestroyLandControllerFetchesStunned(u8),
    /// Stillness in Motion: if your library is empty, exile the source and put five cards from your
    /// graveyard on top of your library in any order.
    StillnessCheck,
    /// Call the Spirit Dragons: for each color, a +1/+1 counter on a Dragon you control of that
    /// color; five different Dragons and you win the game.
    SpiritDragonsUpkeep,
    /// Creatures you control gain these keywords until your next turn.
    GrantAllUntilYourNextTurn(crate::Keywords),
    /// "There is an additional combat phase after this phase followed by an additional main phase"
    /// (cast during a main phase).
    AdditionalCombatAndMain,
    /// "When you next attack this turn, ...": the source's trigger number `n`, once.
    DelayedOnNextAttackThisTurn(usize),
    /// Untap each creature you control.
    UntapCreaturesYouControl,
    /// "Copy the next spell you cast this turn when you cast it": the source's trigger number `n`
    /// triggers when you next cast a spell this turn, with that spell in `extra`.
    CopyNextSpellThisTurn(usize),
    /// Copy the spell in `extra` (still on the stack); its controller may choose new targets.
    CopySpellNewTargets,
    /// Add `n` colorless mana.
    AddColorless(u8),
    /// For the rest of this turn, the source's trigger number `trigger` triggers on `when` (one of
    /// `When::CreatureYouControlEntersThisTurn` or `When::YouCastNoncreature`): a delayed triggered
    /// ability (CR 603.7).
    DelayedThisTurn {
        when: When,
        trigger: usize,
    },
    /// "You may discard a card. When you do, ...": the rest only if a card is discarded.
    MayDiscardThen,
    /// Exile cards from the top until a nonland card; you may cast it without paying its mana cost
    /// if its mana value is at most `max_mv`, or else it goes to your hand (Breaching Dragonstorm).
    ExileUntilNonlandCastFree {
        max_mv: u32,
    },
    /// The source becomes a creature with this base power and toughness, creature type and keywords
    /// until end of turn, in addition to its other types.
    BecomeCreatureUntilEot {
        power: i32,
        toughness: i32,
        subtype: &'static str,
        keywords: crate::Keywords,
    },
    /// "The next time a source of your choice would deal damage to you this turn, prevent that
    /// damage. When damage is prevented this way, ..." (the source's trigger number `trigger`, with
    /// the amount and the source in `extra`).
    PreventNextFromChosenSource {
        trigger: usize,
    },
    /// The source deals damage equal to the trigger's amount to the controller of the object in
    /// `extra`, and you draw that many cards (New Way Forward).
    DamageExtrasControllerAndDrawAmount,
    /// "Counter target spell unless its controller pays {X}", X this spell's X.
    CounterUnlessPaysX(u8),
    /// "You may discard a card. When you discard a nonland card this way, ...": the source's trigger
    /// number `n` (a reflexive trigger).
    MayDiscardReflexiveIfNonland(usize),
    /// Creatures you control with counters on them gain keywords until end of turn.
    GrantYourCreaturesWithCounters(Keywords),
    /// "Discard two cards unless you discard a creature card."
    DiscardTwoUnlessCreature,
    /// "This creature endures X", X the ability's X.
    EndureX {
        spirit: usize,
    },
    /// The source deals damage equal to the number of creatures you control to the creature in `slot`.
    DamageEqualCreaturesYouControl(u8),
    /// Mill cards equal to the number of lands you control.
    MillLandsYouControl,
    /// +1/+1 counters on the creature in `slot`, one per land card in your graveyard.
    CountersPerLandCardInGraveyard(u8),
    /// The creature in `slot` endures X, X the number of counters on the source (Warden of the Grove).
    SlotEnduresSourceCounters {
        slot: u8,
        spirit: usize,
    },
    /// "You may ..." for the rest of the effects.
    MayContinue,
    /// Attach the source (an Equipment) to the token just created.
    AttachToCreated,
    /// The instant or sorcery card in `slot` gains harmonize until end of turn, its harmonize cost its
    /// mana cost (Songcrafter Mage).
    GrantHarmonize(u8),
    /// Return up to `n` permanent cards of your choice from your graveyard to your hand.
    ReturnUpToPermanentCardsToHand(u8),
    /// The player in `slot` shuffles up to `n` cards (your choice) from their graveyard into their
    /// library.
    ShuffleUpToFromGraveyard {
        slot: u8,
        n: u8,
    },
    /// "If this is the second time this ability has resolved this turn, you draw `n` cards." (Ms.
    /// Bumbleflower; counted per source, each turn)
    DrawIfSecondResolutionThisTurn(u8),
    /// "You may behold a Dragon. If you do, ...": the rest only if beheld.
    MayBeholdThen,
    /// The source gains this creature type until end of turn.
    SubtypeUntilEotSelf(&'static str),
    /// For each opponent, a tapped token copy of the card the source exiled (until it leaves)
    /// attacking that opponent; sacrificed at the beginning of the next end step (Mardu Siegebreaker).
    CopyLinkedExileAttacking,
    /// Exile the card in `slot` from your graveyard, copy it, and you may cast the copy free (Shiko).
    ExileCastCopyFree(u8),
    /// Search for up to three monocolored cards with different names and exile them; an opponent
    /// chooses one to shuffle back; you may cast the others free (Emergent Ultimatum).
    SearchMonocoloredOpponentPicks,
    /// Discard a card unless you attacked this turn (Chart a Course).
    DiscardUnlessAttacked,
    /// Offspring: create a 1/1 token copy of the source.
    OffspringCopy,
    /// Add X mana in any combination of colors (X the ability's X): X any-color mana in the pool.
    AddManaAnyColorsX,
    /// Create a token that's a copy of the token in `slot`; two if it has this subtype (Hazel).
    CopyTokenTwiceIfSubtype {
        slot: u8,
        sub: &'static str,
    },
    /// Put a decayed counter on the creature in `slot` (CR 702.147: it gains decayed).
    DecayedCounter(u8),
    /// Exile the creature in `slot`; its controller may search for a basic land card and put it
    /// onto the battlefield tapped (Path to Exile).
    ExileControllerMayFetchBasic(u8),
    /// Double the number of +1/+1 counters on each creature you control (Kalonian Hydra).
    DoubleCountersEachYours,
    /// "You may play an additional land this turn."
    ExtraLandThisTurn,
    /// Reveal the top card of your library: a land goes onto the battlefield, anything else to your
    /// hand (Coiling Oracle).
    RevealTopLandToBattlefieldElseHand,
    /// Destroy the permanent in `slot` and all other permanents with its name (Maelstrom Pulse).
    DestroyWithSameName(u8),
    /// Draw X cards (X the spell's X).
    DrawX,
    /// Add one mana of any color (into the pool).
    AddManaAnyColor,
    /// Exile the creature in `slot`; its controller gains life equal to its power (Swords to
    /// Plowshares).
    ExileControllerGainsPower(u8),
    /// Each creature without this subtype gets -X/-X until end of turn, X the spell's X (Exude Toxin).
    ShrinkAllWithoutSubtypeX(&'static str),
    /// You lose life equal to the mana value of the spell in the trigger's `extra` (Teval).
    LoseLifeCastSpellManaValue,
    /// Each other creature you control becomes a copy of the creature in `slot` until end of turn.
    OthersBecomeCopyOfTarget(u8),
    /// Copy the spell in the trigger's `extra`, then exile that spell with four time counters: it
    /// has suspend (Taigam's flurry).
    CopyThenSuspendSpell,
    /// Exile the permanent in `slot`, then return that card to the battlefield under your control.
    BlinkSlot(u8),
    /// Draw a card for each creature you control.
    DrawPerCreatureYouControl,
    /// Gain `per` life for each creature you control with power `power` or greater.
    GainLifePerCreaturePowerAtLeast {
        per: i32,
        power: i32,
    },
    /// Create X tokens of `def` (X the spell's X).
    CreateTokensX {
        def: usize,
    },
    /// Return a creature you control (your choice, not targeted) to its owner's hand.
    ReturnCreatureYouControl,
    /// Return all creature tokens (`tokens`) or all nontoken creatures to their owners' hands.
    BounceAllCreatures {
        tokens: bool,
    },
    /// Destroy all creatures with power `n` or greater.
    DestroyAllCreaturesPowerAtLeast(i32),
    /// Other creatures you control get +P/+T and gain keywords until end of turn.
    PumpOthersAndGrant {
        power: i32,
        toughness: i32,
        keywords: crate::Keywords,
    },
    /// Attacking creatures you control get +X/+X until end of turn, X the number of attacking
    /// creatures (Jazal Goldmane).
    PumpAttackersPerAttacker,
    /// Create tokens (`def`) equal to the source's power (last known), tapped (Nested Shambler).
    CreateTokensPowerTapped {
        def: usize,
    },
    /// Destroy all creatures if the spell's X is at least `n` (Martial Coup, before its tokens are
    /// made, so they survive: "destroy all other creatures").
    DestroyAllCreaturesIfXAtLeast(u8),
    /// Untap all nonland permanents (yours and the opponent's: Intellectual Offering in 1v1).
    UntapAllNonland,
    /// The source gets +X/+0 until end of turn, X its power ("double this creature's power").
    DoublePowerSelf,
    /// Create tapped tokens (`def`) equal to the trigger's amount (Prosperous Bandit).
    CreateTokensAmountTapped {
        def: usize,
    },
    /// "You win the game." (CR 104.2a)
    WinTheGame,
    /// Create a token (`def`) for each spell you've cast this turn (Murmuration).
    CreateTokensPerSpellCastThisTurn {
        def: usize,
    },
    /// Vanishing's upkeep trigger: remove a time counter from the source; when the last is removed,
    /// sacrifice it.
    VanishingTick,
    /// Tap the permanent in `slot`; it doesn't untap during its controller's next untap step.
    TapFreeze(u8),
    /// Each creature you control with power `min` or greater gets +P/+T and gains keywords until
    /// end of turn (Goreclaw).
    PumpYoursPowerAtLeastAndGrant {
        min: i32,
        power: i32,
        toughness: i32,
        keywords: crate::Keywords,
    },
    /// "Gift a card": the opponent draws a card (the gift was promised: the spell was cast kicked),
    /// and "whenever you give a gift" triggers.
    GiftCard,
    /// Put a +1/+1 counter on each green creature that entered the battlefield this turn.
    CountersOnGreenEnteredThisTurn,
    /// Put X +1/+1 counters on the creature in `slot`, X its power.
    CountersEqualPower(u8),
    /// You win the game if the source has at least `n` counters or you have at least `n` cards in
    /// hand (Twenty-Toed Toad).
    WinIfCountersOrHandAtLeast(i32),
    /// Add one mana that can be either of these colors.
    AddManaEither(crate::Color, crate::Color),
    /// Creature spells you cast this turn can't be countered.
    CreatureSpellsUncounterableThisTurn,
    /// Return the creature in the trigger's `extra` from its owner's graveyard to the battlefield
    /// under its owner's control with a flying counter on it (Luminous Broodmoth).
    ReturnDiedWithFlyingCounter,
    /// Put a quest counter on the source.
    QuestCounterSelf,
    /// Creatures the opponent controls attack this turn if able (Bident of Thassa).
    OpponentsAttackThisTurn,
    /// Create a token (`def`) for each +1/+1 counter the source had as it left the battlefield.
    CreateTokensPerLastCounters {
        def: usize,
    },
    /// Put a +1/+1 counter on the source for each other permanent you control with one of these
    /// subtypes.
    CountersSelfPerOtherWithSubtypes(&'static [&'static str]),
    /// For each token you control, create a token that's a copy of it.
    CopyEachTokenYouControl,
    /// Exile the permanent in `slot`; the source remembers it (its `linked_card`).
    ExileLinked(u8),
    /// The source's linked card's owner creates an X/X token (`def`), X that card's mana value.
    LinkedOwnerCreatesXx {
        def: usize,
    },
    /// The opponent may accept the offer: if they decline, the rest of the effects don't happen.
    OpponentMay,
    /// The creature in `slot` explores (CR 701.44): reveal the top card; a land goes to hand, else
    /// a +1/+1 counter on the creature and its controller may put the card into the graveyard.
    Explore(u8),
    /// Return a land you control (your choice, not targeted) to its owner's hand (the karoo lands).
    ReturnLandYouControl,
    /// The creature in slot `from` deals damage equal to its power (last known if it left) to the
    /// target in slot `to`, a player or a permanent (Warstorm Surge).
    DamageEqualSlotPower {
        from: u8,
        to: u8,
    },
    /// The active player draws `n` cards (Rites of Flourishing: "that player draws").
    ActivePlayerDraws(u8),
    /// Put a loyalty counter on each planeswalker you control with this subtype (Garruk's Wolves).
    LoyaltyEachYouControlSubtype(&'static str),
    /// `who` sacrifices a creature or planeswalker of their choice; if they can't, they discard a
    /// card (Plaguecrafter).
    SacrificeCreatureOrPlaneswalkerElseDiscard {
        who: Who,
    },
    /// The owner of the permanent in `slot` shuffles it into their library, then reveals the top
    /// card; a permanent card goes onto the battlefield (Chaos Warp).
    ChaosWarp(u8),
    /// Destroy all creatures, then draw a card for each one destroyed (Decree of Pain).
    DestroyAllCreaturesDrawPerDestroyed,
    /// Prevent all combat damage that would be dealt this turn (Spore Frog).
    PreventAllCombatDamageThisTurn,
    /// Prevent all damage that would be dealt to you this turn (Riot Control).
    PreventAllDamageToYouThisTurn,
    /// Gain 1 life for each creature your opponents control (Riot Control).
    GainLifePerOpponentCreature,
    /// Untap all lands you control.
    UntapLandsYouControl,
    /// Create tokens (`def`) equal to the source's power (last known), untapped (Jacked Rabbit).
    CreateTokensPower {
        def: usize,
    },
    /// Parley (Selvala): each player reveals their top card; for each nonland card, add {G} and you
    /// gain 1 life; then each player draws a card.
    SelvalaParley,
    /// Each creature without one of these subtypes gets -X/-X until end of turn, X the creatures you
    /// control with one of them (Swarmyard Massacre).
    ShrinkAllWithoutSubtypesPerYours(&'static [&'static str]),
    /// The land in `slot` becomes a creature with this base power and toughness, creature type and
    /// keywords until end of turn; it's still a land (Llanowar Loamspeaker).
    SlotBecomesCreatureUntilEot {
        slot: u8,
        power: i32,
        toughness: i32,
        subtype: &'static str,
        keywords: crate::Keywords,
    },
    /// Set the base power and toughness of each creature you control to X/X until end of turn, X the
    /// cards in your hand on resolution (Jolrael).
    YourCreaturesBasePtHandSize,
    /// You gain 1 life for each creature card in your graveyard (Skyfisher Spider).
    GainLifePerCreatureCardInGraveyard,
    /// Exile the source from its owner's graveyard.
    ExileSourceFromGraveyard,
    /// Evolve (CR 702.100): if the creature in `slot` has greater power or toughness than the source,
    /// put a +1/+1 counter on the source (checked as it resolves).
    Evolve(u8),
    /// Put `n` of the source's own kind of counter on it (hoofprint, acorn: `Object::kind_counters`).
    KindCounterSelf(i32),
    /// "You may sacrifice a token. If you do, ...": the rest only if one is sacrificed.
    MaySacrificeToken,
    /// Create a token that's a copy of the creature the source is attached to, except it isn't
    /// legendary; it has haste (Helm of the Host).
    CopyAttachedNonlegendaryHaste,
    /// Tempting offer (Tempt with Discovery), after your first land: each opponent may search for a
    /// land card and put it onto the battlefield; remembered for `SearchLandIfTempted`.
    TemptOpponentsLand,
    /// For each opponent who searched this way, search for a land card and put it onto the battlefield.
    SearchLandIfTempted,
    /// Cascade (CR 702.85) for the spell in the trigger's `extra`: exile from the top until a nonland
    /// card with lesser mana value; you may cast it free; the rest go to the bottom in a random order.
    Cascade,
    /// Permanents you control gain these keywords until end of turn (Heroic Intervention).
    GrantAllPermanentsYouControl(Keywords),
    /// Destroy the permanent in `slot`; its controller may search for a basic land card and put it
    /// onto the battlefield (untapped) (Assassin's Trophy).
    DestroyControllerMayFetchBasic(u8),
    /// Return each nonland permanent you don't control to its owner's hand (overloaded Cyclonic
    /// Rift).
    BounceOpponentsNonland,
    /// Put a +1/+1 counter on each creature you control with this subtype.
    CountersOnYourSubtype(&'static str),
    /// Return all land cards from your graveyard to the battlefield tapped.
    ReturnLandsFromGraveyardTapped,
    /// Scute Swarm: a token (`def`), or with six or more lands a token copy of the source.
    InsectOrCopyWithSixLands {
        def: usize,
    },
    /// The creature in `slot` gets +X/+X and gains keywords until end of turn, X its power (Xenagos).
    PumpByOwnPowerAndGrant {
        slot: u8,
        keywords: Keywords,
    },
    /// Reveal the top card of your library: a creature card goes to your hand (and the rest of the
    /// effects are skipped); otherwise you may go on (Nylea, Keen-Eyed: then mill it).
    RevealTopCreatureToHandElseMay,
    /// The source deals the trigger's amount of damage to each creature the damaged opponent controls
    /// (Balefire Dragon).
    DamageAmountToEachOpponentCreature,
    /// The source deals the trigger's amount of damage to the target in `slot` (Questing Beast).
    DamageAmountTo(u8),
    /// Shuffle the source from its owner's graveyard into their library (Kogla and Yidaro).
    ShuffleSourceFromGraveyardIntoLibrary,
    /// Destroy each artifact your opponents control (Vandalblast, overloaded).
    DestroyOpponentsArtifacts,
    /// The creature in `slot` gets +X/+0 and gains keywords until end of turn, X the ability's X
    /// (Kessig Wolf Run).
    PumpXAndGrant {
        slot: u8,
        keywords: Keywords,
    },
    /// "After this phase, there is an additional combat phase" (CR 500.8; no main phase between).
    AdditionalCombatAfterThisPhase,
    /// Untap each attacking creature; they gain these keywords until end of turn (Karlach).
    UntapAttackersAndGrant(Keywords),
    /// Exert the source (CR 701.39: it won't untap during your next untap step) and untap each
    /// other creature you control (Combat Celebrant).
    ExertSelfUntapOthers,
    /// Gain control of each artifact the opponent controls, for good (Hellkite Tyrant).
    GainControlOfOpponentsArtifacts,
    /// Create a token (`def`, a 0/0) with +1/+1 counters equal to the trigger's amount (an X/X).
    CreateTokenWithCountersAmount {
        def: usize,
    },
    /// You may put a creature card from your hand onto the battlefield tapped and attacking; it
    /// returns to your hand at the beginning of the next end step (Ilharg).
    PutCreatureFromHandAttackingUntilEnd,
    /// Put the source into its owner's library third from the top (from a graveyard or exile).
    SourceThirdFromTop,
    /// Regenerate the source (CR 701.15): the next time it would be destroyed this turn, instead tap
    /// it, remove all damage from it and remove it from combat.
    RegenerateSelf,
    /// Regenerate the creature in `slot`.
    Regenerate(u8),
    /// Destroy the permanent in `slot`; it can't be regenerated.
    DestroyNoRegen(u8),
    /// Creatures you control get +P/+T and gain keywords and infect until end of turn (Triumph of the
    /// Hordes). Infect (CR 702.90): damage to creatures as -1/-1 counters, to players as poison.
    PumpAllGrantInfect {
        power: i32,
        toughness: i32,
        keywords: Keywords,
    },
    /// Tap or untap the permanent in `slot` (the controller's choice: it toggles).
    TapOrUntap(u8),
    /// Draw a card if the creature in `slot` doesn't have the same name as another creature you
    /// control or a creature card in your graveyard (Guardian Project).
    DrawIfUniqueName(u8),
    /// You may return a land card from your graveyard to the battlefield tapped.
    ReturnLandFromGraveyardTapped,
    /// Sacrifice a land (your choice); if you don't, sacrifice the source (The Gitrog Monster).
    SacrificeLandOrSource,
    /// Put one of the creature cards put into your graveyard from your library this turn onto the
    /// battlefield (Colossal Grave-Reaver).
    MilledCreatureToBattlefield,
    /// Reveal the top `n` cards: lands into your hand, the rest into your graveyard.
    RevealTopLandsToHandRestGraveyard(u8),
    /// Put any number of land cards from your hand onto the battlefield tapped.
    LandsFromHandTapped,
    /// Return all permanent cards from your graveyard to your hand.
    ReturnPermanentCardsToHand,
    /// The source must be blocked each combat this turn if able (Anzrag).
    MustBeBlockedThisTurnSelf,
    /// Eternalize (CR 702.129): create a token that's a copy of the source card (in exile), except
    /// it's a 4/4 black Zombie with no mana cost.
    EternalizeSelf,
    /// "There's an additional combat phase after this [main] phase. At the beginning of that combat,
    /// untap all creatures you control." (Moraug: no additional main phase follows it.)
    AdditionalCombatAfterMainUntap,
    /// "After the second main phase this turn, there's an additional combat phase followed by an
    /// additional main phase. At the beginning of that combat, untap all creatures that attacked this
    /// turn." (World at War)
    AdditionalCombatAfterSecondMainUntapAttackers,
    /// Rebound (CR 702.88): cast from hand, the spell is exiled as it resolves; at the beginning of
    /// your next upkeep, you may cast it from exile without paying its mana cost.
    Rebound,
    /// You may put a creature card with mana value at most the lands you control from your hand or
    /// graveyard onto the battlefield with two +1/+1 counters (Nissa of Shadowed Boughs).
    CreatureFromHandOrGraveyardMvAtMostLands,
    /// Scapeshift: sacrifice any number of lands, then search for up to that many land cards, put
    /// them onto the battlefield tapped, then shuffle.
    Scapeshift,
    /// `who` sacrifices a creature with the greatest power among creatures they control.
    SacrificeGreatestPower(Who),
    /// You sacrifice a creature; if you did, you may return another permanent card from your
    /// graveyard to the battlefield (Rise of the Witch-king).
    SacrificeThenReturnOther,
    /// Tap the permanent in `slot`; its activated abilities can't be activated this turn (Koma).
    TapStopActivations(u8),
    /// Look at the top `n` cards of your library, then put them back in any order.
    LookTopReorder(u8),
    /// Draw a card, then put the source on top of its owner's library (Sensei's Divining Top).
    DrawThenSourceOnTop,
    /// Transform the source (CR 701.28): a transforming double-faced permanent turns over to its other
    /// face. Nothing else changes; it's the same object.
    TransformSelf,
    /// Return the source from your graveyard to the battlefield tapped and transformed, under its
    /// owner's control (Ojer Kaslem).
    ReturnSelfTappedTransformed,
    /// Exile the source, then return it to the battlefield under its owner's control, transformed
    /// (`true`) or front face up (`false`) (Vorinclex, The Grand Evolution).
    ExileSelfReturn {
        transformed: bool,
    },
    /// Reveal the top N cards (N the trigger's amount, "that many"); you may put a creature card
    /// and/or a land card from among them onto the battlefield; the rest go on the bottom in a
    /// random order (Ojer Kaslem).
    RevealAmountPutCreatureAndLand,
    /// Mill `n`; put up to `up_to` creature cards from among the milled cards onto the battlefield
    /// (The Grand Evolution).
    MillPutCreatures {
        n: u8,
        up_to: u8,
    },
    /// Until end of turn, creatures you control gain "{1}: This creature fights target creature you
    /// don't control." (The Grand Evolution; see `Game::granted_fight`.)
    GrantFightAbilityEot,
    /// "You may choose new targets for" the spell or ability in `slot` (Deflecting Swat): each of its
    /// targets in turn, as `Decision::ChooseNewTarget`.
    ChangeTargets(u8),
    /// The source becomes an artifact creature until end of turn (crew, CR 702.122a).
    CrewedSelf,
    /// Put the land cards milled into your graveyard this turn onto the battlefield tapped (Hedge
    /// Shredder: "put them").
    MilledLandsToBattlefieldTapped,
    /// You get `n` {E} (energy counters, CR 122.1).
    Energy(u8),
    /// Return the source to its owner's hand at the beginning of the next end step (Sakashima the
    /// Impostor's kept ability).
    ReturnSelfToHandAtNextEnd,
    /// Zimone: the first time this ability resolves this turn, manifest dread (CR 701.62);
    /// otherwise you may turn a face-down permanent you control face up.
    ManifestDreadFirstElseTurnFaceUp,
    /// Look at the top card of the library of the player in `slot`; you may put it on the bottom.
    LookTopMayBottom(u8),
    /// Draw `draw` cards, then put `back` cards from your hand on top of your library in any order.
    DrawThenPutBack {
        draw: u8,
        back: u8,
    },
    /// Exile all cards from the library of the player in `slot`; then that player shuffles their
    /// hand into their library.
    ExileLibraryShuffleHandIn(u8),
    /// Scroll Rack: exile any number of cards from your hand face down, put that many cards from the
    /// top of your library into your hand, then put the exiled cards on top in any order.
    ScrollRack,
    /// Conduit of Worlds: if you haven't cast a spell this turn, you may cast the card in `slot` from
    /// your graveyard this turn; if you do, you can't cast additional spells this turn.
    ConduitCast(u8),
    /// Until end of turn, the creature in `slot` gains "Whenever this creature becomes tapped, ..."
    /// (the source's trigger number `trigger`; the tapped creature is the item's `extra`).
    GrantTappedTrigger {
        slot: u8,
        trigger: usize,
    },
    /// The creature in the item's `extra` deals damage equal to its power to the target in `slot`.
    ExtraDealsDamageEqualPower(u8),
    /// Counter the spell, activated ability or triggered ability in `slot` (Voidslime).
    CounterSpellOrAbility(u8),
    /// Each player's life total becomes the number of creatures they control (Biorhythm).
    LifeBecomesCreatureCount,
    /// Return all lands to their owners' hands (Sunder).
    BounceAllLands,
    /// Untap up to `n` lands (your own tapped lands, the engine's choice; Palinchron).
    UntapLands(u8),
    /// You may put a land card from your hand onto the battlefield (Broken Bond).
    MayLandFromHand,
    /// Return all permanents to their owners' hands except lands and those with these subtypes
    /// (Cyclone Summoner).
    BounceAllExceptLandsAndSubtypes(&'static [&'static str]),
    /// Gain control of the creature in `slot` for as long as you control the source (Roil Elemental).
    GainControlWhileSource(u8),
    /// You may search your library for a Forest card and put it onto the battlefield tapped under
    /// the control of the player in `slot`, then shuffle (Yavimaya Dryad).
    SearchForestForPlayer(u8),
    /// Awaken `n` on the land in `slot`: `n` +1/+1 counters, and it becomes a 0/0 Elemental creature
    /// with haste (CR 702.113). It's still a land.
    Awaken {
        slot: u8,
        n: u8,
    },
    /// The source becomes a copy of the card in `slot` until end of turn (Shifting Woodland).
    BecomeCopyOfSlotUntilEot(u8),
    /// The permanent in `slot` becomes a `power`/`toughness` creature with `subtype` for good. It's
    /// still a land (Nissa, Sage Animist's −7).
    SlotBecomesCreatureForGood {
        slot: u8,
        power: i32,
        toughness: i32,
        subtype: &'static str,
    },
    /// Soulbond, as the source enters: you may pair it with another unpaired creature you control.
    SoulbondPairOnEnter,
    /// Soulbond, as another creature enters: pair the source with the creature in `slot`, if both
    /// are unpaired.
    SoulbondPairWith(u8),
    /// "You may put a land card from your hand onto the battlefield tapped." (Zimone, Quandrix
    /// Prodigy)
    MayPutLandFromHandTapped,
    /// Draw `n`, or `more` if you control `lands` or more lands.
    DrawMoreIfLands {
        n: u8,
        more: u8,
        lands: u8,
    },
    /// Search for up to X basic land cards, X the creatures attacking you, put them onto the
    /// battlefield tapped (Jaheira's Respite).
    SearchBasicsPerAttackersTapped,
    /// "... unless that player pays {n}": the opponent (the spell's caster) may pay {n} to stop the
    /// rest of the effects (Rhystic Study, Mystic Remora).
    UnlessOpponentPays(u8),
    /// Cumulative upkeep {n} (CR 702.24): an age counter, then pay {n} for each or sacrifice it.
    CumulativeUpkeep(u8),
    /// At the beginning of the next turn's upkeep, the controller of the spell in `slot` draws
    /// `theirs` and you draw `yours` (Arcane Denial; read before the spell is countered).
    NextUpkeepDraws {
        slot: u8,
        theirs: u8,
        yours: u8,
    },
    /// Unearth (CR 702.84): return the source from your graveyard to the battlefield with haste;
    /// exile it at the beginning of the next end step or if it would leave the battlefield.
    Unearth,
    /// The player in `slot` takes an extra turn after this one.
    ExtraTurnFor(u8),
    /// Nissa's +1: three +1/+1 counters on the land in `slot`, untap it, and it becomes a 0/0
    /// Elemental creature with vigilance and haste that's still a land (permanently).
    AnimateLandElemental(u8),
    /// Distribute X +1/+1 counters (the stack entry's X) among creatures you control, one at a time
    /// (`Decision::DistributeCounters`; not targeted).
    DistributeCountersX,
    /// Draw a card for each creature you control with power at least this.
    DrawPerCreaturePowerAtLeast(i32),
    /// Destroy all artifacts and enchantments; a +1/+1 counter on the source for each one destroyed
    /// (Bane of Progress).
    DestroyArtifactsEnchantmentsCountersSelf,
    /// The creature in `slot`: draw a card if its power is 3 or greater, else two +1/+1 counters on it
    /// (Tribute to the World Tree).
    DrawIfPowerThreeElseTwoCounters(u8),
    /// `who` sacrifices `n` permanents of their choice (annihilator, CR 702.86).
    SacrificePermanents {
        who: Who,
        n: u8,
    },
    /// Annihilator X, X the +1/+1 counters on the source (Ulamog, the Defiler).
    AnnihilatorPerCounters,
    /// The source's owner shuffles their graveyard into their library (Ulamog, the Infinite Gyre).
    OwnerShufflesGraveyardIntoLibrary,
    /// Reveal the top card of your library: a creature card goes onto the battlefield; otherwise
    /// you may put it on the bottom (Lurking Predators).
    RevealTopCreatureToBattlefieldElseMayBottom,
    /// Each player gains control of all creatures they own (Homeward Path).
    CreaturesToOwners,
    /// The player in `slot` exiles the top half of their library, rounded up (Ulamog, the Defiler).
    ExileTopHalfOfLibrary(u8),
    /// You create a Treasure for each artifact the opponent controls (Cavern-Hoard Dragon's combat
    /// damage trigger; one opponent).
    TreasuresPerOpponentArtifact {
        def: usize,
    },
    /// Each player exiles cards from the top of their library until they exile a nonland card; you
    /// may cast any number of those nonland cards without paying their mana costs (Etali).
    EachExileUntilNonlandCastFree,
    /// The damaged player (the opponent) gets poison counters equal to the trigger's amount.
    PoisonAmountToOpponent,
    /// You may put a creature card from your hand onto the battlefield; it gains haste, and you
    /// sacrifice it at the beginning of the next end step (Sneak Attack).
    SneakAttack,
    /// Add X mana in any combination of {R} and/or {G}, X the creatures you control (Xenagos).
    AddRedOrGreenPerCreature,
    /// Exile the top `n` cards; put any number of creature and/or land cards from among them onto
    /// the battlefield (Xenagos, the Reveler's −6).
    ExileTopPutCreaturesAndLands(u8),
    /// Put any number of creature cards from your hand onto the battlefield (Ghalta).
    CreaturesFromHand,
    /// Prevent all combat damage that would be dealt to and dealt by the creature in `slot` this
    /// turn (Maze of Ith).
    PreventCombatDamageToAndBy(u8),
    /// You may return another creature you control to its owner's hand; if you do, the source gains
    /// indestructible until end of turn (Temur Sabertooth).
    MayReturnAnotherThenIndestructible,
    /// You may put a land card from your hand onto the battlefield tapped; if you do, draw a card
    /// and repeat (Cultivator Colossus).
    LandFromHandTappedDrawRepeat,
    /// You may put a basic land card from your hand onto the battlefield tapped (Terrain Generator).
    BasicLandFromHandTapped,
    /// Create `n` token copies of the creature in `slot`, with haste; sacrifice them at the
    /// beginning of the next end step (Orthion).
    CopiesHasteSacrifice {
        slot: u8,
        n: u8,
    },
    /// Sarkhan's Unsealing: 4 damage to the target in `slot` (a cast creature spell with power 4, 5
    /// or 6), or with power 7 or more, 4 damage to each opponent and each creature and planeswalker
    /// they control. The cast spell is the item's `extra`.
    UnsealingDamage(u8),
    /// Create `n` token copies of the creature in `slot` with haste; exile them at the beginning of
    /// the next end step (`n` 0: one plus the instant and sorcery spells you've cast this turn,
    /// Rionya).
    CopiesHasteExileAtEnd {
        slot: u8,
        n: u8,
    },
    /// Molten Echoes: a hasty copy, exiled at end step, of the creature in `slot` if it has the
    /// source's chosen creature type.
    CopyIfChosenTypeExileAtEnd(u8),
    /// Mirror March: flip a coin until you lose a flip; a hasty copy (exiled at end step) of the
    /// creature in `slot` for each flip won.
    CoinFlipCopiesExileAtEnd(u8),
    /// You may put a commander you own from the command zone onto the battlefield; it gains haste,
    /// and returns to the command zone at the beginning of the next end step (Hellkite Courser).
    CommanderFromCommandZoneUntilEnd,
    /// Search for any number of creature cards with total mana value `n` or less, onto the
    /// battlefield (Protean Hulk).
    SearchCreaturesTotalManaValue(u32),
    /// The creature in `slot`'s controller draws a card if its power is greater than each other
    /// creature's power (Selvala).
    DrawIfGreatestPower(u8),
    /// Add X mana in any combination of colors, X the greatest power among creatures you control.
    AddAnyColorsGreatestPower,
    /// Primal Surge: exile the top card; if it's a permanent card, you may put it onto the
    /// battlefield, and if you do, repeat.
    PrimalSurge,
    /// A -1/-1 counter on the creature in `slot` (kept as negative `Object::counters`, so +1/+1 and
    /// -1/-1 counters cancel out, CR 704.5q).
    MinusCounter(u8),
    /// Proliferate (CR 701.27): choose any number of permanents and players with counters
    /// (`Decision::Proliferate`), then give each another counter of each kind it already has
    /// (`Game::proliferate_one`); twice per Tekuthal (`CardDef::proliferate_twice`).
    Proliferate,
    /// Myrkul: you may exile the card in `slot` (the creature that died); if you do, create a token
    /// that's a copy of it, except it's an enchantment and loses its other card types.
    ExileMakeEnchantmentCopy(u8),
    /// "... unless that player pays {X}, where X is this creature's power" (Esper Sentinel).
    UnlessOpponentPaysPower,
    /// Destroy all creatures; they can't be regenerated (Damnation, Wrath of God).
    DestroyAllCreaturesNoRegen,
    /// Exalted (CR 702.83), from a "whenever you attack" trigger: if exactly one creature you
    /// control is attacking, it gets +1/+1 until end of turn.
    Exalted,
    /// Undying (CR 702.93), from the source's dies trigger: if it had no +1/+1 counters on it,
    /// return it to the battlefield under its owner's control with a +1/+1 counter on it.
    Undying,
    /// Persist (CR 702.79), from the source's dies trigger: if it had no -1/-1 counters on it,
    /// return it to the battlefield under its owner's control with a -1/-1 counter on it.
    Persist,
    /// Each opponent loses X life, X your devotion to these colors (WUBRG); you gain life equal to
    /// the life lost this way (Gray Merchant of Asphodel).
    DrainDevotion([bool; 5]),
    /// Add mana of this color equal to your devotion to it (Nykthos, Shrine to Nyx).
    AddManaDevotion(crate::Color),
    /// Add one mana of this color for each permanent `count` counts (Cabal Coffers: each Swamp you
    /// control).
    AddManaPerCount {
        color: crate::Color,
        count: ManaCount,
    },
    /// Add mana of this color equal to the source's power (Heronblade Elite: X mana of one color).
    AddManaSourcePower(crate::Color),
    /// Echo {cost} (CR 702.30), from an upkeep trigger: if the source came under your control since
    /// your last upkeep, sacrifice it unless you pay the cost (`Decision::PayUpkeep`). Two players:
    /// your last upkeep was two turns ago (extra turns aren't tracked).
    Echo(crate::mana::ManaCost),
    /// The opponent draws `n` cards if this spell was cast for its alternative cost (Baleful Mastery).
    OpponentDrawsIfAltCost(u8),
    /// Tap all lands the opponent controls (Nature's Will: "that player", one opponent).
    TapOpponentsLands,
    /// Add one mana of this color for each card in the hand of the player in `slot` (Jeska's Will).
    AddManaPerHandSize {
        color: crate::Color,
        slot: u8,
    },
    /// Exile the top `n` cards of your library; you may play them this turn (Jeska's Will).
    ExileTopToPlayThisTurn(u8),
    /// The source deals damage equal to the spells you've cast this turn to the target in `slot`
    /// (Noise Marine).
    DamagePerSpellsCastThisTurn(u8),
    /// Hideaway `n` (CR 702.75): look at the top `n` cards, exile one face down (linked to the
    /// source), and put the rest on the bottom in a random order.
    Hideaway(u8),
    /// You may play the source's hideaway card without paying its mana cost this turn, if `cond`
    /// holds: 0, creatures you control have total power 10 or greater (Mosswort Bridge); 1, an
    /// opponent was dealt 7 or more damage this turn (Spinerock Knoll); 2, you attacked with three
    /// or more creatures this turn (Windbrisk Heights).
    PlayHideaway(u8),
    /// Wand of Wonder: roll a d20 (X: 1 for 1–9, 2 for 10–19, 3 for 20); each opponent exiles
    /// cards from the top until an instant or sorcery card, then shuffles the rest in; you may cast
    /// up to X of those instants and sorceries free.
    WandOfWonder,
    /// Create the token `def`, then choose a reach, vigilance or trample counter for it (Vivien).
    CreateTokenWithKeywordCounterChoice {
        def: usize,
    },
    /// When you next cast a creature spell this turn, search for a creature card with lesser mana
    /// value and put it onto the battlefield (the source's trigger number `trigger`).
    NextCreatureSpellThisTurn(usize),
    /// Search for a creature card with lesser mana value than the item's `extra` (a cast spell),
    /// onto the battlefield.
    SearchCreatureLesserManaValue,
    /// Delina: roll a d20 and create a tapped and attacking, nonlegendary copy of the creature in
    /// `slot`, exiled at end of combat; on 15 or more, you may roll again.
    DelinaRoll(u8),
    /// Create a hasty token copy of the creature in `slot` with "When this token dies, draw a card"
    /// (the source's trigger number `trigger`); sacrifice it at the next end step (Jaxis).
    CopyHasteDiesDrawSacrifice {
        slot: u8,
        trigger: usize,
    },
    /// Put a keyword counter on the source (Zopandrel: indestructible).
    KeywordCounterSelf(Keywords),
    /// Mirage Phalanx: while paired, a hasty token copy of it and of its partner, without soulbond,
    /// exiled at end of combat.
    PhalanxCopies,
    /// For each creature your opponents control, create a token (`def`) that fights a different one
    /// of those creatures (Ezuri's Predation).
    TokenFightsEachOpponentCreature {
        def: usize,
    },
    /// The player in `slot` mills cards equal to the stack item's amount (Altar of Dementia: the
    /// sacrificed creature's power, with `Activated::amount_from_victim_power`).
    MillAmount(u8),
    /// Destroy all artifacts (Creeping Corrosion).
    DestroyAllArtifacts,
    /// Destroy all lands (Armageddon).
    DestroyAllLands,
    /// The player in `slot` draws X cards and loses X life, X the spell's X (Damnable Pact).
    TargetDrawsXLosesX(u8),
    /// Exile all permanents of one type: 0 artifacts, 1 creatures, 2 enchantments, 3 planeswalkers
    /// (Merciless Eviction).
    ExileAllOfType(u8),
    /// Untap all nonland permanents you control (Dramatic Reversal).
    UntapNonlandYouControl,
    /// You gain 1 life for each card in your hand (Venser's Journal).
    GainLifePerCardInHand,
    /// You gain X life and draw X cards, X the lands you control (Nissa, Voice of Zendikar).
    GainAndDrawPerLandYouControl,
    /// "You may exile it. If you do, ...": exile the source from its owner's graveyard; if it isn't
    /// there, the rest of the effects don't happen (Academy Rector).
    ExileSourceFromGraveyardOrStop,
    /// Destroy every artifact, enchantment, and/or creature with mana value in `creature_mv`
    /// (inclusive; (0, 0) for none) (Austere Command's modes).
    DestroyAllMatching {
        artifacts: bool,
        enchantments: bool,
        creature_mv: (u8, u8),
    },
    /// You gain hexproof until end of turn (Dawn's Truce).
    YouGainHexproofEot,
    /// Search for a creature card with mana value at most (or exactly, with `exact`) `plus` more
    /// than the sacrificed creature's (the stack entry's `extra`), put it onto the battlefield
    /// (Eldritch Evolution, Birthing Pod).
    SearchCreatureBySacrificedMv {
        plus: u8,
        exact: bool,
    },
    /// If the source was a creature when it died, return it to the battlefield as an enchantment and
    /// no other card type (Enduring Vitality).
    ReturnSelfAsEnchantment,
    /// Create one `def` token for each creature attacking you (Arachnogenesis).
    CreateTokensPerAttackers {
        def: usize,
    },
    /// Prevent all combat damage this turn by creatures without this subtype.
    PreventCombatDamageExceptSubtype(&'static str),
    /// Create X tokens that are copies of the token in `slot` (X the spell's X).
    CopyTokenX(u8),
    /// Tokens you control gain these keywords until your next turn.
    GrantTokensUntilYourNextTurn(crate::Keywords),
    /// You gain 1 life for each token you control.
    GainLifePerToken,
    /// Until end of turn, tokens created under your control are doubled (Kaya's −2).
    DoubleTokensThisTurn,
    /// Exile all cards from all graveyards, then create a `def` token for each (Kaya's −6).
    ExileGraveyardsTokenPerCard {
        def: usize,
    },
    /// Investigate `n` times (CR 701.36): create `n` Clue tokens (`def`).
    Investigate {
        def: usize,
        n: u8,
    },
    /// The creature in `slot` gets +1/+1 until end of turn for each permanent you control with this
    /// subtype (Confront the Unknown: Clue).
    PumpPerYourSubtype {
        slot: u8,
        sub: &'static str,
    },
    /// Mill `n`, then put a creature, enchantment or land card from among them onto the battlefield
    /// (Fetch Quest).
    MillPutCreatureEnchantmentOrLand(u8),
    /// Mill `n`, then return a creature card milled this way to your hand (Zoological Study).
    MillReturnCreatureToHand(u8),
    /// You may put a creature card from your hand onto the battlefield (Monster Manual).
    MayPutCreatureFromHand,
    /// Counter the spell in `slot`; if it's countered this way, exile it instead of putting it into
    /// its owner's graveyard (Force of Negation).
    CounterExile(u8),
    /// Double the number of each kind of counter on the permanent in `slot` (Deepglow Skate).
    DoubleEachCounter(u8),
    /// Until end of turn, the source becomes a creature of this type with this base power and
    /// toughness and these keywords (Bogardan Dragonheart: a 4/4 Dragon, flying and haste).
    BecomeSubtypeUntilEot {
        subtype: &'static str,
        power: i32,
        toughness: i32,
        keywords: crate::Keywords,
    },
    /// Return the creature card in `slot` from your graveyard to the battlefield; it gains haste,
    /// is exiled at the beginning of the next end step, and is exiled if it would leave the
    /// battlefield (Whip of Erebos: as unearth, `Object::unearthed`).
    ReanimateUnearthed(u8),
    /// The next time you would draw a card this turn, the source deals `n` damage to the target in
    /// `slot` instead (Words of War; the target is chosen as the ability is activated).
    NextDrawDealsDamage {
        slot: u8,
        n: i32,
    },
    /// Choose an exiled card an opponent owns with a void counter on it; you may play it this turn
    /// without paying its mana cost (Dauthi Voidwalker).
    PlayVoidCardFree,
    /// Put the creature card in `slot` (from a graveyard) onto the battlefield under your control
    /// and attach the source to it (Necromancy).
    ReanimateAttachSource(u8),
    /// All creatures get -X/-X until end of turn, X the spell's X (Toxic Deluge).
    AllCreaturesGetMinusX,
    /// Draw a card for each creature you control of this color (Freyalise, Regal Force: green).
    DrawPerCreatureYouControlOfColor(crate::Color),
    /// Evoke's "When this permanent enters, if its evoke cost was paid, its controller sacrifices
    /// it." (CR 702.74a)
    SacrificeIfEvoked,
    /// Untap the creature the source is attached to.
    UntapAttached,
    /// You gain life and draw cards equal to the source's power, its last known power if it left
    /// the battlefield (Lifeblood Hydra: "When this creature dies, ...").
    GainLifeAndDrawSourcePower,
    /// Draw cards equal to the source's power as this resolves, its last known power if it left
    /// the battlefield (Prime Speaker Zegana).
    DrawSourcePower,
    /// You gain 1 life for each spell you've cast this turn (Aetherflux Reservoir).
    GainLifePerSpellCastThisTurn,
    /// You gain half X life and draw half X cards, each rounded down, X the source spell's X (Hydroid
    /// Krasis: "When you cast this spell, ...").
    GainAndDrawHalfX,
    /// You lose life equal to the mana value of the card or permanent in `slot` (Reanimate, Feed the
    /// Swarm). Put it before the effect that moves that object, which keeps the slot legal.
    LoseLifeSlotManaValue(u8),
    /// Put the top card of your library into your hand (revealed); you lose life equal to its mana
    /// value (Darkstar Augur, Dark Confidant).
    RevealTopToHandLoseManaValue,
    /// You lose life equal to the number of cards in your hand (Castle Locthwain).
    LoseLifePerCardInHand,
    /// `who` draws X cards and loses X life, X the cards in their graveyard as this resolves
    /// (Eldritch Pact).
    DrawAndLosePerGraveyardCard(Who),
    /// Each player discards their hand, then draws that many cards minus one (Dark Deal).
    DiscardHandsDrawThatManyMinusOne,
    /// You draw X cards and lose X life, X the permanents you control with this subtype (Graveborn
    /// Muse: Zombies).
    DrawAndLosePerSubtypeYouControl(&'static str),
    /// "Sacrifice another creature. You gain X life and draw X cards, where X is that creature's
    /// power." (Disciple of Bolas; nothing if you control no other creature)
    SacrificeAnotherGainAndDrawPower,
    /// "Sacrifice it unless you return a non-[subtype] land you control to its owner's hand." (the
    /// Lairs: Darigaaz's Caldera)
    ReturnNonSubtypeLandOrSacrificeSelf(&'static str),
    /// `who` loses life equal to the trigger's amount ("target opponent loses that much life":
    /// Sanguine Bond, with `When::YouGainLife`).
    LoseLifeAmount(Who),
    /// `who` loses life equal to the life they've lost this turn (Wound Reflection).
    LoseLifeLostThisTurn(Who),
    /// Regenerate each creature you control (Loxodon Hierarch).
    RegenerateEachCreatureYouControl,
    /// Regenerate the creature the source (an Aura) is attached to (Blessing of Leeches).
    RegenerateAttached,
    /// `who` loses 1 life for each artifact they control (Emissary of Despair: the damaged player).
    LoseLifePerArtifactTheyControl(Who),
    /// Draw cards equal to the greatest power among non-Human creatures you control (Return of the
    /// Wildspeaker).
    DrawGreatestPowerNonHuman,
    /// Non-Human creatures you control get +P/+T until end of turn (Return of the Wildspeaker).
    PumpNonHumanYouControl {
        power: i32,
        toughness: i32,
    },
    /// Draw cards equal to the greatest toughness among creatures you control (Last March of the
    /// Ents).
    DrawGreatestToughnessYouControl,
    /// Put up to `n` creature cards from your hand onto the battlefield, as
    /// `Decision::CreaturesFromHandUpTo` (Tooth and Nail).
    CreaturesFromHandUpTo(u8),
    /// "You may shuffle": `Decision::MayShuffle` (Ponder).
    MayShuffle,
    /// Return a permanent you control to its owner's hand (only a nonland one with `nonland`), as
    /// `Decision::ReturnOwnPermanent` (Dream Stalker, Ancestral Statue).
    ReturnPermanentYouControl {
        nonland: bool,
    },
    /// `who` may search their library for up to X creature cards (X the spell's X), reveal them, put
    /// them into their hand, then shuffle (Weird Harvest; one effect per player).
    SearchCreaturesUpToX(Who),
    /// Untap all creatures that attacked this turn (Relentless Assault).
    UntapCreaturesAttackedThisTurn,
    /// Each noncreature artifact you control becomes a P/T artifact creature until end of turn
    /// (Cyberdrive Awakener: 4/4).
    NoncreatureArtifactsBecomeCreatures {
        power: i32,
        toughness: i32,
    },
    /// Search your library for a card, put it into your graveyard, then shuffle; if it's an instant
    /// or sorcery card, put a +1/+1 counter on the source (Oriq Loremage), as
    /// `Decision::SearchToGraveyardCounter`.
    SearchToGraveyardCounterIfInstantOrSorcery,
    /// Counter the spell in `slot` if it's this color, WUBRG index (Pyroblast: "if it's blue").
    CounterIfColor {
        slot: u8,
        color: u8,
    },
    /// Destroy the permanent in `slot` if it's this color (Pyroblast).
    DestroyIfColor {
        slot: u8,
        color: u8,
    },
    /// Creatures you control gain these keywords and get +X/+X until end of turn, X the greatest
    /// power among creatures you control as it resolves (Pathbreaker Ibex).
    PumpAllGreatestPowerGrant(Keywords),
    /// All creatures get -1/-1 until end of turn for each Swamp you control (Mutilate).
    AllCreaturesMinusPerSwampYouControl,
    /// The creature in `slot` gets -1/-1 until end of turn for each Swamp you control (Defile).
    MinusPerSwampYouControl(u8),
    /// Destroy all artifacts; they can't be regenerated; the controller of each gains life equal to
    /// its mana value (Seeds of Innocence).
    DestroyAllArtifactsNoRegenGainManaValue,
    /// Creatures you control with this subtype gain these keywords until end of turn (Jirina:
    /// Humans, hexproof and indestructible).
    GrantSubtypeYouControlEot {
        sub: &'static str,
        keywords: Keywords,
    },
    /// Tap or untap the creature the source (an Equipment) is attached to; it toggles (Sword of the
    /// Paruns).
    TapOrUntapAttached,
    /// Sacrifice the source, if it's still on the battlefield (Defense of the Heart).
    SacrificeSource,
    /// Stop here unless the ability's `condition` holds as it resolves: an intervening "if" on a
    /// spell (Gift of Estates), where conditions are otherwise checked only for triggers.
    StopUnlessCondition,
    /// Destroy the permanent in `slot`; its controller may search for a land card with a basic land
    /// type and put it onto the battlefield untapped (Boseiju, Who Endures).
    DestroyControllerMayFetchLandWithBasicType(u8),
    /// Destroy the permanent in `slot`; the source deals `n` damage to its controller (Cindervines).
    DestroyDamageController {
        slot: u8,
        n: i32,
    },
    /// Change the target of the single-target spell in `slot` to another legal one, if there is one
    /// (Imp's Mischief), as `Decision::ChangeTheTarget`.
    ChangeTheTarget(u8),
    /// You lose life equal to the mana value (X included) of the spell in `slot` (Imp's Mischief).
    LoseLifeSlotSpellManaValue(u8),
    /// Change a target of the spell or ability in `slot` to the source, if the source is a legal
    /// target for it (Spellskite); with a choice of targets, as `Decision::TargetToSource`.
    ChangeATargetToSource(u8),
    /// Each player chooses an artifact, a creature, an enchantment and a planeswalker from among
    /// the nonland permanents they control, then sacrifices the rest (Cataclysmic Gearhulk), as
    /// `Decision::KeepNonlandOfType`.
    EachKeepsOneNonlandOfEachType,
    /// `who` puts the cards in their hand on the bottom of their library in any order, then draws
    /// that many (Teferi's Puzzle Box), as `Decision::HandToBottom`.
    HandToBottomDrawThatMany(Who),
    /// Sacrifice any number of other permanents, then draw that many cards (God-Eternal Bontu), as
    /// `Decision::SacrificeAnyNumber`.
    SacrificeOthersDrawThatMany,
    /// Each player sacrifices a creature or planeswalker of their choice; if you sacrificed one, you
    /// may return another permanent card from your graveyard to your hand (Deadly Brew).
    EachSacrificeCreatureOrPlaneswalkerMayReturnOther,
    /// Each player sacrifices all artifacts, enchantments and nonbasic lands they control; for each
    /// land sacrificed, its controller may search for a basic land card and put it onto the
    /// battlefield tapped (Wave of Vitriol), as `Decision::BasicsTappedUpTo`.
    WaveOfVitriol,
    /// Search for up to three creature cards and reveal them; if they're three with different names,
    /// one at random goes to your hand; then shuffle (Signal the Clans), as
    /// `Decision::SignalTheClans`.
    SignalTheClans,
    /// You may sacrifice an artifact, creature, enchantment, land or planeswalker; if you do, the
    /// opponent may sacrifice a permanent that shares a card type with it, and if they don't, they
    /// lose 2 life and you draw a card (Braids, Arisen Nightmare).
    BraidsEndStep,
    /// Each noncreature artifact you control becomes a 0/0 artifact creature for good, with `n`
    /// +1/+1 counters (Rise and Shine, overloaded).
    NoncreatureArtifactsBecomeZeroZeroWithCounters(u8),
    /// Exile each creature you don't control; the opponent searches for that many basic land cards
    /// and puts them onto the battlefield tapped, then shuffles (Winds of Abandon, overloaded).
    ExileOpponentsCreaturesTheyFetchBasicsTapped,
    /// Exile the top card of your library; you may put it into your hand unless it has the same
    /// name as another card exiled this way; repeat until you put one into your hand or exile two
    /// with the same name (Tainted Pact), as `Decision::TaintedPact`.
    TaintedPact,
    /// Exile from the top until a nonland card and put it into your hand; repeat while its mana
    /// value is 4 or greater; the source deals 1 damage to you per card put into your hand
    /// (Demonlord Belzenlok).
    BelzenlokDig,
    /// The creature in `slot` (the source, with `None`) gains protection from the color of your
    /// choice until end of turn, as `Decision::ProtectionColor` (Benevolent Bodyguard, Cartel
    /// Aristocrat).
    ProtectionChosenColorEot(Option<u8>),
    /// Creatures you control gain protection from each color until end of turn (Akroma's Will).
    YourCreaturesProtectionEachColorEot,
    /// Remove the creature in `slot` from combat and untap it (Reconnaissance).
    RemoveFromCombatAndUntap(u8),
    /// The creature in `slot` connives X, X the number of attacking creatures: draw X, discard X,
    /// then a +1/+1 counter on it per nonland card discarded (Raffine), as
    /// `Decision::ConniveDiscard`.
    ConniveAttackers(u8),
    /// Draw cards until you have `n` in hand (Damia: "draw cards equal to the difference").
    DrawUpToHandSize(u8),
    /// Take an extra turn after this one; skip the untap step of that turn (Savor the Moment).
    ExtraTurnSkipUntap,
    /// Return a creature of this color (WUBRG index) you control to its owner's hand (Trusted
    /// Advisor).
    ReturnCreatureOfColorYouControl(u8),
    /// "You may put a land card from your hand onto the battlefield." (untapped: Sakura-Tribe Scout)
    MayPutLandFromHand,
    /// Until end of turn, lands you control become `power`/`toughness` creatures that are still lands
    /// (Rude Awakening).
    LandsBecomeCreaturesEot {
        power: i32,
        toughness: i32,
    },
    /// The player in `slot` draws X cards (X the spell's X) (Stroke of Genius).
    DrawXTarget(u8),
    /// The d4 subsystems' effects (dungeons, the initiative, dice, emblems for a player).
    Subsystem(SubsystemEffect),
    /// A manland: the source becomes a creature until end of turn, as `BecomeCreatureUntilEot`
    /// (base power and toughness, keywords, the first of `subtypes`), and also has the other
    /// `subtypes`, these `colors` (`None`: its own), is an artifact too if `artifact`, and has
    /// every creature type if `all_creature_types`. It's still a land. Kept in
    /// `Object::type_changes` (marked `own`, for `Condition::AnimatedByOwnAbility`).
    BecomeCreatureUntilEotWith {
        power: i32,
        toughness: i32,
        subtypes: &'static [&'static str],
        keywords: crate::Keywords,
        colors: Option<[bool; 5]>,
        artifact: bool,
        all_creature_types: bool,
    },
    /// "Until end of turn, creatures you control have base power and toughness X/X and gain all
    /// creature types." (Mirror Entity; X from the activation)
    YourCreaturesBaseXAllTypesEot,
    /// The permanent in `slot` loses all abilities, for as long as it stays on the battlefield
    /// (Abigale). Keyword counters put on it afterwards still count.
    LoseAllAbilities(u8),
    /// The source connives (CR 701.50): draw a card, then discard a card; if it was a nonland
    /// card, a +1/+1 counter on the source (Ledger Shredder), as `Decision::ConniveDiscard`.
    ConniveSelf,
    /// Return all creature cards from your graveyard to the battlefield; each is a base P/T
    /// `subtype` with `keywords` in addition to its other types, for as long as it stays (Storm of
    /// Souls: a 1/1 Spirit with flying).
    ReturnAllCreatureCardsAs {
        power: i32,
        toughness: i32,
        subtype: &'static str,
        keywords: crate::Keywords,
    },
    /// Each player, you first, puts a vow counter on a creature they control and sacrifices the
    /// rest (Promise of Loyalty), as `Decision::VowCreature`. The vows are kept in `Game::vows`
    /// (see `Game::vowed_against`).
    EachVowsOneSacrificesRest,
    /// The source deals the trigger's amount of damage to the player or object in `slot` (All
    /// Will Be One: "target opponent, creature an opponent controls, or planeswalker an opponent
    /// controls"). `DamageAmountTo` takes objects only.
    DamageAmountToAny(u8),
    /// `n` times: each opponent may discard a card; if they don't, they lose `life` life (Professor
    /// Onyx's −8: 7 times, 3 life), as `Decision::DiscardOrLoseLife`.
    OpponentDiscardsOrLosesLife {
        n: u8,
        life: i32,
    },
    /// The creature in `slot` gets +P/+T until your next turn (Fungi Cavern: −4/−0), kept in
    /// `Game::next_turn_pt`.
    PumpUntilYourNextTurn {
        slot: u8,
        power: i32,
        toughness: i32,
    },
    /// Each player, the active player first, loses `life` life unless they discard a card, or with
    /// `sacrifice`, unless they sacrifice an artifact, a creature or a land (Veils of Fear; Sandfall
    /// Cell), as `Decision::LoseUnless`.
    EachPlayerLosesUnless {
        life: i32,
        sacrifice: bool,
    },
    /// Sacrifice an artifact, a creature and a land (Oubliette, after its discard), as
    /// `Decision::SacrificeOfType`; one permanent counts once.
    SacrificeArtifactCreatureAndLand,
    /// Reveal the top `n` cards of your library; put a creature card from among them onto the
    /// battlefield with `counters` +1/+1 counters; it gains `keywords` until your next turn; then
    /// shuffle (Throne of the Dead Three: 10, 3, hexproof), as `Decision::RevealedCreatureOnto`.
    RevealTopCreatureOntoBattlefield {
        n: u8,
        counters: u8,
        keywords: crate::Keywords,
    },
    /// Phasing (CR 702.26): the permanents in the target slots (`all`: every permanent you control)
    /// phase out, with anything attached to them, until they phase in before their controller's next
    /// untap.
    PhaseOut {
        all: bool,
    },
    /// Until your next turn, your life total can't change (and damage to you is prevented: you have
    /// protection from everything) (Teferi's Protection).
    LifeLockedUntilYourNextTurn,
    /// "You may cast a spell with mana value `max_mv` or less from your hand without paying its mana
    /// cost." (Rishkar's Expertise): a free-cast window over those cards, for one spell.
    MayCastFromHandFree {
        max_mv: u32,
    },
    /// Each creature other than the source, anyone's, gets +P/+T until end of turn (Massacre Girl:
    /// −1/−1).
    PumpEachOtherCreature {
        power: i32,
        toughness: i32,
    },
    /// A −1/−1 counter on each creature `who` controls (Archfiend of Ifnir: each opponent).
    MinusCounterEach(Who),
    /// Each creature gets −X/−X until end of turn, X the source permanent's X as cast (The Meathook
    /// Massacre's enters trigger; `AllCreaturesGetMinusX` reads a spell's X).
    AllCreaturesGetMinusSourceX,
    /// Put X +1/+1 counters on the source, then draw half X cards rounded down, X the source's X as
    /// cast (Wan Shi Tong).
    CountersSelfXDrawHalfX,
    /// Sacrifice another permanent (not optional; nothing without one), as
    /// `Decision::SacrificeAnother` when there's a choice (Korvold).
    SacrificeAnotherPermanent,
    /// "You may pay N life. If you do, ...": the rest happens only if paid, offered only when your
    /// life total is at least N (CR 119.4), as `Decision::MayPayLife` (Savra).
    MayPayLife(i32),
    /// Untap all creatures, every player's (Benefactor's Draught).
    UntapAllCreatures,
    /// Put `counters` +1/+1 counters on the creature the source (an Aura) enchants; then that
    /// creature's controller gains `life` life and draws `cards` cards (Well Rested's granted ability).
    CountersAttachedGainDraw {
        counters: i32,
        life: i32,
        cards: u8,
    },
    /// `who` loses life equal to the source's power, last known if it left the battlefield
    /// (Rapacious Guest).
    LoseLifeSourcePower(Who),
    /// You gain life equal to the toughness of the creature in `slot` (Trostani).
    GainLifeSlotToughness(u8),
    /// Draw cards equal to the greatest power among creatures you control (Rishkar's Expertise).
    DrawGreatestPowerYouControl,
    /// Exile the graveyard card in `slot`. If it was a land card, add {R} or {G}; otherwise you gain
    /// `life` life and the source deals `damage` damage to each opponent (Klothys).
    ExileGraveyardCardManaIfLandElseDrain {
        slot: u8,
        life: i32,
        damage: i32,
    },
    /// Mill `n`; then you may pay {`mana`} and `life` life, and if you do, put a card from among the
    /// milled cards (those still in your graveyard) into your hand (Ripples of Undeath), as
    /// `Decision::MayPayManaAndLife` then `Decision::TakeMilledCard`.
    MillThenMayPayTakeOne {
        n: u8,
        mana: u8,
        life: i32,
    },
    /// You may return another permanent you control that shares a permanent type with the one in
    /// `slot` to its owner's hand (Cloudstone Curio), as `Decision::ReturnSharingType`.
    MayReturnAnotherSharingType(u8),
    /// The source deals `amount` damage to each creature each opponent controls, with `player` to
    /// each opponent too, and with `planeswalkers` to each planeswalker they control (Tectonic Hazard,
    /// End the Festivities, Smash to Dust).
    DamageEachOpponentAndTheirs {
        amount: i32,
        player: bool,
        planeswalkers: bool,
    },
    /// Each opponent loses `n` times X life; you gain life equal to the life lost (Debt to the
    /// Deathless: 2).
    DrainXTimes(u8),
    /// You gain life equal to the power of the creature in `slot` (Wall of Reverence).
    GainLifeSlotPower(u8),
    /// You gain 1 life for each colorless creature you control (Tomb of the Spirit Dragon).
    GainLifePerColorlessCreatureYouControl,
    /// Each player sacrifices all permanents they control that are one or more colors (All Is
    /// Dust).
    SacrificeAllColoredPermanents,
    /// The opponent (1v1: the defending player) exiles `n` permanents they control of their
    /// choice, as `Decision::ExileOwnPermanent` (Bane of Bala Ged: 2).
    OpponentExilesPermanents(u8),
    /// Put the creature card in graveyard `slot` onto the battlefield under your control with an
    /// extra creature type (Portal to Phyrexia: Phyrexian).
    ReanimateWithSubtype {
        slot: u8,
        subtype: &'static str,
    },
    /// Counter the spell or ability from the item's `extra` source (Kira's granted trigger).
    CounterExtra,
    /// All Suns' Dawn: for each color, return up to one card of that color from your graveyard to
    /// your hand.
    OneCardOfEachColorToHand,
    /// Chain of Smog: the player in `slot` may copy this spell, choosing a new target player.
    ChainCopy(u8),
    /// Exile the top `n` cards of your library; you may play them this turn. At the beginning of
    /// the next end step, those still exiled go to your graveyard and you create a `def` token for
    /// each (Glimpse the Impossible); see `Game::exiled_until_end`.
    ExileTopToPlayThenGraveyardTokens {
        n: u8,
        def: usize,
    },
    /// Populate (CR 701.31): create a token that's a copy of a creature token you control (your
    /// choice when there's more than one).
    Populate,
    /// You gain life equal to the toughness of the creature in `slot` (Trostani).
    GainLifeEqualSlotToughness(u8),
    /// Imprint (Isochron Scepter): you may exile an instant card with mana value 2 or less from your
    /// hand, linked to the source.
    ImprintInstantFromHand,
    /// You may cast a copy of the source's imprinted card without paying its mana cost.
    CastImprintedCopy,
    /// The creature in `slot` gets +X/-X until end of turn, X the ability's X (Chatterfang).
    PumpXMinusX(u8),
    /// "Gift an extra turn": the opponent takes an extra turn after this one (the gift was
    /// promised: cast kicked), and "whenever you give a gift" triggers (Perch Protection).
    GiftExtraTurn,
    /// The attacking (active) player draws `n` cards and gains control of the source; untap it
    /// (Coveted Jewel).
    AttackingPlayerDrawsAndTakesSource(u8),
    /// Remove all attacking creatures from combat and untap them; they can't attack the caster
    /// (the only opponent here) or their planeswalkers for the rest of the turn, so they don't
    /// attack in the additional combat (Illusionist's Gambit, with `AdditionalCombatAfterThisPhase`).
    RemoveAttackersFromCombatUntapNoAttack,
    /// Exile the graveyard card in `slot`, remembered as exiled with the source (Hazel's
    /// Brewmaster); see `Game::exiled_with`.
    ExileCardWithSource(u8),
    /// The creature in `slot` can't attack until your next turn (Twisted Caverns).
    CantAttackUntilYourNextTurn(u8),
    /// Goad the creature in `slot` until your next turn (CR 701.38; Arena).
    Goad(u8),
    /// Draw three cards and reveal them; you may cast one of them without paying its mana cost
    /// (Mad Wizard's Lair).
    DrawThreeMayCastOneFree,
    /// Flip a coin: if you win, gain control of the spell in `slot` and you may choose new targets
    /// for it; if you lose, counter it (Invert Polarity).
    FlipGainControlOfSpellOrCounter(u8),
    /// The opponent in target `slot` reveals the top X cards of their library (X the item's `x`);
    /// you may put a nonland permanent card with mana value X or less from among them onto the
    /// battlefield under your control, as `Decision::PutFromOpponentsTop`; they put the rest on the
    /// bottom in a random order (Lonis, Cryptozoologist).
    OpponentRevealsTopXPutNonlandPermanent(u8),
    /// Phantasmal Image's granted trigger (`StackKind::SacrificeWhenTargeted`): sacrifice the
    /// source, if it's still the same object.
    SacrificeSourceWhenTargeted,
    /// "If it's not a token, create a token that's a copy of it, except it's an artifact in
    /// addition to its other types." (Vaultborn Tyrant's dies trigger)
    TokenCopyOfSourceArtifactIfNontoken,
    /// Progenitor Mimic's granted trigger (`StackKind::UpkeepTokenCopy`): "if this creature isn't
    /// a token, create a token that's a copy of this creature" (the token keeps the trigger,
    /// CR 707.9b).
    UpkeepTokenCopyOfSource,
    /// Each player who controls an artifact or enchantment creates a token of definition `def`
    /// (Fade from History: a 2/2 green Bear), active player first.
    EachPlayerWithArtifactOrEnchantmentCreatesToken {
        def: usize,
    },
    /// Amass [subtype] `n` (CR 701.44): if you don't control an Army creature, create a 0/0 black
    /// [subtype] Army token (`def`); put `n` +1/+1 counters on an Army you control (the first one,
    /// when there are several); it becomes a [subtype] in addition to its other types.
    Amass {
        subtype: &'static str,
        n: u8,
        def: usize,
    },
    /// Return an instant or sorcery card at random from your graveyard to your hand (Exalted Flamer
    /// of Tzeentch).
    ReturnRandomInstantOrSorceryFromGraveyard,
    /// Look at the top `n` (3) cards of your library; put one into your hand, one on the bottom, and
    /// exile the rest; you may play the exiled card this turn (Expressive Iteration), as
    /// `Decision::IterationPick`.
    LookHandBottomExilePlay(u8),
    /// Choose an instant or sorcery card in your graveyard; you may cast it this turn, and it's exiled
    /// instead of going to the graveyard (Mission Briefing), as `Decision::CastFromGraveyardThisTurn`.
    ChooseGraveyardSpellToCastThisTurn,
    /// Exile each instant and sorcery card from your graveyard; copy each one, and you may cast the
    /// copies free (overloaded Mizzix's Mastery).
    ExileCastCopyFreeEachInstantSorcery,
    /// You gain `life`; if this is the first time this ability has resolved this turn, `counters`
    /// +1/+1 counters on the source (Teething Wurmlet: 1 and 1; counted per source, each turn).
    GainLifeCountersIfFirstResolutionThisTurn {
        life: i32,
        counters: i32,
    },
    /// Return a permanent card with an odd mana value from your graveyard to the battlefield
    /// (Desecrate Reality's adamant half), as `Decision::LookPick` with
    /// `Pick::PermanentOddManaValue`.
    ReturnOddManaValuePermanentToBattlefield,
    /// Tap all creatures (Ensnare).
    TapAllCreatures,
    /// Look at the top `n` cards of your library; put two of them into your hand and the rest on the
    /// bottom in any order (Dig Through Time: 7), as `Decision::TakeTwoBottomRest`.
    LookTakeTwoBottomAnyOrder(u8),
    /// X times: the opponent loses `life` life unless they sacrifice a nonland permanent or discard a
    /// card, their choice each time (Torment of Hailfire: 3), as `Decision::SacrificeDiscardOrLoseLife`.
    OpponentLosesUnlessSacrificesOrDiscardsX {
        life: i32,
    },
    /// Return up to one creature card with mana value `max_mv` or less from your graveyard to the
    /// battlefield, not targeted (Barrowin of Clan Undurr: 3), as `Decision::LookPick` with
    /// `Pick::CreatureManaValueAtMost`.
    ReturnCreatureMvAtMostToBattlefield(u32),
    /// "When [the creature in `slot`] is put into your graveyard this turn, ...": a delayed
    /// triggered ability (CR 603.7), the source's trigger number `trigger`, with that card in slot 0
    /// (Saffi Eriksdotter: return it to the battlefield). It triggers once, only for that object.
    DelayedWhenSlotToYourGraveyardThisTurn {
        slot: u8,
        trigger: usize,
    },
    /// The source deals `n` damage to each untapped creature (Calamity of Cinders).
    DamageEachUntappedCreature(i32),
    /// Destroy all creatures without this subtype (Realm-Cloaked Giant's Cast Off: Giant).
    DestroyAllCreaturesExceptSubtype(&'static str),
    /// The defending player exiles the top `n` cards of their library (Ulamog, the Ceaseless Hunger).
    DefendingPlayerExilesTop(u8),
    /// Exile the top X cards of your library; you may cast instant and sorcery spells with mana value
    /// X or less from among them free; the rest go to your graveyard (Epic Experiment).
    EpicExperiment,
    /// The source deals damage equal to the number of `subtype`s you control to the target in `slot`
    /// (Rolling Hamsphere: Hamsters).
    DamagePerYouControlSubtype {
        subtype: &'static str,
        slot: u8,
    },
    /// The source gets +X/+0 until end of turn, X the greatest mana value among artifacts you
    /// control (Pyreswipe Hawk).
    PumpSelfGreatestArtifactManaValue,
    /// If you're the attacking player, each other attacking creature gets +P/+T until end of turn
    /// (Martial Impetus: "each other creature that's attacking one of your opponents").
    PumpOtherAttackersIfYouAttack {
        power: i32,
        toughness: i32,
    },
    /// "Each player may draw a card, then each player who drew a card this way gains 1 life."
    /// (Kwain), as `Decision::MayDrawGainOne`, you first.
    EachPlayerMayDrawGainOne,
    /// Draw cards equal to the defending player's hand size minus yours; if none were drawn, you
    /// may put a creature card from your hand onto the battlefield (Mr. Foxglove).
    FoxgloveDraw,
    /// The source Class becomes this level (CR 716.2c), and "when this Class becomes level N"
    /// triggers.
    ClassLevelUp(u8),
    /// Return all creature cards with power `n` or less from your graveyard to your hand (Dawn).
    ReturnCreatureCardsPowerAtMostToHand(i32),
    /// Create a `def` token that's X/X, X the mana value of the spell that triggered this (the
    /// trigger's `extra`; Metallurgic Summonings' Construct).
    CreateTokenXxTriggeringSpellManaValue {
        def: usize,
    },
    /// Return all instant and sorcery cards from your graveyard to your hand (Metallurgic
    /// Summonings).
    ReturnAllInstantsAndSorceriesToHand,
    /// Mill `n`; you may put a permanent card from among them into your hand; then if you control
    /// a Squirrel or returned a Squirrel card, create a `food` token (Cache Grab), as
    /// `Decision::CacheGrabPick`.
    CacheGrab {
        n: u8,
        food: usize,
    },
    /// "You may move any number of +1/+1 counters from this creature onto other creatures." as
    /// `Decision::MoveCounterFrom`, one at a time (Forgotten Ancient).
    MayMoveCountersFromSource,
    /// Destroy the permanent in `slot`; its controller may search for a basic land card and put it
    /// onto the battlefield tapped (Sundering Eruption).
    DestroyControllerMayFetchBasicTapped(u8),
    /// "Creatures without flying can't block this turn." (Sundering Eruption): the creatures on
    /// the battlefield without flying as it resolves.
    CreaturesWithoutFlyingCantBlockThisTurn,
    /// Put the creature card in graveyard `slot` onto the battlefield under your control; it gains
    /// haste, and it's exiled at the beginning of the next end step (Puppeteer Clique).
    ReanimateHasteExileAtEnd(u8),
    /// Exile each permanent with mana value X or less that's one or more colors, X the ability's
    /// X (Ugin, the Spirit Dragon's −X).
    ExileEachColoredPermanentMvAtMostX,
    /// Put up to `n` permanent cards from your hand onto the battlefield, as
    /// `Decision::PermanentsFromHandUpTo` (Ugin, the Spirit Dragon's −10).
    PermanentsFromHandUpTo(u8),
    /// Put a shield counter on the creature in `slot`; you control it for as long as it has a
    /// shield counter (Shield Broker). A commander isn't affected (its filter can't exclude it).
    ShieldCounterAndControlWhileShielded(u8),
    /// "Exile any number of nontoken artifacts and/or creatures you control. Return those cards to
    /// the battlefield under their owner's control at the beginning of your next upkeep." (Nahiri's
    /// Resolve), one at a time as `Decision::ExileUntilYourNextUpkeep`.
    ExileYoursUntilYourNextUpkeep,
    /// Put a landmark counter on the source (its `kind_counters`); then with three or more, remove
    /// three, transform it, and create three `def` tokens (Treasure Map).
    LandmarkTransformTreasures {
        def: usize,
    },
    /// The permanent in `slot` phases out until its controller's next untap step (Galadriel's
    /// Dismissal).
    PhaseOutSlot(u8),
    /// Each creature the player in target `slot` controls phases out until that player's next untap
    /// step (Galadriel's Dismissal, kicked).
    PhaseOutCreaturesOfPlayer(u8),
    /// Create a Role token (`def`, an Aura) attached to the creature in `slot` (CR 111.10j). A Role
    /// you already control on that creature is put into its owner's graveyard (CR 303.7).
    CreateRoleAttached {
        def: usize,
        slot: u8,
    },
    /// "You may discard a card. If you do, draw `n` cards." (Witch's Mark: two)
    MayDiscardToDrawN(u8),
    /// Exile the top card of your library face down (`Object::face_down`; CR 406.3: no player may
    /// look at it); put it into your hand at the beginning of your next end step (Necropotence),
    /// see `Game::face_down_to_hand`.
    ExileTopFaceDownToHandAtYourNextEndStep,
    /// The creature in slot `from` deals X damage to the target in slot `to`, X the number of
    /// permanents with subtype `sub` you control, counted on resolution (Dragon Tempest: "it deals X
    /// damage to any target, where X is the number of Dragons you control"); it deals the damage
    /// even if it has left the battlefield (last known information).
    SlotDealsDamagePerSubtypeYouControl {
        from: u8,
        to: u8,
        sub: &'static str,
    },
    /// Destroy all nonartifact creatures (Organic Extinction).
    DestroyAllNonartifactCreatures,
    /// Put a +1/+1 counter on each other creature you control with this subtype (Camellia, the
    /// Seedmiser: Squirrels).
    CountersOnOtherYourSubtype(&'static str),
    /// Create a token (`def`, printed 0/0) with base power and toughness X/X, X the trigger's
    /// amount (Metallurgic Summonings: the cast spell's mana value), not counters.
    CreateTokenXxAmount {
        def: usize,
    },
    /// Return all instant and sorcery cards from your graveyard to your hand (Metallurgic
    /// Summonings).
    ReturnInstantsAndSorceriesFromGraveyard,
    /// Roll a d20; then put any number of creature cards with total mana value X or less from
    /// graveyards onto the battlefield under your control, X the result (Ancient Brass Dragon),
    /// chosen one at a time on resolution (not targeted) as `Decision::ReanimateTotalManaValue`.
    RollD20ReanimateTotalManaValue,
    /// Create a `def` token for each nontoken creature that died this turn (Gadrak).
    CreateTokenPerNontokenCreatureDiedThisTurn {
        def: usize,
    },
    /// Council's dilemma, time or money (Expropriate): each player votes, you first, as
    /// `Decision::ExpropriateVote`; each time vote is an extra turn after this one, and for each
    /// money vote you choose a permanent the voter owns and gain control of it.
    Expropriate,
    /// The player in `slot` scries X, X the spell's X (Kozilek's Command, before its draw).
    ScryXTargetPlayer(u8),
    /// The player in `slot` creates X `def` tokens, X the spell's X (Kozilek's Command's Spawn).
    TargetPlayerCreatesXTokens {
        slot: u8,
        def: usize,
    },
    /// Each player, the active player first, sacrifices a nontoken creature of their choice
    /// (Accursed Marauder), as `Decision::SacrificeNontokenCreatureEach`.
    EachPlayerSacrificesNontokenCreature,
    /// Put a +1/+1 counter on each attacking creature you control (Drana, Liberator of Malakir).
    CountersOnEachAttackingYouControl,
    /// Put +1/+1 counters on each other creature you control equal to that creature's toughness
    /// (Canopy Gargantuan).
    CountersOnOthersEqualToughness,
    /// Remove all counters from the permanent in `slot`: +1/+1 and -1/-1, loyalty, stun, keyword,
    /// lore, time, quest, fellowship, kind and void counters (Vampire Hexmage); `RemoveAllCounters`
    /// takes only +1/+1, stun and keyword counters.
    RemoveEveryKindOfCounter(u8),
    /// Return a card of your choice that the `Pick` allows from your graveyard to your hand, not
    /// targeted (Takenuma: a creature or planeswalker card), as `Decision::LookPick`.
    ReturnPickFromGraveyardToHand(Pick),
    /// "At the beginning of your next upkeep, ...": a delayed triggered ability (CR 603.7), the
    /// source's trigger number `trigger`, at its controller's next upkeep (Pact of Negation); see
    /// `Game::delayed_next_upkeep`.
    DelayedAtYourNextUpkeep {
        trigger: usize,
    },
    /// "Pay {cost}. If you don't, you lose the game." (a Pact's delayed trigger), as
    /// `Decision::PayOrLoseGame`.
    PayOrLoseGame(crate::mana::ManaCost),
    /// Exile the top card of your library face down (you may look at it) and create a `def` token;
    /// when that token leaves the battlefield, the source's trigger `trigger` (a `When::Never`
    /// trigger with `Effect::LinkedExiledCardToHand`) puts the card into your hand (Ugin, the
    /// Ineffable's +1). See `Game::token_linked_exile`.
    ExileTopFaceDownCreateLinkedToken {
        def: usize,
        trigger: usize,
    },
    /// The card in the stack item's `extra` (its zone-change count in `amount`) goes from exile to
    /// its owner's hand, if it's still that exiled card (Ugin, the Ineffable's token leaving).
    LinkedExiledCardToHand,
    /// Put a counter of the source's own kind on it (`Object::kind_counters`), then the player in
    /// `slot` (if any, and legal) draws a card, and another counter goes on it for each card drawn
    /// (Communal Brewing's ingredient counters).
    KindCounterSelfThenPerTargetDraw(u8),
    /// The creature spell in `extra` enters with X additional +1/+1 counters, X the source's kind
    /// counters (Communal Brewing), see `Game::spell_enters_with_counters`.
    CastSpellEntersWithCountersPerKindCounter,
    /// `who` sacrifices a nontoken artifact of their choice (Rootcast Apprenticeship), as
    /// `Decision::SacrificeNontokenArtifact` (automatic with one).
    SacrificeNontokenArtifact(Who),
    /// You may exile three cards from your graveyard; if you do, create a `food` token and ask
    /// again (Insatiable Frugivore's "repeat this process"), as `Decision::ExileThreeForFood`.
    MayExileThreeRepeatFood {
        food: usize,
    },
    /// Creatures you control get +X/+0 and gain `keywords` until end of turn, X the ability's X
    /// (Insatiable Frugivore: menace, X the Foods sacrificed).
    PumpYoursXPowerGrant(crate::Keywords),
    /// `who` gets `n` poison counters (Bloodroot Apothecary: "that player gets two poison
    /// counters").
    PoisonCounters {
        who: Who,
        n: i32,
    },
    /// You gain life equal to the number of creatures you control plus the number of planeswalkers
    /// you control (Ajani, Strength of the Pride's +1).
    GainLifePerCreatureAndPlaneswalkerYouControl,
    /// If you have at least `n` life more than your starting life total, exile the source and each
    /// artifact and creature your opponents control (Ajani, Strength of the Pride's 0: 15).
    ExileSelfAndOpponentsArtifactsCreaturesIfLifeAbove(i32),
    /// Bruna, Light of Alabaster: attach to the source any number of Auras on the battlefield, and
    /// put onto the battlefield attached to it any number of Aura cards that could enchant it from
    /// your graveyard and/or hand, one at a time as `Decision::AttachAura` (game/zones.rs).
    AttachAurasToSource,
    /// Light-Paws, Emperor's Voice: if the entering Aura in `slot` (a triggering slot) was cast, you
    /// may search your library for an Aura card with mana value at most that Aura's and a name
    /// different from each Aura you control, put it onto the battlefield attached to the source,
    /// then shuffle.
    SearchAuraForSourceIfCast(u8),
    /// Sovereigns of Lost Alara, from a "whenever you attack" trigger: if exactly one creature you
    /// control is attacking, you may search your library for an Aura card that could enchant it,
    /// put it onto the battlefield attached to it, then shuffle.
    SearchAuraForLoneAttacker,
    /// Olivia, Crimson Bride: return the creature card in `slot` from your graveyard to the
    /// battlefield tapped and attacking; it gains "When you don't control a legendary Vampire,
    /// exile this creature." (`Object::exile_without_legendary_vampire`).
    ReturnAttackingUntilNoLegendaryVampire(u8),
    /// Dragonhawk, Fate's Tempest: exile the top X cards of your library, X the number of creatures
    /// you control with power 4 or greater; you may play them until your next end step; at the
    /// beginning of that end step, the source's trigger number `trigger` deals 2 damage to each
    /// opponent for each of them still exiled (`Game::delayed_end_step_exiled`).
    ExileTopPowerFourPlayableUntilNextEndStep {
        trigger: usize,
    },
    /// Damage to each opponent equal to the trigger's amount (Dragonhawk's delayed trigger).
    DamageEachOpponentAmount,
    /// Suspend N (CR 702.62a), from an activated ability with `Activated::plot` (exiled from your
    /// hand as its cost): the card stays exiled with N time counters instead of plotted.
    SuspendSource(u8),
    /// Glimpse of Tomorrow: shuffle all permanents you own into your library, reveal that many
    /// cards from the top, put the non-Aura permanent cards onto the battlefield, then the Aura
    /// cards (each attached as `Decision::AuraEntersAttachedTo`), then the rest on the bottom in a
    /// random order.
    GlimpseOfTomorrow,
    /// "If the discarded card was a creature card, amass [subtype] `n`" (Moria Scavenger): the
    /// discard cost's card is the item's `extra` (`Activated::victim_in_extra`).
    AmassIfExtraCreatureCard {
        subtype: &'static str,
        n: u8,
        def: usize,
    },
    /// Stop here unless the card discarded or sacrificed for the cost (the item's `extra`, with
    /// `Activated::victim_in_extra`) is a creature card (Moria Scavenger: "If the discarded card
    /// was a creature card, ...").
    StopUnlessExtraIsCreatureCard,
    /// Look at the top card of your library; if it's a land card, reveal it and create a `def`
    /// token; then draw a card (Fisher's Talent: the Fish). "You may reveal it" is always taken:
    /// revealing only adds the token.
    CreateTokenIfTopIsLandThenDraw {
        def: usize,
    },
    /// The creature in `slot` can't block for as long as you control the source (There and Back
    /// Again's chapter I), see `Game::cant_block_while_controlled`.
    TargetCantBlockWhileYouControlSource(u8),
    /// Gisa, Glorious Resurrector: put all creature cards exiled with the source
    /// (`Game::exiled_with`) onto the battlefield under your control; they gain decayed.
    ReturnExiledWithSourceDecayed,
    /// The player in `slot` loses `life` life unless they sacrifice a nonland permanent or discard a
    /// card (Tergrid's Lantern: 3), as `Decision::SacrificeDiscardOrLoseLife`.
    TargetPlayerLosesUnlessSacrificesOrDiscards {
        slot: u8,
        life: i32,
    },
    /// Discard a card (`Decision::DiscardThenIfInstantOrSorcery`); the rest of the effects happen
    /// only if it was an instant or sorcery card (Vohar, Vodalian Desecrator).
    DiscardThenIfInstantOrSorcery,
    /// Prevent the next `n` damage that would be dealt to the permanent in `slot` this turn (Eiganjo
    /// Castle: 2), see `Game::damage_shields_on`.
    PreventNextDamageToTargetThisTurn {
        slot: u8,
        n: i32,
    },
    /// The source deals X damage to the target in `to`, X the permanents with subtype `sub` you
    /// control (Smaug the Magnificent: Treasures), counted on resolution.
    SourceDamagePerSubtypeYouControl {
        to: u8,
        sub: &'static str,
    },
    /// Create a `def` token for each creature that died this turn, tokens included (Mahadi).
    CreateTokenPerCreatureDiedThisTurn {
        def: usize,
    },
    /// Breath of Fury: sacrifice the creature the source Aura enchants and attach the Aura to a
    /// creature you control (`Decision::MoveAuraTo`); the rest of the effects happen only if it's
    /// attached ("If you do").
    SacrificeEnchantedMoveAura,
    /// Kaalia of the Vast: you may put a creature card with one of these subtypes from your hand onto
    /// the battlefield tapped and attacking (`Decision::CreatureFromHandAttacking`).
    CreatureFromHandAttacking(&'static [&'static str]),
    /// Command Beacon: put your commander into your hand from the command zone.
    CommanderFromCommandZoneToHand,
    /// Exile the top `n` cards of your library (Mystic Forge: 1).
    ExileTopCards(u8),
    /// Lithoform Engine: copy the activated or triggered ability in `slot` (targeted as its source,
    /// `Filter::abilities`) if you control it; its controller may choose new targets for the copy.
    CopyTargetAbilityYouControl(u8),
    /// Lithoform Engine: copy the spell in `slot` if you control it; you may choose new targets for
    /// the copy. With `permanent`, only a permanent spell is copied, and the copy becomes a token
    /// (CR 707.10f).
    CopyTargetSpellYouControl {
        slot: u8,
        permanent: bool,
    },
    /// The source becomes a copy of the permanent in `slot` for good (The Mycosynth Gardens). With
    /// `keep_own`, the copy keeps the source card's `copy_only` activated abilities (Thespian's
    /// Stage: "except it has this ability"; the card needs `copy_keeps_abilities`).
    SourceBecomesCopyOfSlot {
        slot: u8,
        keep_own: bool,
    },
    /// The source deals damage equal to the trigger's amount to the controller of the object in
    /// `extra` (Deflecting Palm, after `PreventNextFromChosenSource`).
    DamageExtrasControllerAmount,
    /// Sylvan Library: you may draw two additional cards (`Decision::SylvanDraw`); if you do,
    /// choose two cards in your hand drawn this turn (`Decision::SylvanPick`), and for each pay 4
    /// life or put it on top of your library (`Decision::SylvanPayOrTop`).
    SylvanLibrary,
    /// Destroy all creatures; you create a tapped `def` token for each nontoken creature destroyed
    /// this way (Blood Money: Treasure).
    DestroyAllCreaturesTappedTokenPerNontoken {
        def: usize,
    },
    /// The player in `slot` draws half the cards in their library and loses half their life, each
    /// rounded up (Peer into the Abyss).
    TargetPlayerDrawsHalfLibraryLosesHalfLife(u8),
    /// Each player draws a card for each of the source's own kind of counter (Otherworld Atlas's
    /// charge counters, `Object::kind_counters`).
    EachPlayerDrawsPerKindCounter,
    /// Search for a creature card with mana value exactly `plus` more than the sacrificed creature's
    /// (the stack entry's `extra`) and put it onto the battlefield with an additional +1/+1 counter,
    /// then shuffle (Neoform).
    SearchCreatureBySacrificedMvPlusCounter {
        plus: u8,
    },
    /// Exchange control of the source and the creature in `slot`; if you don't or can't (no target,
    /// or either has left), sacrifice the source (Gilded Drake).
    ExchangeControlWithSlotOrSacrifice(u8),
    /// Put `n` +1/+1 counters on the creature the source (an Equipment or Aura) is attached to (Bone
    /// Sabres).
    CountersOnAttached(i32),
    /// Create a token that's a copy of the artifact the source (an Aura) enchants; then, if you
    /// control eight or more artifacts with the same name as one another, you win the game
    /// (Mechanized Production).
    CopyAttachedThenEightSameNameWins,
    /// "You may pay {X}, where X is less than or equal to the amount of life you gained. If you do,
    /// draw X cards." (Well of Lost Dreams): the trigger's amount caps X, as `Decision::PayXDrawX`.
    MayPayXUpToAmountDrawX,
    /// Destroy all planeswalkers (Final Act).
    DestroyAllPlaneswalkers,
    /// Each opponent loses all counters (CR 122.1: a player's poison and energy counters) (Final
    /// Act).
    EachOpponentLosesAllCounters,
    /// Exile the creature in `slot` if its power is at most the power of the card in the item's
    /// `extra` (Titan's Presence: the revealed card).
    ExileIfPowerAtMostExtra(u8),
    /// "You may put a land card from your hand onto the battlefield tapped. If you control
    /// `enchantments` or more enchantments, instead you may put a creature or land card ..."
    /// (Composer of Spring: 6), as `Decision::LandOrCreatureFromHandTapped`.
    MayPutLandOrCreatureFromHandTapped {
        enchantments: u8,
    },
    /// "That player gains that much life": the opponent gains the trigger's amount (Angel of
    /// Destiny, 1v1: the damaged player).
    OpponentGainsLifeAmount,
    /// "Each player this creature attacked this turn loses the game" (Angel of Destiny), 1v1: the
    /// opponent, if the source attacked this turn.
    OpponentLosesIfSourceAttackedThisTurn,
    /// Fabricate `n` (CR 702.123): `n` +1/+1 counters on the source, or `n` 1/1 Servo tokens (token
    /// definition `servo`), as `Decision::Fabricate`. Only Servos if the source has left the
    /// battlefield.
    Fabricate {
        n: u8,
        servo: usize,
    },
    /// Food Chain: "Add X mana of any one color, where X is 1 plus the exiled creature's mana value.
    /// Spend this mana only to cast creature spells." The card in `extra` (the activation's victim)
    /// is the exiled creature; the mana is held for creature spells (`Game::creature_spell_mana`).
    AddCreatureSpellManaExtraMvPlusOne,
    /// "if mana from a Treasure was spent to cast it" (Alchemist's Talent, level 3): stop unless
    /// the spell in `extra` (a cast trigger's spell) was paid for with Treasure mana
    /// (`Game::treasure_mana_spent`).
    StopUnlessTreasureManaSpentOnExtra,
    /// Prevent all combat damage that would be dealt to you this turn; for each 1 damage prevented
    /// this way, create a `def` token (Inkshield: a 2/1 Inkling), see `Game::combat_shield_tokens`.
    PreventCombatDamageToYouMakingTokens {
        def: usize,
    },
    /// You gain protection from everything until your next turn (The One Ring): damage to you is
    /// prevented, and nothing can target you (`Game::player_protected_until`).
    YouGainProtectionUntilYourNextTurn,
    /// The controller of the creature in the item's `extra` creates a `def` token that's tapped and
    /// attacking (Najeela's Warriors).
    ExtrasControllerCreatesAttackingToken {
        def: usize,
    },
    /// Put the creature card in `slot` from a graveyard onto the battlefield under your control
    /// with a corpse counter (`Object::corpse_counter`: exiled if it would leave) (From the
    /// Catacombs).
    ReanimateWithCorpseCounter(u8),
    /// "If a source would deal damage to a player or battle this turn, it deals that much damage
    /// plus 2 instead." (Rankle and Torbran), see `Game::plus_two_to_players`.
    DamageToPlayersPlusTwoThisTurn,
    /// The player in `slot` may sacrifice two nonland, nontoken permanents of their choice; if they
    /// don't, you draw two cards (Rakdos, Patron of Chaos; `Decision::PatronOfChaosSacrifice`).
    TargetOpponentMaySacrificeTwoOrYouDrawTwo(u8),
    /// "Whenever this creature attacks a player, exile all cards from that player's hand, then they
    /// draw that many cards. You may play lands and cast spells from among the exiled cards for as
    /// long as they remain exiled. If you cast a spell this way, you may spend mana as though it
    /// were mana of any color to cast it." (Elder Brain), 1v1: the defending player; nothing if the
    /// source is attacking a planeswalker. See `Game::exile_defending_hand_draw_that_many`.
    ExileDefendingHandDrawThatManyPlayable,
    /// "You lose 1 life for each [kind] counter on [the source]" (The One Ring's burden counters,
    /// `Object::kind_counters`).
    YouLoseLifePerKindCounter,
    /// "Draw a card for each [kind] counter on [the source]" (The One Ring).
    YouDrawPerKindCounter,
    /// "Look at target opponent's hand. You may exile a nonland card from it until this creature
    /// leaves the battlefield." (Deep-Cavern Bat): the player in `slot`, as
    /// `Decision::ExileFromHandUntilSourceLeaves`; the card returns to its owner's hand
    /// (`Game::hand_links`).
    ExileFromHandUntilSourceLeaves(u8),
    /// Sunbird's Invocation: reveal the top X cards of your library, X the mana value of the spell
    /// in `extra` (its {X} included); you may cast one with mana value X or less from among them
    /// free (`free_casts_one`); the rest go to the bottom in a random order. The revealed cards
    /// wait in exile, as cascade's do.
    RevealTopMvMayCastOneFree,
    /// Saddle's effect: the source becomes saddled until end of turn by the creature in `extra`
    /// (`Game::saddled`).
    BecomeSaddled,
    /// The Gitrog, Ravenous Ride: you may sacrifice a creature that saddled the source this turn
    /// (`Decision::SacrificeSaddler`); if you do, draw X cards, then put up to X land cards from
    /// your hand onto the battlefield tapped (`Decision::GitrogLandCount`, then
    /// `Decision::GitrogLandPick`), X its power.
    SacrificeSaddlerDrawXLandsX,
    /// The defending player's life total becomes 1 (Master of Cruelties): they lose (or gain) the
    /// difference (CR 119.5).
    OpponentLifeBecomesOne,
    /// The source assigns no combat damage this combat (Master of Cruelties), see
    /// `Game::no_combat_damage_from`.
    SourceAssignsNoCombatDamage,
    /// Palantír of Orthanc: the player in `slot` may have you draw a card
    /// (`Decision::LetDrawOrMill`); if they don't, you mill X cards, X the source's own kind of
    /// counters (influence), and they lose life equal to the total mana value of those cards.
    TargetMayLetYouDrawElseMillKindCounters(u8),
    /// Create a `fewer` token, or a `seven` token instead if you control seven or more lands with
    /// different names (The Necrobloom's landfall).
    CreateTokenBySevenLandNames {
        fewer: usize,
        seven: usize,
    },
    /// "Whenever a source deals damage to [this], that source's controller exiles a card from their
    /// hand at random. If it's a land card, you may put it onto the battlefield under your control.
    /// Otherwise, you may cast it without paying its mana cost." (Rona, Tolarian Obliterator): the
    /// source is the trigger's `extra`; a land asks `Decision::MayPutExiledLandOntoBattlefield`, a
    /// nonland card opens a free cast (`Game::free_casts`).
    DamageSourceControllerExilesRandomFromHand,
    /// "Each opponent sacrifices a nontoken creature or planeswalker of their choice." (Sheoldred //
    /// The True Scriptures), as `Decision::SacrificeNontokenCreatureOrPlaneswalker`.
    OpponentSacrificesNontokenCreatureOrPlaneswalker,
    /// Currency Converter: put a card exiled with the source (`Game::exiled_with`) into its
    /// owner's graveyard (`Decision::ExiledWithToGraveyard`); create a `land` token if it's a land
    /// card, a `nonland` token otherwise.
    ExiledWithSourceToGraveyardToken {
        land: usize,
        nonland: usize,
    },
    /// Exile each creature that crewed the source this turn; return them to the battlefield tapped
    /// under their owner's control at the beginning of the next end step (Golden Argosy).
    ExileCrewersReturnTappedAtEnd,
    /// "Each player draws X cards." (Skyscribing), X the spell's X, you first.
    EachPlayerDrawsX,
    /// Exile the creature in `slot`; return it to the battlefield tapped under its owner's control
    /// at the beginning of the next end step (Morningtide's Light).
    ExileSlotReturnTappedAtEnd(u8),
    /// Until your next turn, prevent all damage that would be dealt to you (Morningtide's Light),
    /// see `Game::damage_to_you_prevented_until`.
    PreventDamageToYouUntilYourNextTurn,
    /// Counter all spells and abilities your opponents control; create a `def` token for each one
    /// countered this way (Glen Elendra's Answer: a 1/1 blue and black Faerie with flying).
    CounterOpponentsSpellsAndAbilitiesTokenEach {
        def: usize,
    },
    /// "Add N mana of any one color. Spend this mana only to cast creature spells." (Somberwald
    /// Sage: 3, one ability per color): N mana of that color held for creature spells
    /// (`Game::creature_color_mana`); it pays that color's pips, hybrid pips with it, and generic.
    AddCreatureSpellMana(u8, crate::Color),
    /// Exile the source; return it to the battlefield under its owner's control at the beginning
    /// of the next end step (Argent Sphinx), as `Flicker`.
    FlickerSelf,
    /// Increment (Topiary Lecturer): if the mana spent on the spell in `extra` is greater than the
    /// source's power or toughness, put a +1/+1 counter on the source.
    IncrementSelf,
    /// Will, Scion of Peace: white and/or blue spells you cast this turn cost {X} less, X the life
    /// you've gained this turn (`Game::wu_discount_turn`).
    WhiteBlueSpellsCostLessLifeGainedThisTurn,
    /// High Tide: until end of turn, each Island tapped for mana adds an additional {U}
    /// (`Game::high_tide`, counted per resolution).
    IslandsAddExtraBlueThisTurn,
    /// Replicate (CR 702.56): copy the source spell once for each time its replicate cost was paid
    /// (scripted as `ManaExt::multikicker`, cast with `Action::CastX`; `Game::times_kicked`). The
    /// copies keep the spell's targets (as `CopySourceSpell`).
    CopySourceSpellPerReplicate,
    /// Casualty: copy the source spell once if a creature was sacrificed as it was cast (its
    /// snapshot's `extra`). The copy keeps the spell's targets (as `CopySourceSpell`).
    CopySourceSpellIfCasualty,
    /// Rain of Riches: stop unless the spell in `extra` was paid for with Treasure mana and is the
    /// first such spell this turn for the source (`Game::treasure_spell_turn`).
    StopUnlessFirstTreasureSpellThisTurn,
    /// The creature in `slot` (the source, with `None`) gains protection from card type `kind`
    /// until end of turn (`Decision::ChooseCardType`'s order: 0 artifact, 1 creature, 2
    /// enchantment, 3 instant, 4 land, 5 planeswalker, 6 sorcery), in
    /// `Game::type_protection_grants` (Seasoned Dungeoneer: "gains protection from creatures",
    /// `kind: 1`).
    ProtectionFromCardTypeEot {
        slot: Option<u8>,
        kind: u8,
    },
    /// The creature in `slot` (the source, with `None`) gains protection from the card type of
    /// your choice until end of turn, as `Decision::ProtectionCardType` (Pippin, Guard of the
    /// Citadel).
    ProtectionChosenCardTypeEot(Option<u8>),
    /// Put a slime counter (`Object::slime`) on each creature you don't control (Toxrill, the
    /// Corrosive's end step trigger).
    SlimeCounterOnEachCreatureYouDontControl,
    /// Adapt `n` (CR 701.46): if the source has no +1/+1 counters on it, put `n` on it (Basking
    /// Broodscale).
    AdaptSelf(i32),
    /// Exile the graveyard card in `slot`; until the end of your next turn, you may play it
    /// (Moonstone, Harsh Mistress: the discarded card).
    ExileGraveyardCardPlayableUntilYourNextTurn(u8),
    /// Put +1/+1 counters equal to the trigger's amount on the source (The Ozolith: the counters
    /// the creature that left had, `When::CreatureYouControlLeavesBattlefield`'s amount).
    CountersSelfAmount,
    /// Move all +1/+1 counters from the source onto the creature in `slot` (The Ozolith).
    MoveAllCountersFromSourceTo(u8),
    /// Mana Drain: counter the spell in `slot`; at the beginning of your next main phase, add {C}
    /// equal to its mana value (`Game::next_main_colorless`).
    CounterThenColorlessAtYourNextMain(u8),
    /// Beza, the Bounding Spring: a `treasure` token if an opponent controls more lands than you;
    /// gain 4 life if an opponent has more life; two `fish` tokens if an opponent controls more
    /// creatures; draw a card if an opponent has more cards in hand (each checked as it resolves).
    BezaCatchUp {
        treasure: usize,
        fish: usize,
    },
    /// Rose Room Treasurer: a `treasure` token the first and second time this resolves this turn
    /// (`Object::resolved_this_turn`); otherwise you may pay {X} and the source deals X damage to
    /// the target in `slot` (`Decision::PayXDamage`).
    TreasureTwiceThenPayXDamage {
        treasure: usize,
        slot: u8,
    },
    /// Return the source from your graveyard to the battlefield (untapped; Forsaken Miner).
    ReturnSelfFromGraveyard,
    /// The creature in `extra` fights the source (Grothama, All-Devouring's granted "you may have
    /// it fight Grothama"); no damage if either has left the battlefield (CR 701.12b).
    ExtraFightsSource,
    /// "Each player draws cards equal to the amount of damage dealt to [the source] this turn by
    /// sources they controlled" (Grothama), from `Object::damage_by`; you first.
    EachPlayerDrawsDamageDealtToSourceThisTurn,
    /// "When you next cast an instant or sorcery spell this turn": the source's trigger number `n`
    /// triggers then, with that spell in `extra` (Ral, Storm Conduit's -2), in
    /// `Game::copy_next_instant_sorcery`.
    CopyNextInstantOrSorceryThisTurn(usize),
    /// Put a +1/+1 counter on the creature in `slot`; if this is the second time this ability has
    /// resolved this turn, double the +1/+1 counters on it instead (Scythecat Cub; counted per
    /// source, each turn, in `Object::resolved_this_turn`).
    CounterOrDoubleOnSecondResolution(u8),
    /// Count this resolution (`Object::resolved_this_turn`) and stop here unless it's the `n`th this
    /// turn (Sephiroth, Fabled SOLDIER: "If this is the fourth time this ability has resolved this
    /// turn, ...").
    StopUnlessNthResolutionThisTurn(u32),
    /// Reveal cards from the top of your library until a creature card; put it onto the
    /// battlefield and the rest on the bottom in a random order (Atla Palani, Nest Tender).
    RevealUntilCreatureOntoBattlefield,
    /// "Sacrifice a [subtype]": you pick one you control (`Decision::SacrificeOfSubtype`; Palani's
    /// Hatcher: an Egg); nothing happens if you control none.
    SacrificeYourSubtype(&'static str),
    /// Put kind counters (`Object::kind_counters`) equal to the trigger's amount on the source
    /// (Simic Ascendancy's growth counters).
    KindCountersSelfAmount,
    /// Put the creature card in `slot` from a graveyard onto the battlefield under its owner's
    /// control (Kenrith, the Returned King).
    ReanimateUnderOwner(u8),
    /// `who` discards `n` cards at random (the game's seeded RNG; Gamble).
    DiscardAtRandom {
        who: Who,
        n: u8,
    },
    /// Each player discards their hand, then draws `n` cards (Wheel of Fortune: 7); you first.
    EachPlayerDiscardsHandThenDraws(u8),
    /// The creature in `slot` gets +X/+X and gains `keywords` until end of turn, X the spell's X
    /// (Tyvar's Stand).
    PumpXXAndGrant {
        slot: u8,
        keywords: crate::Keywords,
    },
    /// Thassa's Oracle: look at the top X cards of your library, X your devotion to blue; put up to
    /// one of them on top and the rest on the bottom in a random order (`Decision::LookPick`). If X
    /// is at least the number of cards in your library (counted as it resolves), you win the game.
    LookTopDevotionToBlueWinIfAtLeastLibrary,
    /// "You may sacrifice a land. If you do, ...": `Decision::MaySacrificeLand`; the rest only if
    /// one is sacrificed (Springbloom Druid).
    MaySacrificeLand,
    /// "You may sacrifice an artifact or creature. If you do, ...":
    /// `Decision::MaySacrificeArtifactOrCreature`; the rest only if one is sacrificed (Midgar's
    /// Reactor Raid).
    MaySacrificeArtifactOrCreature,
    /// Demonic Consultation: choose a card name (`Decision::NameCardInLibrary`), exile the top six
    /// cards of your library, then reveal cards until one with that name; put it into your hand and
    /// exile the other revealed cards.
    DemonicConsultation,
    /// Discard a card (`Decision::DiscardMayCastFree`); if the source has `n` or more of its own
    /// kind of counter (`Object::kind_counters`), you may cast the discarded card without paying
    /// its mana cost (Malcolm, Alluring Scoundrel: chorus counters, 4).
    DiscardThenMayCastFreeIfKindCounters(u8),
    /// Exile the top `n` cards of your library; you may cast those of `color` this turn
    /// (Chandra, Dressed to Kill: 1 for the +1, 5 for the -7, red).
    ExileTopCastColorThisTurn {
        n: u8,
        color: crate::Color,
    },
    /// Nissa, Ascended Animist's +1: create the `def` token (printed 0/0) with base power and
    /// toughness X/X, X the source's loyalty as it resolves.
    CreateTokenXxSourceLoyalty {
        def: usize,
    },
    /// Creatures you control get +1/+1 for each permanent you control with subtype `sub` and gain
    /// `keywords` until end of turn (Nissa, Ascended Animist's −7: Forests, trample).
    PumpYourCreaturesPerSubtype {
        sub: &'static str,
        keywords: crate::Keywords,
    },
    /// Wash Away: counter the spell in `slot` if it wasn't cast from its owner's hand, or any
    /// spell if this was cast for its cleave cost (the item's `alt`).
    CounterIfNotFromHandUnlessCleaved(u8),
    /// "You gain 1 life for each creature you control." (Elspeth Tirel's +2)
    GainLifePerCreatureYouControl,
    /// "Destroy all other permanents except for lands and tokens." (Elspeth Tirel's −5)
    DestroyAllOtherPermanentsExceptLandsAndTokens,
    /// "exile that card with a dream counter on it instead of putting it into your graveyard as it
    /// resolves" (Goliath Daydreamer), for the spell in the trigger's `extra` if it was cast from
    /// your hand (`Game::dream_marked`, `Game::dream_counters`).
    DreamExileExtraIfCastFromHand,
    /// "You may cast a spell from among cards you own in exile with dream counters on them without
    /// paying its mana cost." (Goliath Daydreamer): a one-spell free-cast window.
    MayCastDreamCardFree,
    /// The creature in `slot` becomes a Treasure artifact with "{T}, Sacrifice this artifact: Add
    /// one mana of any color" and loses all other card types and abilities, for as long as it
    /// stays (Vraska, Betrayal's Sting's -2; `TypeChange::treasure_form`).
    BecomeTreasure(u8),
    /// "If target player has fewer than `n` poison counters, they get a number of poison counters
    /// equal to the difference." (Vraska, Betrayal's Sting's -9: 9)
    TargetPlayerPoisonUpTo {
        slot: u8,
        n: i32,
    },
    /// "Choose a counter on target permanent. Put an additional counter of that kind on that
    /// permanent." (Ichormoon Gauntlet): the permanent in `slot`; with more than one kind,
    /// `Decision::ChooseCounterKind`.
    AddCounterOfChosenKind(u8),
    /// The creature in `slot` gets +`power`/+`toughness` until end of turn if it has `subtype`
    /// (Goatnap: a Goat, +3/+0).
    PumpIfSubtype {
        slot: u8,
        subtype: &'static str,
        power: i32,
        toughness: i32,
    },
    /// "You may put a creature card with mana value X or less from your hand onto the battlefield
    /// tapped and attacking, where X is the number of attacking creatures you control." (Kinscaer
    /// Sentry), as `Decision::CreatureFromHandAttackingMaxMv`.
    CreatureFromHandAttackingMvAtMostAttackers,
    /// Return the creature card in `slot` from your graveyard to the battlefield tapped and
    /// attacking (Alesha, Who Smiles at Death).
    ReturnSlotToBattlefieldAttacking(u8),
    /// The source becomes a `power`/`toughness` creature with `subtypes` in addition to its other
    /// types, for as long as it stays (Ride the Shoopuf: a 7/7 Beast).
    SourceBecomesCreature {
        power: i32,
        toughness: i32,
        subtypes: &'static [&'static str],
    },
    /// "You may put a permanent card with equal or lesser mana value from your hand onto the
    /// battlefield" (Kodama of the East Tree): the entering permanent is the item's `extra`; nothing
    /// if Kodama put it there (`Object::put_by_kodama`). As `Decision::PermanentFromHandMaxMv`.
    MayPutPermanentFromHandMvAtMostExtra,
    /// Return the nonland permanent in `slot` to its owner's hand, then that player exiles a card
    /// from their hand (Ashiok, Nightmare Muse's -3), as `Decision::ExileCardFromHand`.
    BounceThenOwnerExilesFromHand(u8),
    /// Sorcerer Class, level 3: the spell in `extra` deals damage to each opponent equal to the
    /// number of instant and sorcery spells you've cast this turn (`Game::instants_sorceries_cast`).
    ExtraDamagesEachOpponentInstantsSorceriesThisTurn,
    /// Roaring Earth's channel: X +1/+1 counters (the item's X) on the land in `slot`, and it
    /// becomes a 0/0 creature with `subtype` and haste for good (still a land), as `Awaken`.
    AwakenX {
        slot: u8,
        subtype: &'static str,
    },
    /// The creature in `slot` can't be blocked this turn by creatures the chosen player controls,
    /// the chosen player one with the most life or tied (The Black Gate). One opponent: only the
    /// other player's creatures can block it, so it gains unblockable when that player has the
    /// most life or is tied (a tie's choice is that player; the other choice does nothing).
    GrantUnblockableIfBlockersMostLife(u8),
    /// The creature in `slot` connives X, X the number of creatures that died this turn
    /// (Spymaster's Vault), as `Decision::ConniveDiscard`.
    ConniveDiedThisTurn(u8),
    /// "Triple the power and toughness of" the creature in `slot` until end of turn (Tifa's Limit
    /// Break): +2X/+2Y.
    TriplePowerToughness(u8),
    /// Discard a card at random (the game's seeded rng); if it's an artifact card, the source deals
    /// `n` damage to each opponent (Reckless Handling: 2).
    DiscardRandomIfArtifactDamageEachOpponent(i32),
    /// Each player, starting with the active player, sacrifices a creature or planeswalker of their
    /// choice (Demon's Disciple), as `Decision::EachSacrificesCreatureOrPlaneswalker`.
    EachPlayerSacrificesCreatureOrPlaneswalker,
    /// Copy the spell in the trigger's `extra` (you control the copy, and may choose new targets;
    /// a permanent spell's copy becomes a token) (Jin-Gitaxias, Progress Tyrant).
    CopyExtraSpell,
    /// "Your opponents can't cast spells this turn." (Silence), `Game::no_more_spells_turn`.
    OpponentsCantCastThisTurn,
    /// "Target creature you control deals damage equal to its power to target creature you don't
    /// control. If the creature you control has trample, excess damage is dealt to that creature's
    /// controller instead." (Ram Through)
    BiteTrampleExcess {
        from: u8,
        to: u8,
    },
    /// Until end of turn, the creature in `slot` (each creature you control, with `None`: overload)
    /// becomes `colors` with `subtype` and base power and toughness `power`/`toughness` (Scale Up: a
    /// green Wurm 6/4).
    BecomeBaseEot {
        slot: Option<u8>,
        power: i32,
        toughness: i32,
        colors: [bool; 5],
        subtype: &'static [&'static str],
    },
    /// Sacrifice `n` lands of your choice (Roiling Regrowth, Planar Engineering), as
    /// `Decision::SacrificeLands`.
    SacrificeLands(u8),
    /// Search for up to `n` cards (`more` instead if you control a creature with power `power` or
    /// greater) (Entish Restoration).
    SearchMoreIfControlPower {
        what: SearchFor,
        to: SearchTo,
        n: u8,
        more: u8,
        power: i32,
    },
    /// Ad Nauseam: reveal the top card, put it into your hand, lose life equal to its mana value;
    /// you may repeat (`Decision::AdNauseamAgain`).
    AdNauseam,
    /// "Each opponent sacrifices a creature or planeswalker with the greatest mana value among
    /// creatures and planeswalkers they control." (Flare of Malice), as
    /// `Decision::SacrificeGreatestMv` among the tied.
    OpponentSacrificesGreatestMvCreatureOrPlaneswalker,
    /// Rev, Tithe Extractor: exile the top card of the opponent's library face down
    /// (`Game::face_down_exiled`); you may cast it for as long as it remains exiled (a land can't be
    /// cast, so a land stays there).
    ExileTopOfOpponentFaceDownCastable,
    /// Ashiok, Nightmare Muse's −7: you may cast up to `n` spells from among face-up cards your
    /// opponents own in exile without paying their mana costs (`Game::free_casts_max`).
    CastFaceUpOpponentExiledFreeUpTo(u8),
    /// "Each opponent exiles the top `n` cards of their library." (Ashiok's Nightmare token: 2)
    EachOpponentExilesTop(u8),
    /// Create `n` `def` tokens tapped (Alchemist's Talent: two tapped Treasures).
    /// Imprint (Chrome Mox): you may exile a nonartifact, nonland card from your hand, as
    /// `Decision::ImprintNonartifactNonland`; it's the source's `hideaway`.
    ImprintNonartifactNonlandFromHand,
    /// "Add N mana of any one color." (Lion's Eye Diamond: 3), as `Decision::ManaOfOneColor`.
    AddManaOneColor(u8),
    /// Cumulative upkeep—Add {R} (Braid of Fire): an age counter, then add {R} for each age counter
    /// or sacrifice it, as `Decision::UpkeepAddManaOrSacrifice`.
    CumulativeUpkeepAddMana(crate::Color),
    CreateTokensTapped {
        def: usize,
        n: u8,
    },
    /// The source deals damage equal to the mana value of the spell in the trigger's `extra` to each
    /// opponent (Alchemist's Talent, level 3).
    DamageEachOpponentCastSpellManaValue,
    /// A second hideaway (Evercoat Ursine's "Hideaway 3, hideaway 3"): the source's current hideaway
    /// card is kept in `Game::hideaway_more`, then Hideaway `n` again.
    HideawayAnother(u8),
    /// "you may play one of them without paying its mana cost" (Evercoat Ursine): a one-spell
    /// free-cast window over the cards hidden away with the source. A land among them can't be
    /// played this way (free-cast windows are spells only).
    MayCastOneHideawayFree,
    /// Put `n` +1/+1 counters on the equipped (or enchanted) creature, or `n_if` if it has
    /// `subtype` (Blade of the Bloodchief: 1, two for a Vampire).
    CountersOnAttachedBySubtype {
        n: i32,
        subtype: &'static str,
        n_if: i32,
    },
    /// "Counter target spell unless its controller pays {X}, where X is this creature's power"
    /// (Mausoleum Wanderer): the source's power, or its last-known power if it was sacrificed as
    /// the cost. Asked as `Decision::PayOrCountered`.
    CounterUnlessPaysSourcePower(u8),
    /// Destroy all creatures with this subtype (Crux of Fate: Dragon); the other mode is
    /// `DestroyAllCreaturesExceptSubtype`.
    DestroyAllCreaturesWithSubtype(&'static str),
    /// Exile all permanents (Apocalypse).
    ExileAllPermanents,
    /// You discard your hand (Apocalypse).
    YouDiscardHand,
    /// Gain control of all permanents with this subtype, then untap all of them (Karrthus, Tyrant of
    /// Jund: Dragons).
    GainControlAllSubtypeThenUntap(&'static str),
    /// Vaevictis Asmadi, the Dire: the controller of each permanent in target slots `0..n` sacrifices
    /// it; each player who sacrificed a permanent this way reveals the top card of their library and
    /// puts it onto the battlefield if it's a permanent card.
    SacrificeTargetsRevealTopPermanent(u8),
    /// Put the source onto the battlefield from the command zone (Derevi); it isn't cast.
    PutSourceOntoBattlefieldFromCommand,
    /// Gluttonous Hellkite's cast trigger: "each player sacrifices X creatures" (X of the spell
    /// that is the source, from its cast snapshot), starting with the active player, as
    /// `Decision::EachSacrificesXCreatures`; the spell then "enters with `n` +1/+1 counters on it
    /// for each creature sacrificed this way" (`Game::sacrifice_enter_counters`).
    EachPlayerSacrificesXCreaturesCountersPer(i32),
    /// "Until your next turn, instant and sorcery spells you cast cost {N} less to cast." (Ral,
    /// Leyline Prodigy's +1: 1), kept in `Game::instant_sorcery_discount_until`.
    InstantSorceryDiscountUntilYourNextTurn(u8),
    /// "Choose a color. Add an amount of mana of that color equal to the number of creatures you
    /// control of the chosen type." (Three Tree City: the source's `chosen_type`), as
    /// `Decision::ManaOfOneColor`.
    AddManaOneColorPerChosenType,
    /// "You may blight `n`. If you do, ..." (Scuzzback Scrounger): `Decision::BlightCreature` picks a
    /// creature you control for `n` -1/-1 counters, or `No` skips the rest (as does controlling none).
    MayBlightThen(u8),
    /// "Add N mana of this color. Spend this mana only to cast creature spells or activate
    /// abilities of creatures." (Castle Garenbrig: six {G}): held in
    /// `Game::creature_ability_color_mana`, it pays as Somberwald Sage's mana does, for a creature
    /// spell or an ability whose source is a creature.
    AddCreatureSpellOrAbilityMana(u8, crate::Color),
    /// The source Case becomes solved (CR 719.3): its "To solve" trigger. Stored as level 2 of
    /// `Object::class_level` (a Case is never a Class), read by `Condition::CaseSolved`.
    SolveCase,
    /// "When that creature dies this turn, ..." (End-Blaze Epiphany): the creature in `slot`, as
    /// this object (`Game::delayed_slot_dies`); the source's trigger number `trigger` fires once,
    /// with the power it died with as the amount.
    DelayedWhenSlotDiesThisTurn {
        slot: u8,
        trigger: usize,
    },
    /// Exile the top N cards of your library (N the trigger's amount), then choose one of them
    /// (`Decision::ChooseExiledToPlay`); until the end of your next turn, you may play it
    /// (End-Blaze Epiphany).
    ExileTopAmountChooseOnePlayableUntilYourNextTurn,
    /// Create `n` `def` tokens that are tapped and attacking (CR 506.3a), not sacrificed later
    /// (Adeline, Resplendent Cathar: one for each opponent).
    CreateTokensTappedAndAttacking {
        def: usize,
        n: u8,
    },
    /// Return the card in `slot` (in a graveyard or exile) to the battlefield under its owner's
    /// control at the beginning of the next end step (`Game::delayed_returns`; Lifeline).
    ReturnSlotAtNextEndStep(u8),
    /// Kindred Summons: choose a creature type (`Decision::KindredSummonsType`), then reveal from
    /// the top until X creature cards of it, X the creatures you control of that type; those go onto
    /// the battlefield, the rest are shuffled in.
    KindredSummons,
    /// "Permanents your opponents control lose hexproof and indestructible until end of turn."
    /// (Shadowspear), as `Game::lose_hexproof_indestructible_turn`.
    OpponentsPermanentsLoseHexproofIndestructibleEot,
    /// "Sacrifice X lands. For each land sacrificed this way, draw a card." (Nahiri's
    /// Lithoforming; X the spell's X), as `Decision::SacrificeLandsDraw`: the cards are drawn once
    /// all the lands are sacrificed.
    SacrificeXLandsDrawEach,
    /// "You may play X additional lands this turn." (Nahiri's Lithoforming; X the spell's X)
    ExtraLandsThisTurnX,
    /// "Exile all nonland permanents that aren't legendary." (Urza's Ruinous Blast)
    ExileAllNonlandNonlegendary,
    /// "For each token you control, create a `def` token" (Cadira, Caller of the Small), counted
    /// as it resolves.
    CreateTokensPerTokenYouControl {
        def: usize,
    },
    /// Create a tapped `def` token for each artifact the opponent controls (Smaug, Wicked Worm's
    /// Treasures; one opponent).
    CreateTappedTokensPerOpponentArtifact {
        def: usize,
    },
    /// The controller of the permanent in the item's `extra` may tap it
    /// (`Decision::MayTapElseOpponentToken`); if they don't, you create a `def` token
    /// (Charismatic Conqueror).
    ExtrasControllerMayTapElseToken {
        def: usize,
    },
    /// "You may pay X life" with X the trigger's amount (`Decision::MayPayLife`); the rest only if
    /// paid (G'raha Tia).
    MayPayLifeAmount,
    /// "Do this only once each turn": stop if the source's ability has done it this turn
    /// (`Game::done_once_turn`), checked before the choice.
    StopIfDoneThisTurn,
    /// Records that the source's ability did it this turn (after the payment).
    MarkDoneThisTurn,
    /// The controller of the creature in the item's `extra` (one that died, a token included) may
    /// draw a card (`Decision::MayDrawCard`; Fecundity).
    ExtrasControllerMayDraw,
    /// Discover N (CR 701.57): exile from the top until a nonland card with mana value N or less; you
    /// may cast it without paying its mana cost (the free-cast window), or else it goes to your hand;
    /// the rest go to the bottom in a random order.
    Discover(u32),
    /// Discover X, X the source's toughness (last known information if it left: Dinosaur Egg's
    /// "When this creature dies, you may discover X, where X is its toughness").
    DiscoverSourceToughness,
    /// "Each opponent may sacrifice a nontoken creature of their choice. Each opponent who doesn't
    /// loses `per` life for each instant and sorcery card in your graveyard." (Fandaniel), as
    /// `Decision::SacrificeNontokenCreatureOrLoseLife`; with no nontoken creature, they just lose it.
    OpponentMaySacrificeNontokenCreatureElseLose {
        per: i32,
    },
    /// The source deals damage equal to the mana value of the spell in the item's `extra` (X
    /// included while it's on the stack) to the target in `slot` (Passionate Archaeologist).
    DamageEqualExtrasManaValue(u8),
    /// "Create a [token] for each creature you control." (The Battle of Bywater: Food)
    CreateTokensPerCreatureYouControl {
        def: usize,
    },
    /// Reckless Endeavor: "Roll two d`sides` and choose one result. [This] deals damage equal to
    /// that result to each creature. Then create a number of [tokens] equal to the other result."
    /// The choice is `Decision::ChooseDamageRoll` (not asked when the two results are equal).
    RollTwoDiceDamageEachCreatureAndTokens {
        sides: u32,
        def: usize,
    },
    /// "[Subtype]s you control get +P/+T until end of turn." (Lathliss, Dragon Queen: Dragons +1/+0)
    PumpYourSubtypeEot {
        sub: &'static str,
        power: i32,
        toughness: i32,
    },
    /// Stop here unless an opponent has the most life or is tied for it (dethrone, CR 702.105; one
    /// opponent: their life is at least yours).
    StopUnlessOpponentHasMostLife,
    /// "You may put a permanent card with mana value less than or equal to that damage from your
    /// hand onto the battlefield" (Broodcaller Scourge): the limit is the item's `amount`, and
    /// nothing happens when it's 0 or less. As `Decision::PermanentFromHandMvAtMost`.
    MayPutPermanentFromHandMvAtMostAmount,
    /// Draw `n` cards if an opponent has cast a spell of one of `colors` this turn (Veil of Summer:
    /// blue or black), from `Game::color_cast_turn`.
    DrawIfOpponentCastColorThisTurn {
        colors: [bool; 5],
        n: u8,
    },
    /// "Spells you control can't be countered this turn." (Veil of Summer): spells already on the
    /// stack too (`Game::spells_uncounterable_turn`).
    YourSpellsUncounterableEot,
    /// "You and permanents you control gain hexproof from [colors] until end of turn." (Veil of
    /// Summer): the permanents are the ones you control as it resolves (CR 611.2c).
    YouAndYourPermanentsHexproofFromColorsEot([bool; 5]),
    /// "Until end of turn, each [sub] creature you control has base power and toughness P/T and
    /// becomes [subtypes] in addition to its other creature types." (Allosaurus Shepherd: Elves,
    /// 5/5 Dinosaurs)
    YourSubtypeBecomeBaseEot {
        sub: &'static str,
        power: i32,
        toughness: i32,
        subtypes: &'static [&'static str],
    },
    /// "Search your library and/or graveyard for a creature card with mana value X or less and put
    /// it onto the battlefield. If you search your library this way, shuffle." (Finale of
    /// Devastation): one `Decision::LookPick` over both zones, after the library is shuffled.
    CreatureFromLibraryOrGraveyardMvAtMostX,
    /// Creatures `who` controls get +X/+X until end of turn, X the spell's X (Finale of Devastation).
    PumpAllX {
        who: Who,
    },
    /// "Shuffle your library, then exile the top card. Until end of turn, you may play that card
    /// without paying its mana cost." (Urza, Lord High Artificer)
    ShuffleExileTopPlayFreeThisTurn,
    /// The player in target slot `n` sacrifices a creature or planeswalker of their choice (Archon
    /// of Cruelty), as `Decision::EachSacrificesCreatureOrPlaneswalker` with no next player.
    TargetPlayerSacrificesCreatureOrPlaneswalker(u8),
    /// "Each opponent who lost life this turn sacrifices a creature with the greatest power among
    /// creatures they control." (Papalymo Totolymo): `SacrificeGreatestPower` for those opponents
    /// (a tie is the sacrificing player's `Decision::SacrificeOneOf`).
    OpponentsWhoLostLifeSacrificeGreatestPower,
    /// "Spells you control can't be countered by [colors] spells this turn." (Autumn's Veil: blue
    /// and black), as `Game::spells_uncounterable_by_colors`: checked against the spell resolving
    /// the counter.
    YourSpellsUncounterableByColorsEot([bool; 5]),
    /// "Creatures you control can't be the targets of [colors] spells this turn." (Autumn's Veil),
    /// as `Game::creatures_untargetable_by_color_spells`: any creature you control this turn, and
    /// any player's spells.
    YourCreaturesUntargetableByColorSpellsEot([bool; 5]),
    /// "Cumulative upkeep—Gain control of a land you don't control." (Herald of Leshrac): an age
    /// counter, then `Decision::UpkeepGainLandsOrSacrifice` picks one land you don't control per age
    /// counter (for good), or `No` sacrifices the source.
    CumulativeUpkeepGainLand,
    /// "Each player gains control of each land they own that you control." (Herald of Leshrac,
    /// leaving the battlefield): "you" is the item's controller.
    OwnersRegainLandsYouControl,
    /// "Exile the top `n` cards of your library. You may cast instant and sorcery spells from among
    /// them this turn without paying their mana costs." (Ral, Leyline Prodigy's -8: 8)
    ExileTopCastInstantsSorceriesFreeThisTurn(u8),
    /// "Draw a card if you control a [color] permanent other than [the source]." (Ral, Leyline
    /// Prodigy's -2: blue)
    DrawIfControlAnotherOfColor(crate::Color),
    /// The source gains infect until end of turn (Inkmoth Nexus, as it becomes a creature).
    SourceGainsInfectUntilEot,
    /// "Move a counter from target permanent you control onto a second target permanent." (Nesting
    /// Grounds): one counter from the permanent in `from` onto the one in `to`; with more than one
    /// kind on it, `Decision::MoveCounterKind` picks which.
    MoveCounterBetweenTargets {
        from: u8,
        to: u8,
    },
    /// "Add X mana in any combination of colors, where X is the total power of attacking creatures.
    /// Spend this mana only to cast spells. Until end of turn, you don't lose this mana as steps
    /// and phases end." (Klauth, Unrivaled Ancient): held in `Game::spell_mana_eot` as any-color
    /// mana, its colors fixed as it's spent.
    AddSpellManaUntilEotPerAttackingPower,
    /// "Each player may pay any amount of mana. Then each player creates a number of [`def`]
    /// tokens equal to the amount of mana they paid this way." (Liege of the Hollows: Squirrels),
    /// as `Decision::PayAnyAmountForTokens`, starting with the active player.
    EachPlayerMayPayAnyManaForTokens {
        def: usize,
    },
    /// "Lands you control enter tapped this turn." (Nahiri's Lithoforming), as
    /// `Game::lands_enter_tapped_turn`.
    YourLandsEnterTappedThisTurn,
    /// Create a `def` token for each token you created this turn (`Game::tokens_created_count`,
    /// counted as it resolves: Thalisse, Reverent Medium's end step Spirits).
    CreateTokensPerTokenCreatedThisTurn {
        def: usize,
    },
    /// A Siege's defeat (CR 310): exile the source, then its controller may cast it transformed
    /// without paying its mana cost (a one-card free-cast window, `Pending::FreeCast`).
    ExileSelfCastTransformed,
    /// "Search your library, graveyard, and/or outside the game for an instant or sorcery card you
    /// own, reveal it, and put it into your hand. If you search your library this way, shuffle."
    /// (Invasion of Arcavios; nothing is outside the game here), as
    /// `Decision::SearchLibraryOrGraveyardInstantOrSorcery`.
    SearchLibraryOrGraveyardInstantOrSorcery,
    /// "An opponent gains control of this artifact." (Wishclaw Talisman): the source, if you control
    /// it, passes to the opponent for good.
    OpponentGainsControlOfSource,
    /// "You become the monarch." (CR 724; `Game::monarch`)
    BecomeMonarch,
    /// "Whenever one or more creatures you control deal combat damage to one or more players this
    /// turn, you become the monarch." (Forth Eorlingas!; `Game::monarch_on_combat_damage`)
    BecomeMonarchOnCombatDamageThisTurn,
    /// Create a `monarch` token if you're the monarch, a `other` token otherwise (Court of Grace:
    /// "If you're the monarch, create a 4/4 white Angel ... instead").
    CreateTokenIfMonarchElse {
        monarch: usize,
        other: usize,
    },
    /// "Each nonland permanent you control becomes a copy of" the permanent in `slot`, for good
    /// (Mirrorform).
    YourNonlandPermanentsBecomeCopyOf(u8),
    /// Sanar, Innovative First-Year's vivid trigger: reveal from the top until X nonland cards (X the
    /// colors among your permanents); for each of those colors you may exile a card of that color
    /// from among them (`Decision::{VividExile, VividColor}`); then shuffle; you may cast the exiled
    /// cards this turn.
    VividRevealExileByColor,
    /// Descendants' Path: reveal the top card of your library; if it's a creature card that shares a
    /// creature type with a creature you control, you may cast it free (a one-spell free-cast window
    /// over the library card); if you don't cast it, it goes to the bottom.
    RevealTopCastFreeIfSharesCreatureType,
    /// "For each of them, create a tapped token that's a copy of it." (Kambal, Profiteering Mayor):
    /// the tokens of the resolving trigger's batch (d2's `Game::token_batch`) still on the battlefield.
    TappedTokenCopiesOfBatch,
    /// "Then if you have the city's blessing, for each token you control that entered this turn,
    /// create a token that's a copy of it." (Ocelot Pride; "entered this turn" is `since_turn`)
    CopyTokensEnteredThisTurnIfBlessing,
    /// "search your library and/or graveyard for a non-Human creature card with mana value X or
    /// less and put it onto the battlefield. If you search your library this way, shuffle."
    /// (Invasion of Ikoria): X is the source permanent's X as cast; one `Decision::LookPick` over
    /// both zones, after the library is shuffled (as Finale of Devastation's).
    NonHumanCreatureFromLibraryOrGraveyardMvAtMostSourceX,
    /// "Create a token that's a copy of it, except the token isn't legendary." for the creature in
    /// `slot`, if it has `subtype` (Miirym, Sentinel Wyrm: a nontoken Dragon).
    TokenCopyOfSlotNonlegendaryIfSubtype {
        slot: u8,
        subtype: &'static str,
    },
    /// Exile the creature in `slot`, then return it under its owner's control; if it has `subtype`,
    /// put a +1/+1 counter on it (Essence Flux: a Spirit).
    BlinkSlotCounterIfSubtype {
        slot: u8,
        subtype: &'static str,
    },
    /// "For each creature token you control, create a token that's a copy of that creature." (Rhys
    /// the Redeemed)
    CopyEachCreatureTokenYouControl,
    /// Exile the top `n` cards of your library; you may play them this turn. If a land card was
    /// exiled this way, create a `land` token; if a nonland card was, a `nonland` token (Bonehoard
    /// Dracosaur: 2, a 3/1 Dinosaur, a Treasure).
    ExileTopPlayableThisTurnTokensByType {
        n: u8,
        land: usize,
        nonland: usize,
    },
    /// Ixhel, Scion of Atraxa (corrupted): if the opponent has three or more poison counters, they
    /// exile the top card of their library face down (`Game::face_down_exiled`); you may play it for
    /// as long as it remains exiled, spending mana as though it were any color (`any_color_mana`).
    CorruptedOpponentExilesTopFaceDownPlayable,
    /// "Each player chooses an artifact, a creature, an enchantment, and a planeswalker from among
    /// the nonland permanents they control, then sacrifices the rest. If {B}{R} was spent to cast
    /// this spell, you choose the permanents for each player instead." (Mythos of Snapdax: the
    /// extra pips by color, WUBRG), as `EachKeepsOneNonlandOfEachType`, or with
    /// `Decision::KeepNonlandOfTypeFor` when the spell's paying sources could have spent them
    /// (`Game::spent_could_include`).
    EachKeepsOneNonlandOfEachTypeYouChooseIfSpent([u8; 5]),
    /// Each opponent sacrifices one of their choice: `0` a nontoken creature, `1` a creature token,
    /// `2` a planeswalker (Sheoldred's Edict's modes), as `Decision::OpponentSacrificesOfKind`.
    OpponentSacrificesOfKind(u8),
    /// Vona's Hunger: ascend as it resolves (CR 702.131a: ten or more permanents, the city's
    /// blessing); then each opponent sacrifices a creature of their choice, or with the blessing,
    /// half the creatures they control rounded up (as `SacrificeCreatures`).
    AscendThenOpponentSacrificesCreatureOrHalf,
    /// "Defending player sacrifices a creature of their choice. If they do, you create a [def]
    /// token." (Gisa's Favorite Shovel: a Walker; one opponent): the token is made when they have a
    /// creature that can be sacrificed, then they sacrifice one (as `SacrificeCreatures`).
    OpponentSacrificesCreatureThenToken {
        def: usize,
    },
    /// Make an Example: the opponent separates the creatures they control into two piles
    /// (`Decision::CreaturePiles`), you choose one (`Decision::SacrificePile`), and they sacrifice
    /// the creatures in it.
    OpponentSeparatesCreaturesYouChoosePile,
    /// Malik, Grim Manipulator: "you and target opponent each secretly choose a creature that
    /// player controls. Then those choices are revealed, and that player sacrifices those
    /// creatures." The player in target slot `n` chooses first, then you
    /// (`Decision::SecretlyChooseCreature`); their choice isn't in your observation.
    EachChoosesCreatureTargetPlayerSacrifices(u8),
    /// "Exile cards from the top of your library until you exile cards with total mana value `n`
    /// or greater. You may cast any number of spells from among them without paying their mana
    /// costs." (Improvisation Capstone: 4), as a free-cast window after it resolves.
    ExileTopUntilTotalMvCastAnyFree(u8),
    /// "Target player creates a token that's a copy of target creature you control."
    /// (Echocasting Symposium): the player in target slot `player`, the creature in `slot`.
    TargetPlayerCreatesTokenCopyOf {
        player: u8,
        slot: u8,
    },
    /// A token copy of the creature in `slot` for you (doubled like any token), if it has `subtype`
    /// (`None`: any); with `nonlegendary`, "except it isn't legendary". The copies are the
    /// `last_created`, so `GrantCreated` and `SacrificeCreatedAtEnd` can follow (Kiki-Jiki,
    /// Necroduality, Quantum Misalignment).
    TokenCopyOfSlot {
        slot: u8,
        subtype: Option<&'static str>,
        nonlegendary: bool,
    },
    /// The player in `slot` puts all the cards from their graveyard on the bottom of their library in
    /// a random order (Endurance).
    PlayerGraveyardToBottomRandom(u8),
    /// "If you haven't added mana with this ability this turn, ... add X mana of any one color, where
    /// X is the number of [subtype] target opponent controls." (Carpet of Flowers: Island; 1v1, the
    /// opponent). Asked as `Decision::ManaOfOneColor`; adding mana counts the source's
    /// `Object::resolved_this_turn`, and a counted source adds none.
    AddManaOneColorPerOpponentSubtypeOnceEachTurn(&'static str),
    /// "Add N mana of any one color. Spend this mana only to cast spells with mana value M or
    /// greater." (Ashling, Rimebound: 2, 4), as `Decision::ManaOfOneColorForBigSpells`; held in
    /// `Game::big_spell_color_mana` (it empties with the pool as the step ends).
    AddManaOneColorForBigSpells {
        n: u8,
        min_mv: u8,
    },
    /// "Gift a tapped [token]": the opponent creates `def` tapped (the gift was promised: the spell
    /// was cast kicked), and "whenever you give a gift" triggers (Sazacap's Brew: a Fish).
    GiftTappedToken(usize),
    /// "Add {R} for each 1 life your opponents have lost this turn." (Neheb, the Eternal; 1v1: the
    /// opponent's `Game::life_lost_now`)
    AddRedPerOpponentLifeLostThisTurn,
    /// "Draw cards equal to the number of cards in your hand." (The Great Synthesis I), counted as
    /// it resolves.
    DrawPerCardInHand,
    /// "Return all non-[subtype] creatures to their owners' hands." (The Great Synthesis II:
    /// Phyrexian)
    BounceAllCreaturesExceptSubtype(&'static str),
    /// "You may cast any number of spells from your hand without paying their mana costs." (The
    /// Great Synthesis III): a free-cast window over the nonland cards in your hand
    /// (`Game::free_casts_from_hand`), open as the ability finishes resolving (CR 608.2g).
    MayCastAnyFromHandFree,
    /// "Copy that ability." (Rings of Brighthearth): the topmost ability on the stack from the
    /// source in `StackItem::extra`, if you control it; the copy goes on the stack after this
    /// ability finishes resolving, choosing new targets (`Game::pending_copies`).
    CopyExtraAbility,
    /// "Sacrifice a creature. If you can't, sacrifice this [permanent]." (Eldrazi Monument): the
    /// creature is the controller's choice (`Decision::SacrificeCreatures`).
    SacrificeCreatureElseSource,
    /// The creature in `slot` gets -X/-X until end of turn, X the ability's X (Grim Hireling).
    PumpMinusXMinusX(u8),
    /// Each creature you control with any of `keywords` (printed or granted) gets +P/+T until end
    /// of turn ("with flying, deathtouch, and/or lifelink": Henrika, Infernal Seer).
    PumpYoursWithAnyKeyword {
        keywords: crate::Keywords,
        power: i32,
        toughness: i32,
    },
    /// Stop here unless the source is on the battlefield transformed: the "If you do" after
    /// `ExileSelfReturn { transformed: true }` (Liliana, Heretical Healer).
    StopUnlessSourceTransformed,
    /// Return the card in `slot` (in a graveyard or exile) to the battlefield under the ability's
    /// controller's control at the beginning of the next end step (`Game::delayed_returns_yours`;
    /// Liliana, Defiant Necromancer's emblem).
    ReturnSlotAtNextEndStepUnderYourControl(u8),
    /// Gain control of the permanent in `slot` until the end of your next turn
    /// (`Game::control_until_your_next_turn`; Treasure Nabber).
    GainControlUntilEndOfYourNextTurn(u8),
    /// You draw a card for each card you've discarded this turn (`Game::discarded_turn`; Change of
    /// Fortune, after `YouDiscardHand`).
    DrawPerCardYouDiscardedThisTurn,
    /// Double the life total of the controller of the creature the source is attached to
    /// (Celestial Mantle: "double its controller's life total"; CR 107.1b: gain or lose the
    /// difference).
    DoubleLifeOfAttachedController,
    /// Reveal the top card of your library and put it into your hand; each opponent loses X life
    /// and you gain X life, X its mana value (Twilight Prophet).
    RevealTopToHandDrainManaValue,
    /// Emperor of Bones: put a creature card exiled with the source (`Game::exiled_with`) onto the
    /// battlefield under your control with a finality counter; it gains haste and is sacrificed at
    /// the beginning of the next end step. The player picks it
    /// (`Decision::ExiledWithToBattlefieldFinality`).
    ExiledWithSourceCreatureToBattlefieldFinality,
    /// Counter the triggering spell (the trigger's `extra`) if no mana was spent to cast it
    /// (`Object::mana_spent`; Lavinia, Azorius Renegade).
    CounterTriggeringSpellIfNoManaSpent,
    /// Chain of Vapor: return the permanent in slot `n` to its owner's hand; then its controller may
    /// sacrifice a land (`Decision::SacrificeLandToCopy`). If they do, they copy this spell and choose
    /// a new target for the copy (`Game::pending_copies`).
    BounceThenMaySacrificeLandToCopy(u8),
    /// Whirlwind Denial: "For each spell and ability your opponents control, counter it unless its
    /// controller pays {generic}": top of the stack down, one `Decision::PayOrCountered` each. Script
    /// it with `at` and `len` 0; it re-queues itself with the next item (`len`: how many opponent
    /// items there were when the last one was asked, so a countered one doesn't skip the next).
    CounterOpponentItemsUnlessPay {
        generic: u8,
        at: u8,
        len: u8,
    },
    /// Saw in Half: destroy the creature in slot `n`; if it dies this way, its controller creates two
    /// token copies of it with half its power and toughness, rounded up (`Object::copy_base_pt`).
    DestroyThenTwoHalfCopies(u8),
    /// Captivating Vampire: gain control of the creature in slot `n` for as long as it stays; it
    /// becomes these creature types in addition to its other types.
    GainControlBecomesSubtypes(u8, &'static [&'static str]),
    /// "Each creature deals N damage to its controller." (Rakdos Charm: 1)
    EachCreatureDealsDamageToItsController(u8),
    /// Exhume: "Each player puts a creature card from their graveyard onto the battlefield": you,
    /// then the opponent, each pick their own (`Decision::ExhumePick`); then they enter together.
    EachPlayerReturnsCreatureCard,
    /// Living Death: each player exiles all creature cards from their graveyard, then sacrifices all
    /// creatures they control, then puts all cards they exiled this way onto the battlefield.
    LivingDeath,
    /// "Draw a card for each Aura you control that's attached to a creature." (Sage's Reverie)
    DrawPerYourAuraAttachedToCreature,
    /// `who` sacrifices a nontoken enchantment of their choice (Vile Mutilator), as
    /// `Decision::SacrificeNontokenEnchantment` (automatic with one).
    SacrificeNontokenEnchantment(Who),
    /// `who` sacrifices a nontoken creature of their choice (Vile Mutilator), as
    /// `Decision::SacrificeNontokenCreatureEach` with no next player.
    SacrificeNontokenCreature(Who),
    /// Each player, you first, chooses a creature or planeswalker they control, then sacrifices
    /// the rest (Single Combat), as `Decision::KeepOne`.
    EachKeepsCreatureOrPlaneswalkerSacrificesRest,
    /// Players can't cast creature or planeswalker spells until the end of your next turn (Single
    /// Combat), in `Game::creature_walker_spells_locked_until`.
    NoCreatureOrPlaneswalkerSpellsThroughYourNextTurn,
    /// Each player, you first, chooses a nonland permanent they control; all other nonland
    /// permanents return to their owners' hands (Consuming Tide), as `Decision::KeepOne`.
    EachKeepsNonlandBouncesRest,
    /// You draw a card for each opponent with more cards in hand than you (Consuming Tide).
    DrawPerOpponentWithMoreCardsInHand,
    /// Search your library for up to `max` cards with different names (`exactly`: exactly `max`,
    /// none named like the source, or nothing; a "may"), as `Decision::SearchDifferentNames`; the
    /// opponent then chooses `picks` of them (`Decision::SplitFoundCards`). The chosen go to your
    /// hand if `picked_to_hand`, otherwise to your graveyard, the rest the other way; then shuffle
    /// (Gifts Ungiven: 4, 2, graveyard; Burning-Rune Demon: exactly 2, 1, hand).
    SearchDifferentNamesOpponentSplits {
        max: u8,
        exactly: bool,
        picks: u8,
        picked_to_hand: bool,
    },
    /// "Copy target spell. You may choose new targets for the copy." (See Double): the spell in
    /// `slot`, whoever controls it; you control the copy (CR 707.10), and a copy of a permanent
    /// spell becomes a token (CR 707.10f).
    CopyTargetSpell(u8),
    /// "Exile the top card of that player's library. Until end of turn, you may cast that card."
    /// (Ragavan; 1v1, the damaged player is the opponent): `Object::playable` this turn, with
    /// `playable_cast_only` (a land can't be played).
    ExileTopOfDamagedCastThisTurn,
    /// Add mana of this color equal to the mana value of the card in the item's `extra` (the
    /// activation's victim, with `Activated::victim_in_extra`) (Soldevi Adnate, Illuminor Szeras:
    /// "Add an amount of {B} equal to the sacrificed creature's mana value").
    AddManaExtraMv(crate::Color),
    /// Imprint (Extraplanar Lens): exile the permanent in `slot`; it's the source's linked card
    /// (`Object::hideaway`).
    ExileTargetImprint(u8),
    /// Yawgmoth's Will: "Until end of turn, you may play lands and cast spells from your graveyard.
    /// If a card would be put into your graveyard from anywhere this turn, exile that card
    /// instead." Sets `Game::yawgmoth_turn`.
    PlayFromYourGraveyardThisTurn,
    /// "When [this] enters, sacrifice it unless it escaped." (Uro, Titan of Nature's Wrath; see
    /// `Game::entered_escaped`)
    SacrificeSourceUnlessEscaped,
    /// Madness's trigger (CR 702.35a): the source, exiled as it was discarded, may be cast for its
    /// madness cost (`ManaExt::madness`) in a one-card cast window; if it isn't, it's put into its
    /// owner's graveyard (the window's `free_casts_rest_to_graveyard`).
    MadnessCastWindow,
    /// "Gain control of all creatures target player controls." (Emrakul, the World Anew)
    GainControlAllCreaturesOfTarget(u8),
    /// "Sacrifice all creatures you control." (Emrakul, the World Anew)
    SacrificeAllCreaturesYouControl,
    /// "You may cast a spell with mana value X or less from your hand without paying its mana
    /// cost." (Electrodominance): `MayCastFromHandFree` with the item's X.
    MayCastFromHandFreeMvAtMostX,
    /// "Search your library for up to X basic land cards, where X is the number of colors among
    /// permanents you control. Reveal those cards, put them into your hand, then shuffle."
    /// (Prismatic Undercurrents' vivid)
    SearchBasicsToHandPerColorsAmongYours,
    /// The creature in `slot` deals damage equal to the trigger's amount to `who` (Saskia the
    /// Unyielding: "it deals that much damage to the chosen player"); it deals the damage even if
    /// it has left the battlefield (last known information, CR 608.2h).
    SlotDealsDamageAmountToPlayer {
        slot: u8,
        who: Who,
    },
    /// The controller of the object in `extra` sacrifices permanents of their choice equal to the
    /// trigger's amount (Phyrexian Obliterator, after `When::DealtDamage`: "that source's
    /// controller sacrifices that many permanents").
    ExtrasControllerSacrificesAmount,
    /// Each opponent may put a land card from their hand onto the battlefield; one who doesn't
    /// draws a card (Kynaios and Tiro of Meletis, after `MayPutLandFromHand` for you), as
    /// `Decision::LandFromHandElseDraw`.
    OpponentMayPutLandElseDraws,
    /// The player in `slot` may search their library for `what` and put it `to` (`Decision::Search`,
    /// where `No` finds nothing), then shuffle (Pattern of Rebirth: "that creature's controller").
    SlotPlayerSearches {
        slot: u8,
        what: SearchFor,
        to: SearchTo,
    },
    /// Each opponent loses X life and you scry X, X the permanents you control with this subtype
    /// (The Scarab God: Zombies).
    OpponentsLoseAndScryPerYourSubtype(&'static str),
    /// Exile the graveyard card in `slot`; create a token that's a copy of it, except it's a 4/4
    /// black Zombie (its only creature type) (The Scarab God).
    ExileSlotTokenCopyBlackZombie4(u8),
    /// The source, now in a graveyard (its dies trigger), returns to its owner's hand at the
    /// beginning of the next end step (The Scarab God), through `Game::return_to_hand_at_end`.
    ReturnSelfFromGraveyardToHandAtNextEnd,
    /// Exile the creature in `slot`, then return it to the battlefield under its owner's control
    /// (Emiel the Blessed).
    BlinkSlotToOwner(u8),
    /// Put `n` +1/+1 counters on the creature in `slot`, or `subtype_n` instead if it has
    /// `subtype` (Emiel the Blessed: 1, or 2 on a Unicorn).
    CountersSlotMoreIfSubtype {
        slot: u8,
        n: i32,
        subtype: &'static str,
        subtype_n: i32,
    },
    /// A token copy of the creature card in `slot` (in a graveyard), except it's an artifact in
    /// addition (`Object::also_artifact`); the copies are the `last_created`, so `GrantCreated` and
    /// `SacrificeCreatedAtEnd` can follow (Feldon of the Third Path).
    TokenCopyOfGraveyardCardArtifact(u8),
    /// A token copy of the permanent in `slot`, only once each turn for the source
    /// (`Object::once_each_turn`; Ondu Spiritdancer: "Do this only once each turn").
    TokenCopyOfSlotOnceEachTurn(u8),
    /// Destroy all artifacts and enchantments; you gain `n` life for each permanent destroyed this
    /// way (Fracturing Gust: 2).
    DestroyAllArtifactsAndEnchantmentsGainPer(i32),
    /// "Destroy [the nonland permanent in `slot`]. Its controller creates a tapped [`def`] token."
    /// (Cityscape Leveler: a Powerstone). The token is made even if the permanent isn't destroyed
    /// (indestructible); nothing happens if the target is gone or no target was chosen.
    DestroyTargetControllerCreatesTappedToken {
        slot: u8,
        def: usize,
    },
    /// "put a +1/+1 counter on [the source]" if the trigger's amount (the mana spent on that spell)
    /// is still greater than the source's power (Liberator's intervening "if", CR 603.4).
    CounterSelfIfAmountAbovePower,
    /// "{T}: Return the exiled card to its owner's hand." (Ugin's Labyrinth): its imprinted card.
    ReturnImprintedToHand,
    /// Explore the Vastlands: each player, you first, looks at the top five cards of their library
    /// and may take a land card and/or an instant or sorcery card from among them into their hand
    /// (`Decision::ExploreVastlands`); the rest go on the bottom in a random order.
    EachPlayerTakesLandAndSpellFromTopFive,
    /// Forgotten Cellar: "you may cast spells from your graveyard this turn, and if a card would be
    /// put into your graveyard from anywhere this turn, exile it instead." (`Game::cellar_turn`)
    CastFromGraveyardAndExileInsteadThisTurn,
    /// The creature in `slot` gains protection from colorless or from the color of your choice
    /// until end of turn, as `Decision::ProtectionColorOrColorless` (Giver of Runes).
    ProtectionChosenColorOrColorlessEot(u8),
    /// "You may pay {cost} if this permanent is attached to a creature you control. If you do,
    /// create a token that's a copy of that creature. If you didn't create a token this way, create
    /// a `def` token." (Springheart Nantuko's landfall), as `Decision::MayPayCopyAttachedElseToken`.
    MayPayCopyAttachedElseToken {
        cost: crate::mana::ManaCost,
        def: usize,
    },
    /// "Until end of turn, this creature gains `keywords` and gets +X/+X, where X is that spell's
    /// mana value" (Skittering Cicada), the spell in the trigger's `extra`.
    PumpSelfByExtraMv(Keywords),
    /// The creature in `slot` has base power and toughness `power`/`toughness` until end of turn
    /// (layer 7b) (Flayer of Loyalties: 10/10).
    BasePtEot {
        slot: u8,
        power: i32,
        toughness: i32,
    },
    /// The creature in `slot` gets +X/+X or -X/-X until end of turn, X the number of permanents you
    /// control with this subtype as it resolves (Liliana of the Dark Realms: Swamps). The
    /// controller chooses on resolution (`Decision::PumpOrShrink`).
    PumpOrShrinkPerYourSubtype {
        slot: u8,
        sub: &'static str,
    },
    /// Until end of turn, creatures the player in `slot` controls lose all abilities and have base
    /// power and toughness `power`/`toughness` (Sudden Spoiling: 0/2), in the type-changing store.
    PlayersCreaturesLoseAbilitiesBaseEot {
        slot: u8,
        power: i32,
        toughness: i32,
    },
    /// Until end of turn, the creature in `slot` has the source's trigger number `trigger`, a
    /// "Whenever this creature attacks" trigger, fired for it (Flayer of Loyalties: annihilator 2).
    GrantAttackTrigger {
        slot: u8,
        trigger: usize,
    },
    /// The opponent (the triggering spell's caster, 1v1) exiles the top card of their library; if
    /// it's a nonland card, you may cast it without paying its mana cost (Mind's Dilation), as a
    /// free cast (`Game::free_casts`; not cast, it stays exiled).
    ExileTriggeringPlayersTopCastFree,
    /// "Do this only once each turn" (Deep Gnome Terramancer): the rest of the effects happen only
    /// the first time this ability gets here each turn (`Game::first_trigger_this_turn`, keyed by
    /// the source and the trigger); later, the rest is skipped. Put it after the "you may", so a
    /// declined one doesn't use the turn's once.
    OnlyOnceEachTurn,
    /// "Choose a creature. Whenever that creature deals combat damage to a player this turn, ..."
    /// (Azra Oddsmaker): not a target, so any creature on the battlefield (hexproof, shroud and
    /// protection don't stop it), asked as `Decision::ChooseCreatureForTrigger`. The source's
    /// trigger number `trigger` fires, controlled by this ability's controller
    /// (`Game::chosen_combat_damage`).
    ChooseCreatureCombatDamageTrigger {
        trigger: usize,
    },
    /// At the beginning of the next end step, return the source (a nontoken card that died) from
    /// your graveyard to the battlefield under your control (Avacyn, Angel of Horror:
    /// `Game::delayed_returns_yours`).
    ReturnSelfAtNextEndStepUnderYourControl,
    /// Exile the graveyard card in `slot`; you may play it this turn (Containment Construct).
    ExileGraveyardCardPlayableThisTurn(u8),
    /// Twilight Diviner: "create a token that's a copy of one of them", the player's pick
    /// (`Decision::CopyOneFromGraveyardBatch`) among the batch's creatures that entered or were
    /// cast from a graveyard and are still on the battlefield (`Game::token_batch`).
    TokenCopyOfOneFromGraveyardBatch,
    /// Death Cloud: each player loses X life, discards X cards, sacrifices X creatures, then X
    /// lands (X the spell's), queued as those effects, you first in each.
    DeathCloud,
    /// `who` sacrifices `n` lands of their choice, as `Decision::SacrificeLands`.
    SacrificeLandsBy(Who, u8),
    /// Destroy the permanent in `slot`; if it's put into a graveyard this way, its controller creates
    /// a `def` token (Terastodon: a 3/3 green Elephant).
    DestroyControllerCreatesToken {
        slot: u8,
        def: usize,
    },
    /// Return the card in `slot` from a graveyard to the battlefield tapped under your control
    /// (Brought Back).
    ReanimateTapped(u8),
    /// The permanent in `slot` becomes all colors until end of turn (Tam, Mindful First-Year).
    BecomeAllColorsEot(u8),
    /// Untap up to `n` lands you control, the player picking each (`Decision::UntapLandsUpTo`;
    /// Treachery: 5; Frantic Search: 3).
    UntapLandsUpToChosen(u8),
    /// Enter the Infinite: draw cards equal to the number in your library, then put a card from
    /// your hand on top (`Decision::HandToTop`); no maximum hand size this turn
    /// (`Game::no_max_hand_turn`).
    EnterTheInfinite,
    /// "Choose a creature type. Return all creature cards of the chosen type from your graveyard to
    /// the battlefield." (Bloodline Bidding), as `Decision::ReanimateAllOfType`.
    ReanimateAllOfChosenType,
    /// Spry and Mighty: choose exactly two creatures you control (`Decision::ChooseTwoCreatures`);
    /// draw X, and they get +X/+X and trample until end of turn, X the difference in their powers.
    SpryAndMighty,
    /// Creatures the player in `slot` controls get +`n`/+`n` until end of turn; untap them
    /// (Trystan's Command: 3).
    PumpUntapPlayersCreatures {
        slot: u8,
        n: i32,
    },
    /// Exile the permanent in `slot`; it returns under its owner's control at the beginning of the
    /// next end step with an additional +1/+1 or loyalty counter (Semester's End).
    ExileReturnNextEndStepWithCounter(u8),
    /// Creatures can't be blocked this turn (Venser, the Sojourner's -1).
    CreaturesUnblockableThisTurn,
    /// Abdel Adrian: exile any number of other nonland permanents you control until the source
    /// leaves the battlefield (`Decision::ExileYoursUntilLeaves`), then create a `def` token for
    /// each one exiled.
    ExileYoursUntilLeavesTokenEach(usize),
    /// Exile the top `n` cards of your library; put all permanent cards exiled this way onto the
    /// battlefield under your control at the same time (Deep Space 9). No choice, except where an
    /// Aura card enters attached (`Decision::ExiledAuraEntersAttachedTo`, CR 303.4f).
    ExileTopPutAllPermanents(u8),
    /// Lane S's round-13 effects (Kenrith): game/s13.rs.
    LaneS13(S13Effect),
    /// Lane T (poison): create `def` tokens for each poison counter your opponents have (Phyrexian
    /// Swarmlord; 1v1, the opponent's poison counters), through `Effect::CreateToken` (doubled).
    CreateTokensPerOpponentPoison {
        def: usize,
    },
    /// Lane T (poison): each creature your opponents control gets -1/-1 until end of turn for each
    /// poison counter its controller has (Phyresis Outbreak).
    OpponentCreaturesMinusPerPoison,
    /// Lane T (poison): each opponent sacrifices a creature or planeswalker of their choice (Vraska's
    /// Fall).
    EachOpponentSacrificesCreatureOrPlaneswalker,
    /// Lane T (poison): reveal the top card of your library; a creature or planeswalker card goes to
    /// your hand, otherwise you may put it on the bottom (`Decision::Tuck`) (Ajani, Sleeper Agent's +1).
    RevealTopCreatureOrPlaneswalkerToHandElseMayBottom,
    /// Lane T (poison): the creature in `slot` gains toxic `n` until end of turn (CR 702.164; Skrelv,
    /// Defector Mite). Instances add up (CR 702.164b).
    GrantToxicEot {
        slot: u8,
        n: u8,
    },
    /// Lane T (poison): choose a color (`Decision::ProtectionColor`, with
    /// `Game::hexproof_color_pending` set); the creature in `slot`
    /// gains hexproof from that color until end of turn and can't be blocked by creatures of that
    /// color this turn (Skrelv, Defector Mite).
    HexproofAndUnblockableByChosenColorEot(u8),
    /// Lane T: "put a +1/+1 counter on a creature you control" (not targeted; Sword of Truth and
    /// Justice): the controller picks one (`Decision::DistributeCounters` with one counter left).
    PlusCounterOnACreatureYouControl,
    /// Lane T, round 8 (The Mimeoplasm): effects resolved in game/t8.rs.
    LaneT8(T8Effect),
    /// Lane S's round-15 effects (Galadriel, NL 470): game/s15.rs.
    LaneS15(S15Effect),
    /// Lane S's round-16 effects (Nezahal, Titans' Nest, Rally the Galadhrim, Faerie Artisans):
    /// game/s16.rs.
    LaneS16(S16Effect),
    /// Lane S's Light-Paws effects (NL 160, aura voltron): game/lp_s.rs.
    LaneLpS(LpSEffect),
    /// Lane T's Light-Paws effects (Auras put onto the battlefield without being cast, Flickerform,
    /// Sunbond): game/lp_t.rs.
    LaneLpT(LpTEffect),
    /// Lane E's effects (Light-Paws, NL 160): game/lp_e.rs.
    LaneLpE(LpEEffect),
    /// Lane K's effects (Kynaios and Tiro: Bribery, Selvala's Stampede): game/lp_k.rs.
    LaneLpK(LpKEffect),
    /// Lane H's effects (Polukranos, Hail Hydra, NL 130): game/lp_h.rs.
    LaneLpH(LpHEffect),
    /// Lane B's effects (Sythis NL 2293, Y'shtola NL 1367, Baylen NL 427): game/lp_b.rs.
    LaneLpB(LpBEffect),
    /// Lane W's effects (Witherbloom, the Balancer, NL 608): game/lp_w.rs.
    LaneLpW(LpWEffect),
    /// Lane C's effects (Dakkon Blackblade, NL 475: Delay, Ranger-Captain of Eos, Sevinne's
    /// Reclamation): game/lp_c.rs.
    LaneLpC(LpCEffect),
    /// Lane D's effects (Faerie Tribal, NL 103; Prosper, NL 2346): game/lp_d.rs.
    LaneLpD(LpDEffect),
    /// Lane J's effects (Jetmir, Nexus of Revels, NL 225): game/lp_j.rs.
    LaneLpJ(LpJEffect),
    /// Lane R's effects (K'rrik, Son of Yawgmoth, NL 99): game/lp_r.rs.
    LaneLpR(LpREffect),
    /// Lane G's effects (The Gitrog Monster, NL 305): game/lp_g.rs.
    LaneLpG(LpGEffect),
    /// Lane P's effects (Phenax mill, NL 65): game/lp_p.rs.
    LaneLpP(LpPEffect),
    /// Lane N's effects (Phenax mill, NL 65): game/lp_n.rs.
    LaneLpN(LpNEffect),
    /// Lane F's effects (Cloud Strife equipment, NL 398): game/lp_f.rs.
    LaneLpF(LpFEffect),
    /// Lane X's effects (meld: Gisela and Bruna, Titania and Argoth): game/lp_x.rs.
    LaneLpX(LpXEffect),
    /// Lane A's effects (Adam's Angels, NL 101): game/lp_a.rs.
    LaneLpA(LpAEffect),
    /// Lane O's effects (RuricMo's goad deck, NL 1602): game/lp_o.rs.
    LaneLpO(LpOEffect),
    /// Lane U's effects (The Ur-Dragon, NL 100): game/lp_u.rs.
    LaneLpU(LpUEffect),
    /// Lane Q's effects (Counter Proliferation, NL 102): game/lp_q.rs.
    LaneLpQ(LpQEffect),
    /// Lane V's effects (Edgar Markov's Vampires, NL 96): game/lp_v.rs.
    LaneLpV(LpVEffect),
    /// Lane CL's effects (ninjutsu, must-block, The Aetherspark): game/lp_cl.rs.
    LaneLpCl(LpClEffect),
    /// Lane NS's effects (Feather, miracle): game/lp_ns.rs.
    LaneLpNs(LpNsEffect),
    /// Lane HZ's effects (Adam's Hazel, NL 3546): game/lp_hz.rs.
    LaneLpHz(LpHzEffect),
    /// Lane GU's effects (Adam's Gears of Urza, NL 5): game/lp_gu.rs.
    LaneLpGu(LpGuEffect),
    /// Lane PC's effects (DonSpider's Hoo'se Turn is it?, NL 487): game/lp_pc.rs.
    LaneLpPc(LpPcEffect),
    /// Pool-grow round 2's effects (lane PC): game/gr_pc.rs.
    GrowPc(GrowPcEffect),
    /// Pool-grow round 3's effects (lane PD): game/gr_pd.rs.
    GrowPd(GrowPdEffect),
    /// Multiplayer, core only (never scripted): after every opponent answered a tempting offer
    /// (`Effect::OpponentMay`), the rest of the spell runs once for each who accepted
    /// (game/seats.rs).
    TemptExpand,
    /// Myriad (CR 702.116a), `StackKind::Myriad`: a token copy of the attacking source tapped and
    /// attacking each opponent other than the defending player (`StackItem::about`), exiled at end
    /// of combat.
    MyriadCopies,
    /// Lane PD's multiplayer effects (phase 2): game/mp_pd.rs. Each runs its card's original
    /// two-player effect unchanged when two players are in the game.
    LaneMpPd(MpPdEffect),
    /// Lane PD's playgroup deck (DonSpider's The Goat), resolved in game/lp_pd.rs.
    LaneLpPd(LpPdEffect),
    /// Multiplayer phase 2, lane PA's effects: game/mp_pa.rs.
    LaneMpPa(MpPaEffect),
    /// Lane PA's playgroup cards (Grande's Maralen, NL 553; DonSpider's Lasagna Fritters, NL 343):
    /// game/lp_pa.rs.
    LaneLpPa(LpPaEffect),
    /// Lane PB's multiplayer effects (phase 2): game/mp_pb.rs.
    MpPb(MpPbEffect),
    /// Lane PB's playgroup effects (DonSpider's The Lich King, Spr3adsh33t's Wheel of Snakes):
    /// game/lp_pb.rs.
    LaneLpPb(LpPbEffect),
    /// "Add `n` mana in any combination of colors. Spend this mana only to ..." (`use_`): kept
    /// apart from the pool (game/restricted_mana.rs).
    AddRestrictedMana {
        n: u8,
        use_: RestrictedManaUse,
    },
    /// Cards push 4, core lane p910's effects: game/w4c_p910.rs.
    LaneW4cP910(W4cP910Effect),
    /// Push 3 core, lane K's effects (bug fixes): game/w3c_k.rs.
    LaneW3cK(W3cKEffect),
    /// Push 3 core lane B: branches on resolution (if/otherwise, unless, "if you do"):
    /// game/w3c_b.rs.
    LaneW3cB(W3cBEffect),
    /// "Change the target of" the spell or ability in `slot` (lane P, game/w3c_p.rs; Return
    /// the Favor): as `ChangeTargets`, but it must be changed if it can be (CR 115.7a).
    W3cPChangeTarget(u8),
    /// Copy the spell or ability in `slot`, whoever controls it; you control the copy and may choose
    /// new targets for it (lane P, game/w3c_p.rs; Return the Favor).
    W3cPCopySpellOrAbility(u8),
    /// Push 3 core, lane A: an effect that takes a count (game/w3c_a.rs).
    LaneW3cA(&'static crate::game::w3c_a::W3cAEffect),
    /// Push 3, core lane C: copy effects (game/w3c_c.rs).
    LaneW3cC(W3cCEffect),
    /// Push 3 core lane G's effects (coins, dice, random picks, clash): game/w3c_g.rs.
    LaneW3cG(crate::game::w3c_g::W3cGEffect),
    /// Push 3 core, lane E: casting and playing cards from graveyards and exile (game/w3c_e.rs).
    LaneW3cE(crate::game::w3c_e::W3cEEffect),
    /// Cards push 3, core lane F's effects (keyword triggers): game/w3c_f.rs.
    LaneW3cF(W3cFEffect),
    /// Push 3 core lane D's effects (cost reductions for this turn): game/w3c_d.rs.
    LaneW3cD(crate::game::w3c_d::W3cDEffect),
    /// Cards push 3, core lane H: counter operations (game/w3c_h.rs).
    LaneW3cH(W3cHEffect),
    /// Push 4 core, lane P3: choices by each player or an opponent (game/w4c_p3.rs).
    LaneW4cP3(crate::game::w4c_p3::W4cP3Effect),
    /// Push 4 core, lane p2: giving abilities (game/w4c_p2.rs).
    LaneW4cP2(crate::game::w4c_p2::W4cP2Effect),
    /// Core lane mass (cards push 4): effects on everything that passes a list of tests:
    /// game/w4c_mass.rs.
    LaneW4cMass(W4cMassEffect),
    /// Push 4 core, lane ready5 (game/w4c_ready5.rs).
    LaneW4cReady5(crate::game::w4c_ready5::W4cReady5Effect),
    /// Push 4 core lane zonecast2's effects (the next spell, more ways to cast): game/w4c_zonecast2.rs.
    LaneW4cZonecast2(crate::game::w4c_zonecast2::W4cZonecast2Effect),
    /// Push 4 core, lane trigcond's effects: game/w4c_trigcond.rs.
    LaneW4cTrigcond(crate::game::w4c_trigcond::W4cTrigcondEffect),
    /// Push 4 core, lane small: several small mechanics (game/w4c_small.rs).
    LaneW4cSmall(crate::game::w4c_small::W4cSmallEffect),
    /// Push 5 core, lane small: small additive pieces (game/w5c_small.rs).
    LaneW5cSmall(crate::game::w5c_small::W5cSmallEffect),
    /// Push 5 core, lane meta2: Modern meta pieces (game/w5c_meta2.rs).
    LaneW5cMeta2(crate::game::w5c_meta2::W5cMeta2Effect),
    /// Push 5 core, lane std1: tokens with counters, converge (game/w5c_std1.rs).
    LaneW5cStd1(crate::game::w5c_std1::W5cStd1Effect),
    /// Push 5 core, lane meta5: branches, look at the top X, reveal until (game/w5c_meta5.rs).
    LaneW5cMeta5(crate::game::w5c_meta5::W5cMeta5Effect),
    /// Push 5 core, lane meta6 (game/w5c_meta6.rs).
    LaneW5cMeta6(crate::game::w5c_meta6::W5cMeta6Effect),
    /// Push 5 core, lane meta3: small effects (game/w5c_meta3.rs).
    LaneW5cMeta3(crate::game::w5c_meta3::W5cMeta3Effect),
    /// Push 5 core, lane meta4 (game/w5c_meta4.rs).
    LaneW5cMeta4(crate::game::w5c_meta4::W5cM4Effect),
    /// Push 5 core, lane meta1: the Standard meta decks' last pieces (game/w5c_meta.rs).
    LaneW5cMeta(crate::game::w5c_meta::W5cMetaEffect),
    /// Push 5 core, lane cond (game/w5c_cond.rs).
    LaneW5cCond(crate::game::w5c_cond::W5cCondEffect),
    /// Push 5 core, lane post1: speed (game/w5c_post1.rs).
    LaneW5cPost1(crate::game::w5c_post1::W5cPost1Effect),
    /// Push 5 core, lane mod1: Modern meta pieces (game/w5c_mod1.rs).
    LaneW5cMod1(crate::game::w5c_mod1::W5cMod1Effect),
    /// Push 5 core, lane mod2 (game/w5c_mod2.rs).
    LaneW5cMod2(crate::game::w5c_mod2::W5cMod2Effect),
    /// Push 5 core, lane mod3 (game/w5c_mod3.rs).
    LaneW5cMod3(crate::game::w5c_mod3::W5cMod3Effect),
    /// Push 5 core, round 2 lane stdm2 (game/w5c_stdm2.rs).
    LaneW5cStdm2(crate::game::w5c_stdm2::W5cStdm2Effect),
    /// Push 5 core, lane scope: monstrosity N (game/w5c_scope.rs).
    LaneW5cScope(crate::game::w5c_scope::W5cScopeEffect),
    /// Push 5 core, lane attack: combat and graveyard pieces (game/w5c_attack.rs).
    LaneW5cAttack(crate::game::w5c_attack::W5cAttackEffect),
    /// Push 5 core, lane stdm1: Standard meta cards' last pieces (game/w5c_stdm1.rs).
    LaneW5cStdm1(crate::game::w5c_stdm1::W5cStdm1Effect),
    /// Push 5 core, lane cost2 (game/w5c_cost2.rs).
    LaneW5cCost2(crate::game::w5c_cost2::W5cCost2Effect),
    /// Push 5 core round 2, lane oth2 (game/w5c_oth2.rs).
    LaneW5cOth2(crate::game::w5c_oth2::W5cOth2Effect),
    /// Push 5 core, lane oth3: restricted and kept mana (game/w5c_oth3.rs).
    LaneW5cOth3(crate::game::w5c_oth3::W5cOth3Effect),
    /// Push 5 core, round 2, lane oth4 (game/w5c_oth4.rs).
    LaneW5cOth4(crate::game::w5c_oth4::W5cOth4Effect),
    /// Push 5 core, round 2, lane oth5 (game/w5c_oth5.rs).
    LaneW5cOth5(crate::game::w5c_oth5::W5cOth5Effect),
    /// Push 5 core, lane cnt1 (game/w5c_cnt1.rs).
    LaneW5cCnt1(crate::game::w5c_cnt1::W5cCnt1Effect),
    /// Push 5 core, lane cnt2: count-driven effects (game/w5c_cnt2.rs).
    LaneW5cCnt2(crate::game::w5c_cnt2::W5cCnt2Effect),
    /// Push 5 core, lane copy (game/w5c_copy.rs).
    LaneW5cCopy(crate::game::w5c_copy::W5cCopyEffect),
    /// Push 5 core round 2, lane choice (game/w5c_choice.rs).
    LaneW5cChoice(crate::game::w5c_choice::W5cChoiceEffect),
    /// Push 5 core, lane kwt2: void branches, becomes saddled / an artifact creature (game/w5c_kwt2.rs).
    LaneW5cKwt2(crate::game::w5c_kwt2::W5cKwt2Effect),
    /// Push 5 core, lane zone1: casting from a hand, library, graveyard or exile (game/w5c_zone1.rs).
    LaneW5cZone1(crate::game::w5c_zone1::W5cZone1Effect),
    /// Push 5 core, lane branch: "if ..., otherwise", optional sacrifices (game/w5c_branch.rs).
    LaneW5cBranch(crate::game::w5c_branch::W5cBranchEffect),
    /// Push 5 core, lane kwt1 (game/w5c_kwt1.rs).
    LaneW5cKwt1(crate::game::w5c_kwt1::W5cKwt1Effect),
    /// Push 5 core, round 2, lane zone2: casts and plays from a library, a graveyard or exile
    /// (game/w5c_zone2.rs).
    LaneW5cZone2(crate::game::w5c_zone2::W5cZone2Effect),
    /// Push 5 core, round 2, lane ctrs: counter pieces (game/w5c_ctrs.rs).
    LaneW5cCtrs(crate::game::w5c_ctrs::W5cCtrsEffect),
    /// Push 5 core, lane oth1 (game/w5c_oth1.rs).
    LaneW5cOth1(crate::game::w5c_oth1::W5cOth1Effect),
}

/// Push 3 core, lane K's effects (game/w3c_k.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cKEffect {
    /// Heavenly Blademaster: "you may attach any number of Auras and Equipment you control to it",
    /// the source itself as `LpFEffect::AttachAnyNumberToSlot`'s target
    /// (`Decision::LpFAttachAnyNumber`).
    AttachAnyNumberToSource,
    /// "Put a shield counter on target [permanent]" (slot; CR 122.1c), as any other counter put
    /// (Brotherhood Outcast, Protection Magic).
    ShieldCounterOnSlot(u8),
}

/// What restricted mana may pay for ([`Effect::AddRestrictedMana`], game/restricted_mana.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestrictedManaUse {
    /// Dragon spells (Desolation of Smaug).
    DragonSpell,
    /// Dragon creature spells (Rivaz of the Claw).
    DragonCreatureSpell,
    /// Dragon spells and abilities of Dragons (Crucible of the Spirit Dragon).
    DragonSpellOrAbility,
    /// Creature spells with mana value 4 or greater or with {X} in their mana costs (Helga).
    CreatureMvFourOrX,
    /// Pool-grow r13: {B} for creature spells (Mudflat Village).
    G13BlackCreatureSpell,
    /// Push 5 core, lane meta1: instant and sorcery spells (Great Hall of the Biblioplex).
    W5cMetaInstantOrSorcerySpell,
    /// Push 5 core, lane oth3's restrictions (game/w5c_oth3.rs).
    W5cOth3(crate::game::w5c_oth3::W5cOth3Use),
}

/// Lane PA's playgroup effects ([`Effect::LaneLpPa`]), resolved in game/lp_pa.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPaEffect {
    /// Blight Rot: `n` -1/-1 counters on the creature in `slot` (CR 122.1a), as one event.
    MinusCounters { slot: u8, n: u8 },
    /// "Then if there is an Elf card in your graveyard, ...": the rest of the effects happen only
    /// if there is (Dawnhand Eulogist, Trystan); checked as it resolves (CR 608.2c).
    StopUnlessElfCardInYourGraveyard,
    /// Creakwood Safewright: remove a -1/-1 counter from the source, if it has one.
    RemoveMinusCounterSelf,
    /// Aurora Awakener's vivid reveal: reveal from the top until X permanent cards (X the colors
    /// among permanents you control), put any number of those onto the battlefield, the rest of
    /// the revealed cards on the bottom in a random order.
    VividRevealPermanents,
    /// Harmonized Crescendo: choose a creature type (`Decision::ChooseCreatureType`), then draw a
    /// card for each permanent you control of that type.
    ChooseTypeDrawPerPermanent,
    /// Lluwen: mill `n`, then you may put a creature or land card from among the milled cards on
    /// top of your library (`Decision::LookPick`).
    MillMayTopCreatureOrLand(u8),
    /// Lluwen: a token `def` for each land card in your graveyard.
    TokensPerLandCardInYourGraveyard(usize),
    /// Morcant's Eyes: a token `def` for each card with this subtype in your graveyard.
    TokensPerSubtypeCardInYourGraveyard(&'static str, usize),
    /// Maralen: exile the top two cards of the target opponent's library (target `slot`); you may
    /// cast one of them this turn as Maralen allows (game/lp_pa.rs, `LpPaState::maralen`).
    MaralenExileTopTwo { slot: u8 },
    /// Trystan, Penitent Culler: you may exile an Elf card from your graveyard
    /// (`Decision::ExileFromGraveyard`, its picks narrowed to Elf cards); if you don't, the rest of
    /// the effects don't happen.
    MayExileElfCardFromYourGraveyard,
    /// Champions of the Perfect leaving the battlefield: return the card exiled as its cost to its
    /// owner's hand.
    ReturnBeheldCardToHand,
    /// Liquimetal Coating, Liquimetal Torque: the permanent in `slot` becomes an artifact in
    /// addition to its other types until end of turn (layer 4, CR 613.1d).
    SlotBecomesArtifactEot(u8),
    /// Canoptek Scarab Swarm: exile the target player's graveyard (`slot`); a token `def` for each
    /// artifact or land card exiled this way.
    ExileGraveyardTokensPerArtifactOrLand { slot: u8, def: usize },
    /// Thornbite Staff's granted "{2}, {T}: This creature deals 1 damage to any target": the
    /// equipped creature (`StackItem::extra`) deals `n` damage to the target in `slot`.
    ExtraDealsDamageToSlot { slot: u8, n: i32 },
    /// Kaya's Ghostform: return the card that was the enchanted permanent (`StackItem::extra`) to
    /// the battlefield under your control, if it's still in the graveyard or exile it went to.
    ReturnExtraUnderYourControl,
    /// Not Dead After All: until end of turn, the creature in `slot` has "When this creature dies,
    /// return it ...": recorded in `LpPaState::not_dead`.
    GrantReturnWithWickedRole(u8),
    /// Not Dead After All's granted trigger: return the creature (`StackItem::extra`) to the
    /// battlefield tapped under its owner's control, then a Wicked Role (`def`) attached to it.
    ReturnExtraTappedWithRole(usize),
    /// Rendmaw: each player creates a tapped token `def`, goaded for the rest of the game (by you).
    EachPlayerTappedTokenGoadedForever(usize),
    /// Impending's "remove a time counter from it" (CR 702.176a).
    RemoveTimeCounterSelf,
    /// Create a token `def` tapped (Overlord of the Hauntwoods' Everywhere).
    TokenTapped(usize),
    /// Yedora: you may return the card in `slot` (a creature card that died) to the battlefield
    /// face down under its owner's control; it's a Forest land with no other types or abilities.
    ReturnSlotFaceDownForest(u8),
    /// Spell mastery: if there are two or more instant and/or sorcery cards in your graveyard, add
    /// `n` mana of `color` (Dark Petition).
    AddManaIfSpellMastery(crate::Color, u8),
    /// Increasing Ambition: search for a card to your hand, or two if this spell was cast from a
    /// graveyard (flashback).
    SearchAnyToHandTwoIfFlashback,
    /// Dina's Guidance: the card `SearchTo::LpPaHold` found goes into your hand or graveyard, as
    /// you choose (`Decision::May`: `Yes` the graveyard, `No` the hand).
    FoundToHandOrGraveyard,
    /// Search for up to N basic land cards, put them onto the battlefield tapped (Harvest Season,
    /// Traverse the Outlands, Celebrate the Harvest, Boundless Realms).
    BasicsTappedPerCount(LpPaCount),
    /// "Then if there are N or more basic land types among lands you control, scry `scry`." (Path
    /// to the Festival)
    ScryIfBasicLandTypes { types: u8, scry: u8 },
    /// A reflexive trigger: put the source's trigger `n` (a `When::Never` one) on the stack (Prishe's
    /// Wanderings: "When you search your library this way").
    Reflexive(usize),
    /// Traverse the Ulvenwald: a basic land card to your hand; with delirium, a creature or land card
    /// instead.
    BasicOrDeliriumCreatureOrLandToHand,
    /// Far Wanderings: a basic land onto the battlefield tapped; with threshold, up to three.
    BasicTappedThresholdThree,
    /// "Then if you control N or more [subtype]s, create `n` `def` tokens." (Hour of Promise)
    TokensIfControlSubtype {
        sub: &'static str,
        at_least: u8,
        def: usize,
        n: u8,
    },
    /// "Then if you control N or more lands and/or [subtype]s, create a `def` token." (Tend the
    /// Sprigs)
    TokenIfLandsOrSubtype {
        sub: &'static str,
        at_least: u8,
        def: usize,
    },
    /// Secret Salvage: exile the card in `slot` from your graveyard, then search for any number of
    /// cards with its name, to your hand.
    ExileSlotSearchSameName(u8),
    /// Damage to the player in `slot` equal to the number of nonbasic lands they control
    /// (Anathemancer).
    DamageSlotPerNonbasicLands(u8),
    /// Return the creature card in `slot` from your graveyard to the battlefield; it gains haste,
    /// and you sacrifice it at the beginning of the next end step (Apprentice Necromancer).
    ReanimateHasteSacrificeAtEnd(u8),
    /// Damage to `slot` equal to the greatest number of creatures you control that have a creature
    /// type in common (Basalt Ravager).
    DamageSlotGreatestSharedType(u8),
    /// Each player loses a third of their life, rounded up (Dire Fleet Ravager).
    EachPlayerLosesThirdRoundedUp,
    /// Damage to `slot` equal to the number of `sub`s you control (Firefist Adept).
    DamageSlotPerSubtypeYouControl { slot: u8, sub: &'static str },
    /// Stop here unless you control `n` or more `sub`s (Docent of Perfection).
    StopUnlessControlSubtype { sub: &'static str, n: u8 },
    /// A token copy of the creature in `slot`; it gains haste and is exiled at the beginning of
    /// the next end step (Inalla).
    CopyTokenHasteExileAtEnd(u8),
    /// "The player whose turn it is may end the turn." (Obeka): `Decision::May` to the active
    /// player.
    ActivePlayerMayEndTurn,
    /// Tap all creatures the player in `slot` controls (Tempest Caller).
    TapAllCreaturesOfSlotPlayer(u8),
    /// Put the card exiled with the source's hideaway into its owner's hand (Watcher for
    /// Tomorrow).
    HideawayToHand,
    /// Gain control of the creature in `slot` for as long as the source remains on the battlefield
    /// (Sower of Temptation; not "as long as you control it").
    GainControlWhileSourceOnBattlefield(u8),
    /// Incubate `n` (CR 701.53): create the Incubator token `def` with `n` +1/+1 counters.
    IncubateN { def: usize, n: i32 },
    /// Incubate X, X the number of creature cards in your graveyard (Blight Titan).
    IncubateCreatureCardsInGraveyard(usize),
    /// Incubate X, X the source's power, as it last existed if it left (Bloated Processor).
    IncubateSourcePower(usize),
    /// Incubate `n` X times, X the source's X (Progenitor Exarch).
    IncubateNXTimes { def: usize, n: i32 },
    /// Transform the permanent in `slot` (an Incubator token: Progenitor Exarch, Attentive
    /// Skywarden).
    TransformSlot(u8),
    /// Create a `def` token for each opponent you have (Darksteel Splicer).
    CreateTokenPerOpponent(usize),
    /// You gain X life, X the spell's X (White Sun's Twilight).
    GainLifeX,
    /// Exile all creatures, then incubate X, X the number exiled this way (Sunfall).
    ExileAllCreaturesIncubate(usize),
    /// Goad each creature the player in `slot` controls, until your next turn (Geode Rager).
    GoadAllOfSlotPlayer(u8),
    /// "Each opponent can't block with more than one creature this combat." (Mirri, Weatherlight
    /// Duelist)
    OpponentsBlockWithOneThisCombat,
    /// Stop resolving unless the item's `amount` is at least `n` (Baba Lysaga: three card types
    /// among the sacrificed permanents).
    StopUnlessAmountAtLeast(i32),
    /// Reconfigure's "Attach to target creature you control" (CR 702.151a): attaches the source
    /// to the creature in `slot`, like `Effect::Attach`, but isn't an equip ability (CR 702.6).
    ReconfigureAttach(u8),
    /// Reconfigure's "unattach from a creature" (CR 702.151a): the source becomes unattached.
    ReconfigureUnattach,
    /// "Goad each creature that player controls" of a combat damage trigger (`Who::DefendingPlayer`:
    /// Komainu Battle Armor), until your next turn.
    GoadAllOfDamagedPlayer,
    /// "You choose which creatures block this combat and how those creatures block" (Odric,
    /// Master Tactician): its controller declares every defending player's blockers this combat.
    YouChooseBlocksThisCombat,
    /// "Gain control of" the creature in the slot (Beguiler of Wills), for as long as the game
    /// lasts (CR 613.1b).
    GainControl(u8),
    /// "Exchange control of" the two slots' permanents (CR 701.12b: neither changes unless both are
    /// still legal targets): Spawnbroker.
    ExchangeControl(u8, u8),
    /// Black Sun's Twilight: "If X is 5 or more, return a creature card with mana value X or less
    /// from your graveyard to the battlefield tapped" (`Decision::PickOneOf`, the card chosen on
    /// resolution).
    ReturnCreatureMvAtMostXTappedIfXAtLeast(u8),
    /// "Return that card to the battlefield under your control at the beginning of the next end
    /// step" (Marchesa, the Black Rose): the card in the slot.
    ReturnAtNextEndStepUnderYou(u8),
    /// Portal Mage: "you may reselect which player or permanent target attacking creature is
    /// attacking" (`Decision::LpPaReselectAttack`).
    ReselectAttack(u8),
    /// Battle cry (CR 702.91a): each other attacking creature gets +1/+0 until end of turn.
    BattleCry,
    /// Ria Ivor: "the next time [the creature in `slot`] would deal combat damage to one or more
    /// players this combat, prevent that damage. If damage is prevented this way, create that many"
    /// `mite` tokens.
    PreventNextCombatDamageToPlayersForTokens { slot: u8, mite: usize },
    /// A charge counter (the object's own kind, `Object::kind_counters`) on the permanent in `slot`
    /// (Filigree Vector).
    ChargeCounter(u8),
    /// "Transform all Incubator tokens you control" (The Argent Etchings).
    TransformYourIncubators,
    /// "Destroy all other permanents except for artifacts, lands, and Phyrexians" (The Argent
    /// Etchings).
    DestroyOthersExceptArtifactsLandsPhyrexians,
    /// "Return up to `n` creature cards with total mana value `mv` or less from your graveyard to
    /// the battlefield" (Lively Dirge): chosen on resolution one at a time with
    /// `Decision::ReanimateTotalManaValue` (your graveyard only, `No` to stop), then they enter
    /// together.
    ReturnUpToCreaturesTotalMv { n: u8, mv: u32 },
    /// "You may choose a token you control. If you do, each other token you control becomes a copy
    /// of that token." (Brudiclad, Telchor Engineer; CR 707.2): `Decision::May`, then
    /// `Decision::PickOneOf` names the token. Asked only with two or more tokens.
    OtherTokensMayBecomeCopyOfChosen,
    /// The source becomes a copy of the permanent in `slot` until end of turn, except it keeps its
    /// own name and is legendary (`CardDef::copy_keeps_name`; Sarkhan, Soul Aflame).
    BecomeCopyOfSlotUntilEotKeepName(u8),
    /// "You may exchange control of this creature and that spell [`StackItem::extra`]. If you do,
    /// you may choose new targets for the spell." (Perplexing Chimera; the may is the trigger's
    /// `optional`; new targets with `Decision::ChooseNewTarget`, CR 115.7)
    ExchangeControlWithSpell,
    /// Ripples of Potential, before its `Effect::Proliferate`: start noting the permanents its
    /// controller controls that get counters this way.
    NoteProliferated,
    /// Ripples of Potential, after it: "choose any number of permanents you control that had a
    /// counter put on them this way. Those permanents phase out." (CR 702.26; picked with
    /// `Decision::Proliferate`, `Yes` when done)
    PhaseOutChosenProliferated,
    /// Earthbend N (the land in `slot`, a land you control): it becomes a 0/0 creature with haste
    /// that's still a land, gets N +1/+1 counters, and "When it dies or is exiled, return it to the
    /// battlefield tapped" (the source card's `LpPaExt::earthbend_return_trigger`).
    Earthbend { slot: u8, n: u8 },
    /// Return the card in `extra` from a graveyard or exile to the battlefield tapped under its
    /// owner's control (earthbend's return).
    ReturnExtraTapped,
    /// Gift of Immortality's trigger: return the dead card in `extra` (zone-change count in
    /// `amount`, as `ReturnExtraUnderYourControl`) under its owner's control; then return the
    /// source Aura card to the battlefield attached to it at the beginning of the next end step.
    ReturnExtraThenAuraAtEndStep,
    /// "Return target creature card [slot 0] ... to the battlefield, then return up to two target
    /// Aura and/or Equipment cards [the other slots] ... attached to that creature" (Unfinished
    /// Business; an Aura that can't enchant it stays, CR 303.4g).
    ReturnWithAttachments,
    /// Beseech the Mirror, after its `SearchTo::LpPaHold` search: exile the found card; if the
    /// spell was bargained (`extra`) and its mana value is at most `mv`, you may cast it without
    /// paying its mana cost; it goes to your hand if it isn't cast that way.
    ExileFoundMayCastIfBargained { mv: u32 },
    /// "You may sacrifice another creature or planeswalker." (Tevesh Szat's +1): asked with
    /// `Decision::MaySacrificeArtifactOrCreature` (its options switched by
    /// `LpPaState::sac_creature_or_walker`); `No` skips the rest of the ability.
    MaySacrificeAnotherCreatureOrPlaneswalker,
    /// "... then draw another card if the sacrificed permanent was a commander."
    DrawIfSacrificedCommander,
    /// "Gain control of all commanders. Put all commanders from the command zone onto the
    /// battlefield under your control." (Tevesh Szat's -10)
    GainAllCommanders,
    /// Gathering Stone: "look at the top card of your library. If it's a card of the chosen type,
    /// you may reveal it and put it into your hand. If you don't put the card into your hand, you
    /// may put it into your graveyard." (`Decision::May`, twice at most)
    LookTopChosenTypeToHandElseGraveyard,
    /// Ripple N (CR 702.60) for the spell in `extra` (Thrumming Stone: "Spells you cast have
    /// ripple 4"): you may (`Decision::May`) reveal the top N cards; those with the spell's name
    /// may be cast free (a free-cast window), the rest go to the bottom.
    Ripple(u8),
    /// Tamiyo, Field Researcher's +1: until your next turn, whenever a creature in slots 0 and 1
    /// deals combat damage, its card's trigger number `trigger` (written with `When::Never`)
    /// happens for you.
    WatchCombatDamage { trigger: usize },
    /// Tamiyo's emblem: "You may cast spells from your hand without paying their mana costs."
    EmblemCastFromHandFree,
    /// pool-grow (Alchemist's Refuge): "You may cast spells this turn as though they had flash."
    FlashThisTurn,
    /// pool-grow (Nin, the Pain Artist): the controller of the creature in `slot` draws X cards.
    SlotControllerDrawsX(u8),
    /// pool-grow (Dockside Extortionist): a `def` token for each artifact and enchantment your
    /// opponents control.
    TokensPerOpponentArtifactOrEnchantment(usize),
    /// pool-grow (Acolyte Hybrid): destroy the permanent in `slot`; if it's destroyed this way, its
    /// controller draws a card.
    DestroySlotControllerDrawsIfDestroyed(u8),
    /// pool-grow (Juri, Master of the Revue): the source deals damage equal to its power (its last
    /// known power once it has left the battlefield, CR 608.2h) to the creature, planeswalker or
    /// player in `slot`.
    DamageSourcePowerAnyTarget(u8),
    /// pool-grow (Chandra's Ignition): the creature in `slot` deals damage equal to its power to
    /// each other creature and each opponent.
    SlotPowerToEachOtherCreatureAndOpponent(u8),
    /// pool-grow (Aether Vial): you may put a creature card with mana value equal to the number of
    /// charge counters on the source from your hand onto the battlefield
    /// (`Decision::MayCreatureFromHand`, narrowed by `LpPaState::vial_mv`).
    MayPutCreatureFromHandMvChargeCounters,
    /// pool-grow round 4 (Ancient Silver Dragon): roll a d`sides` (CR 706) and draw cards equal to
    /// the result.
    RollDieDraw(u32),
    /// pool-grow round 4 (Painful Truths): converge, "you draw X cards and lose X life, where X is
    /// the number of colors of mana spent to cast this spell" (CR 207.2c; `Game::lppa_converge`).
    ConvergeDrawLose,
    /// pool-grow round 4 (Thrakkus the Butcher): each permanent of this subtype you control gets
    /// +X/+0 until end of turn, X its power ("double the power").
    DoublePowerOfYourSubtype(&'static str),
    /// pool-grow round 4 (Demon of Dark Schemes): all other creatures get +P/+T until end of turn.
    OtherCreaturesGetUntilEot(i32, i32),
    /// pool-grow round 4 (Wrathful Red Dragon): the trigger's `extra` permanent (the damaged
    /// Dragon) deals the trigger's amount to the creature, planeswalker or player in `slot`.
    ExtraDealsAmountToSlot(u8),
    /// pool-grow round 4 (Liesa, Forgotten Archangel): return the card in `slot` from its graveyard to
    /// its owner's hand at the beginning of the next end step.
    ReturnSlotToHandAtNextEnd(u8),
    /// pool-grow round 4 (Perplex): counter the spell in `slot` unless its controller discards their
    /// hand (`Decision::May`, asked of that player; `LpPaState::perplex`).
    CounterUnlessControllerDiscardsHand(u8),
    /// pool-grow round 4 (Victimize): "Sacrifice a creature. If you do, ..." (required; the rest of
    /// the effects only if one is sacrificed).
    SacrificeCreatureIfYouDo,
    /// pool-grow round 4 (Entropic Battlecruiser): each opponent with no cards in hand loses `n`
    /// life ("each opponent who can't [discard] loses 3 life", checked before they discard).
    EachOpponentWithEmptyHandLoses(i32),
    /// pool-grow round 4 (Stasis): "sacrifice this unless you pay {cost}" (`Decision::PayUpkeep`).
    SacrificeSourceUnlessPay(crate::mana::ManaCost),
    /// pool-grow round 4 (Random Encounter): shuffle your library, mill four, put each creature card
    /// milled this way onto the battlefield with haste until end of turn, and return those creatures
    /// to their owner's hand at the beginning of the next end step.
    RandomEncounter,
    /// pool-grow round 4 (The World Tree): search your library for any number of cards with this
    /// subtype and put them onto the battlefield (one search per such card, each may find nothing).
    SearchSubtypeAnyNumberToBattlefield(&'static str),
    /// pool-grow round 4 (Dragon's Fire): 3 damage to the creature or planeswalker in `slot`, or, if
    /// a Dragon was beheld (`extra`: the card in hand, or the Dragon you control), damage equal to its
    /// power instead.
    DamageEqualToBeheldPower(u8),
    /// pool-grow round 4 (Legion's Initiative): exile all creatures you control; at the beginning of
    /// the next combat they return under their owners' control with haste until end of turn
    /// (`LpPaState::legion`).
    ExileYourCreaturesUntilNextCombat,
    /// pool-grow round 4 (Rivaz of the Claw): exile the card in `extra` if it's still in a
    /// graveyard as the object it was (`amount`: its zcc there).
    ExileExtraFromGraveyard,
    /// pool-grow round 4 (Naktamun Lorespinner): the source becomes prepared (`Game::become_prepared`).
    BecomePrepared,
    /// pool-grow round 10 (Temur Battle Rage's ferocious): the creature in `slot` gains `keywords`
    /// until end of turn if you control a creature with at least `power` power.
    GrantIfControlPowerAtLeast {
        slot: u8,
        power: i32,
        keywords: Keywords,
    },
    /// pool-grow round 10 (Sokenzan): `n` tokens `def` for you; they gain haste until end of turn.
    TokensWithHasteEot { def: usize, n: u8 },
    /// pool-grow round 10: you (or `each` player) put your hand away (`shuffle`: shuffled into your
    /// library, Whirlpool Rider; else discarded, Tolarian Winds), then draw that many cards.
    HandAwayDrawThatMany { shuffle: bool, each: bool },
    /// pool-grow round 10 (Banishing Knack, Retraction Helix): until end of turn the creature in
    /// `slot` gains "{T}: Return target nonland permanent to its owner's hand."
    GrantBounceAbilityEot(u8),
    /// pool-grow round 10 (storm granted by Prismari or Ral's emblem): copy the spell in `extra`
    /// `amount` times (the spells cast before it this turn), choosing new targets.
    StormCopyExtra,
    /// pool-grow round 10 (Ral, Crackling Wit's −10): you get the storm emblem (its trigger is this
    /// card's `storm_emblem_trigger`).
    StormEmblem,
    /// pool-grow round 10 (Slithermuse): choose an opponent; if they have more cards in hand than
    /// you, draw the difference.
    DrawUpToOpponentsHand,
    /// pool-grow round 10 (Crackle with Power): 5 times X damage to each target.
    FiveXDamageToEachTarget,
    /// pool-grow round 10 (Shark Typhoon's cycling): a `def` token that's X/X (the ability's X).
    CreateTokenXxX { def: usize },
    /// pool-grow round 10 (Vexing Shusher): the spell in `slot` can't be countered.
    SpellUncounterable(u8),
    /// pool-grow round 10 (Cavalcade of Calamity): `n` damage to the player or planeswalker the
    /// attacker in `extra` is attacking.
    DamageWhatExtraAttacks(i32),
    /// pool-grow round 10 (Past in Flames): each instant and sorcery card in your graveyard gains
    /// flashback until end of turn (its mana cost).
    InstantsSorceriesGainFlashback,
    /// pool-grow round 10 (Phyrexian Revoker): choose a nonland card name (`Decision::PickOneOf`
    /// among nonland permanents and commanders, one per name).
    RevokerChooseName,
    /// 12-14 unbans (Sylvan Primordial): after the per-player `Destroy` slots `0..slots`, search for
    /// up to X `what` cards, put them onto the battlefield tapped, where X is the number of those
    /// slots' permanents destroyed this way (gone from the battlefield; an indestructible or
    /// regenerated one stays and isn't counted).
    SearchTappedPerSlotsDestroyed { slots: u8, what: SearchFor },
    /// 12-14 wanted batch (Oko, Thief of Crowns' +1): the permanent in `slot` loses all abilities
    /// and becomes a `colors` `subtype` creature with base power and toughness `pt`, for as long as
    /// it stays (`TypeChange::creature_form`).
    BecomeCreatureForm {
        slot: u8,
        subtype: &'static str,
        pt: (i32, i32),
        colors: [bool; 5],
    },
    /// 12-14 wanted batch: destroy each permanent with mana value X or less (the ability's X) that's
    /// an artifact, creature or enchantment (Pernicious Deed), or, with `nonland`, each nonland
    /// permanent (Gaze of Granite).
    DestroyEachMvAtMostX { nonland: bool },
    /// 12-14 wanted batch (Fumigate): destroy all creatures; you gain 1 life for each destroyed.
    DestroyAllCreaturesGainPerDestroyed,
    /// 12-14 wanted batch (Phyrexian Rebirth): destroy all creatures, then create one `def` token
    /// that's X/X, X the number destroyed.
    DestroyAllCreaturesThenTokenXxX { def: usize },
    /// 12-14 wanted batch (Feed the Infection, Phyrexian Atlas): each opponent with at least
    /// `poison` poison counters loses `n` life.
    EachPoisonedOpponentLoses { poison: u8, n: u8 },
    /// 12-14 wanted batch (Wurmquake): a `def` token that's X/X, X the mana spent to cast the
    /// source spell, then one more for each opponent with at least `poison` poison counters.
    TokensManaSpentXxXPerPoisonedOpponent { def: usize, poison: u8 },
    /// 12-14 wanted batch (Expand the Sphere): look at the top `n` cards, put up to `up_to` land
    /// cards from among them onto the battlefield tapped and the rest on the bottom in a random
    /// order; proliferate once for each land fewer than `up_to` put this way.
    TopLandsTappedProliferateShort { n: u8, up_to: u8 },
}

/// Lane PA: what "up to X basic land cards" counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPaCount {
    /// The number of tapped creatures you control.
    TappedCreatures,
    /// The greatest power among creatures you control.
    GreatestPower,
    /// The number of different powers among creatures you control.
    DifferentPowers,
    /// The number of lands you control.
    Lands,
}

/// Multiplayer phase 2, lane PA's effects ([`Effect::LaneMpPa`]), resolved in game/mp_pa.rs. With
/// two players each does exactly what the effects it replaced did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpPaEffect {
    /// "You gain life equal to the life lost this way" after each opponent lost `n` (Kokusho):
    /// `n` for each opponent who lost it.
    GainLifeLostByEachOpponent(i32),
    /// "Choose an opponent. You and that player each draw N cards." (Intellectual Offering): the
    /// chosen opponent draws (yours is a separate `Draw`).
    ChosenOpponentDraws(u8),
    /// "Choose an opponent. Untap all nonland permanents you control and all nonland permanents
    /// that player controls." (Intellectual Offering)
    UntapNonlandYoursAndChosenOpponents,
    /// "For each opponent, create a [def] token that's tapped and attacking that player"
    /// (Adeline, Resplendent Cathar).
    TokenAttackingEachOpponent(usize),
    /// "It deals that much damage to each other opponent" (Kediss): the creature in the slot deals
    /// the trigger's amount to each opponent other than the one it's about.
    SlotDealsAmountToEachOtherOpponent(u8),
    /// Breena, the Demagogue: if the attacked opponent (`StackItem::about`) still has more life
    /// than another of your opponents, the attacking (active) player draws a card and you put two
    /// +1/+1 counters on a creature you control (`Decision::LpOPutTwoCounters`, without its `No`).
    BreenaDrawAndCounters,
}

/// What an [`Effect::AddManaPerCount`] counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ManaCount {
    /// Permanents you control with this subtype ("for each Swamp you control").
    YouControlSubtype(&'static str),
    /// Basic permanents you control with this subtype ("for each basic Swamp you control").
    YouControlBasicSubtype(&'static str),
    /// Permanents on the battlefield with this subtype, anyone's ("for each Elf on the battlefield").
    OnBattlefieldSubtype(&'static str),
    /// Creature cards of this color (WUBRG index) in your graveyard (Crypt of Agadeem: black).
    CreatureCardsOfColorInYourGraveyard(u8),
    /// The +1/+1 counters on the source (Gyre Sage).
    PlusCountersOnSource,
    /// Creature cards in your graveyard (Deathbloom Ritualist; lane PB).
    LpPbCreatureCardsInYourGraveyard,
    /// Creatures you control with defender (Overgrown Battlement, Axebane Guardian; lane PB).
    LpPbYourCreaturesWithDefender,
    /// Cards you've drawn this turn (Kydele; lane PB).
    LpPbCardsDrawnThisTurn,
    /// Lane PB: other permanents you control with this subtype (Baldur's Gate: "other Gates").
    LpPbOtherYouControlSubtype(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchFor {
    BasicLand,
    Any,
    /// An instant or sorcery card with this mana value.
    InstantOrSorceryWithManaValue(u32),
    /// A creature card with mana value at most X.
    CreatureMvAtMostX,
    /// A creature card with mana value at most this (X filled in on resolution).
    CreatureMvAtMost(u32),
    /// A land card with one of these basic land types (Plains, Island, Swamp, Mountain, Forest in
    /// WUBRG order); `basic`: basic land cards only ("a basic Plains, Swamp, or Forest card").
    LandTypes {
        types: [bool; 5],
        basic: bool,
    },
    /// A card with one of these names.
    Named(&'static [&'static str]),
    /// A card of this color (WUBRG index).
    Colored(u8),
    /// A card with this subtype ("a Dragon card").
    Subtype(&'static str),
    /// A colorless nonland card.
    ColorlessNonland,
    /// Any land card.
    Land,
    /// A creature card with mana value at least this (Fierce Empath).
    CreatureMvAtLeast(u32),
    /// A basic land card; with more to find, the rest must share a basic land type with the first
    /// found (Myriad Landscape: "up to two basic land cards that share a land type").
    BasicLandSharingType,
    /// A card with exactly this mana value (transmute).
    ManaValue(u32),
    /// A green creature card with mana value at most X (resolved to `ColoredCreatureMvAtMost`).
    GreenCreatureMvAtMostX,
    /// A creature card of this color (WUBRG index) with mana value at most this.
    ColoredCreatureMvAtMost(u8, u32),
    /// An instant or sorcery card (Mystical Tutor).
    InstantOrSorcery,
    /// A nonlegendary card (Unmarked Grave).
    Nonlegendary,
    /// An artifact or enchantment card (Enlightened Tutor).
    ArtifactOrEnchantment,
    /// An enchantment card (Academy Rector).
    Enchantment,
    /// A creature card with at most this power (Imperial Recruiter).
    CreaturePowerAtMost(i32),
    /// A creature card with exactly this mana value (Birthing Pod).
    CreatureMvExactly(u32),
    /// An artifact card with exactly this mana value (Trophy Mage: 3).
    ArtifactManaValue(u32),
    /// An artifact card with a mana ability, or a basic land card (Moonsilver Key).
    ArtifactWithManaAbilityOrBasicLand,
    /// An artifact card with mana cost {0} or {1} (Urza's Saga). The engine's costs don't tell
    /// {0} from no mana cost, so an artifact with none counts too.
    ArtifactManaCostZeroOrOne,
    /// A colorless creature card (Sanctum of Ugin).
    ColorlessCreature,
    /// A colorless creature card with mana value at least this (Conduit of Ruin: 7).
    ColorlessCreatureMvAtLeast(u32),
    /// An artifact card (Inventors' Fair, Goblin Engineer, Reckless Handling).
    Artifact,
    /// A creature or land card (Archdruid's Charm).
    CreatureOrLand,
    /// An enchantment card with mana value at most this (Zur the Enchanter: 3).
    EnchantmentMvAtMost(u32),
    /// "a basic land card or Gate card" (Open the Gates, Circuitous Route).
    BasicLandOrGate,
    /// A card with mana value N or less (Beseech the Queen, resolved from `ManaValueAtMostLands`).
    ManaValueAtMost(u32),
    /// "a card with mana value less than or equal to the number of lands you control" (Beseech the
    /// Queen): counted as the search resolves, into `ManaValueAtMost`.
    ManaValueAtMostLands,
    /// A card with any of these subtypes ("an Aura, God, or Demigod card": Invasion of Theros).
    AnySubtype(&'static [&'static str]),
    /// An Aura or Equipment card (Open the Armory).
    AuraOrEquipment,
    /// A permanent card with mana value X or less (Wargate); resolved to `PermanentMvAtMost`.
    PermanentMvAtMostX,
    /// A permanent card with mana value at most this.
    PermanentMvAtMost(u32),
    /// A permanent card (Planar Bridge).
    Permanent,
    /// A nonlegendary creature card of this color (WUBRG index) with mana value at most this
    /// (Woodland Bellower: green, 3).
    NonlegendaryColoredCreatureMvAtMost(u8, u32),
    /// Lane C: an instant or sorcery card with mana value at most this (Spellseeker: 2).
    InstantOrSorceryMvAtMost(u32),
    /// An artifact creature card (Sphinx Summoner; lane D).
    ArtifactCreature,
    /// Lane A: a snow permanent card, a legendary card, or a Saga card (Search for Glory).
    LpASnowLegendaryOrSaga,
    /// Lane GU: a noncreature artifact card (Arcum Dagsson).
    LpGuNoncreatureArtifact,
    /// Lane PA (Personal Tutor): a sorcery card.
    LpPaSorcery,
    /// Lane PA (Firemind's Foresight): an instant card with this mana value.
    LpPaInstantMv(u32),
    /// Lane PA (Whir of Invention): an artifact card with mana value X or less; resolved
    /// to `LpPaArtifactMvAtMost` as the search starts.
    LpPaArtifactMvAtMostX,
    LpPaArtifactMvAtMost(u32),
    /// Lane PA (Ringsight): a card that shares a color with a legendary creature you control;
    /// resolved to `LpPaColors` (those creatures' colors) as the search starts.
    LpPaSharesColorWithYourLegendaryCreature,
    LpPaColors([bool; 5]),
    /// Lane PA (Map the Frontier, Prishe's Wanderings): a basic land card or a card with this
    /// subtype.
    LpPaBasicLandOr(&'static str),
    /// Lane PA (Into the North): a snow land card.
    LpPaSnowLand,
    /// Lane PA (Secret Salvage): a card with the same name as this card.
    LpPaSameNameAs(crate::ObjId),
    /// Lane PD: a legendary creature card (War of the Last Alliance).
    LpPdLegendaryCreature,
    /// Lane PD: a creature, instant, or sorcery card with mana value at most N (Bring to Light).
    LpPdCreatureInstantSorceryMvAtMost(u32),
    /// Lane PD: a basic land card or a Town card, not the card definition named (Reach the
    /// Horizon: "with different names"; narrowed to the first card's name after it's found).
    LpPdBasicOrTownNot(Option<usize>),
    /// pool-grow (Magda, Brazen Outlaw): an artifact card or a card with this subtype.
    LpPaArtifactOrSubtype(&'static str),
    /// pool-grow r1: a legendary card (Thalia's Lancers).
    GrowLegendary,
    /// Pool-grow round 3 (lane PD): a legendary card (Captain Sisay).
    GrPdLegendary,
    /// pool-grow round 4 (Sarkhan's Triumph): a creature card with this subtype.
    LpPaSubtypeCreature(&'static str),
    /// pool-grow round 5 (Merchant Scroll): a blue instant card.
    G5BlueInstant,
    /// Pool-grow round 6 (Recruiter of the Guard): a creature card with toughness at most this.
    GrPcCreatureToughnessAtMost(i32),
    /// Pool-grow round 6 (Skyshroud Poacher): a permanent card with this subtype ("an Elf permanent
    /// card").
    GrPcPermanentSubtype(&'static str),
    /// Pool-grow round 7 (Dragon's Approach): a creature card with this subtype ("a Dragon
    /// creature card").
    GrPcCreatureSubtype(&'static str),
    /// Pool-grow round 8 (lane PD): a basic Plains card or a creature card with mana value 1 or
    /// less (Starfield Shepherd).
    GrPdBasicPlainsOrCreatureMvAtMostOne,
    /// Pool-grow round 8 (lane PD): an artifact card with exactly this mana value (Oswald
    /// Fiddlebender).
    GrPdArtifactMvExactly(u32),
    /// Push 5 core, lane small3: a card of any of these kinds ("up to two planeswalker cards").
    W5cSmallAnyOf(crate::game::w5c_small::W5cSmallKinds),
    /// Push 5 core, lane mod1 (game/w5c_mod1.rs): "an instant card or a card with flash" ...
    W5cMod1(crate::game::w5c_mod1::W5cMod1Search),
    /// Push 5 core, round 2 lane stdm2: a card of any of these kinds with mana value at most this
    /// ("artifact, creature, and/or enchantment cards with mana value 1 or less").
    W5cStdm2AnyOfMvAtMost(crate::game::w5c_small::W5cSmallKinds, u32),
    /// Push 5 core, round 2, lane oth4: an instant card or a card with flash (printed; Mystical
    /// Teachings).
    W5cOth4InstantOrFlash,
    /// Push 5 core, round 2, lane oth5: a card of this kind (game/w5c_oth5.rs).
    W5cOth5(crate::game::w5c_oth5::W5cOth5Card),
    /// Push 5 core, lane kwt2: a nonland permanent card with mana value N or less (game/w5c_kwt2.rs).
    W5cKwt2NonlandPermanentMvAtMost(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchTo {
    Hand,
    Battlefield {
        tapped: bool,
    },
    /// Shuffle, then put the card on top.
    Top,
    /// On top, or onto the battlefield tapped instead if you control a permanent with this subtype
    /// (Embermouth Sentinel). Decided as the search resolves.
    TopOrTappedIfYouControl(&'static str),
    /// Into the graveyard.
    Graveyard,
    /// Onto the battlefield tapped with a stun counter on it.
    BattlefieldTappedStunned,
    /// Exile it; you may cast it without paying its mana cost this turn (Ugin's −11).
    ExileCastFreeThisTurn,
    /// Onto the battlefield tapped under this player's control (Yavimaya Dryad).
    BattlefieldTappedUnder(u8),
    /// Onto the battlefield with an additional +1/+1 counter (Neoform).
    BattlefieldPlusCounter,
    /// Onto the battlefield tapped; then, if you control `n` or more lands, untap it (Fabled
    /// Passage: 4).
    BattlefieldTappedUntapIfLands(u8),
    /// Opposition Agent: exiled instead, playable by the searcher's opponent for as long as it
    /// stays exiled, with mana of any color.
    ExiledForOpponent,
    /// Onto the battlefield tapped if it's a land card, otherwise into your hand (Archdruid's
    /// Charm).
    TappedIfLandElseHand,
    /// Exiled face down; the searcher may play it for as long as it remains exiled (Hoarding
    /// Broodlord).
    ExileFaceDownPlayable,
    /// Lane PA (Long-Term Plans): shuffle, then put the card third from the top.
    LpPaThirdFromTop,
    /// Lane PA (Dina's Guidance): reveal it and leave it in the library until the next effect
    /// puts it where its controller chooses (`LpPaEffect::FoundToHandOrGraveyard`).
    LpPaHold,
    /// Lane PD: the card stays in the library, held in `LpPdState::held` for the effect after the
    /// search (Verdant Mastery); held cards aren't offered again.
    LpPdHold,
}

/// What a static ability affects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    This,
    /// Attacking tokens you control (Bone-Cairn Butcher).
    YourAttackingTokens,
    YourCreatures,
    /// Creatures you control with a +1/+1 counter on them.
    YourCreaturesWithCounters,
    /// The creature this Equipment or Aura is attached to.
    Attached,
    /// Other creatures you control with flying (printed or granted until end of turn).
    OtherYourFliers,
    /// Other creatures you control with this subtype.
    OtherYourSubtype(&'static str),
    /// Creatures you control of the source's chosen color.
    YourCreaturesOfChosenColor,
    /// Creatures you control of the source's chosen creature type.
    YourCreaturesOfChosenType,
    /// Untapped creatures you control with this subtype ("Untapped Dragons you control").
    YourUntappedSubtype(&'static str),
    /// Attacking creatures you control (Berserkers' Onslaught).
    YourAttackingCreatures,
    /// Artifact creatures you control (Thopter Engineer).
    YourArtifactCreatures,
    /// Other creatures you control (Nylea, God of the Hunt).
    OtherYourCreatures,
    /// Every land on the battlefield (Yavimaya, Cradle of Growth).
    EachLand,
    /// Land creatures you control (Sylvan Advocate).
    YourLandCreatures,
    /// Other permanents you control, of any type (Avacyn, Angel of Hope).
    OtherYourPermanents,
    /// Creatures your opponents control (Elesh Norn, Grand Cenobite).
    OpponentsCreatures,
    /// Other artifact creatures you control (Cyberdrive Awakener).
    OtherYourArtifactCreatures,
    /// Other enchantments you control (Sterling Grove).
    OtherYourEnchantments,
    /// Creatures with flying, printed or until end of turn; anyone's (Gravitational Shift).
    CreaturesWithFlying,
    /// Creatures without flying (printed or until end of turn); anyone's (Gravitational Shift).
    CreaturesWithoutFlying,
    /// Tapped creatures you control (Sword of the Paruns).
    YourTappedCreatures,
    /// Untapped creatures you control (Sword of the Paruns).
    YourUntappedCreatures,
    /// Other non-Human creatures you control, by printed creature types (Mikaeus, the
    /// Unhallowed); a changeling is a Human, so it's left out.
    OtherYourNonHumanCreatures,
    /// Other colorless creatures you control (It That Heralds the End).
    OtherYourColorlessCreatures,
    /// Other tapped creatures you control (Adept Watershaper).
    OtherYourTappedCreatures,
    /// Creatures you control with a mana ability, as printed (Raggadragga, Goreguts Boss).
    YourCreaturesWithManaAbility,
    /// Creature tokens you control (Caretaker's Talent).
    YourCreatureTokens,
    /// All creatures of the source's chosen color, anyone's (Gauntlet of Power).
    CreaturesOfChosenColor,
    /// Other permanents you control with this subtype, any card type (Scion of Oona: "Other
    /// Faeries you control have shroud").
    OtherYourSubtypePermanents(&'static str),
    /// Lane T (poison): creatures you control with toxic, printed or granted until end of turn
    /// (`Game::toxic_of`; Skrelv's Hive).
    YourCreaturesWithToxic,
    /// Lane S (Light-Paws): creatures you control with an Aura attached ("Creatures you control
    /// that are enchanted": Guardian's Magemark).
    YourEnchantedCreatures,
    /// Lane H: modified creatures you control (Kodama of the West Tree; `Game::lph_is_modified`).
    LpHModifiedYourCreatures,
    /// Lane J: every creature with this subtype, anyone's, the source too (Deranged Hermit:
    /// "Squirrel creatures get +1/+1."), by printed creature types as `OtherYourSubtype`.
    LpJSubtypeCreatures(&'static str),
    /// Push 5 core, lane meta3 (game/w5c_meta3.rs): other creatures with this subtype, anyone's
    /// (Lord of Atlantis), by printed creature types as `LpJSubtypeCreatures`.
    W5cMeta3OtherSubtypeCreatures(&'static str),
    /// Push 5 core, lane meta3: creature tokens, anyone's (Illness in the Ranks).
    W5cMeta3CreatureTokens,
    /// Push 5 core, lane meta3: creatures of the source's chosen type your opponents control
    /// (Plague Engineer).
    W5cMeta3OpponentsCreaturesOfChosenType,
    /// Lane F: equipped creatures you control (Firion, Wild Rose Warrior), `Game::lpf_equipped`.
    LpFYourEquippedCreatures,
    /// Lane F: creatures you control that are enchanted or equipped (Halvar, God of Battle): an Aura
    /// or an Equipment attached to it, anyone's (`Game::lpf_enchanted_or_equipped`).
    LpFYourEnchantedOrEquippedCreatures,
    /// Lane A: creatures you control with a divinity counter on them (Kindred Boon;
    /// `Game::lpa_has_divinity`).
    LpAYourCreaturesWithDivinity,
    /// Lane U: other creatures you control of the source's chosen creature type, changelings
    /// included (Morophon, the Boundless).
    LpUOtherYourCreaturesOfChosenType,
    /// Lane V: each creature, anyone's (Coat of Arms).
    LpVEachCreature,
    /// Lane GU: artifacts you control, of any type (Darksteel Forge, Indomitable Archangel).
    LpGuYourArtifacts,
    /// Lane PD: planeswalkers you control (Shalai, Voice of Plenty).
    LpPdYourPlaneswalkers,
    /// pool-grow round 4 (Legion's Initiative): creatures you control of this color (WUBRG index).
    LpPaYourCreaturesOfColor(u8),
    /// Pool-grow r5: every creature of the source's chosen creature type, anyone's (Steely
    /// Resolve).
    G5CreaturesOfChosenType,
    /// Pool-grow r9: other untapped creatures you control (Saryth, the Viper's Fang).
    G9OtherYourUntappedCreatures,
    /// Pool-grow r9: other artifacts you control (Inspirit, Flagship Vessel).
    G9OtherYourArtifacts,
    /// Core lane H: other creatures you control with a counter of any kind on them.
    W3cHOtherYourCreaturesWithCounters,
    /// Cards push 4, core lane p910: "creatures you control with counters on them", of any kind (Nev,
    /// the Practical Dean).
    W4cP910YourCreaturesWithAnyCounter,
    /// Push 4 core, lane ready5: other legendary creatures you control (Arvad the Cursed).
    W4cReady5OtherYourLegendaryCreatures,
    /// Push 5 core, lane cnt1: each legendary creature you control (Heroes' Podium).
    W5cCnt1YourLegendaryCreatures,
    /// Lane small: tokens you control with this subtype, any card type ("Zombie tokens you control").
    W4cSmallYourSubtypeTokens(&'static str),
    /// Push 5 core, lane small: creatures you control with either subtype, each counted once
    /// ("Insects and Spiders you control", "Goblins and/or Orcs"); `true`: other ones only.
    W5cSmallYourEither(&'static str, &'static str, bool),
    /// Push 5 core, lane small: creatures you control that are tokens and/or have this subtype,
    /// each counted once ("creatures you control that are Zombies and/or tokens").
    W5cSmallYourSubtypeOrToken(&'static str),
    /// Push 5 core, lane small3: creatures you control with any of these subtypes, each counted
    /// once ("Skeletons, Vampires, and Zombies you control").
    W5cSmallYourAnyOf(&'static [&'static str]),
    /// Push 5 core, lane mod2: other creatures you control with any of these subtypes, each counted
    /// once (Kaheera: "Each other creature you control that's a Cat, Elemental, ..."; game/w5c_mod2.rs).
    W5cMod2OtherYourAnyOf(&'static [&'static str]),
    /// Push 5 core, lane scope: permanents in any of these, each once (game/w5c_scope.rs).
    W5cScope(&'static [crate::game::w5c_scope::W5cScopeOf]),
    /// Push 5 core, round 2, lane oth4: creatures without this subtype, anyone's (Harmonious
    /// Archon: "Non-Archon creatures"), by printed creature types and changeling (game/w5c_oth4.rs).
    W5cOth4NonSubtypeCreatures(&'static str),
    /// Push 5 core, round 2, lane oth4: historic creatures you control (artifact, legendary or
    /// Saga; CR 700.6).
    W5cOth4YourHistoricCreatures,
    /// Push 5 core, lane cnt2: artifact creatures and creatures with this subtype you control, each
    /// counted once ("Artifact creatures and Heroes you control"; game/w5c_cnt2.rs).
    W5cCnt2YourArtifactCreaturesOrSubtype(&'static str),
    /// Push 5 core, round 2, lane ctrs (game/w5c_ctrs.rs).
    W5cCtrs(crate::game::w5c_ctrs::W5cCtrsScope),
}

/// What a scaled static ability counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    /// Permanents you control with this subtype ("for each Forest you control").
    PerYouControlSubtype(&'static str),
    /// Fellowship counters on the source.
    PerFellowshipCounter,
    /// Creatures you control ("power is equal to the number of creatures you control").
    PerCreatureYouControl,
    /// Other creatures you control with base power 1 (Zinnia).
    PerOtherYourCreatureBasePowerOne,
    /// Creatures you control with base power or toughness 1 (Sword of the Squeak).
    PerYourCreatureBasePowerOrToughnessOne,
    /// Colors among permanents you control (Faeburrow Elder).
    PerColorAmongYourPermanents,
    /// The source's own kind of counters (Chitterspitter's acorn counters).
    PerKindCounter,
    /// Artifacts you control (Cranial Plating).
    PerArtifactYouControl,
    /// Enchantments on the battlefield other than the source (Ancestral Mask).
    PerOtherEnchantmentOnBattlefield,
    /// Cards you've drawn this turn (Knowledge Is Power).
    PerCardDrawnThisTurn,
    /// Other creatures on the battlefield with flying, printed or granted until end of turn (Pride
    /// of the Clouds).
    PerOtherCreatureWithFlying,
    /// Cards in all players' hands (Multani, Maro-Sorcerer).
    PerCardInAllHands,
    /// The number of cards in all graveyards (Lord of Extinction).
    PerCardInAllGraveyards,
    /// Slime counters on the affected permanent itself (`Object::slime`; Toxrill, the Corrosive:
    /// "Creatures you don't control get -1/-1 for each slime counter on them").
    PerSlimeCounterOnIt,
    /// Creatures that entered the battlefield under your control this turn (Kinbinding;
    /// `Game::creatures_entered`).
    PerCreatureEnteredUnderYourControlThisTurn,
    /// Other creatures you control with flying, printed or granted until end of turn (Skycat
    /// Sovereign).
    PerOtherYourCreatureWithFlying,
    /// Lands you control (Blackblade Reforged).
    PerLandYouControl,
    /// Enchantments you control (Ethereal Armor).
    PerEnchantmentYouControl,
    /// Artifacts and/or enchantments you control (All That Glitters).
    PerArtifactOrEnchantmentYouControl,
    /// Auras attached to the permanent this is attached to, anyone's, this one included
    /// (Auramancer's Guise).
    PerAuraAttachedToIt,
    /// Auras you control that are attached to a creature (Sage's Reverie).
    PerYourAuraAttachedToCreature,
    /// Lane S (Light-Paws): Auras attached to the source itself, anyone's (Kor Spiritdancer: "for
    /// each Aura attached to it").
    PerAuraAttachedToThis,
    /// Auras and Equipment attached to the permanent this is attached to, anyone's, this one
    /// included (Mantle of the Ancients).
    PerAuraOrEquipmentAttachedToIt,
    /// Lane P: creature cards in all graveyards (Bonehoard, Cruel Somnophage).
    PerCreatureCardInAllGraveyards,
    /// Lane N: creature cards in all graveyards (Mortivore, Nighthowler).
    LpNCreatureCardsInAllGraveyards,
    /// Lane N: cards in the chosen player's graveyard (Sewer Nemesis: the source's chosen mode 1 is
    /// its controller, otherwise their opponent, as Saskia's "choose a player").
    LpNCardsInChosenPlayersGraveyard,
    /// Lane N: Crabs, Oozes, and/or Horrors you control, this one included (Uchuulon).
    LpNCrabsOozesHorrorsYouControl,
    /// Lane F: Equipment attached to the creature the static applies to (Bruenor Battlehammer:
    /// "Each creature you control gets +2/+0 for each Equipment attached to it.").
    LpFEquipmentAttachedToIt,
    /// Lane F: Auras and Equipment attached to the source itself, anyone's (Kellan, the
    /// Fae-Blooded: "for each Aura and Equipment attached to Kellan").
    LpFAuraOrEquipmentAttachedToThis,
    /// Lane V: per other creature on the battlefield that shares a creature type with the creature
    /// it applies to (Coat of Arms), see `Game::lpv_shares_creature_type`.
    LpVPerOtherCreatureSharingTypeWithIt,
    /// Lane DK: permanents you control that are Spirits and/or enchantments, this one included
    /// (Katilda, Dawnhart Martyr and Katilda's Rising Dawn; `Game::lpdk_spirits_or_enchantments`).
    LpDkSpiritsOrEnchantmentsYouControl,
    /// Lane PB: opponents whose life total is less than half their starting life total (Anya,
    /// Merciless Angel), `Game::mppb_scale`.
    MpPbOpponentsBelowHalfStartingLife,
    /// Pool-grow round 8 (lane PD): creatures and/or enchantments you control, each counted once
    /// (Strength of the Harvest).
    GrPdCreatureOrEnchantmentYouControl,
    /// pool-grow round 10 (Enigma Drake, Haughty Djinn): instant and sorcery cards in your graveyard.
    LpPaInstantSorceryInYourGraveyard,
    /// Push 3 core, lane A: any count source, read continuously (game/w3c_a.rs).
    W3cA(&'static crate::game::w3c_a::W3cACount),
    /// Core lane H: "for each [kind] counter on" the source.
    W3cHPerCounterOnSource(W3cHKinds),
}

/// A condition on a static ability ("as long as ...").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaticCondition {
    /// Threshold: seven or more cards in your graveyard.
    Threshold,
    /// The source is untapped.
    Untapped,
    /// The source has at least this many +1/+1 counters.
    CountersAtLeast(i32),
    /// Your life total is at least this.
    LifeAtLeast(i32),
    /// Its controller controls a creature with a counter (of any kind) on it.
    ControlCreatureWithCounter,
    /// The source hasn't dealt damage since it entered the battlefield (Karakyk Guardian).
    HasntDealtDamage,
    /// The source's mode, chosen as it entered, is this one (the Sieges).
    ChosenMode(u8),
    /// At least this many different kinds of counters among creatures its controller controls.
    CounterKindsAmongYoursAtLeast(u8),
    /// The source has at least this many quest counters.
    QuestCountersAtLeast(i32),
    /// Its controller has the city's blessing (ascend).
    CitysBlessing,
    /// Its controller controls at least this many lands.
    ControlLandsAtLeast(u8),
    /// The creature the source is attached to is tapped (`true`) or untapped (`false`) (Sword of
    /// the Paruns).
    AttachedTapped(bool),
    /// The creature the source is attached to is this color, WUBRG index (Shield of the Oversoul).
    AttachedIsColor(u8),
    /// The source's controller has completed a dungeon (Nadaar).
    CompletedDungeon,
    /// Its controller controls at least this many artifacts (Teething Wurmlet: three). Printed card
    /// types are counted, as `ControlLandsAtLeast` does.
    ControlArtifactsAtLeast(u8),
    /// The source Class is at this level or higher (CR 716: a Class's level 2 and 3 statics), see
    /// `Game::class_level`.
    ClassLevelAtLeast(u8),
    /// Another Aura is attached to the creature the source is attached to (Face of Divinity).
    AttachedHasAnotherAura,
    /// This color (WUBRG index) isn't in the source's controller's commander's color identity
    /// (with a partner, either's); with no commander, no color is (Commander's Plate).
    OutsideCommanderIdentity(u8),
    /// Its controller controls at least this many enchantments (Hallowed Haunting: seven), printed
    /// card types counted, as `ControlArtifactsAtLeast` does.
    ControlEnchantmentsAtLeast(u8),
    /// The source has at least this many kind counters (`Object::kind_counters`: a Spacecraft's
    /// charge counters; Deep Space 9's "9+ | ...").
    KindCountersAtLeast(i32),
    /// Lane T (poison): corrupted, an opponent has at least this many poison counters (1v1: the
    /// opponent; Skrelv's Hive: 3).
    OpponentPoisonAtLeast(u8),
    /// Lane J: its controller controls at least this many creatures (Jetmir, Nexus of Revels: 3, 6,
    /// 9), counted with `Game::creatures`.
    LpJControlCreaturesAtLeast(u8),
    /// Lane J: lieutenant, its controller controls their commander (Thunderfoot Baloth), as
    /// `Condition::ControlCommander`.
    LpJControlCommander,
    /// Lane G: there are at least this many land cards in its controller's graveyard (Elvish
    /// Reclaimer: three).
    LpGLandCardsInGraveyardAtLeast(u8),
    /// Lane F: the source is equipped (Cloud, Planet's Champion: "as long as Cloud is equipped").
    LpFSourceEquipped,
    /// Lane A: its controller has at least this much life more than their starting life total
    /// (Righteous Valkyrie: 7), as `Condition::LifeAtLeastStartingPlus`.
    LpALifeAtLeastStartingPlus(i32),
    /// Lane O: an opponent's life total is less than half their starting life total (Anya,
    /// Merciless Angel; two players: the opponent).
    LpOOpponentBelowHalfStartingLife,
    /// Lane V: its controller has at least the first life and an opponent has at most the second
    /// (Blood Baron of Vizkopa: 30 and 10).
    LpVLifeAtLeastOpponentAtMost(i32, i32),
    /// Lane V: the top card of its controller's library is black (Vampire Nocturnus).
    LpVTopOfLibraryBlack,
    /// Lane PA: the creature the source is attached to is blocking or blocked by a creature with
    /// one of these creature types (Sting, the Glinting Dagger: a Goblin or Orc).
    LpPaAttachedBlockingOrBlockedBySubtype(&'static [&'static str]),
    /// "as long as you control a [subtype]" (Drover of the Mighty: Dinosaur; lane PB).
    LpPbControlSubtype(&'static str),
    /// Delirium: four or more card types among cards in your graveyard (Deathcap Cultivator;
    /// lane PB).
    LpPbDelirium,
    /// Lane PB: you control at least `.1` permanents with printed subtype `.0` (Gatebreaker Ram:
    /// two or more Gates).
    LpPbControlSubtypeAtLeast(&'static str, u8),
    /// Celebration: "as long as two or more nonland permanents entered the battlefield under your
    /// control this turn" (game/w3c_f.rs).
    W3cFCelebration,
    /// "as long as an artifact entered the battlefield under your control this turn" (Sentinel Sarah
    /// Lyons; game/w3c_f.rs).
    W3cFArtifactEntered,
    /// Push 5 core, lane small3: the count (for the source's controller, `other` meaning not the
    /// source) is at least N ("as long as you control at least three other snow permanents").
    W5cSmallCountAtLeast(&'static crate::game::w3c_a::W3cACount, i32),
    /// Push 5 core, lane meta1: card types among cards exiled with the source (game/w5c_meta.rs).
    W5cMeta(crate::game::w5c_meta::W5cMetaStaticCond),
    /// Push 5 core, round 2 lane stdm2: "as long as you haven't cast a spell this turn", "as long as
    /// you've lost life this turn" (game/w5c_stdm2.rs).
    W5cStdm2(crate::game::w5c_stdm2::W5cStdm2Static),
    /// Push 5 core, lane scope: "As long as this creature is monstrous" (game/w5c_scope.rs).
    W5cScopeMonstrous,
    /// Push 5 core, lane stdm1 (game/w5c_stdm1.rs).
    W5cStdm1(crate::game::w5c_stdm1::W5cStdm1StaticCond),
    /// Push 5 core, round 2, lane oth4: "as long as another creature entered the battlefield under
    /// your control this turn" (game/w5c_oth4.rs).
    W5cOth4OtherCreatureEntered,
    /// Push 5 core, round 2, lane oth5: "as long as it's attacking" (game/w5c_oth5.rs).
    W5cOth5(crate::game::w5c_oth5::W5cOth5While),
    /// Push 5 core, lane kwt1: you have an enduring story (game/w5c_kwt1.rs).
    W5cKwt1EnduringStory,
    /// Push 5 core, round 2, lane ctrs: about the source (game/w5c_ctrs.rs).
    W5cCtrs(crate::game::w5c_ctrs::W5cCtrsStatic),
}

/// A static ability that changes characteristics (CR 604, 613 layers 6 and 7c).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Static {
    pub scope: Scope,
    /// "During your turn".
    pub your_turn_only: bool,
    pub condition: Option<StaticCondition>,
    /// An extra creature type it gives.
    pub subtype: Option<&'static str>,
    /// The creature loses all abilities (layer 6) and has this base power and toughness (layer 7b).
    pub lose_abilities: bool,
    pub base_pt: Option<(i32, i32)>,
    /// Protection from these colors, WUBRG (CR 702.16).
    pub protection: [bool; 5],
    /// Multiply power and toughness by a count.
    pub scale: Option<Scale>,
    pub power: i32,
    pub toughness: i32,
    pub keywords: Keywords,
    /// Sets the colors of what it applies to (Witness Protection: green and white; Imprisoned in
    /// the Moon: colorless).
    pub set_colors: Option<[bool; 5]>,
    /// What it applies to is a land and no other card type, with "{T}: Add {C}" (Imprisoned in the
    /// Moon). Supertypes stay.
    pub becomes_land: bool,
}

/// What an emblem does (CR 114).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmblemKind {
    /// Creatures you control get +2/+2 and have vigilance, trample and indestructible.
    VivienAnthem,
    /// Whenever a player casts a spell, its owner's card's trigger number `trigger` happens (Kaito).
    OnAnySpellCast { trigger: usize },
    /// Creatures you control get +2/+2 and have flying (Elspeth, Sun's Champion).
    ElspethAnthem,
    /// Creatures you control get +3/+3 and have trample (Garruk, Cursed Huntsman).
    GarrukAnthem,
    /// "You have no maximum hand size."
    NoMaxHandSize,
    /// "Lands you control have indestructible." (Nissa, Who Shakes the World)
    LandsIndestructible,
    /// An emblem with a triggered ability: trigger number `trigger` of the card that made it
    /// (written with `When::Never`) happens whenever `when` fires for the emblem's owner.
    Triggered { when: When, trigger: usize },
    /// "Whenever you cast a [color] spell, ...": trigger number `trigger` of the card that made it
    /// (written with `When::Never`), for its owner's spells of `color` (a `Color` index; Chandra,
    /// Dressed to Kill: red). The trigger's `extra` is that spell.
    OnYourColorSpellCast { color: usize, trigger: usize },
    /// "Swamps you control have '{T}: Add {B}{B}{B}{B}.'" (Liliana of the Dark Realms): each Swamp
    /// you control adds {B}{B}{B} more as it taps for mana.
    SwampsAddFourBlack,
    /// "Creatures you control have double strike, trample, hexproof, and haste." (Domri Rade's −7;
    /// pool-grow r9, `Game::g9_keywords`)
    G9DomriRade,
}

/// Which looked-at card may be picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Any,
    CreaturePowerAtMost(i32),
    InstantOrSorcery,
    /// A creature card with mana value at most the number of lands you control.
    CreatureMvAtMostLands,
    CreatureOrLand,
    /// A land card.
    Land,
    /// An instant, a sorcery, or a card with this subtype ("an instant, sorcery, or Dragon card").
    InstantSorceryOrSubtype(&'static str),
    /// An enchantment card.
    Enchantment,
    /// A non-Human creature card (Kinnan, Bonder Prodigy).
    NonHumanCreature,
    /// A permanent card with an odd mana value (Desecrate Reality).
    PermanentOddManaValue,
    /// A creature card with mana value at most this (Barrowin of Clan Undurr: 3).
    CreatureManaValueAtMost(u32),
    /// A creature or planeswalker card (Takenuma, Abandoned Mire).
    CreatureOrPlaneswalker,
    /// A noncreature, nonland card (Narset, Parter of Veils).
    NoncreatureNonland,
    /// A non-Human creature card with mana value at most this (Invasion of Ikoria).
    NonHumanCreatureManaValueAtMost(u32),
    /// A card with any of these subtypes; changeling counts for creature types (Eclipsed Elf: an
    /// Elf, Swamp, or Forest card).
    SubtypesAny(&'static [&'static str]),
    /// A permanent card (Midnight Tilling; lane S).
    Permanent,
    /// Lane GU: an artifact card (Muzzio, Visionary Architect).
    LpGuArtifact,
    /// Lane PA: an Aura, creature, or planeswalker card (Ajani, Mentor of Heroes).
    LpPaAuraCreatureOrPlaneswalker,
    /// Lane PB: a historic card (artifact, legendary or Saga; CR 700.6) (Monumental Henge).
    LpPbHistoric,
    /// pool-grow round 4 (Ureni of the Unwritten): a creature card with this subtype.
    LpPaSubtypeCreature(&'static str),
    /// Push 5 core, lane small: a creature card.
    W5cSmallCreature,
    /// Push 5 core, lane small3: a card of any of these kinds ("an enchantment or land card").
    W5cSmallAnyOf(crate::game::w5c_small::W5cSmallKinds),
    /// Push 5 core, lane meta2: a non-Avatar creature card or a planeswalker card (Overlord of the
    /// Balemurk).
    W5cMeta2NonAvatarCreatureOrPlaneswalker,
    /// Push 5 core, lane meta3: a colorless card (Ancient Stirrings; game/w5c_meta3.rs).
    W5cMeta3Colorless,
    /// Push 5 core, lane attack: this pick, and taking one isn't optional when one can be taken
    /// ("return a creature card from your graveyard"; game/w5c_attack.rs).
    W5cAttackMust(&'static Pick),
    /// Push 5 core, lane oth3: a land card or a card with {X} in its mana cost (game/w5c_oth3.rs).
    W5cOth3LandOrX,
    /// Push 5 core, lane cnt1: a legendary creature card (Heroes' Podium, Kolvori).
    W5cCnt1LegendaryCreature,
    /// Push 5 core, lane zone1: a Plains card or a nonland permanent card with mana value 3 or less
    /// (There's Coffee in that Nebula; game/w5c_zone1.rs).
    W5cZone1PlainsOrSmallPermanent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookTo {
    Hand,
    Top,
    Battlefield,
    /// Stays in exile; you may play it until the end of your next turn.
    PlayFromExile,
    /// Stays in exile; you may play it this turn.
    PlayFromExileThisTurn,
    /// Onto the battlefield tapped.
    BattlefieldTapped,
    /// Onto the battlefield with two +1/+1 counters.
    BattlefieldTwoCounters,
    /// Onto the battlefield tapped and attacking; returned to its owner's hand at end of combat
    /// (Arthur, Marigold Knight; `Game::hand_at_end_combat`).
    BattlefieldAttackingReturnAtEndOfCombat,
    /// Onto the battlefield, with three +1/+1 counters if its mana value is 3 or less (Turntimber
    /// Symbiosis).
    BattlefieldThreeCountersIfMvAtMost3,
    /// Lane D: may be played until the end of the chooser's next turn, spending mana as though it
    /// were mana of any color to cast it (You Find Some Prisoners).
    PlayFromExileAnyColor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LookRest {
    Graveyard,
    /// Into the graveyard, and one card must be taken if any can ("Put one of them into your hand").
    GraveyardTakeOne,
    /// Into the graveyard, after taking two (one at a time) ("Put two of them into your hand").
    GraveyardTakeTwo,
    /// Into the graveyard; if no card was taken, a +1/+1 counter on the source (Ainok Wayfarer).
    GraveyardElseCounter,
    /// The bottom of the library in a random order.
    BottomRandom,
    /// Each one you may put into your graveyard; the rest stay on top (Traveling Botanist).
    MayGraveyard,
    /// The bottom of the library in the order you choose; one card must be taken if any can.
    BottomAnyOrderTakeOne,
    /// Lane GU: the bottom of the library in the order you choose; taking one is optional (Muzzio,
    /// Visionary Architect).
    LpGuBottomAnyOrder,
    /// pool-grow round 10 (Stock Up): two must be taken (one at a time) if they can; the rest on
    /// the bottom of the library in the order you choose.
    LpPaBottomTakeTwo,
    /// pool-grow round 10 (Pieces of the Puzzle): up to two taken (one at a time); the rest into the
    /// graveyard.
    LpPaGraveyardUpToTwo,
    /// Push 5 core, lane meta5: one must be taken if any can; the rest on the bottom of the library
    /// in a random order.
    W5cMeta5BottomRandomTakeOne,
    /// Push 5 core, lane meta5: two must be taken (one at a time) if they can; the rest on the
    /// bottom of the library in a random order.
    W5cMeta5BottomRandomTakeTwo,
    /// Push 5 core, lane oth3: up to two taken (one at a time, each optional); the rest on the
    /// bottom of the library in a random order (game/w5c_oth3.rs).
    W5cOth3BottomRandomUpToTwo,
}

/// An intervening "if" clause, checked when the ability triggers and again on resolution
/// (CR 603.4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    /// The source has reached at least this stage (a gained triggered ability, Kellan). Checked
    /// when the ability would trigger.
    StageAtLeast(u8),
    /// Raid: you attacked this turn.
    Attacked,
    /// You control another creature with this subtype.
    ControlAnother(String),
    /// You control a creature with at least this power.
    ControlPowerAtLeast(i32),
    /// You control another creature with at least this power.
    ControlAnotherPowerAtLeast(i32),
    /// Morbid: a creature died this turn.
    CreatureDiedThisTurn,
    /// Always true (an unconditional "enters with" counter).
    Always,
    /// An opponent lost life this turn.
    OpponentLostLifeThisTurn,
    /// The source wasn't this creature type when it left the battlefield.
    SourceWasNot(&'static str),
    /// The source had a revival counter when it left the battlefield.
    HadRevival,
    /// Threshold: seven or more cards in your graveyard.
    Threshold,
    /// The source was kicked.
    Kicked,
    /// You control a creature with a counter (of any kind) on it.
    ControlCreatureWithCounter,
    /// "If you cast it": the source entered the battlefield as a resolving spell.
    CastIt,
    /// You've cast two or more spells this turn.
    CastTwoSpellsThisTurn,
    /// The source's mode, chosen as it entered, is this one (the Sieges).
    ChosenMode(u8),
    /// Both conditions hold.
    Both(Box<Condition>, Box<Condition>),
    /// A creature died under your control this turn.
    CreatureDiedUnderYourControlThisTurn,
    /// You've cast both a creature spell and a noncreature spell this turn.
    CastCreatureAndNoncreatureThisTurn,
    /// Creatures you control have total toughness at least this.
    TotalToughnessAtLeast(i32),
    /// It's your main phase.
    YourMainPhase,
    /// You have exactly this many cards in your hand (Triskaidekaphile).
    HandSizeExactly(u8),
    /// You control a creature with the greatest power, or tied for it, among all creatures.
    ControlGreatestPower,
    /// An opponent controls more lands than you (Loyal Warhound).
    OpponentControlsMoreLands,
    /// The source's X (as it was cast) is at least this (ravenous: "If X is 5 or more").
    XAtLeast(u8),
    /// It's the first combat phase of the turn.
    FirstCombatOfTurn,
    /// The source hasn't been exerted this turn.
    NotExertedThisTurn,
    /// You control at least this many artifacts.
    ControlArtifactsAtLeast(u32),
    /// The source is in a graveyard or exile (it died or was exiled).
    SourceInGraveyardOrExile,
    /// It was cast from its owner's hand ("if you cast it from your hand").
    CastFromHand,
    /// Its controller controls at least this many lands.
    ControlLandsAtLeast(u8),
    /// The cast creature spell (the trigger's `extra`) has power from `.0` through `.1` (checked as
    /// it triggers).
    CastPowerBetween(i32, i32),
    /// The source is tapped ("if this artifact is tapped", Mana Vault).
    SourceTapped,
    /// The source is untapped ("if this artifact is untapped", Howling Mine).
    SourceUntapped,
    /// It's its controller's turn (a "your draw step" trigger built on `When::EachDrawStep`).
    YourTurn,
    /// Its controller controls their commander (lieutenant: "if you control your commander").
    ControlCommander,
    /// It isn't its controller's turn. With `When::PlayerPlaysLand`: "whenever an opponent plays a
    /// land" (a land is played only on its player's own turn).
    NotYourTurn,
    /// Its controller controls at least `.1` permanents with subtype `.0` (Revel in Riches: ten or
    /// more Treasures).
    ControlSubtypeAtLeast(&'static str, u32),
    /// An opponent controls at least this many creatures (Defense of the Heart).
    OpponentControlsCreaturesAtLeast(u8),
    /// An opponent lost at least this much life this turn (Bloodchief Ascension: 2).
    OpponentLostLifeAtLeast(i32),
    /// The source has at least this many quest counters (Bloodchief Ascension: three).
    SourceQuestCountersAtLeast(i32),
    /// You've completed a dungeon (CR 309.7).
    CompletedDungeon,
    /// You have the initiative (CR 725).
    HaveInitiative,
    /// The source is a creature this turn from its own "this becomes a creature" ability
    /// (`Effect::BecomeCreatureUntilEotWith`): the ability it gains then (Raging Ravine's attack
    /// trigger).
    AnimatedByOwnAbility,
    /// Its controller gained life this turn (Witch of the Moors).
    YouGainedLifeThisTurn,
    /// Its controller has at least this much life (Felidar Sovereign: 40).
    LifeAtLeast(i32),
    /// No creatures are on the battlefield (Pyrohemia).
    NoCreaturesOnBattlefield,
    /// Its controller lost life this turn (Lunar Convocation: "if you gained and lost life this
    /// turn", with `Both` and `YouGainedLifeThisTurn`).
    YouLostLifeThisTurn,
    /// Its Class is at this level or higher (a Class's level 2 and 3 triggered abilities).
    ClassLevelAtLeast(u8),
    /// At least this much colorless mana was spent to cast the spell (Desecrate Reality's
    /// adamant: 3), with `Effect::StopUnlessCondition` before the adamant part.
    ColorlessSpentAtLeast(u32),
    /// Its controller created a token this turn (Bennie Bracks), from `Game::token_created_turn`.
    YouCreatedTokenThisTurn,
    /// Its controller controls at least this many lands with different names (The Necrobloom, Field
    /// of the Dead: seven).
    ControlLandsWithDifferentNamesAtLeast(u8),
    /// Its controller has at least this much life more than their starting life total (Angel of
    /// Destiny: 15).
    LifeAtLeastStartingPlus(i32),
    /// The source has one or more +1/+1 counters on it (The Ozolith).
    SourceHasCounters,
    /// Its controller controls no permanent with this subtype (Ophiomancer: "if you control no
    /// Snakes").
    ControlNoSubtype(&'static str),
    /// Its controller controls no creature with decayed (Jadar, Ghoulcaller of Nephalia).
    ControlNoCreatureWithDecayed,
    /// The source has at least this many kind counters (`Object::kind_counters`; Simic Ascendancy:
    /// twenty growth counters).
    SourceKindCountersAtLeast(i32),
    /// Its controller has cast at least this many instant and sorcery spells this turn
    /// (`Game::instants_sorceries_cast`; Case of the Ransacked Lab: four).
    InstantsSorceriesCastThisTurnAtLeast(u8),
    /// The source Case is solved (`Effect::SolveCase`): its "Solved" abilities.
    CaseSolved,
    /// The source Case isn't solved yet: its "To solve" end-step trigger (CR 719.3).
    CaseUnsolved,
    /// Its controller has sacrificed at least this many Clues this turn (`Game::clues_sacrificed`;
    /// Briarbridge Patrol: three).
    SacrificedCluesThisTurnAtLeast(u32),
    /// With `When::YouCast`: at least this much mana was spent to cast that spell
    /// (`Object::mana_spent`; Raggadragga: seven), checked as it triggers.
    ManaSpentToCastAtLeast(u32),
    /// A creature is on the battlefield (Lifeline: "if another creature is on the battlefield",
    /// checked after the dying creature has left).
    CreatureOnBattlefield,
    /// A creature its controller controlled dealt combat damage to a player this turn
    /// (`Game::combat_damaged_player`; 1v1: the opponent was dealt combat damage; Tymna's X is 1).
    OpponentDealtCombatDamageThisTurn,
    /// A player (either) lost at least this much life this turn (Y'shtola, Night's Blessed: four).
    PlayerLostLifeThisTurnAtLeast(i32),
    /// You control no permanent with this subtype other than the source (Thopter Assembly).
    ControlNoOtherSubtype(&'static str),
    /// No spells were cast last turn, by any player (the werewolves' front faces).
    NoSpellsCastLastTurn,
    /// A player cast two or more spells last turn (the werewolves' back faces).
    PlayerCastTwoOrMoreSpellsLastTurn,
    /// You have the city's blessing (ascend; Twilight Prophet's upkeep trigger).
    YouHaveCitysBlessing,
    /// Another creature (not the source) entered the battlefield under your control last turn
    /// (Ephara, God of the Polis; `Game::creature_entries`).
    CreatureEnteredUnderYourControlLastTurn,
    /// "If [mana] was spent to cast it" on an enters trigger (Wistfulness: {G}{G}, {U}{U}; by color,
    /// WUBRG): the permanent was cast and its paying sources made these pips
    /// (`Game::spent_could_include`; exact with `ManaExt::cast_only_from_single_color_pool`).
    ManaSpentToCastIncludes([u8; 5]),
    /// Lane T (poison): corrupted, an opponent has at least this many poison counters (1v1: the
    /// opponent; Contaminant Grafter: 3). An intervening "if" on a trigger (CR 603.4).
    OpponentPoisonAtLeast(u8),
    /// Lane T (poison): one or more players being attacked are poisoned (CR 122.1f: one or more
    /// poison counters). 1v1: the active player's opponent, with an attacker attacking them (not
    /// only planeswalkers) (Norn's Decree).
    AttackedPlayerPoisoned,
    /// Lane B: a Room's door `k` is unlocked (0 left, 1 right), so a door's triggered ability works
    /// only while that door is unlocked (Dusty Parlor, CR 709.5). Always true off the battlefield or
    /// for a card that isn't a Room.
    LpBDoorUnlocked(u8),
    /// Lane J: you control at least this many creatures (Epic Struggle: twenty).
    LpJControlCreaturesAtLeast(u8),
    /// Lane X (meld): "if [there are `graveyard_lands` or more land cards in your graveyard and] you
    /// both own and control [the source] and a [creature, or land if `partner_land`] named
    /// `partner`" (Gisela, the Broken Blade; Titania, Voice of Gaea): `Game::lpx_meld_ready`.
    LpXMeldReady {
        partner: &'static str,
        partner_land: bool,
        graveyard_lands: u8,
    },
    /// Lane A: its controller gained at least this much life this turn (Griffin Aerie: 3, Angelic
    /// Accord: 4), from `Game::life_gained_this_turn`.
    LpALifeGainedThisTurnAtLeast(i32),
    /// Lane A: the active player, an opponent, controls more creatures than you (Keeper of the
    /// Accord, on "each opponent's end step").
    LpAActiveOpponentControlsMoreCreatures,
    /// Lane A: the active player, an opponent, controls more lands than you (Keeper of the Accord).
    LpAActiveOpponentControlsMoreLands,
    /// Lane A: you control at least this many lands with the same name (Endless Atlas: three).
    LpALandsWithSameNameAtLeast(u8),
    /// Lane GU: you control no artifacts (Glimmervoid).
    LpGuControlNoArtifacts,
    /// Lane GU: it's your upkeep (Scourglass: "Activate only during your upkeep.").
    LpGuYourUpkeep,
    /// Lane PA: there is an Elf card in your graveyard and the source has a -1/-1 counter on it
    /// (Creakwood Safewright).
    LpPaElfCardAndSourceMinusCounter,
    /// Lane PA: the source has a time counter on it (impending's end step trigger).
    LpPaSourceHasTimeCounter,
    /// Lane PB: you control a red permanent (Kederekt Parasite's intervening "if", CR 603.4).
    LpPbControlRedPermanent,
    /// Lane PA: a creature with this subtype died under your control this turn (Brimaz, Blight of
    /// Oreskos: Phyrexian), as it last existed.
    LpPaSubtypeDiedUnderYouThisTurn(&'static str),
    /// Lane PA: the source is attached to a creature (reconfigure's unattach, CR 702.151a).
    LpPaSourceAttachedToCreature,
    /// Lane PA: it's the declare attackers step (Portal Mage: "enters during the declare attackers
    /// step").
    LpPaDuringDeclareAttackers,
    /// Lane PB: the active player has no cards in hand (Ghirapur Orrery's intervening "if").
    LpPbActivePlayerHandEmpty,
    /// Lane PD: you control a legendary creature (Rivendell: "Activate only if you control a
    /// legendary creature.").
    LpPdControlLegendaryCreature,
    /// Lane PB: the source is harnessed (The Soul Stone's ∞ ability).
    LpPbHarnessed,
    /// Lane PD: it's the enchanted player's turn (Tenuous Truce: "At the beginning of enchanted
    /// opponent's end step").
    LpPdEnchantedPlayersTurn,
    /// pool-grow r1: no permanents left the battlefield this turn (Sarevok, Deathbringer).
    GrowNoPermanentLeftThisTurn,
    /// pool-grow round 4 (Rith, Liberated Primeval): a creature an opponent controlled was dealt
    /// excess damage this turn (`LpPaState::excess`).
    LpPaOpponentDealtExcessThisTurn,
    /// pool-grow round 4 (Naktamun Lorespinner): a player has at most this many cards in hand.
    LpPaAPlayerHandAtMost(u8),
    /// pool-grow round 10 (Thran Quarry): you control no creatures.
    LpPaControlNoCreatures,
    /// Pool-grow round 12 (lane PD): a player has one or fewer cards in hand (Temple of the Dead).
    GrPdAPlayerHandAtMostOne,
    /// Pool-grow round 12 (lane PD): you have this many creature cards in your graveyard
    /// (Oversold Cemetery).
    GrPdCreatureCardsInYourGraveyardAtLeast(u8),
    /// Push 3 core, lane K: the defending player of the source (an attacker) controls more lands
    /// than you (Aerial Surveyor; CR 506.2, 508.5). Two players: the opponent, as
    /// `OpponentControlsMoreLands` (game/w3c_k.rs).
    W3cKDefendingPlayerControlsMoreLands,
    /// Push 3, core lane C (game/w3c_c.rs).
    W3cC(W3cIf),
    /// Push 3 core lane G (game/w3c_g.rs).
    W3cG(crate::game::w3c_g::W3cGCond),
    /// Push 3 core, lane E: you've cast this many or more spells this turn.
    W3cESpellsCastThisTurnAtLeast(u8),
    /// Celebration (an ability word, CR 207.2c): "if two or more nonland permanents entered the
    /// battlefield under your control this turn" (game/w3c_f.rs).
    W3cFCelebration,
    /// Revolt (an ability word, CR 207.2c): "if a permanent left the battlefield under your control
    /// this turn" (game/w3c_f.rs).
    W3cFRevolt,
    /// Core lane H: the count is at least this (game/w3c_h.rs).
    W3cHAtLeast(W3cHCount, i32),
    /// Core lane H: the count is less than this (game/w3c_h.rs).
    W3cHLessThan(W3cHCount, i32),
    /// Cards push 4, core lane p910: game/w4c_p910.rs.
    W4cP910(W4cP910Condition),
    /// Push 4 core, lane P3: you control this many untapped permanents of this subtype (High Perfect
    /// Morcant's cost, with `Activated::w4c_p3_tap`).
    W4cP3UntappedSubtypeAtLeast(&'static str, u8),
    /// Lane p2: the source isn't a token (Merchant of Truth: "a nontoken creature you control dies",
    /// itself included).
    W4cP2SourceIsntToken,
    /// Push 4 core lane zonecast2's (game/w4c_zonecast2.rs).
    W4cZonecast2(crate::game::w4c_zonecast2::W4zc2If),
    /// Push 4 core, lane trigcond: game/w4c_trigcond.rs.
    W4cTrigcond(crate::game::w4c_trigcond::W4cTrigcondCondition),
    /// Push 5 core, lane small: delirium, greatest toughness, mana value N or greater, power above
    /// base power (game/w5c_small.rs).
    W5cSmall(crate::game::w5c_small::W5cSmallCond),
    /// Push 5 core, lane meta5: a count at least N (game/w5c_meta5.rs).
    W5cMeta5(crate::game::w5c_meta5::W5cMeta5If),
    /// Push 5 core, lane meta1: animated for good by its own ability (game/w5c_meta.rs).
    W5cMeta(crate::game::w5c_meta::W5cMetaCond),
    /// Push 5 core, lane cond: monarch, toughness, tokens, life and creature comparisons
    /// (game/w5c_cond.rs).
    W5cCond(crate::game::w5c_cond::W5cCondIf),
    /// Push 5 core, lane cond: the inner condition doesn't hold ("if no creatures died this turn").
    /// Only for conditions about the game as it is (game/w5c_cond.rs).
    W5cCondNot(Box<Condition>),
    /// Push 5 core, lane post1: max speed (game/w5c_post1.rs).
    W5cPost1(crate::game::w5c_post1::W5cPost1Cond),
    /// Push 5 core, round 2 lane stdm2: void (game/w5c_stdm2.rs).
    W5cStdm2(crate::game::w5c_stdm2::W5cStdm2If),
    /// Push 5 core, lane cost1: "if its sneak cost was paid" (game/w5c_cost1.rs).
    W5cCost1(crate::game::w5c_cost1::W5cCost1If),
    /// Push 5 core, lane cost2: cast using web-slinging (game/w5c_cost2.rs).
    W5cCost2(crate::game::w5c_cost2::W5cCost2If),
    /// Push 5 core, lane cnt1: several counts at least N (game/w5c_cnt1.rs).
    W5cCnt1(crate::game::w5c_cnt1::W5cCnt1If),
    /// Push 5 core, lane kwt2: void, attacks while saddled (game/w5c_kwt2.rs).
    W5cKwt2(crate::game::w5c_kwt2::W5cKwt2Cond),
    /// Push 5 core, lane branch: what happened this turn, the source spell, the top card
    /// (game/w5c_branch.rs).
    W5cBranch(crate::game::w5c_branch::W5cBranchIf),
    /// Push 5 core, lane kwt1: dilemmas, an enduring story (game/w5c_kwt1.rs).
    W5cKwt1(crate::game::w5c_kwt1::W5cKwt1Cond),
    /// Push 5 core, round 2, lane ctrs (game/w5c_ctrs.rs).
    W5cCtrs(crate::game::w5c_ctrs::W5cCtrsCond),
    /// Push 5 core, lane oth1: entered, descended, activation counts (game/w5c_oth1.rs).
    W5cOth1(crate::game::w5c_oth1::W5cOth1If),
}

/// A spell's effect or a triggered ability: target slots, then effects in order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ability {
    pub targets: Vec<Filter>,
    pub effects: Vec<Effect>,
    pub condition: Option<Condition>,
    /// "You may ..." for the whole ability: the controller chooses on resolution.
    pub optional: bool,
    /// "Up to N targets": only this many slots must be filled (CR 115.1, 601.2c).
    pub min_targets: Option<usize>,
    /// All graveyard targets must come from a single graveyard.
    pub same_graveyard: bool,
    /// A modal triggered ability's modes ("choose one —"): if not empty, the controller picks one as
    /// the ability goes on the stack (CR 700.2b), and its targets come from that mode.
    pub modes: Vec<Ability>,
    /// "N damage divided as you choose among" its targets: the total, divided as it goes on the
    /// stack with at least 1 to each target (CR 601.2d). Zero for everything else.
    pub divide: u8,
    /// The divided total is the number of lands you control as it goes on the stack, instead of
    /// `divide` (Ureni: "X damage divided ..., where X is the number of lands you control").
    pub divide_lands: bool,
    /// "Each of X target ...": exactly the ability's X targets.
    pub targets_exactly_x: bool,
    /// "Choose any target, then choose another target for each time this spell was kicked"
    /// (Comet Storm): exactly 1 + `Game::times_kicked` of its slots are chosen.
    pub targets_one_plus_kicks: bool,
}

impl Ability {
    pub fn new(targets: Vec<Filter>, effects: Vec<Effect>) -> Ability {
        Ability {
            targets,
            effects,
            condition: None,
            optional: false,
            min_targets: None,
            same_graveyard: false,
            modes: Vec::new(),
            divide: 0,
            divide_lands: false,
            targets_exactly_x: false,
            targets_one_plus_kicks: false,
        }
    }

    pub fn optional(mut self) -> Ability {
        self.optional = true;
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    /// "When this creature enters" (CR 603.6a).
    Enters,
    /// "When this creature dies" (CR 603.6c, 603.10a).
    Dies,
    /// "Whenever you cast a noncreature spell" (prowess, CR 702.108).
    YouCastNoncreature,
    /// Only by an effect: a reflexive trigger or a granted ability.
    Never,
    /// "Whenever another creature you control enters".
    AnotherCreatureYouControlEnters,
    /// "Whenever this creature attacks" (CR 508.3a).
    Attacks,
    /// "Whenever you gain life for the first time each turn" (or "during each of your turns").
    YouGainLifeFirstTime { your_turn_only: bool },
    /// "Whenever you draw your second card each turn".
    YouDrawSecond,
    /// Landfall: "Whenever a land you control enters".
    LandYouControlEnters,
    /// "Whenever this creature deals combat damage to a player".
    DealsCombatDamageToPlayer,
    /// "Whenever equipped creature deals combat damage to a player".
    EquippedDealsCombatDamageToPlayer,
    /// "Whenever another nontoken creature dies" (any player's).
    AnotherNontokenCreatureDies,
    /// "Whenever another nontoken creature you control dies".
    AnotherNontokenCreatureYouControlDies,
    /// "Whenever this or another nontoken [subtype] you control enters".
    NontokenYouControlEntersWithSubtype(&'static str),
    /// "Whenever a creature you control with power N or greater enters".
    YourCreatureEntersWithPowerAtLeast(i32),
    /// "Whenever you attack with N or more creatures".
    YouAttackWithAtLeast(u8),
    /// "Whenever an opponent casts a spell".
    OpponentCasts,
    /// "Whenever you put one or more +1/+1 counters on this creature", at most once each turn.
    CountersPutOnThis,
    /// "Whenever one or more +1/+1 counters are put on another non-Hydra creature you control".
    CountersOnAnotherNonHydraYouControl,
    /// "Whenever a creature you control deals combat damage to a player".
    YourCreatureDealsCombatDamageToPlayer,
    /// "Whenever a creature you control deals combat damage during your turn": the creature fills
    /// a triggering slot, and the amount is the damage it dealt this step.
    YourCreatureDealsCombatDamageOnYourTurn,
    /// "Whenever an opponent loses life" (the amount travels with the trigger).
    OpponentLosesLife,
    /// "Whenever a source you control deals noncombat damage to an opponent" (with the amount).
    YourSourceDealsNoncombatDamageToOpponent,
    /// "Whenever you cast a spell".
    YouCast,
    /// Flurry (Tarkir: Dragonstorm): "Whenever you cast your second spell each turn".
    YouCastSecondSpell,
    /// "Whenever a nontoken creature you control without [subtype] dies"; slot 0 is that card.
    YourNontokenCreatureDiesWithout(&'static str),
    /// "At the beginning of combat on your turn", for a card in your graveyard.
    BeginCombatYourTurnFromGraveyard,
    /// "Whenever an opponent discards a card"; slot 0 is that card.
    OpponentDiscards,
    /// "Whenever equipped creature becomes untapped".
    EquippedBecomesUntapped,
    /// "Whenever you gain life" (every time).
    YouGainLife,
    /// "Whenever you attack": once per combat, when you declare one or more attackers.
    YouAttack,
    /// "Whenever another [subtype] you control enters".
    AnotherYouControlEntersWithSubtype(&'static str),
    /// "Whenever this creature or another creature you control dies".
    CreatureYouControlDies,
    /// "At the beginning of combat on your turn".
    BeginCombatYourTurn,
    /// "At the beginning of [your / each] end step".
    EndStep { your_turn_only: bool },
    /// "Whenever you cast a spell during an opponent's turn".
    YouCastOnOpponentsTurn,
    /// "At the beginning of [your / each] upkeep".
    Upkeep { your_turn_only: bool },
    /// "Whenever you draw a card".
    YouDraw,
    /// "Whenever an opponent draws a card".
    OpponentDraws,
    /// "Whenever you cast an instant or sorcery spell".
    YouCastInstantOrSorcery,
    /// Like `YouCastInstantOrSorcery`, with the spell in `extra` and, as the amount, how many
    /// instants and sorceries you cast before it this turn (Thousand-Year Storm).
    YouCastInstantOrSorceryCounted,
    /// "Whenever you cast a noncreature or [subtype] spell".
    YouCastNoncreatureOrSubtype(&'static str),
    /// "Whenever a creature an opponent controls enters".
    CreatureOpponentControlsEnters,
    /// A Saga's chapter ability, when its Nth lore counter is put on it (CR 714.2).
    Chapter(u8),
    /// "Whenever this creature becomes tapped" (CR 603.2; entering tapped isn't becoming tapped).
    BecomesTapped,
    /// "Whenever one or more creatures you control deal combat damage to a player": once per
    /// combat damage step.
    YourCreaturesDealCombatDamageToPlayer,
    /// "Whenever a counter is put on a creature you control. This ability triggers only once each
    /// turn." (Counters it enters with count, CR 122.6.)
    CounterPutOnYourCreatureOnceEachTurn,
    /// "Whenever one or more counters are put on a creature you control, if it's the first time
    /// counters have been put on that creature this turn" (slot 0 is that creature).
    FirstCountersOnYourCreatureThisTurn,
    /// "Whenever you cast a [subtype] spell".
    YouCastSubtype(&'static str),
    /// "Whenever equipped creature attacks".
    EquippedAttacks,
    /// "Whenever a creature you control dies while this card is in your graveyard".
    CreatureYouControlDiesFromGraveyard,
    /// "Whenever this creature or another creature you control dies, if it had counters on it"; the
    /// dead creature is in the stack item's `extra`.
    CreatureYouControlWithCountersDies,
    /// "Whenever a creature you control with a counter on it deals combat damage to a player".
    YourCreatureWithCounterDealsCombatDamageToPlayer,
    /// "Whenever a creature you control or a creature spell you control becomes the target of a
    /// spell or ability an opponent controls" (once per target).
    YourCreatureTargetedByOpponent,
    /// "When this creature leaves the battlefield" (any zone it goes to).
    LeavesBattlefield,
    /// "When you cast this spell" (from the stack).
    YouCastThis,
    /// "When you cast this spell": triggers from the stack as the spell becomes cast (CR 601.2i).
    CastThisSpell,
    /// "Whenever you cast a colorless spell".
    YouCastColorless,
    /// "At the beginning of each combat" (every player's).
    BeginCombatEachTurn,
    /// Only as a delayed trigger: "Whenever a creature you control enters this turn".
    CreatureYouControlEntersThisTurn,
    /// "Whenever another nontoken creature you control enters": slot 0 (triggering) is that creature.
    AnotherNontokenCreatureYouControlEnters,
    /// "Whenever one or more cards leave your graveyard during your turn" (cards leaving between two
    /// times triggers are put on the stack count as one event).
    CardsLeaveYourGraveyardDuringYourTurn,
    /// "Whenever a card leaves your graveyard during your turn, ... This ability triggers only once
    /// each turn."
    CardLeavesYourGraveyardOnceEachTurn,
    /// "Whenever a creature you control enters, if you cast it": fired as a cast creature spell
    /// resolves; slot 0 (triggering) is that creature.
    CastCreatureYouControlEnters,
    /// "Whenever another creature dies" (any player's, tokens included).
    AnotherCreatureDies,
    /// "Whenever an opponent casts an instant or sorcery spell".
    OpponentCastsInstantOrSorcery,
    /// "Whenever you cast a creature spell".
    YouCastCreature,
    /// "Whenever another creature you control with power N or greater enters".
    AnotherCreatureYouControlEntersWithPowerAtLeast(i32),
    /// "Whenever one or more other creatures die, ... This ability triggers only once each turn."
    OtherCreaturesDieOnceEachTurn,
    /// "Whenever an opponent casts a noncreature spell".
    OpponentCastsNoncreature,
    /// "Whenever a creature token you control deals combat damage to a player" (each one).
    YourCreatureTokenDealsCombatDamageToPlayer,
    /// "Whenever this creature is dealt damage" (the amount is the trigger's amount).
    DealtDamage,
    /// "Whenever a token you control leaves the battlefield".
    TokenYouControlLeaves,
    /// "Whenever a token you control enters".
    TokenYouControlEnters,
    /// "Whenever you give a gift".
    YouGiveGift,
    /// "Whenever a creature you control without flying dies" (the creature in `extra`).
    CreatureYouControlWithoutFlyingDies,
    /// "Whenever a creature you control attacks" (once for each attacker).
    CreatureYouControlAttacks,
    /// "Whenever another [A] or [B] you control enters" (any permanent with one of the subtypes).
    AnotherYouControlEntersWithAnySubtype(&'static [&'static str]),
    /// "Whenever another creature you control with base power N enters" (that creature is the
    /// trigger's first target, if its first filter is `triggering`).
    AnotherCreatureYouControlEntersWithBasePower(i32),
    /// "Whenever another creature you control enters, if it wasn't cast".
    AnotherCreatureYouControlEntersNotCast,
    /// "Whenever you expend N": as you spend your Nth total mana on spells this turn.
    Expend(u8),
    /// "At the beginning of each player's draw step" (either player's permanent; the active player is
    /// "that player").
    EachDrawStep,
    /// "When you cycle this card": from the graveyard, as its cycling ability is activated.
    YouCycleThis,
    /// "Whenever equipped creature dies".
    EquippedDies,
    /// "Whenever a creature you control leaves the battlefield" (any zone it goes to).
    CreatureYouControlLeavesBattlefield,
    /// "Whenever an opponent casts a noncreature spell with mana value less than this creature's
    /// power" (Pollywog Prodigy): checked as it triggers.
    OpponentCastsNoncreatureMvBelowPower,
    /// "Whenever an opponent attacks with creatures, if two or more of those creatures are attacking
    /// you and/or planeswalkers you control" (two players: two or more attackers).
    OpponentAttacksWithAtLeastTwo,
    /// "Whenever an opponent casts their second spell each turn".
    OpponentCastsSecondSpell,
    /// "Enchantment spells you cast from your hand have cascade": when you cast one, with it in `extra`.
    YouCastEnchantmentFromHand,
    /// "Whenever this creature blocks" (CR 509.1i), as blockers are declared.
    Blocks,
    /// "Whenever you scry or surveil".
    YouScryOrSurveil,
    /// "Whenever a creature you control deals combat damage to a player": once for each creature, with
    /// the damage it dealt as the amount (Old Gnawbone).
    YourCreatureDealsCombatDamageToPlayerAmount,
    /// "Whenever a source you control deals 5 or more damage to a player" (Dragonborn Champion).
    YourSourceDealsFiveOrMoreToPlayer,
    /// "Whenever this creature deals 6 or more damage to an opponent" (Deus of Calamity).
    DealsSixOrMoreToOpponent,
    /// "Whenever one or more creatures you control with trample deal combat damage to a player": the
    /// amount is the damage those creatures dealt (Quartzwood Crasher).
    YourTramplersDealCombatDamageToPlayer,
    /// "Whenever one or more cards leave your graveyard" (any turn).
    CardsLeaveYourGraveyard,
    /// "Whenever one or more land cards are put into your graveyard from anywhere".
    LandCardsToYourGraveyard,
    /// "Whenever one or more creature cards are put into your graveyard from your library".
    CreatureCardsMilledToYourGraveyard,
    /// "Whenever this creature becomes blocked" (CR 509.3c), as blockers are finished.
    BecomesBlocked,
    /// "Whenever you cast a green permanent spell".
    YouCastGreenPermanent,
    /// "Whenever one or more land cards are put into your graveyard from your library".
    LandCardsMilledToYourGraveyard,
    /// "Whenever a player plays a land" (Horn of Greed): fires for every player's permanents.
    PlayerPlaysLand,
    /// "When this is put into a graveyard from anywhere" (the source itself; Worldspine Wurm).
    PutIntoGraveyardFromAnywhere,
    /// "Whenever an enchantment you control enters" (constellation), this one included.
    EnchantmentYouControlEnters,
    /// "At the beginning of your first main phase" (precombat main, CR 505.1a).
    FirstMainPhaseYourTurn,
    /// "Whenever you investigate for the first time each turn" (Erdwal Illuminator).
    YouInvestigateFirstTimeEachTurn,
    /// "Whenever a creature an opponent controls dies" (tokens included).
    OpponentCreatureDies,
    /// "Whenever another creature you control dies" (tokens included; `AnotherNontokenCreatureYouControlDies`
    /// is nontoken only).
    AnotherCreatureYouControlDies,
    /// "Whenever this creature or another [subtype] you control dies" (tokens included; Undead
    /// Augur: Zombie). The creature it was is checked as it last existed.
    ThisOrAnotherYouControlDiesWithSubtype(&'static str),
    /// "Whenever an artifact is put into a graveyard from the battlefield" (anyone's, tokens included).
    ArtifactToGraveyardFromBattlefield,
    /// "Whenever an artifact is put into an opponent's graveyard from the battlefield".
    ArtifactToOpponentsGraveyardFromBattlefield,
    /// "Whenever you discard a card" (cycling included: it discards the card). Slot 0, if its first
    /// filter is `triggering`, is the discarded card in your graveyard.
    YouDiscard,
    /// "Whenever you cast an enchantment spell" (from any zone); the spell is in `extra`.
    YouCastEnchantment,
    /// "Whenever you cast an artifact spell" (from any zone); the spell is in `extra`.
    YouCastArtifact,
    /// "Whenever one or more +1/+1 counters are put on this creature": every time (entering with
    /// them included, CR 122.6). `CountersPutOnThis` is the once-each-turn version.
    PlusCountersPutOnThis,
    /// "Whenever you lose life" (every time; the amount travels with the trigger).
    YouLoseLife,
    /// "Whenever you sacrifice a permanent" (each one).
    YouSacrifice,
    /// "Whenever a player sacrifices another permanent" (any player's, each one).
    PlayerSacrificesAnother,
    /// "Whenever you sacrifice a token".
    YouSacrificeToken,
    /// "Whenever you sacrifice a [subtype]" (each one; Rapacious Guest: Food).
    YouSacrificeSubtype(&'static str),
    /// "Whenever this creature or another creature or artifact you control dies" (tokens included;
    /// Al Bhed Salvagers).
    ThisOrAnotherCreatureOrArtifactYouControlDies,
    /// "Whenever another permanent you control enters" (Altar of the Brood).
    AnotherPermanentYouControlEnters,
    /// "Whenever another creature you control of this color enters" (a `Color` index: Ivy Lane
    /// Denizen, green).
    AnotherCreatureYouControlEntersWithColor(usize),
    /// "Whenever you cast a noncreature spell with mana value N or greater" (Jin-Gitaxias: 3).
    YouCastNoncreatureMvAtLeast(u32),
    /// "Whenever a player casts their first multicolored spell each turn", for its controller's own
    /// spell (Zenith Chronicler pairs it with `OpponentCastsFirstMulticolored`).
    YouCastFirstMulticolored,
    /// The opponent's first multicolored spell each turn (Zenith Chronicler).
    OpponentCastsFirstMulticolored,
    /// "Whenever an opponent casts their first noncreature spell each turn" (Shadow in the Warp).
    OpponentCastsFirstNoncreature,
    /// "Whenever you cast a legendary spell" (Rona, Herald of Invasion).
    YouCastLegendary,
    /// "Whenever you cast a [color] spell" (a `Color` index; K'rrik: black).
    YouCastColor(usize),
    /// Push 5 core, lane meta3: "Whenever you cast a spell that's [any of these colors]", WUBRG bits
    /// (Questing Druid; game/w5c_meta3.rs).
    W5cMeta3YouCastColors(u8),
    /// Push 5 core, lane meta3: "Whenever a player casts a spell with mana value N or less" (any
    /// player; the trigger is about them; Eidolon of the Great Revel; game/w5c_meta3.rs).
    W5cMeta3AnyPlayerCastsMvAtMost(u32),
    /// "Whenever a player casts their second spell each turn" (Ledger Shredder).
    PlayerCastsSecondSpell,
    /// Magecraft: "Whenever you cast or copy an instant or sorcery spell" (the spell in `extra`).
    YouCastOrCopyInstantOrSorcery,
    /// "Whenever an opponent casts a spell from anywhere other than their hand" (Ghostly Pilferer).
    OpponentCastsNotFromHand,
    /// "Whenever a creature deals damage to you": that creature in slot 0 (No Mercy: destroy it).
    CreatureDealsDamageToYou,
    /// "Whenever a creature you control deals combat damage to a player": that creature in slot 0
    /// (Sphere Grid).
    YourCreatureDealsCombatDamageToPlayerIt,
    /// "Whenever one or more [subtype]s you control deal damage to a player": once for a combat
    /// damage step, once for each noncombat damage event (Francisco: Pirates).
    YourSubtypeDealDamageToPlayer(&'static str),
    /// "Whenever this creature deals damage to an opponent" (Looter il-Kor), combat or not.
    DealsDamageToOpponent,
    /// "Whenever a [subtype] attacks", anyone's: the attacker in slot 0 (Najeela: Warrior).
    SubtypeAttacks(&'static str),
    /// "Whenever this becomes untapped": in an untap step or by an effect (Ghostly Pilferer).
    BecomesUntapped,
    /// An Aura's grant: enchanted creature has "Whenever this creature becomes untapped, ... This
    /// ability triggers only once each turn." (Well Rested): on the Aura, once each turn.
    EnchantedBecomesUntappedOnceEachTurn,
    /// "Whenever a card is put into an opponent's graveyard from anywhere" (Bloodchief Ascension;
    /// tokens aren't cards).
    CardToOpponentsGraveyard,
    /// "Whenever ... a creature card is put into a graveyard from anywhere other than the
    /// battlefield" (Syr Konrad), anyone's.
    CreatureCardToGraveyardNotFromBattlefield,
    /// "Whenever ... a creature card leaves your graveyard" (Syr Konrad).
    CreatureCardLeavesYourGraveyard,
    /// "Whenever a creature of the chosen type dies" (Species Specialist: the source's
    /// `chosen_type`), anyone's, as it last existed.
    CreatureOfChosenTypeDies,
    /// A delayed "whenever a creature dies this turn" (Massacre Girl), for
    /// `Effect::DelayedThisTurn`.
    CreatureDiesThisTurn,
    /// "Whenever you sacrifice a [color] creature" (a `Color` index; Savra: black, green).
    YouSacrificeCreatureOfColor(usize),
    /// "Whenever you discard one or more cards": one trigger for the discards before the next
    /// priority, the count in its amount (Cryptcaller Chariot: "that many").
    YouDiscardOneOrMore,
    /// "Whenever you sacrifice one or more [subtype]s": one trigger for the sacrifices before the
    /// next priority, the count in its amount (Camellia: Foods).
    YouSacrificeOneOrMoreSubtype(&'static str),
    /// "Whenever a creature you control with flying enters": that creature in slot 0 when the first
    /// filter is `triggering` (Dragon Tempest).
    CreatureWithFlyingYouControlEnters,
    /// "Whenever a creature an opponent controls blocks" (Benefactor's Draught, delayed this turn).
    OpponentCreatureBlocks,
    /// "Whenever an opponent searches their library" (Wan Shi Tong).
    OpponentSearchesLibrary,
    /// "Whenever you put one or more counters on a permanent or player": once for each permanent or
    /// player, the number put in the trigger's amount (All Will Be One). "You" is the controller of
    /// the resolving spell or ability, else the permanent's controller.
    YouPutCounters,
    /// "Whenever you cast a multicolored spell" (Lobber Crew), every one.
    YouCastMulticolored,
    /// "Whenever an opponent is dealt noncombat damage" (Chandra's Spitfire), from any source.
    OpponentDealtNoncombatDamage,
    /// An Aura's "Whenever enchanted creature deals damage to an opponent" (Curiosity, Ophidian
    /// Eye), combat or not.
    EnchantedDealsDamageToOpponent,
    /// "Whenever a permanent you control enters tapped" (Amulet of Vigor): checked as triggers are
    /// next put on the stack, so "enters tapped" set by the effect that put it there counts. Slot 0
    /// (if `triggering`) is that permanent.
    PermanentYouControlEntersTapped,
    /// "Whenever a nonartifact permanent you control enters" (Cloudstone Curio); slot 0 (if
    /// `triggering`) is that permanent.
    NonartifactPermanentYouControlEnters,
    /// "Whenever an artifact you control enters" (Teething Wurmlet); slot 0 (if `triggering`) is
    /// that artifact.
    ArtifactYouControlEnters,
    /// "Whenever this creature attacks for the first time each turn" (Aurelia).
    AttacksFirstTimeEachTurn,
    /// "Whenever you sacrifice a nontoken permanent" (Skittering Precursor); slot 0 (if
    /// `triggering`) is that card.
    YouSacrificeNontoken,
    /// "Whenever an opponent sacrifices a nontoken permanent" (It That Betrays); slot 0 (if
    /// `triggering`) is that card where it went.
    OpponentSacrificesNontoken,
    /// "Whenever an opponent draws a card except the first one they draw in each of their draw
    /// steps" (Orcish Bowmasters).
    OpponentDrawsExceptFirstInDrawStep,
    /// "Whenever another colorless creature you control enters" (Glaring Fleshraker); slot 0 (if
    /// `triggering`) is that creature.
    AnotherColorlessCreatureYouControlEnters,
    /// "Whenever you cast a colorless spell with mana value N or greater" (Sanctum of Ugin: 7); the
    /// spell in `extra`.
    YouCastColorlessMvAtLeast(u32),
    /// "Whenever one or more creature cards are put into your graveyard from anywhere, ... This
    /// ability triggers only once each turn." (Sefris; tokens aren't cards).
    CreatureCardsToYourGraveyardOnceEachTurn,
    /// "Whenever another source you control deals exactly 1 damage to a permanent or player"
    /// (Ghyrson Starn); slot 0 (if `triggering`) is that permanent or player.
    AnotherSourceYouControlDealsExactlyOne,
    /// "Whenever one or more creatures an opponent controls attack you and aren't blocked"
    /// (Coveted Jewel), once blockers are declared.
    OpponentCreaturesAttackYouUnblocked,
    /// "Whenever you complete a dungeon" (Sefris; CR 309.7).
    YouCompleteDungeon,
    /// "Whenever another creature you control with flying enters" (Watcher of the Spheres); slot 0
    /// (if `triggering`) is that creature.
    AnotherCreatureWithFlyingYouControlEnters,
    /// "Whenever a [subtype] deals damage to you" (Mikaeus, the Unhallowed: Human), any source with
    /// the subtype; slot 0 (if `triggering`) is that source ("destroy it").
    SubtypeDealsDamageToYou(&'static str),
    /// "Whenever a [subtype] you control enters" (Dragon Tempest: Dragon), tokens included; slot 0
    /// (if `triggering`) is that permanent ("it deals ...").
    SubtypeYouControlEnters(&'static str),
    /// The delayed "when target creature is put into your graveyard this turn" of
    /// `Effect::DelayedWhenSlotToYourGraveyardThisTurn` (Saffi Eriksdotter); slot 0 (if
    /// `triggering`) is that card in the graveyard. Never fired by `fire()`.
    SlotCreatureToYourGraveyardThisTurn,
    /// "Whenever you cast an instant or sorcery spell", with that spell's mana value (X included) as
    /// the trigger's amount and the spell in `extra` (Metallurgic Summonings).
    YouCastInstantOrSorceryWithMv,
    /// "Whenever enchanted creature attacks" (Martial Impetus).
    EnchantedAttacks,
    /// "Whenever one or more [subtype]s you control deal combat damage to a player" (The Odd Acorn
    /// Gang: Squirrels).
    YourSubtypeDealCombatDamageToPlayer(&'static str),
    /// "When this Class becomes level N" (CR 716.2c).
    ClassBecomesLevel(u8),
    /// "When this creature is turned face up" (morph, manifest; Rattleclaw Mystic).
    TurnedFaceUp,
    /// "Whenever an artifact you control is put into a graveyard from the battlefield" (Marionette
    /// Master), its last controller's, this one included.
    ArtifactYouControlToGraveyardFromBattlefield,
    /// "Whenever another creature or artifact you control is put into a graveyard from the
    /// battlefield" (Marionette Apprentice).
    AnotherCreatureOrArtifactYouControlToGraveyardFromBattlefield,
    /// "When this [permanent] is put into a graveyard from the battlefield", tokens included (the
    /// Wicked Role).
    ThisPutIntoGraveyardFromBattlefield,
    /// "Whenever an opponent sacrifices a noncreature token" (Bloodroot Apothecary), fired from
    /// `Game::sacrificed`.
    OpponentSacrificesNoncreatureToken,
    /// "Whenever an Aura you control enters, if you cast it" (Light-Paws): fired as an Aura spell
    /// resolves onto the battlefield (`Game::cast_aura_entered`, game/zones.rs), with the Aura in a
    /// triggering first slot.
    CastAuraYouControlEnters,
    /// "Whenever [this] deals combat damage to a player for the first time each turn" (Raphael, Tag
    /// Team Tough), with the damage as the amount; see `Game::combat_damaged_player`.
    DealsCombatDamageToPlayerFirstTimeEachTurn,
    /// "Whenever you play a card from exile" (Prosper, Tome-Bound): a land played or a spell cast
    /// from exile, fired by `Game::played_from_exile` (game/zones.rs).
    YouPlayCardFromExile,
    /// "Whenever a [subtype] you control attacks" (Utvara Hellkite: Dragon), this one included; slot
    /// 0 (if `triggering`) is the attacker.
    SubtypeYouControlAttacks(&'static str),
    /// "Whenever a [subtype] is put into a graveyard from the battlefield" (Ygra, Eater of All: a
    /// Food), anyone's, tokens included; slot 0 (if `triggering`) is that card. The subtype is
    /// checked as it last existed on the battlefield, statics included (Ygra's own Foods).
    SubtypeToGraveyardFromBattlefield(&'static str),
    /// "When this [permanent] enters untapped" (Witch's Cottage): checked with the "enters tapped"
    /// triggers, once its enter replacements have applied.
    EntersUntapped,
    /// "Whenever the Ring tempts you" (CR 701.54), fired once the Ring-bearer is chosen or asked
    /// for.
    RingTemptsYou,
    /// "Whenever you choose a creature as your Ring-bearer" (Call of the Ring), the same one again
    /// included (CR 701.54c); slot 0 (if `triggering`) is that creature.
    YouChooseRingBearer,
    /// "At the beginning of your upkeep, if [this] is in the command zone" (Oloro, Ageless
    /// Ascetic): fired for the active player's cards in the command zone, not their permanents.
    YourUpkeepInCommandZone,
    /// "Whenever a [subtype] attacks", any player's (Najeela: Warrior); the attacker is the item's
    /// `extra`.
    CreatureOfSubtypeAttacks(&'static str),
    /// "Whenever you cast a spell from your hand" (Sunbird's Invocation), with the spell in `extra`.
    YouCastSpellFromHand,
    /// With `Effect::DelayedThisTurn`: "until end of turn, whenever a player casts an instant or
    /// sorcery spell" (Bonus Round), controlled by that player, with the spell in `extra`.
    PlayerCastsInstantOrSorceryThisTurn,
    /// "Whenever a permanent becomes untapped" (Mesmeric Orb), anyone's, this one included; slot 0
    /// (if `triggering`) is that permanent.
    PermanentBecomesUntapped,
    /// "Whenever [this] attacks a player and isn't blocked" (Master of Cruelties), once blockers are
    /// declared (`Game::fire_unblocked_at_player`).
    AttacksAndIsntBlocked,
    /// Path of Ancestry: its mana was spent on a creature spell that shares a creature type with
    /// your commander (fired on the land by the payment).
    ManaSpentOnCommanderTypeCreature,
    /// Tandem Lookout's granted "whenever this creature deals damage to an opponent": fired on the
    /// card with `CardDef::soulbond_damage_draw` when it or the creature paired with it deals
    /// damage to an opponent (controlled by the damaging creature's controller).
    PairedDealsDamageToOpponent,
    /// "Whenever a creature you don't control with a slime counter on it dies" (Toxrill, the
    /// Corrosive), from d3's `Object::last_slime` as it left the battlefield; slot 0 (if
    /// `triggering`) is the creature card.
    CreatureYouDontControlWithSlimeDies,
    /// "Whenever you cast an artifact, instant, or sorcery spell, ... This ability triggers only
    /// once each turn." (Jin-Gitaxias, Progress Tyrant); its `extra` is that spell.
    YouCastArtifactInstantOrSorceryOnceEachTurn,
    /// "Whenever an opponent casts an artifact, instant, or sorcery spell, ... This ability
    /// triggers only once each turn." (Jin-Gitaxias, Progress Tyrant); its `extra` is that spell.
    OpponentCastsArtifactInstantOrSorceryOnceEachTurn,
    /// "Whenever you commit a crime" (CR 700.13): as a spell you cast, or an ability you activate or
    /// put on the stack, targets an opponent, anything they control, or a card in their graveyard;
    /// once for each spell or ability. Fired for your permanents and for the cards in your graveyard
    /// (Forsaken Miner).
    YouCommitCrime,
    /// "Other creatures have 'Whenever this creature attacks, ...'" (Grothama, All-Devouring): fired
    /// on the source for each other attacking creature, anyone's, controlled by the attacker's
    /// controller, with the attacker in `extra`.
    OtherCreatureAttacksGranted,
    /// "When the Nth [kind] counter is put on this" (Claim the Kingdom: the fourth plan counter), on
    /// `Object::kind_counters` reaching N as counters are put on it.
    KindCountersReachOnThis(i32),
    /// "Whenever you sacrifice an artifact" (Moonstone Eulogist), each one.
    YouSacrificeArtifact,
    /// "Whenever one or more +1/+1 counters are put on a creature you control": once for each
    /// placement by an effect (`Game::add_counters`), the number put in the trigger's amount (Simic
    /// Ascendancy: "that many").
    PlusCountersOnYourCreature,
    /// "Whenever you tap this [permanent] for mana" (Forbidden Orchard): a triggered ability, not a
    /// mana ability (CR 605.1b), fired on the source after its mana is added, whether tapped by hand
    /// or by the automatic payer; controlled by the source's controller.
    TappedForMana,
    /// "Whenever you sacrifice an artifact or creature" (Ravenous Squirrel), each one.
    YouSacrificeArtifactOrCreature,
    /// Only as a delayed trigger (`Effect::DelayedThisTurn`): "Whenever a creature you control deals
    /// combat damage to a player or planeswalker this turn" (Flitterwing Nuisance), once for each
    /// creature and each player or planeswalker it deals combat damage to.
    YourCreatureDealsCombatDamageToPlayerOrPlaneswalkerThisTurn,
    /// "Whenever you cast a creature spell of the chosen type" (Vanquisher's Banner): the source's
    /// `Object::chosen_type`, chosen as it entered (`CardDef::choose_creature_type`); the spell in
    /// `extra`.
    YouCastCreatureOfChosenType,
    /// "Whenever this creature deals damage to one or more creatures" (Briarbridge Patrol): once for
    /// each combat damage step it deals damage to creatures in, and once for each other damage
    /// event.
    DealsDamageToOneOrMoreCreatures,
    /// "Whenever a creature you control with a mana ability attacks" (Raggadragga): once for each
    /// such attacker, which is the trigger's `extra` (`Effect::UntapExtra`: "untap it").
    CreatureYouControlWithManaAbilityAttacks,
    /// "Whenever you cast an artifact or enchantment spell" (Alela, Artful Provocateur): once for
    /// each such spell, an artifact enchantment included.
    YouCastArtifactOrEnchantment,
    /// "Whenever an artifact creature you control deals combat damage to a player" (Sharding
    /// Sphinx): once for each such creature.
    YourArtifactCreatureDealsCombatDamageToPlayer,
    /// "Whenever one or more artifact creatures you control deal combat damage to a player"
    /// (Thopter Spy Network): once for each combat damage step.
    YourArtifactCreaturesDealCombatDamageToPlayer,
    /// An Aura's grant "as long as enchanted creature is <color> (WUBRG index), it has 'Whenever
    /// this creature deals damage to an opponent, ...'" (Helm of the Ghastlord). The ability is the
    /// creature's, so the creature's controller controls the trigger; "that player" is the
    /// opponent it damaged.
    EnchantedOfColorDealsDamageToOpponent(u8),
    /// "Whenever a creature dies" (Lifeline): any creature other than the source, with the card that
    /// died in slot 0 when the first target filter is `triggering`.
    AnotherCreatureDiesIt,
    /// "Whenever an opponent casts a spell, if no mana was spent to cast it" (Boromir, Warden of
    /// the Tower): checked as it's cast (`Object::mana_spent`), with that spell as the trigger's
    /// `extra` (`Effect::CounterExtra`).
    OpponentCastsWithNoManaSpent,
    /// "Whenever an opponent draws their second card each turn" (Gleaming Splendor).
    OpponentDrawsSecond,
    /// "Whenever ... a planeswalker you control dies" (Cruel Celebrant): a noncreature planeswalker
    /// put into a graveyard from the battlefield (a creature one is `CreatureYouControlDies`'s).
    PlaneswalkerYouControlDies,
    /// "At the beginning of each of your postcombat main phases" (Tymna the Weaver).
    PostcombatMainYourTurn,
    /// "Whenever one or more tokens you control enter": once per batch of tokens entering before
    /// the trigger goes on the stack (`Game::fire_token_batch`), with the count as the amount and
    /// the tokens in `Game::token_enter_batches` (read with `Game::token_batch`).
    OneOrMoreTokensYouControlEnter,
    /// "Whenever one or more tokens your opponents control enter" (Kambal, Profiteering Mayor), as
    /// `OneOrMoreTokensYouControlEnter`; with `once_each_turn`, "This ability triggers only once
    /// each turn" (`Game::triggered_once_turn`).
    OneOrMoreTokensOpponentsControlEnter { once_each_turn: bool },
    /// "Whenever a creature token leaves the battlefield" (Twilight Drover): anyone's.
    CreatureTokenLeavesBattlefield,
    /// "Whenever you cast a noncreature spell", with the mana spent to cast it as the amount
    /// (Uncover the Moon-Letters: "draw X cards, where X is the amount of mana spent").
    YouCastNoncreatureManaSpent,
    /// "Whenever you attack with one or more [subtype]" (Hermes, Overseer of Elpis: Birds): once
    /// as attackers are declared, if any attacker has the subtype.
    YouAttackWithSubtype(&'static str),
    /// "Whenever an artifact or creature an opponent controls enters untapped" (Charismatic
    /// Conqueror), with that permanent as the trigger's `extra`.
    ArtifactOrCreatureOpponentControlsEntersUntapped,
    /// "Whenever one or more cards are put into exile from your library and/or your graveyard"
    /// (Laelia, the Blade Reforged): batched (`Game::fire_batched`), the count as the amount.
    CardsExiledFromYourLibraryOrGraveyard,
    /// "Whenever this creature becomes the target of a spell" (Goldspan Dragon): a spell's
    /// targets (not an ability's), anyone's, as they're chosen.
    BecomesTargetOfSpell,
    /// "Whenever you cast a noncreature spell", with that spell's mana value (X included) as the
    /// amount (G'raha Tia, Scion Reborn: "pay X life, where X is that spell's mana value").
    YouCastNoncreatureMv,
    /// "Whenever a creature is put into your graveyard from the battlefield" (Angelic Renewal): a
    /// creature you own, with the card in slot 0 when the first target filter is `triggering`.
    CreatureToYourGraveyardFromBattlefieldIt,
    /// "Whenever a creature deals combat damage to you": that creature in slot 0, the damage as the
    /// amount (The Cabbage Merchant). Combat damage only; `CreatureDealsDamageToYou` is any damage.
    CreatureDealsCombatDamageToYou,
    /// "Whenever an opponent casts a spell with mana value, power, or toughness equal to the chosen
    /// number" (Talion, the Kindly Lord: `Object::chosen_number`), the spell in `extra`.
    OpponentCastsChosenNumber,
    /// "Whenever you cast a spell from exile", the spell in `extra` (Passionate Archaeologist).
    YouCastSpellFromExile,
    /// "Whenever you cast your first noncreature spell each turn" (Valeria Richards, Precocious).
    YouCastFirstNoncreature,
    /// "Whenever another creature or artifact you control enters" (Weftstalker Ardent), once per
    /// permanent.
    AnotherCreatureOrArtifactYouControlEnters,
    /// "Whenever one or more artifacts you control enter", batched like the token batches, with how
    /// many entered as the amount (Ingenious Artillerist: "deals that much damage").
    OneOrMoreArtifactsYouControlEnter,
    /// A battle's last defense counter was removed (CR 310: it's "defeated").
    BattleDefeated,
    /// "Whenever you cast an instant or sorcery spell from your hand" (the spell in `extra`;
    /// Invocation of the Founders).
    YouCastInstantOrSorceryFromHand,
    /// "Whenever an opponent sacrifices a creature" (Malik, Grim Manipulator), each one.
    OpponentSacrificesCreature,
    /// "Whenever one or more players sacrifice one or more creatures, ... This ability triggers only
    /// once each turn." (Evin, Waterdeep Opportunist), with `Game::first_trigger_this_turn`.
    PlayersSacrificeCreaturesOnceEachTurn,
    /// "Whenever this creature transforms into [this face]" (Ashling, Rekindled // Ashling,
    /// Rimebound): fired on the permanent after it transforms on the battlefield, for the face it is
    /// now (its triggers are that face's). A d2-theme piece added by d1.
    TransformsIntoThisFace,
    /// "Whenever you activate an ability, if it isn't a mana ability" (Rings of Brighthearth):
    /// fired as its costs are paid (loyalty abilities too), with the ability's source in the
    /// trigger's `StackItem::extra`.
    YouActivateNonManaAbility,
    /// "Whenever one or more tokens you control enter, ... This ability triggers only once each
    /// turn." (Caretaker's Talent): `OneOrMoreTokensYouControlEnter`, once each turn.
    OneOrMoreTokensYouControlEnterOnceEachTurn,
    /// "Whenever an opponent taps an artifact for mana" (Treasure Nabber): fired for the tapper's
    /// opponent, once per tap, with the artifact in slot 0 (a `triggering` filter) and as `extra`.
    OpponentTapsArtifactForMana,
    /// "Whenever this creature deals damage" (Olivia's Attendants), to anything, combat or not:
    /// once per damage event (once for a combat damage step), with the damage dealt as the amount.
    DealsDamageAmount,
    /// "Whenever a land an opponent controls enters" (Archaeomancer's Map).
    LandOpponentControlsEnters,
    /// "Whenever another enchantment you control enters" (Ephara, Ever-Sheltering): constellation
    /// without the source itself.
    AnotherEnchantmentYouControlEnters,
    /// "Whenever you sacrifice a land" (Hearthhull, the Worldseed), fired in `Game::sacrificed`.
    YouSacrificeLand,
    /// Madness (CR 702.35a): this card was discarded and exiled instead (fired from exile).
    MadnessExiled,
    /// "When enchanted creature dies" (Pattern of Rebirth): on an Aura attached to the creature as
    /// it died; slot 0 (a `triggering` filter) is that creature's controller as it died (last
    /// known information, `Chosen::Player`), and `extra` is the creature.
    EnchantedCreatureDies,
    /// "Whenever equipped creature deals combat damage to a creature" (Kaldra Compleat's granted
    /// "exile that creature"): fires on the Equipment, with that creature as the triggering object.
    EquippedDealsCombatDamageToCreature,
    /// "Whenever you cast a spell, if the amount of mana spent to cast that spell is greater than
    /// [this creature's] power" (Liberator): the amount spent is the trigger's `amount`, that spell
    /// its `extra`. Only triggers while the condition holds (CR 603.4).
    YouCastSpentMoreThanPower,
    /// "When you unlock this door" (a Room, CR 709.5): door 0 is the left half, 1 the right. It
    /// triggers when the Room enters with that door unlocked (that half was cast) too.
    UnlockThisDoor(u8),
    /// "Colorless spells you cast from your hand with mana value N or greater have cascade" (Zhulodok,
    /// Void Gorger: 7, two triggers for "cascade, cascade"); the spell in `extra`.
    YouCastColorlessFromHandMvAtLeast(u32),
    /// "Whenever an opponent casts their first spell each turn" (Mind's Dilation).
    OpponentCastsFirstSpell,
    /// "Whenever a spell or ability an opponent controls destroys a noncreature permanent you
    /// control" (Karmic Justice): fired from `destroy` while an opponent's spell or ability
    /// resolves, once per permanent actually put into the graveyard; the permanent in `extra`.
    OpponentDestroysYourNoncreature,
    /// "Whenever one or more lands enter under an opponent's control without being played" (Deep
    /// Gnome Terramancer): fired for each land put onto the battlefield while a spell or ability
    /// resolves (a land played isn't), for the land controller's opponent.
    LandEntersUnderOpponentNotPlayed,
    /// "Whenever a [subtype or subtype] you control deals combat damage to a player" (Moria
    /// Marauder: a Goblin or Orc), once for each such creature.
    YourCreatureOfSubtypesDealsCombatDamageToPlayer(&'static [&'static str]),
    /// "Whenever one or more other creatures you control enter, if they entered or were cast from
    /// a graveyard, ... This ability triggers only once each turn." (Twilight Diviner): batched
    /// like the token batches, with only the creatures from a graveyard (`Object::graveyard_origin`)
    /// in the batch (`Game::token_batch`); a batch with none doesn't trigger.
    OtherCreaturesYouControlEnterFromGraveyardOnceEachTurn,
    /// "Whenever a permanent you control of the chosen type enters" (the source's
    /// `Object::chosen_type`; Dawn-Blessed Pennant), from `Game::chosen_type_permanent_entered`.
    PermanentYouControlOfChosenTypeEnters,
    /// "Whenever another nontoken [subtype] you control enters": any permanent with the subtype,
    /// creature or not (Lathliss, Dragon Queen), from `Game::nontoken_subtype_entered`.
    AnotherNontokenPermanentYouControlEntersWithSubtype(&'static str),
    /// Lane T (poison): whenever you proliferate (CR 701.27), once per proliferate, even when nothing
    /// had counters (Ezuri, Stalker of Spheres).
    YouProliferate,
    /// Lane T (poison): `YouProliferate`, for a card in your graveyard (Voidwing Hybrid: "When you
    /// proliferate, return this card from your graveyard to your hand.").
    YouProliferateFromGraveyard,
    /// Lane T (poison): whenever a creature you control becomes the target of a spell (any player's),
    /// once per creature per spell (Venerated Rotpriest).
    YourCreatureBecomesTargetOfSpell,
    /// Lane T (poison): whenever you cast a creature or planeswalker spell (Ajani, Sleeper Agent's
    /// emblem).
    YouCastCreatureOrPlaneswalker,
    /// Lane T (poison): whenever one or more creatures an opponent controls deal combat damage to
    /// you, once per combat damage step (Norn's Decree).
    OpponentCreaturesDealCombatDamageToYou,
    /// Lane T (poison): whenever a player attacks (CR 508.3: declares one or more attackers),
    /// either player, for permanents of both players (Norn's Decree). The attacking player is the
    /// active player (`Who::ActivePlayer`).
    PlayerAttacks,
    /// Lane S (Light-Paws): whenever an Equipment you control enters; the Equipment fills a
    /// `triggering` first slot (Sigarda's Aid).
    LpSEquipmentYouControlEnters,
    /// Lane T (Light-Paws), heroic: "Whenever you cast a spell that targets this creature" (Hero of
    /// Iroas): fired as a spell its controller casts is put on the stack, once per spell however
    /// many of its targets this is (`Game::lpt_heroic`, game/lp_t.rs). Copies aren't cast.
    YouCastSpellTargetingThis,
    /// Lane T (Light-Paws): an Aura's grant "Enchanted creature has "Whenever you gain life, ...""
    /// (Sunbond, Light of Promise): on the Aura, fired whenever the enchanted creature's controller
    /// gains life; that player controls the trigger, the amount is the life gained and `extra` is
    /// the creature (`Game::lpt_enchanted_controller_gained_life`).
    EnchantedControllerGainsLife,
    /// Lane H: "When this creature becomes monstrous" (Hydra Broodmaster), with the monstrosity's X
    /// as the amount (fired by `LpHEffect::MonstrosityX`, game/lp_h.rs).
    LpHBecomesMonstrous,
    /// Lane H: "Whenever a modified creature you control deals combat damage to a player" (Kodama of
    /// the West Tree), once per such creature; modified: it has a counter on it, is equipped, or is
    /// enchanted by an Aura its controller controls (CR 700.9, `Game::lph_is_modified`).
    LpHModifiedYourCreatureDealsCombatDamageToPlayer,
    /// Lane H: "Whenever ... another nontoken Hydra you control dies" (Polukranos, Engine of Ruin),
    /// tokens excluded, the creature checked as it last existed.
    LpHAnotherNontokenHydraYouControlDies,
    /// Lane H: the source itself died while transformed: the "Whenever Polukranos ... dies" half of
    /// a back face's dies trigger, kept on the front face (a card that leaves the battlefield is
    /// front face up, CR 711.8) and fired by `Game::lph_after_zone_change`.
    LpHDiedTransformed,
    /// Lane H: "Whenever a +1/+1 counter is removed from this creature" (Protean Hydra): noticed by
    /// `Game::lph_protean_watch` at each state-based check, the counters removed since as the amount.
    LpHPlusCountersRemoved,
    /// Lane W: "When this creature becomes the target of a spell or ability an opponent controls"
    /// (Eternal Scourge): fired on the permanent as the opponent's spell or ability targets it, once
    /// per spell or ability (`Game::lpw_targeted_by_opponent`, game/lp_w.rs).
    LpWBecomesTargetOfOpponent,
    /// Lane J: "Whenever you attack with one or more non-[subtype] creatures" (Anim Pakal,
    /// Thousandth Moon: non-Gnome): once as attackers are declared, if any attacker lacks the
    /// subtype (the mirror of `YouAttackWithSubtype`).
    LpJYouAttackWithNonSubtype(&'static str),
    /// Lane G: "Whenever a land you control is put into a graveyard from the battlefield" (Titania,
    /// Protector of Argoth), fired for the land's last controller in `Game::zone_triggers_once`, once
    /// per land.
    LpGLandYouControlToGraveyardFromBattlefield,
    /// Lane P: "Whenever a [subtype] you control deals combat damage to a player" (Captain
    /// N'ghathrod: Horrors), once for each such creature, the damage it dealt as the amount
    /// (`Game::lpp_combat_damage_to_player`, game/lp_p.rs).
    LpPYourSubtypeDealsCombatDamageToPlayer(&'static str),
    /// Lane P: "Whenever you commit a crime, ... This ability triggers only once each turn."
    /// (Deepmuck Desperado; `Game::lpp_crime`, game/lp_p.rs).
    LpPYouCommitCrimeOnceEachTurn,
    /// Lane N: "Whenever one or more nonland cards are milled" (Screeching Scorchbeast), any
    /// player's, for permanents of both players: once for the cards milled since triggers were last
    /// put on the stack, that number as the amount (`Game::lpn_flush_milled`, game/lp_n.rs).
    LpNNonlandCardsMilled,
    /// Lane N: the same, "This ability triggers only once each turn." (Mirelurk Queen).
    LpNNonlandCardsMilledOnceEachTurn,
    /// Lane N: "Whenever a player mills one or more creature cards" (Zellix, Sanity Flayer): once for
    /// each player who milled creature cards since triggers were last put on the stack.
    LpNPlayerMillsCreatureCards,
    /// Lane N: "Whenever a creature attacks you or a planeswalker you control" (Riddlekeeper): once
    /// for each attacker an opponent declares (two players: every attack is at you or yours); the
    /// attacker is the item's `extra` (`Game::lpn_creature_attacks`).
    LpNCreatureAttacksYou,
    /// Lane F: "Whenever you attack a player with one or more equipped creatures" (Akiri, Fearless
    /// Voyager): once, as attackers are declared, if an equipped attacker attacks a player (not a
    /// planeswalker).
    LpFYouAttackPlayerWithEquipped,
    /// Lane F: "Whenever an equipped creature you control attacks" (Nahiri, Forged in Fury): once
    /// per such attacker, the attacker the item's `extra` (`Game::lpf_creature_attacks`).
    LpFEquippedYouControlAttacks,
    /// Lane F: "Whenever equipped creature dies" with the creature that died as the item's `extra`
    /// (Sword of the Realms: "return it to its owner's hand"; `Game::lpf_equipped_died`).
    LpFEquippedDies,
    /// Lane F: "Whenever a nontoken Equipment you control enters" (Firion, Wild Rose Warrior); the
    /// Equipment is the item's `extra` (`Game::lpf_equipment_entered`).
    LpFNontokenEquipmentYouControlEnters,
    /// Lane A: landfall with the land in `extra` ("Whenever a land you control enters ... If that
    /// land is a Plains": Emeria Shepherd).
    LpALandYouControlEnters,
    /// Lane A: "Whenever your commander enters or attacks" (Tome of Legends): a commander the
    /// trigger's controller owns, entering under anyone's control or attacking.
    LpAYourCommanderEntersOrAttacks,
    /// Lane A: "At the beginning of your upkeep, if [this card] is in your graveyard" (Arden Angel),
    /// fired for the active player's graveyard cards.
    LpAYourUpkeepInGraveyard,
    /// Lane A: Breathkeeper Seraph's granted "When this creature dies" (`LpAExt::soulbond_dies_return`),
    /// on the Seraph's card with the creature that died as `extra`; fired by `Game::lpa_creature_died`.
    LpAPairedDies,
    /// Lane A: Breathkeeper Seraph's delayed "at the beginning of your next upkeep" (fired by
    /// `Game::lpa_upkeep`, the card as `extra` and its graveyard zcc as `amount`).
    LpAReturnAtYourUpkeep,
    /// Lane O: "Whenever a goaded creature attacks" (Vengeful Ancestor), either player's: the
    /// attacker in `extra` (`Game::lpo_attacker_declared`).
    LpOGoadedCreatureAttacks,
    /// Lane O: "Whenever enchanted player is attacked" (Curse of Opulence), once per combat as
    /// attackers are declared (`Game::lpo_attacks_declared`).
    LpOEnchantedPlayerAttacked,
    /// Lane O: "Whenever you're dealt damage" (Darien, King of Kjeldor): the damage as the amount
    /// (`Game::lpo_player_dealt_damage`).
    LpOYoureDealtDamage,
    /// Lane U: "Whenever a creature you control of the chosen type enters or attacks" (Kindred
    /// Discovery: the source's `chosen_type`), from `Game::lpu_entered` and
    /// `Game::lpu_creature_attacks` (game/lp_u.rs).
    LpUYourCreatureOfChosenTypeEntersOrAttacks,
    /// Lane U: "Whenever one or more [subtype]s you control attack" (The Ur-Dragon: Dragons): once
    /// as attackers are declared, the item's amount the number of them (`Game::lpu_attacked`).
    LpUYourSubtypeAttackCount(&'static str),
    /// Lane U: "Whenever a [subtype] you control becomes the target of a spell or ability an
    /// opponent controls" (Scalelord Reckoner: Dragon), once for each such permanent a spell or
    /// ability targets (`Game::lpu_targeted_by_opponent`).
    LpUSubtypeYouControlTargetedByOpponent(&'static str),
    /// Lane U: "Whenever this creature deals combat damage to a player, if that player attacked you
    /// during their last turn" (O-Kagachi, Vengeful Kami), fired only when the condition holds
    /// (`Game::lpu_hit_players`).
    LpUDealsCombatDamageToPlayerWhoAttackedYouLastTurn,
    /// Lane Q: "Whenever a +1/+1 counter is put on this creature" (Fathom Mage): once for each
    /// counter put on it, entering with counters included (CR 122.6; `Game::lpq_plus_counters_put`).
    LpQEachPlusCounterPutOnThis,
    /// Lane Q: "Whenever a creature you control with a +1/+1 counter on it deals combat damage to a
    /// player" (Bred for the Hunt): once per such creature (`Game::lpq_plus_counter_hits`).
    LpQYourCreatureWithPlusCounterDealsCombatDamageToPlayer,
    /// Lane Q: "Whenever a creature you control dies or is put into the command zone, if it had one
    /// or more +1/+1 counters on it" (Reyhan, Last of the Abzan): the creature in `extra`, the
    /// number of +1/+1 counters it had as the amount (`Game::lpq_died_or_command`).
    LpQYourCreatureWithPlusCountersDiesOrCommand,
    /// Lane Q: "Whenever a creature dealt damage by this creature this turn dies" (Predator Ooze;
    /// `LpQState::damaged`, `Game::lpq_died_or_command`).
    LpQCreatureDealtDamageByThisDies,
    /// Lane Q: a state trigger (CR 603.8): "When this artifact has N or more charge counters on it"
    /// (Darksteel Reactor, `LpQExt::state_trigger_kind_counters`), fired at each state-based check
    /// while the condition holds and no such trigger of it is waiting or on the stack.
    LpQKindCountersAtLeast,
    /// Lane V: "Whenever you cast a spell of the chosen type" (Door of Destinies: the source's
    /// `Object::chosen_type`, any spell with that creature type), from `Game::lpv_spell_cast`.
    LpVYouCastSpellOfChosenType,
    /// Lane V: "Whenever you cast a [subtype] creature spell" (Bloodlord of Vaasgoth: Vampire), the
    /// spell in `extra`, from `Game::lpv_spell_cast`.
    LpVYouCastSubtypeCreatureSpell(&'static str),
    /// Lane V, eminence: "Whenever you cast another [subtype] spell, if [this] is in the command
    /// zone or on the battlefield" (Edgar Markov: Vampire), fired from the command zone (its owner)
    /// and the battlefield (its controller) by `Game::lpv_spell_cast`.
    LpVEminenceYouCastAnotherSubtype(&'static str),
    /// Lane V: "Whenever a creature you control attacks" with that attacker in `extra` (Shared
    /// Animosity), once per attacker, from `Game::lpv_attackers_declared`.
    LpVCreatureYouControlAttacksIt,
    /// Lane V: "Whenever a [subtype] you control deals combat damage to a player", that creature in
    /// `extra` ("put a +1/+1 counter on it": Stensia Masquerade, Vampire), from
    /// `Game::lpv_combat_damage_to_player`.
    LpVYourSubtypeDealsCombatDamageToPlayerIt(&'static str),
    /// Lane V: "Whenever one or more other creatures you control with power N or less enter ...
    /// This ability triggers only once each turn." (Welcoming Vampire: 2), from `Game::lpv_entered`.
    LpVOtherCreaturesPowerAtMostEnterOnceEachTurn(i32),
    /// Lane V: "Whenever a creature an opponent controls dies" with that card in `extra` and its
    /// zone-change count in the graveyard as the amount, not a target slot, so the ability still
    /// resolves when a token has ceased to exist (Patron of the Vein), from
    /// `Game::lpv_opponent_creature_died`.
    LpVOpponentCreatureDiesIt,
    /// Lane LIFE: "Whenever you pay life" (Font of Agonies): once for each payment of more than 0
    /// life (CR 119.4, 118.3c), with the life paid as the amount (`Game::pay_life`, game/lp_life.rs).
    /// Losing life that isn't paid doesn't fire it.
    YouPayLife,
    /// Lane DK: "Whenever you foretell a card" (Dream Devourer; CR 702.143a), fired for the player
    /// who foretold it, printed foretell or granted (`Game::lpdk_foretold`, game/lp_dk.rs).
    LpDkYouForetell,
    /// Lane CL: "Whenever a creature you control attacks", once per attacker as it's declared,
    /// with the attacker in `extra` (Fighter Class; `Game::lpcl_attackers_declared`).
    LpClCreatureYouControlAttacksExtra,
    /// Lane CL: "Whenever equipped creature deals combat damage during your turn" (The
    /// Aetherspark's, while it's attached): on the Equipment, once per combat damage step, with
    /// the total combat damage that creature dealt as the amount (`Game::lpcl_combat_damage`).
    LpClEquippedDealsCombatDamageYourTurn,
    /// Lane NS: "Whenever damage that would be dealt to you is prevented" (Selfless Squire): fired
    /// for the player the damage would have been dealt to, with the prevented amount as the
    /// item's amount, by every prevention in `Game::deal_damage` (`Game::lpns_damage_prevented`,
    /// game/lp_ns.rs; CR 615). Damage to permanents doesn't fire it.
    DamageToYouPrevented,
    /// Lane NS: "Whenever you cast a noncreature spell that targets only [this creature]"
    /// (Feather, Radiant Arbiter): fired as the spell is put on the stack, the spell as `extra`
    /// (`Game::lpns_spell_cast`). Copies aren't cast.
    LpNsCastNoncreatureTargetingOnlyThis,
    /// Lane NS, miracle (CR 702.94a): "When you reveal this card this way": never fired by
    /// `Game::fire`; put on the stack by `Game::lpns_miracle_answer` when the owner reveals the
    /// card (in hand) as the first card they drew this turn.
    LpNsMiracle,
    /// Lane GU: "Whenever one or more artifact creatures you control enter, ... This ability
    /// triggers only once each turn." (Losheel, Clockwork Scholar), fired by
    /// `Game::lpgu_artifact_creature_entered`.
    LpGuArtifactCreaturesYouControlEnterOnceEachTurn,
    /// Lane PD, more than two players only: "Whenever this creature deals combat damage to an
    /// opponent" (Hydra Omnivore), fired by `Game::mppd_hit_players` with the damage as the item's
    /// amount and the damaged player as `about`. Never fired in a two-player game.
    MpPdDealsCombatDamageToOpponent,
    /// Lane PD, more than two players only: "Whenever a player attacks one or more of your
    /// opponents" for an attacking player other than you (Jolene, the Plunder Queen; your own
    /// attacks are `When::YouAttack`), fired by `Game::mppd_attacks_declared`. Never fired in a
    /// two-player game.
    MpPdOtherPlayerAttacksYourOpponents,
    /// Lane PB, more than two players only (game/mp_pb.rs): a creature another player controls
    /// dealt combat damage to one of your opponents (Edric), once for each such creature, the
    /// creature in `extra`.
    MpPbOtherCreatureHitsYourOpponent,
    /// Lane PB, more than two players only: one or more creatures another player controls dealt
    /// combat damage to one or more of your opponents (Nelly Borca), once a combat damage step,
    /// `about` that player.
    MpPbOtherPlayerHitsYourOpponent,
    /// Lane PB, more than two players only: creatures another player controls attack one of your
    /// opponents or their planeswalkers (Frontier Warmonger), once per declaration.
    MpPbOtherPlayerAttacksYourOpponent,
    /// Lane PB, more than two players only: the creature this Aura enchants dealt combat damage to
    /// an opponent (Super State): `about` that opponent, `extra` the creature, `amount` the damage.
    MpPbEnchantedHitsOpponent,
    /// Lane PB, more than two players only: the beginning of combat on your turn (Hot Pursuit).
    MpPbBeginCombatYourTurn,
    /// Lane PB, more than two players only: this permanent entered (Stalking Leonin's secret
    /// choice: with one opponent there is nothing to choose).
    MpPbEnters,
    /// Lane PB: "Whenever you cast your first spell each turn" (Vial Smasher; the spell as
    /// `extra`, its mana value as `amount`).
    LpPbYouCastFirstSpellEachTurn,
    /// Lane PB: "Whenever one or more creatures attack" (Roar of Resistance), any player's attack.
    LpPbCreaturesAttack,
    /// "Whenever you cast a spell with mana value N or greater" (Spider Manifestation; lane PB).
    LpPbYouCastMvAtLeast(u32),
    /// "Whenever you cast a kicked spell" (Lullmage's Familiar; lane PB).
    LpPbYouCastKicked,
    /// "Whenever you cast a spell from anywhere other than your hand" (Keeper of Secrets; lane PB):
    /// the spell's mana value as `amount`.
    LpPbYouCastNotFromHand,
    /// Keranos: "Reveal the first card you draw on each of your turns. Whenever you reveal a land
    /// card this way, ..." (lane PB; the card as `extra`).
    LpPbFirstDrawRevealedLand,
    /// Keranos: "... Whenever you reveal a nonland card this way, ..." (lane PB).
    LpPbFirstDrawRevealedNonland,
    /// Cipher: the creature a card is encoded on dealt combat damage to a player (the encoded
    /// card's trigger; lane PB).
    LpPbEncodedCreatureHit,
    /// "Whenever you cast a historic spell" (artifact, legendary or Saga; CR 700.6): lane PC,
    /// Traxos, Scourge of Kroog.
    LpPcYouCastHistoric,
    /// "Whenever day becomes night or night becomes day" (CR 726.2; lane PC, The Celestus).
    LpPcDayNightChanges,
    /// Lane PB: never fires by itself; a trigger another creature is granted
    /// (`Effect::GrantAttackTrigger`: Fire Nation Palace's firebending).
    LpPbGrantedOnly,
    /// Lane PB: see `LpPbExt::on_creature_ability` (Elrond, Moon-Reader).
    LpPbCreatureAbilityActivated,
    /// Lane PB: see `LpPbExt::counters_on_subtypes` (The Great Goblin).
    LpPbCountersOnSubtype,
    /// Lane PB: see `LpPbExt::another_dies_subtypes` (The Great Goblin).
    LpPbAnotherSubtypeDies,
    /// Lane PB: see `LpPbExt::on_nontoken_artifact` (Ultron).
    LpPbAnotherNontokenArtifactEnters,
    /// Lane PB: "Whenever a creature you control deals combat damage to a player", fired with that
    /// player as `about` (Grenzo, Havoc Raiser; `LpPbExt::on_creature_hits_player`).
    LpPbYourCreatureHitsPlayer,
    /// "When you spend this mana to cast ..." (lane PB): the source's mana paid for a qualifying
    /// spell (the spell as `extra`).
    LpPbManaSpent,
    /// pool-grow (Necklace of Girion): "Whenever a Forest you control enters" (`Game::lppa_land_entered`).
    LpPaForestYouControlEnters,
    /// Pool-grow round 7 (lane PC, game/gr_pc7.rs): "Whenever you attack with this creature and/or
    /// your commander" (Ainok Strike Leader), once per declaration.
    GrPcYouAttackWithThisOrCommander,
    /// From its owner's graveyard: "Landfall — Whenever a land you control enters" (Bloodghast).
    GrPcGraveyardLandYouControlEnters,
    /// From its owner's graveyard: "Whenever another creature is put into your graveyard from the
    /// battlefield" (Nether Traitor).
    GrPcGraveyardAnotherCreatureToYourGraveyard,
    /// "Whenever a Mountain you control enters, if you control at least five other Mountains"
    /// (Valakut, the Molten Pinnacle): the Mountain as `extra`.
    GrPcMountainYouControlEnters,
    /// "Whenever a player sacrifices another creature" (Zodiark, Umbral God).
    GrPcPlayerSacrificesAnotherCreature,
    /// "Whenever one or more nontoken creatures you control die" (The Skullspore Nexus), batched,
    /// with their total power as `amount`.
    GrPcNontokenCreaturesYouControlDie,
    /// Push 3 core, lane K: "Whenever a player sacrifices a permanent" (Mayhem Devil, Carmen,
    /// Cruel Skymarcher), the source itself included: it looks back in time (CR 603.10a), so its
    /// own sacrifice triggers it (game/w3c_k.rs).
    W3cKPlayerSacrificesAPermanent,
    /// Push 3, core lane C: a permanent this copies enters or dies, in `extra` (game/w3c_c.rs).
    W3cC(W3cWhen),
    /// Push 3 core lane G: flips, rolls and clashes (game/w3c_g.rs).
    W3cG(crate::game::w3c_g::W3cGWhen),
    /// Push 3 core, lane E's triggers (game/w3c_e.rs).
    LaneW3cE(crate::game::w3c_e::W3cEWhen),
    /// Squad's "When this creature enters, if its squad cost was paid" (CR 702.157a), the times it
    /// was paid as `amount` (game/w3c_f.rs).
    W3cFSquadEnters,
    /// "Whenever a creature token you control enters" (Securitron Squadron), the source itself
    /// included; with a triggering filter, that token.
    W3cFCreatureTokenYouControlEnters,
    /// Valiant (an ability word, CR 207.2c): "Whenever this creature becomes the target of a spell
    /// or ability you control for the first time each turn".
    W3cFValiant,
    /// Exploit's "When this creature enters" (CR 702.110a), its source remembered as the object
    /// that entered.
    W3cFExploitEnters,
    /// "When this creature exploits a creature" (CR 702.110b).
    W3cFExploits,
    /// "Whenever a creature you control exploits a creature" (Colonel Autumn).
    W3cFYourCreatureExploits,
    /// Battalion (an ability word, CR 207.2c): "Whenever this creature and at least two other
    /// creatures attack".
    W3cFBattalion,
    /// Training (CR 702.149a): "Whenever this creature and at least one other creature with power
    /// greater than this creature's power attack".
    W3cFTraining,
    /// "Whenever you sacrifice a Clue or Food" (Jenny Flint), once for a permanent that's both.
    W3cFYouSacrificeClueOrFood,
    /// "Whenever a creature you control connives" (CR 701.50f): once the process is complete, that
    /// creature as the triggering object.
    W3cFYourCreatureConnives,
    /// "Whenever another [subtype] you control enters", that permanent as the triggering object.
    W3cFAnotherYouControlEnters(&'static str),
    /// "Whenever a permanent is put into an opponent's graveyard" (Patron of the Nezumi), tokens
    /// included; `about` is that player.
    W3cFPermanentToOpponentsGraveyard,
    /// "Whenever you copy a spell" (The Twelfth Doctor), each copy put onto the stack.
    W3cFYouCopySpell,
    /// "Whenever you discard one or more land cards" (Doctor Doom), once for a simultaneous batch.
    W3cFYouDiscardOneOrMoreLands,
    /// Core lane H's counter triggers (game/w3c_h.rs).
    W3cH(W3cHWhen),
    /// Cards push 4, core lane p910's trigger events: game/w4c_p910.rs.
    W4cP910(W4cP910When),
    /// Lane p2: "Whenever you cast a spell that shares a creature type with this creature, ... This
    /// ability triggers only once each turn." (Folk Hero; game/w4c_p2.rs)
    W4cP2YouCastSharingTypeOnceEachTurn,
    /// Push 4 core, lane trigcond's events: game/w4c_trigcond.rs.
    W4cTrigcond(crate::game::w4c_trigcond::W4cTrigcondWhen),
    /// Push 4 core, lane small's triggers (game/w4c_small.rs).
    LaneW4cSmall(crate::game::w4c_small::W4cSmallWhen),
    /// Push 5 core, lane small's triggers (game/w5c_small.rs).
    LaneW5cSmall(crate::game::w5c_small::W5cSmallWhen),
    /// Push 5 core, lane copy: "whenever you cycle a card", "whenever this creature evolves"
    /// (game/w5c_copy.rs).
    LaneW5cCopy(crate::game::w5c_copy::W5cCopyWhen),
    /// Push 5 core, lane meta6 (game/w5c_meta6.rs).
    LaneW5cMeta6(crate::game::w5c_meta6::W5cMeta6When),
    /// Push 5 core round 2, lane choice (game/w5c_choice.rs).
    LaneW5cChoice(crate::game::w5c_choice::W5cChoiceWhen),
    /// Push 5 core, lane meta1's triggers (game/w5c_meta.rs).
    LaneW5cMeta(crate::game::w5c_meta::W5cMetaWhen),
    /// Push 5 core, lane mod1's triggers (game/w5c_mod1.rs).
    LaneW5cMod1(crate::game::w5c_mod1::W5cMod1When),
    /// Push 5 core, lane attack's triggers (game/w5c_attack.rs).
    LaneW5cAttack(crate::game::w5c_attack::W5cAttackWhen),
    /// Push 5 core, lane stdm1's triggers (game/w5c_stdm1.rs).
    LaneW5cStdm1(crate::game::w5c_stdm1::W5cStdm1When),
    /// Push 5 core, lane cnt2's triggers (game/w5c_cnt2.rs).
    LaneW5cCnt2(crate::game::w5c_cnt2::W5cCnt2When),
    /// Push 5 core, lane kwt2's triggers (game/w5c_kwt2.rs).
    LaneW5cKwt2(crate::game::w5c_kwt2::W5cKwt2When),
    /// Push 5 core, lane zone1 (game/w5c_zone1.rs).
    LaneW5cZone1(crate::game::w5c_zone1::W5cZone1When),
    /// Push 5 core, lane kwt1: new trigger shapes (game/w5c_kwt1.rs).
    LaneW5cKwt1(crate::game::w5c_kwt1::W5cKwt1When),
    /// Push 5 core, round 2, lane ctrs' triggers (game/w5c_ctrs.rs).
    LaneW5cCtrs(crate::game::w5c_ctrs::W5cCtrsWhen),
    /// Push 5 core, lane oth1's triggers (game/w5c_oth1.rs).
    LaneW5cOth1(crate::game::w5c_oth1::W5cOth1When),
}

/// Lane Q's effects ([`Effect::LaneLpQ`]), resolved in game/lp_q.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpQEffect {
    /// "Put a loyalty counter on each other planeswalker you control." (Ajani, the Greathearted)
    LoyaltyEachOtherPlaneswalker,
    /// "you may put that many +1/+1 counters on each creature you control. Do this only once each
    /// turn." (Nykthos Paragon; the trigger's amount, `Object::once_each_turn`)
    CountersAmountEachYoursOnceEachTurn,
    /// "At the beginning of your first main phase, remove all charge counters from this artifact.
    /// Add one mana of any color for each charge counter removed this way." (Coalition Relic)
    RemoveKindCountersAddAnyColor,
    /// "Search your library for a creature card with mana value equal to the number of verse
    /// counters on [this], put it onto the battlefield, then shuffle." (Yisan, the Wanderer Bard;
    /// the verse counter is its kind counter, put on as a cost)
    SearchCreatureMvKindCounters,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trigger {
    pub when: When,
    pub ability: Ability,
}

/// A dungeon card (CR 309), in the order `game::d4::rooms` lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dungeon {
    /// Lost Mine of Phandelver.
    LostMine,
    /// Dungeon of the Mad Mage.
    MadMage,
    /// Tomb of Annihilation.
    Tomb,
    /// Undercity: only by venturing into Undercity (the initiative, CR 725.2).
    Undercity,
    /// Not a dungeon: the Ring emblem's triggered abilities (CR 701.54c), carried as
    /// `StackKind::Room` rows of `rooms(TheRing)` so they need no stack kind of their own. Nothing
    /// ventures into it.
    TheRing,
}

/// The d4 subsystems' effects ([`Effect::Subsystem`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SubsystemEffect {
    /// "Venture into the dungeon" (CR 701.49a).
    Venture,
    /// "Venture into Undercity" (CR 701.49b, the initiative).
    VentureUndercity,
    /// "You take the initiative" (CR 725.1).
    TakeInitiative,
    /// A room ability's tokens: `n` of the token definition with this name (and P/T, for a
    /// creature token).
    RoomToken {
        name: &'static str,
        power: i32,
        toughness: i32,
        n: u8,
    },
    /// "Roll a d`sides`. You create a number of [tokens] equal to the result." (CR 706)
    RollDieCreateTokens { sides: u32, def: usize },
    /// "Target [player] gets an emblem with ..." (the player in target slot `slot`).
    EmblemForTarget { slot: u8, kind: EmblemKind },
    /// The end of a bottommost room's ability: the dungeon is completed once the last copy of it
    /// leaves the stack (CR 704.5t).
    CompleteDungeon,
    /// "This Saga gains ..." (Urza's Saga): the source has its chapter-`n` grants from now on, while
    /// it stays on the battlefield (`SubsystemExt::chapter_activated`, `chapter_mana`).
    GainChapterAbilities(u8),
    /// "Draw another card if you've completed a dungeon." (Imoen): `n` cards then.
    DrawIfCompletedDungeon(u8),
    /// "Create `n` [tokens]. Create `completed` of those tokens instead if you've completed a
    /// dungeon." (Safana: Treasures, 1 or 3)
    TokensByDungeon { def: usize, n: u8, completed: u8 },
    /// "Untap a creature you control. If you've completed a dungeon, untap all creatures you
    /// control instead." (White Plume Adventurer), as `Decision::UntapOwnCreature`.
    UntapOneOrAllByDungeon,
    /// "If that player lost less than `n` life this turn, they lose life equal to the difference."
    /// (Lolth's emblem, on the damaged opponent: the one opponent in 1v1)
    OpponentLosesDifferenceFrom(i32),
    /// "Flip a coin. If you lose the flip, this [source] deals `n` damage to you." (Mana Crypt)
    FlipCoinLoseDamageYou(i32),
    /// "The Ring tempts you" (CR 701.54a): choose your Ring-bearer, and your Ring emblem gains its
    /// next ability.
    RingTempts,
    /// The Ring's third ability: the blocker in the item's `extra` is sacrificed by its controller
    /// at end of combat, if it's still blocking.
    RingSacrificeBlocker,
    /// "Create a token that's a copy of [the creature in `slot`], except it's 1/1. The token enters
    /// tapped and attacking [that player]. Sacrifice it at the beginning of the next end step."
    /// (Echoing Assault; that player is the one opponent in 1v1.)
    AttackingOneOneCopy(u8),
    /// "Equip commander" (Commander's Plate): attach the source to a commander creature its
    /// controller controls. The ability is offered only while there is one
    /// (`Game::lacks_chapter_activated`), so it takes no target slot.
    AttachToYourCommander,
    /// "This creature deals damage equal to the total mana value of other permanents you control
    /// to each opponent." (Summon: Bahamut's chapter IV, Mega Flare)
    DamageEachOpponentTotalManaValueOfOthers,
    /// "Until end of turn, you may cast instant and sorcery spells from any graveyard. If a spell cast
    /// this way would be put into a graveyard, exile it instead." (The Great Work's chapter III):
    /// sets `Game::any_graveyard_spells_turn`; such a cast is a flashback-style cast (`CastFlashback`,
    /// its mana cost, exiled as it leaves the stack).
    CastSpellsFromAnyGraveyardThisTurn,
    /// "This [source] deals X damage to [the target in `slot`], where X is the amount of mana spent to
    /// cast that spell." (Chandra, Dressed to Kill's emblem; that spell is the item's `extra`)
    DamageManaSpentOnThatSpell(u8),
    /// "Roll a d`sides`. Put [the permanent in `slot`] into its owner's library just beneath the top
    /// X cards of that library, where X is the result." (Underdark Rift: a d10)
    RollDiePutTargetBeneathTop { sides: u32, slot: u8 },
    /// "Flip a coin. If you lose the flip, this [source] deals `n` damage to you. If you win the
    /// flip, ...": a lost flip deals the damage and skips the rest of the effects; a won flip goes
    /// on to them (Ral, Monsoon Mage: 1, then "you may exile Ral ...").
    FlipCoinLoseDamageYouElseContinue(i32),
}

/// Lane T's Light-Paws effects ([`Effect::LaneLpT`]), resolved in game/lp_t.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpTEffect {
    /// "Return each Aura card from your graveyard to the battlefield. Only creatures can be
    /// enchanted this way." (Retether, with `artifacts_and_enchantments: false, creatures_only:
    /// true`), or "Return all artifact and enchantment cards from all graveyards to the battlefield
    /// under their owners' control." (Open the Vaults, `true, false`). Each Aura card's owner picks
    /// what it enters attached to among what's already on the battlefield
    /// (`Decision::GraveyardAuraEntersAttachedTo`, CR 303.4f); one that could enchant nothing stays
    /// in the graveyard (CR 303.4g). Then everything enters at once.
    ReturnFromGraveyards {
        artifacts_and_enchantments: bool,
        creatures_only: bool,
    },
    /// "Return [the Aura and/or Equipment cards in every target slot] from your graveyard to the
    /// battlefield attached to enchanted creature." (Mantle of the Ancients) An Aura that can't
    /// enchant it stays in the graveyard; an Equipment that can't be attached enters unattached.
    ReturnSlotsAttachedToEnchanted,
    /// "Exile enchanted creature and all Auras attached to it. At the beginning of the next end
    /// step, return that card to the battlefield under its owner's control. If you do, return the
    /// other cards exiled this way to the battlefield under their owners' control attached to that
    /// creature." (Flickerform; `LpTState::flickerform`)
    ExileEnchantedWithAurasReturnAtEnd,
    /// "Put that many +1/+1 counters on this creature": the trigger's amount, on the creature in
    /// its `extra` (Sunbond's granted ability, from `When::EnchantedControllerGainsLife`).
    CountersAmountOnExtra,
}

/// Lane C's effects ([`Effect::LaneLpC`]), resolved in game/lp_c.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpCEffect {
    /// "Counter target spell [in `slot`]. If the spell is countered this way, exile it with three
    /// time counters on it instead of putting it into its owner's graveyard. If it doesn't have
    /// suspend, it gains suspend." (Delay) A card in exile with time counters is suspended (the
    /// upkeep's suspend step: its owner removes one, and with the last one gone may cast it free,
    /// a creature with haste).
    CounterExileSuspended { slot: u8, time_counters: u8 },
    /// "Your opponents can't cast noncreature spells this turn." (Ranger-Captain of Eos)
    OpponentsCantCastNoncreatureThisTurn,
    /// "If this spell was cast from a graveyard, you may copy this spell" (Sevinne's Reclamation):
    /// a spell (not a copy) cast from a graveyard asks `Decision::May`; otherwise, or on `No`, the
    /// rest of the spell's effects are skipped. Follow it with [`LpCEffect::CopyThisSpell`].
    MayIfCastFromGraveyard,
    /// Copy the resolving spell; the copy goes on the stack after it resolves, its controller
    /// choosing new targets ("and may choose a new target for the copy", `Game::pending_copies`).
    CopyThisSpell,
}

/// Lane J's effects ([`Effect::LaneLpJ`]), resolved in game/lp_j.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpJEffect {
    /// "... then create X `def` tokens that are tapped and attacking, where X is the number of
    /// +1/+1 counters on [the source]." (Anim Pakal, Thousandth Moon), the source's last known
    /// counters if it has left the battlefield. Attacking without being declared (CR 506.3a).
    CreateTokensAttackingPerSourceCounters { def: usize },
    /// "Then create a `def` token for each muster counter on this enchantment." (Assemble the
    /// Legion): the source's own kind of counter (`Object::kind_counters`), last known if it left.
    CreateTokensPerKindCounter { def: usize },
    /// "Destroy all nontoken creatures." (Hour of Reckoning)
    DestroyAllNontokenCreatures,
    /// "Destroy all creatures. They can't be regenerated. For each creature destroyed this way, its
    /// controller creates a `def` token." (March of Souls: a 1/1 white Spirit with flying)
    DestroyAllCreaturesNoRegenTokenPerDestroyed { def: usize },
    /// "... goad each creature that player controls." (Marisi, Breaker of the Coil, on its "deals
    /// combat damage to a player" trigger; 1v1: the controller's opponent), until the controller's
    /// next turn, as `Effect::Goad`.
    GoadEachCreatureOpponentControls,
    /// "Goad all creatures you don't control." (Disrupt Decorum): every opponent's creatures, until
    /// the controller's next turn, as `Effect::Goad`. Two players: the same as
    /// `GoadEachCreatureOpponentControls`.
    GoadEachCreatureOpponentsControl,
}

/// Lane K's effects ([`Effect::LaneLpK`]), resolved in game/lp_k.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpKEffect {
    /// "Search target opponent's library [the player in target slot 0] for a creature card and put
    /// that card onto the battlefield under your control. Then that player shuffles." (Bribery) The
    /// caster picks among that library's creature cards, or finds nothing
    /// (`Decision::SearchOpponentLibraryCreature`, CR 701.19b); the card's owner stays the opponent.
    SearchTargetOpponentCreatureOntoBattlefield,
    /// Council's dilemma, wild or free (Selvala's Stampede): each player votes, you first, as
    /// `Decision::WildOrFreeVote` (mirroring Expropriate's). Reveal cards from the top of your
    /// library until you reveal a creature card for each wild vote, put those creature cards onto
    /// the battlefield, then shuffle the rest into your library; then you may put a permanent card
    /// from your hand onto the battlefield for each free vote (`Decision::PermanentsFromHandUpTo`).
    WildOrFreeVote,
}

/// Lane N's effects ([`Effect::LaneLpN`]), resolved in game/lp_n.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpNEffect {
    /// "`who` mills half their library, rounded down" (Traumatize) or "rounded up" (Terisian
    /// Mindbreaker).
    MillHalfLibrary { who: Who, round_up: bool },
    /// "Each opponent reveals cards from the top of their library until they reveal X land cards,
    /// then puts all cards revealed this way into their graveyard." (Mind Grind, X the spell's X.)
    /// Revealing isn't milling (CR 701.13), so no mill trigger sees these cards.
    OpponentsRevealUntilXLandsToGraveyard,
    /// "that player mills that many cards" (Mindcrank, from `When::OpponentLosesLife`: the opponent
    /// mills the trigger's amount).
    OpponentMillsAmount,
    /// "`who` gets `n` rad counters" (`Who::TargetPlayer`: Mirelurk Queen; Screeching Scorchbeast's
    /// each player: `each_player`); the source's trigger number `trigger` is their rad trigger, as
    /// Nuclear Fallout's (`T8State::rad`).
    GetRad {
        who: Who,
        each_player: bool,
        n: i32,
        trigger: usize,
    },
    /// "you may create that many [def] tokens. Do this only once each turn." (Screeching
    /// Scorchbeast): the trigger's amount, at most once each turn per permanent.
    CreateAmountTokensOnceEachTurn { def: usize },
    /// "Target player [slot] mills X cards, where X is this creature's toughness." (Phenax's granted
    /// ability; last known toughness if the creature left.)
    TargetMillsSourceToughness(u8),
    /// "Exchange target opponent's life total [slot] with this creature's toughness." (Tree of
    /// Perdition, CR 701.12): the player's life becomes the toughness (gaining or losing the
    /// difference), and the creature's toughness becomes the old life total (`LpNState::toughness`).
    ExchangeLifeWithSourceToughness(u8),
    /// "exile up to one target creature card from an opponent's graveyard [slot]. If you do, create
    /// a token that's a copy of this creature." (Uchuulon)
    ExileSlotThenCopySource(u8),
    /// "Draw a card. If a graveyard has twenty or more cards in it, draw three cards instead."
    /// (Visions of Beyond)
    DrawOneOrThreeIfAGraveyardHasTwenty,
    /// "You may cast target instant or sorcery card [slot] from an opponent's graveyard without
    /// paying its mana cost." (Memory Plunder: a one-spell free-cast window.)
    CastSlotFree(u8),
}

/// Lane H's effects ([`Effect::LaneLpH`]), resolved in game/lp_h.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpHEffect {
    /// Cleansing Meditation: "Destroy all enchantments. Threshold — If there are seven or more
    /// cards in your graveyard, instead destroy all enchantments, then return all cards in your
    /// graveyard destroyed this way to the battlefield." (threshold checked on resolution)
    CleansingMeditation,
    /// Ecological Appreciation: search your library and graveyard for up to four creature cards
    /// with different names, each with mana value X or less (`Decision::LpHAppreciationSearch`);
    /// an opponent chooses two of them (`Decision::LpHAppreciationOpponentChooses`); the chosen are
    /// shuffled into your library, the rest enter the battlefield.
    EcologicalAppreciation,
    /// Genesis Hydra's cast trigger: reveal the top X cards of your library (X the spell's X, from
    /// its cast snapshot); you may put a nonland permanent card with mana value X or less from among
    /// them onto the battlefield (`Decision::LpHGenesisPick`); then shuffle the rest in.
    GenesisHydraReveal,
    /// "Monstrosity X." (CR 701.37, Hydra Broodmaster; X the ability's X): if the source isn't
    /// monstrous, put X +1/+1 counters on it and it becomes monstrous (`LpHState::monstrous`), which
    /// fires its `When::LpHBecomesMonstrous` triggers with X as their amount.
    MonstrosityX,
    /// Create `amount` tokens of `def` (printed 0/0), each with base power and toughness X/X, X the
    /// trigger's amount (Hydra Broodmaster: "create X X/X green Hydra creature tokens").
    CreateXxTokensAmount { def: usize },
    /// Moorland Rescuer's dies trigger: return any number of other creature cards with total power
    /// X or less from your graveyard to the battlefield, X the source's last known power
    /// (`Decision::LpHRescuerPick`), then exile the source card from your graveyard.
    MoorlandRescuer,
    /// Oblivion Ring's enters trigger: exile the permanent in `slot` (even if the source already
    /// left, CR 610.3 doesn't apply to two separate triggers), remembered for `ORingReturn`.
    ORingExile(u8),
    /// Oblivion Ring's leaves trigger: return the card its enters trigger exiled (while the source
    /// was that permanent) to the battlefield under its owner's control.
    ORingReturn,
    /// "Destroy all nonland permanents." (Ondu Inversion)
    DestroyAllNonland,
    /// Protean Hydra's "Whenever a +1/+1 counter is removed from this creature, put two +1/+1
    /// counters on it at the beginning of the next end step.": the trigger's amount is the counters
    /// removed at once (one trigger for them all), so `2 * amount` counters are due
    /// (`LpHState::end_step_counters`).
    TwoCountersPerRemovedAtNextEndStep,
}

/// Lane W's effects ([`Effect::LaneLpW`]), resolved in game/lp_w.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpWEffect {
    /// "Destroy all creatures you don't control" (Plague Wind, with `no_regen`: "They can't be
    /// regenerated."), and with `planeswalkers` "and all planeswalkers you don't control" (In
    /// Garruk's Wake).
    DestroyAllYouDontControl { planeswalkers: bool, no_regen: bool },
    /// "Search your library for up to X cards, put those cards into your hand, then shuffle."
    /// (Diabolic Revelation), as `Decision::Search` for any card, X the spell's X.
    SearchAnyUpToX,
    /// "Exile this creature." (Eternal Scourge's trigger): only if it's still the object the trigger
    /// came from, on the battlefield (CR 400.7).
    ExileSource,
    /// "Draw X cards, where X is the greatest power among creatures you controlled as you cast this
    /// spell. If this spell was cast from exile, you gain twice X life." (Lifestream's Blessing): X
    /// is the spell's amount, fixed as it was cast (`ZonesExt::amount_greatest_power_on_cast`).
    DrawAmountGainTwiceIfCastFromExile,
    /// "Target player creates `n` tapped `def` tokens." (Verdant Command: two Squirrels)
    TargetPlayerCreatesTapped { slot: u8, def: usize, n: u8 },
    /// "Exile all opponents' graveyards, then create X `def` tokens, where X is the greatest power
    /// among creature cards exiled this way." (Szat's Will)
    ExileOpponentsGraveyardsTokensPerGreatestPower { def: usize },
    /// "Create X `def` tokens, where X is the sacrificed creature's power." (Tend the Pests): the
    /// creature sacrificed for the spell's additional cost is its `extra`; its last-known power.
    TokensPerSacrificedPower { def: usize },
    /// "When you do, copy this spell for each creature sacrificed this way." (Plumb the Forbidden,
    /// on `When::YouCastThis`): the spell's X counts them (`ZonesExt::sacrifice_any_number_for_copies`);
    /// nothing if none were.
    CopySourceSpellPerSacrificed,
}

/// Lane R's effects ([`Effect::LaneLpR`]), resolved in game/lp_r.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpREffect {
    /// "Destroy each creature with power N or less." (Gix's Command: 2)
    DestroyAllCreaturesPowerAtMost(i32),
    /// "Put a -1/-1 counter on each nonblack creature." (Midnight Banshee)
    MinusCounterEachNonblack,
    /// "Each opponent discards their hand." (Myojin of Night's Reach)
    EachOpponentDiscardsHand,
    /// "Put two +1/+1 counters on up to one creature. It gains lifelink until end of turn." (Gix's
    /// Command): chosen on resolution, not targeted (`Decision::LpRCountersLifelinkUpToOne`).
    TwoCountersLifelinkUpToOne,
    /// "Return up to N creature cards from your graveyard to your hand." (Gix's Command: two),
    /// chosen one at a time on resolution, not targeted (`Decision::LpRReturnCreatureCardsUpTo`).
    ReturnCreatureCardsUpTo(u8),
    /// "Put target [card in `slot`] ... onto the battlefield tapped under your control. Then that
    /// player mills X cards." (Geth, Lord of the Vault): its owner mills the ability's X.
    ReanimateTappedThenOwnerMillsX(u8),
    /// "Return it [the dead creature card in `slot`] to the battlefield under your control with an
    /// additional +1/+1 counter on it at the beginning of the next end step. That creature is a
    /// black Zombie in addition to its other colors and types." (Grave Betrayal)
    ReturnAtNextEndStepAsBlackZombie(u8),
    /// "Exile the top seven cards of that player's library, then put a creature card from among
    /// them onto the battlefield under your control." (Lord of the Void; two players: the
    /// opponent), the card picked as `Decision::LpRPutExiledCreature`.
    ExileTopSevenPutCreature,
}

/// Lane E's effects ([`Effect::LaneLpE`]), resolved in game/lp_e.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpEEffect {
    /// "All damage that would be dealt this turn to you and permanents you control is dealt to
    /// enchanted creature instead." (Saving Grace's enters trigger: the creature the source Aura
    /// enchants as it resolves, for the rest of the turn; `LpEState::redirect_this_turn`)
    RedirectToEnchantedThisTurn,
}

/// Lane S's round-16 effects ([`Effect::LaneS16`]), resolved in game/s16.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum S16Effect {
    /// "Exile [the source]. Return it to the battlefield tapped under its owner's control at the
    /// beginning of the next end step." (Nezahal, Primal Tide)
    ExileSelfReturnTappedAtEnd,
    /// "Add {C}. Spend this mana only to cast a spell that's one or more colors without {X} in its
    /// mana cost." (Titans' Nest): held in `S16State::colored_spell_mana`.
    AddColorlessForColoredSpells,
    /// Conspire's copy: if the spell was conspired (two creatures tapped as it was cast), copy it;
    /// the copy may have new targets (Rally the Galadhrim).
    CopyIfConspired,
    /// "Create a token that's a copy of that creature except it's an artifact in addition to its
    /// other types. Then exile all other tokens created with this creature." (Faerie Artisans: the
    /// entering creature in `slot`)
    ArtifactCopyExileOthers(u8),
}

/// Lane S's round-15 effects ([`Effect::LaneS15`]), resolved in game/s15.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum S15Effect {
    /// "Destroy target enchantment. Create X `def` tokens, where X is that enchantment's mana
    /// value." (Aura Mutation: the enchantment in `slot`)
    DestroySlotTokensPerManaValue { slot: u8, def: usize },
    /// "Add X mana of this color, where X is the number of other creatures you control." (Brigid,
    /// Doun's Mind, one ability per color)
    AddPerOtherCreature(crate::Color),
    /// "Destroy all creatures with no counters on them." (Damning Verdict)
    DestroyAllCreaturesWithoutCounters,
    /// "Create X `def` tokens, where X is the number of attacking creatures." (Galadhrim Ambush)
    CreateTokensPerAttackingCreature { def: usize },
    /// "Return each creature without a +1/+1 counter on it to its owner's hand." (Wave Goodbye)
    BounceCreaturesWithoutPlusCounter,
    /// The tokens just created have these keywords for good ("except the token has flying":
    /// Irenicus's Vile Duplication).
    GrantCreatedPermanently(crate::Keywords),
}

/// Lane S's round-13 effects ([`Effect::LaneS13`]), resolved in game/s13.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum S13Effect {
    /// "The next time target creature adapts this turn, it adapts as though it had no +1/+1
    /// counters on it." (Biomancer's Familiar: the creature in `slot`)
    NextAdaptIgnoresCounters(u8),
    /// "Until your next turn, you may cast sorcery spells as though they had flash." (Teferi, Time
    /// Raveler's +1)
    SorceriesFlashUntilYourNextTurn,
    /// Graft (CR 702.58a): move one +1/+1 counter from the source onto the creature in `slot`, if the
    /// source still has one.
    MoveOnePlusCounterFromSourceTo(u8),
    /// "Add X mana in any combination of {A} and/or {B}, where X is [the source]'s power." (Vivi
    /// Ornitier)
    AddEitherPerSourcePower(crate::Color, crate::Color),
    /// "Add X mana of any one color" (`Decision::ManaOfOneColor`), X as `OneTypeMana` says.
    AddOneType(OneTypeMana),
    /// Incubation Druid, one ability per type (WUBRG index, 5: colorless): one mana of this type,
    /// three if the source has a +1/+1 counter on it; offered only while a land you control could
    /// produce that type (CR 106.7).
    AddLandType(u8),
    /// Redshift, Rocketeer Chief, one ability per color: X mana of this color, X its power, that
    /// only abilities can spend (`S13State::ability_mana`).
    AddAbilityManaPerPower(crate::Color),
    /// Approach of the Second Sun: win if it was cast from your hand and you've cast another spell
    /// with its name this game; otherwise it goes seventh from the top of its owner's library and
    /// you gain 7 life.
    ApproachOfTheSecondSun,
    /// "Draw a card for each color among permanents you control." (Chromatic Orrery)
    DrawPerColorAmongYourPermanents,
    // ---- The Mimeoplasm (NL 49) ----
    /// "Reveal cards from the top of your library until you reveal a basic land card. Put that card
    /// into your hand and all other cards revealed this way into your graveyard." (Hermit Druid)
    RevealUntilBasicLandRestGraveyard,
    /// "Mill `n` cards, then you may return a permanent card from among them to your hand."
    /// (Midnight Tilling; `Decision::LookPick` with `Pick::Permanent`)
    MillMayReturnPermanent(u8),
    /// "All creatures get -X/-X until end of turn, where X is the number of permanent cards in your
    /// graveyard." (Terror Tide)
    AllCreaturesMinusYourGraveyardPermanents,
    /// "Then if there are `n` or more cards in your graveyard, you may play the exiled card without
    /// paying its mana cost." (Cemetery Tampering: the source's hideaway card, through the one-spell
    /// free-cast window)
    PlayHideawayIfGraveyardAtLeast(u8),
}

/// The X of `S13Effect::AddOneType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OneTypeMana {
    /// Accomplished Alchemist: the life you gained this turn.
    LifeGainedThisTurn,
    /// Arbor Adherent: the greatest toughness among other creatures you control.
    GreatestOtherToughness,
    /// Astral Cornucopia: the charge counters on the source.
    PerKindCounter,
}

/// Lane T's round-8 effects ([`Effect::LaneT8`]), resolved in game/t8.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum T8Effect {
    /// Discard a card (`Decision::Discard`, one card), remembered for
    /// [`T8Effect::ReflexiveWithDiscardedManaValue`] (The Ancient One).
    DiscardOneRemembered,
    /// "When you discard a card this way": trigger number `n` of the source triggers now, its amount
    /// the discarded card's mana value (and the card in `extra`); nothing if no card was discarded.
    ReflexiveWithDiscardedManaValue(usize),
    /// The active player mills cards equal to the number in their hand (Dreamborn Muse).
    ActivePlayerMillsHandSize,
    /// The source deals damage equal to its power (last known if it left) to the player in `slot`,
    /// and you gain that much life (Ukkima, Stalking Shadow).
    DamageTargetPlayerAndGainSourcePower(u8),
    /// The source becomes a copy of the card in `slot`, except it has flying and the source card's
    /// `copy_only` abilities (`copy_keeps_abilities`; Likeness Looter).
    BecomeCopyOfSlotWithFlying(u8),
    /// Each player gets X rad counters (the spell's X); the source's trigger number `trigger` is
    /// their rad trigger (`T8Effect::RadMill`; Nuclear Fallout).
    EachPlayerGetsXRad { trigger: usize },
    /// The rad trigger's effect: mill as many cards as you have rad counters; for each
    /// nonland card milled, lose 1 life and a rad counter.
    RadMill,
    /// Mill `n`; you may put up to `up_to` creature and/or land cards from among the milled cards
    /// into your hand (`Decision::GraveyardToHand`, limited to them; Smuggler's Surprise).
    MillThenUpToCreaturesOrLandsToHand { n: u8, up_to: u8 },
    /// Round 9: mill cards equal to the source's kind counters (Out of the Tombs' eon counters;
    /// `Object::kind_counters`).
    MillPerKindCounter,
}

/// Lane S's Light-Paws effects ([`Effect::LaneLpS`]), resolved in game/lp_s.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpSEffect {
    /// "Prevent all damage that black and/or red sources would deal to creatures you control this
    /// turn." (Surge of Salvation)
    PreventBlackRedToYourCreaturesThisTurn,
    /// "Remove a task counter from [the source]. Then if it has no task counters on it, destroy
    /// [it]." (Heliod's Punishment: task counters are its `Object::kind_counters`)
    RemoveKindCounterThenDestroyIfNone,
    /// Attach the Equipment or Aura in slot `what` to the creature in slot `to` (Sigarda's Aid:
    /// "you may attach it to target creature you control").
    AttachSlotTo { what: u8, to: u8 },
}

/// Lane B's effects ([`Effect::LaneLpB`]), resolved in game/lp_b.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpBEffect {
    /// "Gift a [token]": the opponent creates `def` (the gift was promised: the spell was cast
    /// kicked), and you give a gift (Bilbo's Gambit: a Treasure).
    GiftToken(usize),
    /// "Players can't cast spells this turn." (Bilbo's Gambit, gift promised)
    NoSpellsThisTurn,
    /// The attacking creatures you control get +P/+T until end of turn (Champions from Beyond's
    /// full party: "those creatures", the creatures you attacked with).
    PumpAttackers { power: i32, toughness: i32 },
    /// Create X tokens of `def`, X the source's X as it was cast (an enters trigger of a permanent
    /// spell with {X}: Champions from Beyond, Farmer Cotton, Springleaf Parade, Wildfire Awakener).
    CreateTokensSourceX(usize),
    /// Job select: "create a 1/1 colorless Hero creature token, then attach this to it." (`def`
    /// the token; Black Mage's Rod)
    CreateTokenAttachSource(usize),
    /// The creature the source is attached to deals `n` damage to each opponent (Black Mage's Rod's
    /// granted "Whenever you cast a noncreature spell, this creature deals 1 damage to each
    /// opponent"); nothing while it's unattached.
    AttachedDealsDamageEachOpponent(i32),
    /// Creatures you control with this subtype get +P/+T and gain keywords until end of turn
    /// (Circle of Power: "Wizards you control get +1/+0 and gain lifelink until end of turn.").
    PumpSubtypeGrant {
        sub: &'static str,
        power: i32,
        toughness: i32,
        keywords: Keywords,
    },
    /// The source deals `n` damage to each opponent, or `full` instead if you have a full party (a
    /// Cleric, a Rogue, a Warrior and a Wizard among creatures you control, each a different
    /// creature: CR 700.8) (The Destined Black Mage).
    DamageEachOpponentFullParty { n: i32, full: i32 },
    /// "If this spell was cast from your hand, create a `def` token." (Transpose)
    CreateTokenIfCastFromHand(usize),
    /// "Then if it's the first end step of the turn, there is an additional end step after this
    /// step." (Y'shtola Rhul; `Game::lpb_take_extra_end_step`)
    ExtraEndStepIfFirst,
    /// Incubate X, X the triggering spell's mana value (the trigger's `extra`): create the
    /// Incubator token `def` with X +1/+1 counters (Chrome Host Seedshark, CR 701.53).
    IncubateSpellManaValue(usize),
    /// Destroy the artifact in `slot` (it can't be regenerated), then create X `def` tokens, X its
    /// mana value (Artifact Mutation).
    DestroyNoRegenTokensPerManaValue { slot: u8, def: usize },
    /// "Sacrifice a Food token." (The Cabbage Merchant): the first Food token you control.
    SacrificeFoodToken,
    /// Put +1/+1 counters equal to the triggering spell's mana value (the trigger's `extra`) on the
    /// creature in `slot`, if one was chosen (Dusty Parlor).
    CountersSlotSpellManaValue(u8),
}

/// Lane D's effects ([`Effect::LaneLpD`]), resolved in game/lp_d.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpDEffect {
    /// "Add {B} for each charge counter on this enchantment." (Black Market: its charge counters are
    /// `Object::kind_counters`.)
    AddManaPerKindCounter(crate::Color),
    /// "You gain N life for each artifact you control." (Filigree Angel)
    GainLifePerArtifactYouControl(i32),
    /// "Target player's life total becomes N." (Magister Sphinx: the player in slot 0, CR 119.5)
    TargetPlayerLifeBecomes(i32),
    /// "Its controller can't cast spells this turn." (Render Silent: the controller of the spell in
    /// slot 0, read before it's countered)
    SlotSpellControllerCantCastThisTurn(u8),
    /// "If its prowl cost was paid, draw a card." (Latchkey Faerie's enter trigger, checked as it
    /// resolves: `LpDState::prowled`)
    DrawIfProwled,
    /// "Destroy each nonland permanent with mana value X whose controller was dealt combat damage
    /// by this creature this turn." (Steel Hellkite: X as activated; the player is the opponent
    /// the source dealt combat damage to this turn, `Game::combat_damaged_player`, two players)
    DestroyMvXOfPlayersDamagedBySource,
    /// "Add {R}. Until end of turn, you don't lose this mana as steps and phases end." (Birgi, God
    /// of Storytelling: `LpDState::birgi_red`, kept in `Game::enter`)
    AddRedUntilEndOfTurn,
    /// "Exile the top X cards of your library. Until the end of your next turn, you may play those
    /// cards." (Commune with Lava: X as cast)
    ExileTopXToPlayUntilNextTurn,
    /// "Exile the top `n` cards of target opponent's library [slot 0] face down. You may look at and
    /// play those cards for as long as they remain exiled." (Expensive Taste)
    ExileTopOfTargetOpponentFaceDownPlayable(u8),
    /// "[This] deals `amount` damage to each opponent and each creature they control. If this spell
    /// was cast from exile, it deals `from_exile` damage ... instead." (Delayed Blast Fireball)
    DamageEachOpponentAndTheirsMoreIfCastFromExile { amount: i32, from_exile: i32 },
    /// "Each opponent exiles cards from the top of their library until they exile a nonland card.
    /// You may cast any number of spells from among those nonland cards without paying their mana
    /// costs." (Fevered Suspicion; a free-cast window like Etali's)
    OpponentsExileUntilNonlandYouCastFree,
    /// "Exile all the cards from your hand, then draw that many cards. Until the end of your next
    /// turn, you may play cards exiled this way." (Hex Magic)
    ExileHandDrawThatManyPlayUntilNextTurn,
    /// "Exile target creature [slot]. Until the end of your next turn, you may cast that card and
    /// you may spend mana as though it were mana of any color to cast that spell." (Hurl Through
    /// Hell)
    ExileSlotCastableUntilNextTurnAnyColor(u8),
    /// "Exile the top `n` cards of your library. Until the end of your next turn, you may play those
    /// cards. If this spell was cast from a graveyard, you may play cards this way without paying
    /// their mana costs." (Ignite the Future)
    ExileTopToPlayUntilNextTurnFreeIfCastFromGraveyard(u8),
    /// "Exile the top card of your library." as a card exiled with the source (Theater of Horrors:
    /// `LpDState::theater`, played through `Game::lpd_theater_playable`)
    ExileTopWithSource,
    /// Stops the rest of the ability unless the triggering spell (`StackItem::extra`) is the first
    /// spell its controller cast from exile this turn (Wild-Magic Sorcerer's cascade).
    StopUnlessFirstSpellCastFromExileThisTurn,
    /// "Exile the top `n` cards of target opponent's library [slot 0]. Choose one of them. Until the
    /// end of your next turn, you may play that card, and you may spend mana as though it were mana
    /// of any color to cast it." (You Find Some Prisoners), as `Decision::LookPick` with
    /// `LookTo::PlayFromExileAnyColor`.
    ExileTopOfTargetOpponentChooseOnePlayableAnyColor(u8),
}

/// Lane G's effects ([`Effect::LaneLpG`]), resolved in game/lp_g.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpGEffect {
    /// "Destroy each nonland permanent with mana value 2 or less. Add {B} or {G} for each permanent
    /// destroyed this way." (Culling Ritual): each mana is one that can be either color.
    CullingRitual,
    /// Cumulative upkeep—Pay `n` life (Glacial Chasm: 2): an age counter, then pay `n` life for each
    /// or sacrifice the source, as `Decision::LpGPayLifeUpkeep` (paying only with that much life,
    /// CR 119.4).
    CumulativeUpkeepPayLife(i32),
    /// Nissa, Resurgent Animist's landfall after its mana: "Then if this is the second time this
    /// ability has resolved this turn, reveal cards from the top of your library until you reveal an
    /// Elf or Elemental card. Put that card into your hand and the rest on the bottom of your library
    /// in a random order." (counted on the source as `DrawIfSecondResolutionThisTurn` does)
    NissaSecondResolutionReveal,
    /// "Search your library for up to four land cards with different names and reveal them. An
    /// opponent chooses two of those cards. Put the chosen cards into your graveyard and the rest
    /// into your hand. Then shuffle." (Realms Uncharted), as `Decision::LpGRealmsSearch` then
    /// `Decision::LpGRealmsOpponentChooses`.
    RealmsUncharted,
    /// "Add one mana of any type the sacrificed land could produce." (Squandered Resources, with
    /// `Activated::victim_in_extra`): one mana that can be any type the land in `extra` could
    /// produce (CR 106.7), read from the card in the graveyard.
    AddManaSacrificedLandCouldProduce,
    /// "Until end of turn, lands you control gain \"Sacrifice this land: Add {B}.\"" (Rain of Filth),
    /// `LpGState::rain_of_filth`, granted in `Game::borrowed_activated`.
    LandsGainSacrificeForBlackThisTurn,
}

/// Lane P's effects ([`Effect::LaneLpP`]), resolved in game/lp_p.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPEffect {
    /// "Each player mills ten cards. For each player, choose a creature or planeswalker card in that
    /// player's graveyard. Put those cards onto the battlefield under your control. Then each
    /// creature you control becomes a Phyrexian in addition to its other types." (Breach the
    /// Multiverse), the choices as `Decision::LpPGraveyardPick`, you first.
    BreachTheMultiverse,
    /// "Each player mills two cards. Then you put a creature card from a graveyard onto the
    /// battlefield under your control." (Extract from Darkness), as `Decision::LpPGraveyardPick`.
    ExtractFromDarkness,
    /// `who` mills half their library, rounded up (Fleet Swallower, Maddening Cacophony kicked).
    MillHalfLibraryRoundedUp(Who),
    /// "[This] gets +X/-X until end of turn, where X is the number of Islands you control."
    /// (Charix, the Raging Isle)
    PlusXMinusXPerIsland,
    /// "that player mills that many cards": the controller's opponent mills the stack item's amount
    /// (Captain N'ghathrod's Horror trigger; 1v1, the damaged player is the opponent).
    OpponentMillsAmount,
    /// "If this creature is tapped, exile target creature card from a graveyard [slot] and untap
    /// this creature." (Eater of the Dead)
    IfTappedExileSlotAndUntap(u8),
    /// "Exile target creature card from a graveyard [slot]. This creature becomes a copy of that
    /// card, except it has this ability." (Dimir Doppelganger; with `copy_keeps_abilities` and a
    /// `copy_only` twin of the ability, as Likeness Looter)
    ExileSlotBecomeCopy(u8),
    /// "Whenever a card is put into an opponent's graveyard from anywhere this turn, that player
    /// loses 1 life." (Duskmantle Guildmage): a delayed trigger for the rest of the turn
    /// (`LpPState::drains`, fired by `Game::lpp_card_to_graveyard`).
    CardsToOpponentsGraveyardDrainThisTurn,
    /// "You may cast [the card in slot] without paying its mana cost. If a spell cast this way would
    /// be put into a graveyard, exile it instead." (Diluvian Primordial): a one-spell free-cast
    /// window that reaches the graveyard; the spell is exiled as it leaves the stack.
    MayCastSlotFreeExiledAfter(u8),
    /// Lazav, Dimir Mastermind: "you may have Lazav become a copy of that card [`StackItem::extra`],
    /// except its name is Lazav, Dimir Mastermind, it's legendary in addition to its other types,
    /// and it has hexproof and this ability."
    LazavBecomesCopy,
}

/// Lane F's effects ([`Effect::LaneLpF`]), resolved in game/lp_f.rs (Cloud Strife equipment, NL 398).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpFEffect {
    /// Attach the Equipment in `slot` (if it's still yours and the source is still a creature on
    /// the battlefield) to the source (Cloud, Ex-SOLDIER: "attach up to one target Equipment you
    /// control to it").
    AttachSlotToSource(u8),
    /// "draw a card for each equipped attacking creature you control." (Cloud, Ex-SOLDIER)
    DrawPerEquippedAttacker,
    /// "Then if [the source] has power 7 or greater, create two Treasure tokens [`def`]." (Cloud,
    /// Ex-SOLDIER; its power as it last existed if it left)
    TwoTokensIfSourcePowerSevenOrMore { def: usize },
    /// Akiri, Fearless Voyager: "You may unattach an Equipment from a creature you control. If you
    /// do, tap that creature and it gains indestructible until end of turn." (`Decision::LpFUnattach`)
    UnattachEquipmentTapIndestructible,
    /// Ardenn, Intrepid Archaeologist: "you may attach any number of Auras and Equipment you control
    /// to target permanent or player [slot]" (`Decision::LpFAttachAnyNumber`).
    AttachAnyNumberToSlot(u8),
    /// Inventory Management: "For each Aura and Equipment you control, you may attach it to a
    /// creature you control." (`Decision::LpFAttachEach`)
    AttachEachToYourCreature,
    /// Attach the Aura or Equipment in slot `what` to the creature in slot `to`, if it legally can
    /// (an Equipment: a creature; an Aura: what it could enchant) (Codsworth, Halvar).
    AttachSlotTo { what: u8, to: u8 },
    /// Buster Sword (after its draw): "then you may cast a spell from your hand with mana value less
    /// than or equal to that damage [the item's amount] without paying its mana cost."
    CastFromHandFreeMvAtMostAmount,
    /// Sword of the Realms: "return it [the creature that died, the item's `extra`] to its owner's
    /// hand."
    ReturnExtraToOwnersHand,
    /// Nahiri, Forged in Fury: "exile the top card of your library. You may play that card this
    /// turn. You may cast Equipment spells this way without paying their mana costs."
    ExileTopPlayableEquipmentFree,
    /// Stoneforge Mystic: "You may put an Equipment card from your hand onto the battlefield."
    /// (`Decision::LpFEquipmentFromHand`)
    MayPutEquipmentFromHand,
    /// Firion, Wild Rose Warrior: "create a token that's a copy of it [the item's `extra`], except
    /// it has "This Equipment's equip abilities cost {2} less to activate." Sacrifice that token
    /// at the beginning of the next upkeep."
    FirionCopy,
}

/// Lane X's effects ([`Effect::LaneLpX`]), resolved in game/lp_x.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpXEffect {
    /// "... you both own and control [the source] and a [creature, or land if `partner_land`] named
    /// `partner`, exile them, then meld them into `into`." (CR 701.42): checked again as it
    /// resolves; if either isn't exiled, neither is melded (CR 701.42c). The melded permanent is one
    /// object (`Game::lpx_meld`).
    Meld {
        partner: &'static str,
        partner_land: bool,
        into: &'static str,
    },
    /// "Put `counters` +1/+1 counters on target land you control [slot]. It becomes a 0/0 Elemental
    /// creature with haste. It's still a land." (Titania, Gaea Incarnate: four), permanently.
    AwakenLandHaste { slot: u8, counters: i32 },
}

/// Lane A's effects ([`Effect::LaneLpA`]), resolved in game/lp_a.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpAEffect {
    /// Angel of Serenity: "exile up to three other target creatures from the battlefield and/or
    /// creature cards from graveyards" (slots 0-2), linked to the source (`LpAState::serenity`).
    SerenityExile,
    /// Angel of Serenity: "When this creature leaves the battlefield, return the exiled cards to
    /// their owners' hands."
    SerenityReturn,
    /// Cosmos Elixir: "draw a card if your life total is greater than your starting life total.
    /// Otherwise, you gain `gain` life."
    DrawIfAboveStartingElseGain { gain: i32 },
    /// Karoo: "sacrifice it unless you return an untapped [subtype] you control to its owner's
    /// hand." (`Decision::LpAReturnUntappedOrSacrifice`)
    ReturnUntappedSubtypeOrSacrifice(&'static str),
    /// Heirloom Blade: "you may reveal cards from the top of your library until you reveal a
    /// creature card that shares a creature type with it [the creature that died, `extra`]. Put
    /// that card into your hand and the rest on the bottom of your library in a random order."
    RevealUntilSharesTypeWithExtra,
    /// Emeria Shepherd: return the card in slot 0 from your graveyard to your hand; if the land in
    /// `extra` is a Plains, you may put it onto the battlefield instead
    /// (`Decision::LpAShepherdToBattlefield`).
    ShepherdReturn,
    /// Kindred Boon: put a divinity counter on the creature in this slot (`LpAState::divinity`).
    DivinityCounter(u8),
    /// The Book of Exalted Deeds: "Put an enlightened counter on target Angel [slot]. It gains 'You
    /// can't lose the game and your opponents can't win the game.'" (`LpAState::enlightened`)
    Enlighten(u8),
    /// Arden Angel: "roll a four-sided die. If the result is 1, return [this card] from your
    /// graveyard to the battlefield."
    RollD4ReturnSourceOn1,
    /// You gain life equal to the item's X (Search for Glory: the {S} spent, with
    /// `CardDef::x_is_snow_spent`).
    GainLifeX,
    /// Mazemind Tome: "exile it. If you do, you gain `life` life."
    ExileSourceThenGain(i32),
    /// Dawnbreak Reclaimer: "choose a creature card in an opponent's graveyard, then that player
    /// chooses a creature card in your graveyard. You may return those cards to the battlefield
    /// under their owners' control." (`Decision::LpAReclaimerTheirs`, `LpAReclaimerYours`,
    /// `LpAReclaimerReturn`)
    ReclaimerChoose,
    /// Breathkeeper Seraph's granted dies trigger: set up the return of the card that died
    /// (`extra`) at the beginning of the trigger controller's next upkeep (`LpAState::upkeep_returns`).
    ReturnExtraAtYourNextUpkeep,
    /// Breathkeeper Seraph's delayed trigger: return the card (`extra`), if it's still the card in
    /// the graveyard (zcc `amount`), to the battlefield under its owner's control.
    ReturnExtraUnderOwner,
}

/// Lane O's effects ([`Effect::LaneLpO`]), resolved in game/lp_o.rs (RuricMo's goad deck, NL 1602).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpOEffect {
    /// "Suspect target creature [slot]." (CR 701.60: it has menace and can't block for as long as
    /// it's suspected; `LpOState::suspected`.)
    Suspect(u8),
    /// "Then goad all suspected creatures." (Nelly Borca): each suspected creature on the
    /// battlefield is goaded until your next turn.
    GoadAllSuspected,
    /// Hot Pursuit's enters trigger: suspect the creature in `slot`; as long as the source remains
    /// on the battlefield, that creature is also goaded (`LpOState::goaded_while`).
    SuspectAndGoadWhileSource(u8),
    /// "Each player may put two +1/+1 counters on a creature they control", you first
    /// (`Decision::LpOPutTwoCounters`); with `goad`, each creature that got counters this way is
    /// goaded (Agitator Ant), otherwise the creatures of each player who did can't attack you or
    /// planeswalkers you control until your next turn (Orzhov Advokist).
    EachPlayerMayPutTwoCounters { goad: bool },
    /// Havoc Eater: goad the creature in `slot` (if any), then put X +1/+1 counters on the source,
    /// X that creature's power.
    GoadSlotCountersEqualPower(u8),
    /// "Put a double strike counter on [the creature in `slot`], then goad [it]." (Spectacular
    /// Showdown)
    DoubleStrikeCounterAndGoad(u8),
    /// Spectacular Showdown overloaded: a double strike counter on each creature, then goad each.
    DoubleStrikeCounterAndGoadEach,
    /// "Destroy all creatures that aren't enchanted. They can't be regenerated." (Winds of Rath)
    DestroyAllUnenchantedNoRegen,
    /// "Remove [the creature in `slot`] from combat." (Labyrinth of Skophos; CR 506.4)
    RemoveFromCombat(u8),
    /// "Exile enchanted creature." (Redemption Arc)
    ExileEnchanted,
    /// Vengeful Ancestor: the goaded attacker (`extra`) deals 1 damage to its controller.
    ExtraDealsOneToItsController,
    /// Gideon's Sacrifice: choose a creature or planeswalker you control
    /// (`Decision::LpOChoosePermanentForDamage`); all damage that would be dealt this turn to you
    /// and permanents you control is dealt to it instead (if it's still on the battlefield).
    RedirectToChosenThisTurn,
    /// Immortal Obligation: return the creature card in `slot` from an opponent's graveyard to the
    /// battlefield under its owner's control with a duty counter on it (`LpOState::duty`).
    ReturnWithDutyCounter(u8),
    /// Prisoner's Dilemma: the opponent secretly chooses silence or snitch
    /// (`Decision::LpOSilenceOrSnitch`): silence 4 damage, snitch 8 (two players: "each
    /// opponent" is that one).
    PrisonersDilemma,
    /// Take the Bait: prevent all combat damage that would be dealt this turn to you and
    /// planeswalkers you control; untap all attacking creatures and goad them.
    PreventCombatDamageUntapGoadAttackers,
    /// Comeuppance: prevent all damage that would be dealt this turn to you and planeswalkers you
    /// control by sources you don't control; the source spell deals the prevented damage to a
    /// creature source, or to a noncreature source's controller (`LpOState::comeuppance`).
    Comeuppance,
    /// Otherworldly Escort's dies trigger: if the card (the source) wasn't a Spirit, return it to
    /// the battlefield under its owner's control with four charge counters, a Spirit Detective.
    ReturnAsSpiritDetective,
    /// Smuggler's Share: draw a card for each opponent who drew two or more cards this turn, then
    /// create a Treasure (`def`) for each opponent who had two or more lands enter under their
    /// control this turn.
    SmugglersShare { def: usize },
    /// Curse of Opulence: you create a token (`def`, a Gold), and so does the attacking player if
    /// they're your opponent.
    GoldForYouAndAttackingOpponent { def: usize },
    /// Frontier Warmonger: the attacking creatures you control gain `keywords` until end of turn.
    GrantYourAttackersEot(crate::Keywords),
    /// "Cloak the top card of your library." (CR 701.58: manifested, a 2/2 face-down creature
    /// with ward {2}; `LpOState::cloaked`, read by `Game::lpo_cloak_ward`.) Ransom Note.
    CloakTop,
}

/// Lane U's effects ([`Effect::LaneLpU`]), resolved in game/lp_u.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpUEffect {
    /// "[Subtype] creatures get +P/+T until end of turn.": every player's (Bladewing the Risen:
    /// Dragons +1/+1).
    PumpAllSubtypeEot {
        sub: &'static str,
        power: i32,
        toughness: i32,
    },
    /// "Bolster N" (CR 701.39): N +1/+1 counters on a creature with the least toughness among the
    /// creatures you control, your choice among those tied (`Decision::LpUBolster`).
    Bolster(i32),
    /// Stop here unless the top card of your library is a creature card of the source's chosen
    /// type (Herald's Horn: "look at the top card of your library. If it's a creature card of the
    /// chosen type, ...").
    StopUnlessTopIsCreatureOfChosenType,
    /// Put the top card of your library into your hand (revealed).
    TopCardToHand,
    /// Put a +1/+1 counter on the source for each of the colors of the spell in `extra` (Ramos,
    /// Dragon Engine).
    CountersSelfPerExtraColors,
    /// "Until end of turn, this becomes a copy of [the permanent in slot], except it's an artifact
    /// in addition to its other types." (Mirror of the Forebears)
    BecomeCopyOfSlotUntilEotArtifact(u8),
    /// Scion of the Ur-Dragon: search your library for a Dragon permanent card
    /// (`Decision::LpUScionSearch`) and put it into your graveyard; if you do, the source becomes a
    /// copy of that card until end of turn. Then shuffle.
    ScionSearch,
    /// "If X is N or more, return all creature cards from your graveyard to the battlefield."
    /// (Finale of Eternity: 10)
    ReanimateAllIfXAtLeast(u8),
}

/// Lane V's effects ([`Effect::LaneLpV`]), resolved in game/lp_v.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpVEffect {
    /// "[The spell in `extra`] gains bloodthirst N." (Bloodlord of Vaasgoth: 3): if that spell
    /// becomes a permanent, it enters with N +1/+1 counters if an opponent was dealt damage this
    /// turn (each instance applies on its own, CR 702.54c).
    GrantBloodthirstToExtra(u8),
    /// Eminence's token (Edgar Markov): if the source is still in the command zone or on the
    /// battlefield (the intervening "if", CR 603.4), its controller creates a `def` token.
    EminenceToken { def: usize },
    /// "That creature becomes a [subtype] in addition to its other types" for the creature in
    /// `slot`, for as long as it stays on the battlefield (Olivia Voldaren: Vampire).
    SlotBecomesSubtypes(u8, &'static [&'static str]),
    /// Shared Animosity: the attacker in `extra` gets +1/+0 until end of turn for each other
    /// attacking creature that shares a creature type with it (counted on resolution).
    PumpExtraPerOtherAttackerSharingType,
    /// "Put a +1/+1 counter on it": the creature in `extra` (Stensia Masquerade).
    CounterOnExtra,
    /// Pact of the Serpent: "Choose a creature type. Target player [slot 0] draws X cards and loses
    /// X life, where X is the number of creatures they control of the chosen type." The caster
    /// names the type (`Decision::LpVPactCreatureType`).
    ChooseTypeTargetDrawsAndLosesPerCreature,
    /// "Exile it": the card in `extra`, if it's still that card in a graveyard (its zone-change count
    /// is the item's amount; Patron of the Vein).
    ExileExtraFromGraveyard,
}

/// Lane CL's effects ([`Effect::LaneLpCl`]), resolved in game/lp_cl.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpClEffect {
    /// Ninjutsu's effect (CR 702.49a): put the source from your hand onto the battlefield tapped
    /// and attacking the player or planeswalker the returned creature was attacking (CR 702.49c),
    /// recorded as the cost was paid (`LpClState::ninjutsu`).
    Ninjutsu,
    /// "Then you may attach an Equipment you control to [the source]." (Yuffie, Materia Hunter),
    /// as `Decision::LpClAttachEquipment`.
    MayAttachEquipmentToSource,
    /// "[The target in `slot`] blocks it [the attacker in the item's `extra`] this combat if able."
    /// (Fighter Class): a blocking requirement (CR 509.1c), `LpClState::must_block`.
    SlotBlocksExtraIfAble(u8),
    /// "Put that many loyalty counters on [the source]." (The Aetherspark), the item's amount.
    LoyaltyCountersAmount,
}

/// Lane NS's effects ([`Effect::LaneLpNs`]), resolved in game/lp_ns.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpNsEffect {
    /// Feather, Radiant Arbiter: "you may choose any number of other creatures that spell could
    /// target and pay {2} for each of those creatures. If you do, for each of those creatures, copy
    /// that spell. The copy targets that creature." The spell is the trigger's `extra`
    /// (`Decision::LpNsFeatherCopies`; CR 707.10).
    FeatherCopies,
    /// Miracle's trigger (CR 702.94a): "you may cast it by paying [cost] rather than its mana cost"
    /// if the revealed card (the source) is still in hand: a one-spell cast window offering only
    /// the miracle cast (`LpNsState::miracle_casts`); passing declines.
    MiracleCastWindow,
}

/// Lane HZ's effects ([`Effect::LaneLpHz`]), resolved in game/lp_hz.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpHzEffect {
    /// "Each opponent loses X life and you gain X life, where X is the number of other [subtypes]
    /// you control." (Valley Rotcaller: Squirrels, Bats, Lizards, and Rats). Counted as it
    /// resolves (CR 608.2h); a permanent with two of the subtypes counts once.
    OpponentsLoseYouGainPerOtherYourSubtypes(&'static [&'static str]),
}

/// Lane GU's effects ([`Effect::LaneLpGu`]), resolved in game/lp_gu.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpGuEffect {
    /// "Creatures your opponents control lose all abilities and have base power and toughness 1/1
    /// until end of turn." (Vedalken Humiliator), untargeted: every opponent.
    OpponentsCreaturesLoseAbilitiesBaseEot(i32, i32),
    /// "Put a +1/+1 counter on each artifact creature you control." (Steel Overseer)
    CountersOnEachYourArtifactCreature,
    /// "Destroy all permanents except for artifacts and lands." (Scourglass)
    DestroyAllExceptArtifactsAndLands,
    /// "Target permanent becomes an artifact in addition to its other types." for as long as it
    /// stays (CR 611.2c, layer 4: a `TypeChange` lasting `u32::MAX`; Memnarch).
    SlotBecomesArtifact(u8),
    /// "Create a token that's a copy of it" for each artifact creature you control (March of
    /// Progress overloaded: "each artifact creature you control").
    TokenCopyOfEachYourArtifactCreature,
    /// "Target artifact creature's controller sacrifices it. That player may search their library
    /// for a noncreature artifact card, put it onto the battlefield, then shuffle." (Arcum
    /// Dagsson): the creature in the slot; the search is `Decision::Search` for that player.
    ControllerSacrificesSlotMaySearchNoncreatureArtifact(u8),
    /// "Reveal any number of artifact cards in your hand. Add {C}{C} for each card revealed this
    /// way." (Metalworker): a mana ability (CR 605.1a); the player picks the cards
    /// (`Decision::LpGuRevealArtifacts`).
    RevealArtifactsAddTwoColorlessEach,
    /// "You may tap X untapped Myr you control. If you do, this creature gets +X/+0 until end of
    /// turn and deals X damage to the player or planeswalker it's attacking." (Myr Battlesphere):
    /// the player picks the Myr (`Decision::LpGuTapMyr`).
    MayTapMyrPumpAndDamageDefender,
    /// "Look at the top X cards of your library, where X is the greatest mana value among
    /// artifacts you control. You may put an artifact card from among them onto the battlefield.
    /// Put the rest on the bottom of your library in any order." (Muzzio, Visionary Architect)
    LookTopGreatestArtifactMvMayPutArtifact,
    /// "Artifacts you control gain [keywords] until end of turn." (Emergency Regeneration: hexproof
    /// and indestructible): the artifacts you control as it resolves (CR 611.2c).
    GrantYourArtifactsEot(crate::Keywords),
    /// "That player adds {C} for each artifact they control." (Blinkmoth Urn): the active player,
    /// whose first main phase it is, counted as it resolves.
    ActivePlayerAddsColorlessPerArtifact,
    /// "You may put an artifact card from your hand onto the battlefield." (Master Transmuter):
    /// `Decision::LpGuArtifactFromHand`.
    MayPutArtifactFromHand,
}

/// Lane PD's multiplayer effects ([`Effect::LaneMpPd`]), resolved in game/mp_pd.rs. With two
/// players each runs the two-player effect its card was scripted with before (named in its doc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpPdEffect {
    /// Cavern-Hoard Dragon: "you create a Treasure token for each artifact that player controls".
    /// Two players: `Effect::TreasuresPerOpponentArtifact`.
    TreasuresPerThatPlayersArtifact { def: usize },
    /// Nature's Will: "tap all lands that player controls". Two players:
    /// `Effect::TapOpponentsLands`.
    TapThatPlayersLands,
    /// Carpet of Flowers: "add X mana of any one color, where X is the number of [subtype]s target
    /// opponent controls" (the opponent chosen as it resolves). Two players:
    /// `Effect::AddManaOneColorPerOpponentSubtypeOnceEachTurn`.
    AddManaOneColorPerChosenOpponentSubtype(&'static str),
    /// Hydra Omnivore: "it deals that much damage to each other opponent" (the item's amount, to
    /// each opponent but `about`). Only ever on the stack with more than two players. (Named
    /// without "Damage" so the card's frozen effect tags, from before it had this, don't move.)
    ThatMuchToEachOtherOpponent,
    /// Sewer Nemesis: "Whenever the chosen player casts a spell, that player mills a card." (an
    /// opponent chose with mode 0). Two players: `Effect::Mill { who: Who::EachOpponent, n: 1 }`.
    ChosenOpponentCasterMills,
}

/// Lane PD's effects for DonSpider's The Goat ([`Effect::LaneLpPd`]), resolved in game/lp_pd.rs.
/// Control changes are `Game::lppd_give_control` (CR 108.4, 302.6, 506.4) and
/// `Game::lppd_exchange_control` (CR 701.12b).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPdEffect {
    /// "Target player gains control of target permanent you control." (Donate, Bazaar Trader,
    /// Harmless Offering, Zedruu; Wrong Turn's creature need not be yours).
    GiveControl { player: u8, perm: u8 },
    /// "Target opponent gains control of another target permanent you control. If they do, you
    /// draw a card." (Stiltzkin, Moogle Merchant)
    GiveControlThenDraw { player: u8, perm: u8, n: u8 },
    /// "The player to your right gains control of this artifact." (Bucknard's Everfull Purse,
    /// Hithlain Rope): the previous player in turn order (CR 101.4: turns pass to the left).
    SourceToPlayerOnRight,
    /// "Target opponent gains control of this artifact and puts a charge counter on it." (Jinxed
    /// Choker)
    SourceToTargetWithCounter(u8),
    /// Pumpkin Bombs: "put a fuse counter on this artifact. It deals damage equal to the number of
    /// fuse counters on it to target opponent. They gain control of this artifact."
    FuseCounterDamageThenGive(u8),
    /// Yes Man: "Target opponent gains control of Yes Man. When they do, you draw two cards and put
    /// a quest counter on Yes Man."
    GiveSourceDrawTwoQuest(u8),
    /// "Exchange control of" the two targets (Vedalken Plotter, Legerdemain, Role Reversal,
    /// Shifting Grift).
    Exchange { a: u8, b: u8 },
    /// Modify Memory: the exchange, then "If you control neither creature, draw three cards."
    ExchangeDrawIfNeither { a: u8, b: u8, n: u8 },
    /// Reins of Power: "Untap all creatures you control and all creatures target opponent controls.
    /// You and that opponent each gain control of all creatures the other controls until end of
    /// turn. Those creatures gain haste until end of turn."
    SwapCreaturesUntilEot(u8),
    /// Rust Elemental: "sacrifice another artifact. If you can't, tap this creature and you lose 4
    /// life." (`Decision::SacrificeAnotherPermanent`, limited to artifacts by `LpPdExt`)
    SacrificeAnotherArtifactElseTapLose(i32),
    /// Zedruu: "you gain X life and draw X cards, where X is the number of permanents you own that
    /// your opponents control."
    GainAndDrawPerOwnedOpponentsControl,
    /// Taunt from the Rampart: "Goad all creatures your opponents control. Until your next turn,
    /// those creatures can't block."
    GoadOpponentsCreaturesCantBlock,
    /// Jinxed Choker: "this artifact deals damage to you equal to the number of charge counters on
    /// it."
    DamageYouPerCounter,
    /// Jinxed Choker: "remove one from it" (a charge counter; nothing if there's none).
    RemoveCounter,
    /// Pendant of Prosperity: "This artifact's owner draws a card, then that player may put a land
    /// card from their hand onto the battlefield."
    OwnerDrawsMayPutLand,
    /// Yes Man's leaves-the-battlefield trigger: "its owner creates a tapped 1/1 white Soldier
    /// creature token for each quest counter on it".
    OwnerTappedTokensPerQuest { def: usize },
    /// Contested War Zone: "that creature's controller gains control of this land" (the creature in
    /// this slot).
    SourceToControllerOf(u8),
    /// Nine Lives: "When this enchantment leaves the battlefield, you lose the game." (its controller
    /// as it left, unless they can't lose)
    YouLoseTheGame,
    /// Kefnet's Monument: "target creature ... doesn't untap during its controller's next untap
    /// step" (not tapped by this).
    SkipNextUntap(u8),
    /// Communal Brewing: put a kind counter on the source, then each target player draws a card
    /// and the source gets another kind counter for each card drawn this way.
    KindCounterSelfThenEachTargetDraws,
    /// The Second Doctor: "each player may draw a card. Each opponent who does can't attack you or
    /// permanents you control during their next turn." Step `k` (0..=MAX_SEATS) first settles
    /// step k-1's player, then asks the k-th player in turn order from you
    /// (`Decision::MayDrawCard`).
    DoctorMayDraw(u8),
    /// Sokrates, Athenian Teacher: until end of turn, the creature in this slot gains "If this
    /// creature would deal combat damage to a player, prevent that damage. This creature's
    /// controller and that player each draw half that many cards, rounded down."
    SokraticDialogue(u8),
    /// Cultural Exchange: the players in slots 0 and 1; `Decision::ExchangeCreaturesPick`.
    CulturalExchange,
    /// Amass [subtype] X (CR 701.44a), X from the activation (Barad-dûr: "{X}{X}{B}, {T}: Amass
    /// Orcs X."): `Effect::Amass` with the item's X.
    AmassX { subtype: &'static str, def: usize },
    /// Archway of Innovation: "The next spell you cast this turn has improvise."
    NextSpellImprovise,
    /// "exchange control of this [permanent] and target permanent [slot]" (Conjured Currency).
    ExchangeSourceWith(u8),
    /// "Draw cards equal to the sacrificed creature's power." (Life's Legacy; the item's `extra`.)
    DrawSacrificedPower,
    /// "Draw two cards. If the sacrificed creature was legendary, draw three cards instead."
    /// (Nasty End)
    DrawTwoThreeIfSacrificedLegendary,
    /// "When this enters, you may exile [slot]. When this leaves the battlefield, return the exiled
    /// card" as two abilities (Fiend Hunter, Leonin Relic-Warder): as `ExileUntilSourceLeaves`,
    /// except that if the source already left, the card is exiled for good (the leaves trigger
    /// came and went first; CR 610.3c is only for "until").
    ExileReturnWhenLeaves(u8),
    /// Rocco: "search your library for a creature card with mana value X or less, put it onto the
    /// battlefield", X as the source was cast (CR 107.3m).
    SearchCreatureMvAtMostSourceX,
    /// Judgment Bolt: the source deals damage to the controller of the creature in `slot` equal to
    /// the permanents with `subtype` you control (Equipment).
    DamageSlotControllerPerYourSubtype { slot: u8, subtype: &'static str },
    /// Aurelia, the Law Above: stop here unless at least `n` creatures are attacking ("whenever a
    /// player attacks with N or more creatures", from `When::PlayerAttacks`).
    GateAttackersAtLeast(u8),
    /// Planar Incision: exile the permanent in `slot`, then return it under its owner's control
    /// with a +1/+1 counter on it (CR 610.3).
    BlinkToOwnerWithCounter(u8),
    /// Legions to Ashes / Echoing Calm: `exile` (else destroy) the permanent in `slot`, and every
    /// other permanent with its name, tokens of its controller only if `tokens_of_controller`
    /// (Legions to Ashes), else every other permanent of its types among enchantments (Echoing
    /// Calm: all enchantments with that name).
    AndSameName {
        slot: u8,
        exile: bool,
        tokens_of_controller: bool,
    },
    /// Roiling Terrain: destroy the land in `slot`, then deal damage to its controller equal to
    /// the land cards in that player's graveyard.
    DestroyLandDamagePerGraveyardLands(u8),
    /// Spell Stutter: counter the spell in `slot` unless its controller pays {n} plus {1} for each
    /// permanent of `subtype` you control.
    CounterUnlessPaysPlusPerSubtype { slot: u8, n: u8, subtype: &'static str },
    /// Gateway Plaza: "sacrifice it unless you pay {N}" (`Decision::PayUpkeep`, CR 118.12).
    SacrificeUnlessPay(u8),
    /// Keening Stone: "Target player mills X cards, where X is the number of cards in that
    /// player's graveyard."
    MillPerGraveyard(u8),
    /// Contested War Zone: "Attacking creatures get +N/+0 until end of turn." (anyone's)
    PumpAllAttackers(i32),
    /// "Target opponent may [do the rest]" (Tataru Taru's draw): `Decision::May` for the player in
    /// this slot; no skips the rest of the ability.
    TargetMay(u8),
    /// Valley Floodcaller: "[subtypes] you control get +1/+1 until end of turn. Untap them."
    PumpUntapYourSubtypes(&'static [&'static str]),
    /// Tataru Taru: "create a tapped Treasure token" (the intervening "if it isn't that player's
    /// turn" and "only once each turn" are checked as it triggers).
    CreateTapped { def: usize },
    /// Kataki, War's Wage: the active player's artifacts each ask "sacrifice this artifact unless
    /// you pay {1}" (`Decision::PayUpkeep`, one at a time).
    KatakiUpkeep,
    /// Shield Sphere: "put a -0/-1 counter on it" (CR 122.1a; `LpPdState::toughness_counters`).
    MinusToughnessCounterSelf,
    /// Ratadrabik of Urborg: "create a token that's a copy of that creature [the item's `extra`,
    /// as it last existed: CR 608.2h], except it's not legendary and it's a 2/2 black Zombie in
    /// addition to its other colors and types." (CR 707.9b)
    RatadrabikCopy,
    /// Tenuous Truce: "you and that player [the enchanted player] each draw a card."
    YouAndEnchantedPlayerDraw,
    /// "Return target creature card [slot] from your graveyard to the battlefield with N additional
    /// +1/+1 counters on it" (Prison Break: 1), or only if it has `only_subtype` (Heroic Return: "If
    /// a Hero enters this way, it enters with two additional +1/+1 counters on it.").
    ReanimateWithCounters {
        slot: u8,
        n: i32,
        only_subtype: Option<&'static str>,
    },
    /// "Return target creature card [slot] from your graveyard to the battlefield. Then if the gift
    /// was promised and that creature isn't legendary, create a token that's a copy of that
    /// creature, except it's 1/1." (Coiling Rebirth's kicked half; the gift is its kicker)
    ReanimateThenOneOneCopyIfNonlegendary(u8),
    /// "If you have a full party, you may cast a spell with mana value N or less from your hand
    /// without paying its mana cost." (Coveted Prize: 4; CR 700.8)
    MayCastFromHandFreeIfFullParty(u32),
    /// "Return target creature card [slot] from your graveyard to the battlefield. That creature
    /// gains haste. Return it to your hand at the beginning of the next end step." (Cauldron Dance)
    ReanimateHasteReturnAtEnd(u8),
    /// "Converge — Search your library for a creature, instant, or sorcery card with mana value
    /// less than or equal to the number of colors of mana spent to cast this spell" (converge is
    /// an ability word, CR 207.2c; the mana is spent as costs are paid, CR 601.2h), held as `LpPaState::found` (Bring to Light).
    ConvergeSearchCreatureInstantSorcery,
    /// "exile that card, then shuffle. You may cast that card without paying its mana cost." The
    /// held card (`LpPaState::found`) is exiled and offered in a one-spell free-cast window
    /// (CR 608.2g).
    ExileFoundMayCastFree,
    /// Emergent Sequence: the held land (`LpPaState::found`) enters tapped, becomes a 0/0 green and
    /// blue Fractal creature that's still a land, with a +1/+1 counter for each land that entered
    /// under your control this turn (itself included).
    FoundLandBecomesFractal,
    /// "The next time a source of your choice would deal damage to you this turn, prevent half that
    /// damage, rounded down." (Dark Sphere): `Decision::ChooseDamageSource` with the
    /// `HALF_DAMAGE_SHIELD` trigger number (CR 615.7).
    PreventHalfNextFromChosenSource,
    /// "Target creature [slot] becomes the color or colors of your choice until end of turn."
    /// (Scuttlemutt), as `Decision::LpPdColorsOfChoice`, one color at a time (CR 105.3).
    ColorsOfChoiceEot(u8),
    /// Verdant Mastery's placing, after its search held the cards (`SearchTo::LpPdHold`): one to an
    /// opponent if the alternative cost was paid, two onto your battlefield tapped, the rest to
    /// your hand, each chosen by you (`Decision::LpPdVerdantPlace`).
    VerdantPlace,
}

/// Lane PB's multiplayer effects ([`Effect::MpPb`]), resolved in game/mp_pb.rs. Each is reached
/// only in games of more than two players.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MpPbEffect {
    /// Edric, Spymaster of Trest: the controller of the creature in `extra` may draw a card.
    ExtraControllerMayDraw,
    /// Nelly Borca: you and the player `about` (whose creatures dealt the damage) each draw a card.
    YouAndThatPlayerDraw,
    /// Frontier Warmonger: the attacking creatures that attack one of your opponents or a
    /// planeswalker they control gain menace until end of turn.
    MenaceAttackersAtYourOpponents,
    /// Super State: the creature in `extra` deals `amount` damage to each opponent other than
    /// `about`.
    ExtraDamagesEachOtherOpponent,
    /// Hot Pursuit: "if two or more players have lost the game, gain control of all goaded and/or
    /// suspected creatures until end of turn. Untap them. They gain haste until end of turn."
    HotPursuitSteal,
    /// Stalking Leonin: secretly choose an opponent (remembered for this object).
    ChooseOpponentForSource,
    /// Stalking Leonin: "Exile target creature that's attacking you if it's controlled by the
    /// chosen player." Two players: exiles the target (the chosen player is the only opponent).
    ExileSlotIfChosenPlayers(u8),
    /// Extort (CR 702.101a): each opponent loses 1 life and you gain life equal to the total life
    /// lost this way; replaces the two-player drain that follows it. Two players: does nothing.
    ExtortDrain,
    /// Mob Verdict (secret council, CR 701.38 [CR?]): each player votes for another player, then
    /// 2 damage to each opponent and each creature they control per vote they got, and a card per
    /// vote you got.
    MobVerdict,
}

/// Lane PB's playgroup effects ([`Effect::LaneLpPb`]), resolved in game/lp_pb.rs: DonSpider's The
/// Lich King (NL 138) and Spr3adsh33t's Wheel of Snakes (NL 82). Every "each player" and "each
/// opponent" runs over the players still in the game, in turn order from the controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPbEffect {
    /// "Each player discards their hand, then draws cards equal to the greatest number of cards a
    /// player discarded this way." (Windfall, Jace's Archivist; CR 701.9)
    DiscardHandsDrawGreatest,
    /// "Each player discards all the cards in their hand, then draws that many cards."
    /// (Incendiary Command)
    DiscardHandsDrawThatMany,
    /// "Each player shuffles the cards from their hand into their library, then draws that many
    /// cards." (Molten Psyche)
    ShuffleHandsDrawThatMany,
    /// Molten Psyche's metalcraft: if you control three or more artifacts as it resolves, damage
    /// to each opponent equal to the number of cards that player has drawn this turn.
    MetalcraftDamagePerCardsDrawn,
    /// "Each player shuffles their hand and graveyard into their library, then draws seven cards."
    /// (Day's Undoing, Echo of Eons, Memory)
    ShuffleHandsAndGraveyardsDrawSeven,
    /// Day's Undoing: "If it's your turn, end the turn." (CR 723)
    EndTheTurnIfYours,
    /// Hour of Devastation: all creatures lose indestructible until end of turn (those on the
    /// battlefield as it resolves, CR 611.2c), then 5 damage to each creature and each
    /// non-Bolas planeswalker.
    HourOfDevastation,
    /// Iron Maiden: damage to the active player equal to the cards in their hand minus 4.
    DamageActivePlayerHandMinusFour,
    /// Phyrexian Tyranny: the player who drew (the controller with `you`, else "that player")
    /// loses 2 life unless they pay {2} (`Decision::PayToStop`).
    LoseTwoUnlessPayTwo { you: bool },
    /// Kederekt Parasite: "you may": `Decision::May`, and the rest only if `Yes`.
    YouMay,
    /// Waste Not: by the discarded card (slot 0): a creature card, a 2/2 black Zombie (`zombie`);
    /// a land card, {B}{B}; otherwise, draw a card.
    WasteNot { zombie: usize },
    /// Forced Fruition: "that player draws seven cards."
    ThatPlayerDrawsSeven,
    /// Fevered Visions: the active player draws a card; if they're your opponent with four or
    /// more cards in hand, 2 damage to them.
    FeveredVisions,
    /// Throne of the God-Pharaoh: each opponent loses life equal to the number of tapped
    /// creatures you control.
    EachOpponentLosesPerTappedCreature,
    /// Folio of Fancies: each opponent mills cards equal to the number of cards in their hand.
    EachOpponentMillsHandSize,
    /// Vial Smasher: an opponent chosen at random (CR 705-style random choice, not a player's) is
    /// dealt damage equal to the mana value of the spell in slot 0, or a planeswalker they control
    /// (`Decision::Pick`, `No` for the player).
    VialSmasher,
    /// Reality Shift: exile the creature in slot 0; its controller manifests the top card of
    /// their library (CR 701.40a).
    ExileThenControllerManifests(u8),
    /// Nicol Bolas, Planeswalker's −9: 7 damage to the player or planeswalker in slot 0; that
    /// player (the planeswalker's controller) discards seven cards, then sacrifices seven
    /// permanents of their choice.
    BolasUltimate(u8),
    /// Xyris: you and the player dealt the combat damage each draw that many cards.
    YouAndDamagedPlayerDrawAmount,
    /// Wheel and Deal: the player in slot `n` discards their hand, then draws seven cards.
    SlotPlayerWheels(u8),
    /// Commit: the spell or nonland permanent in `slot` goes into its owner's library second from
    /// the top (a spell leaves the stack).
    SecondFromTop(u8),
    /// Biomass Mutation: creatures you control (as it resolves) have base power and toughness
    /// X/X until end of turn (layer 7b, CR 613.4b).
    YourCreaturesBaseXEot,
    /// Roar of Resistance: creatures attacking your opponents and/or planeswalkers they control
    /// get +2/+0 until end of turn.
    AttackersAtYourOpponentsGetTwo,
    /// Axebane Guardian: add `count` mana in any combination of colors (a mana ability, CR 605).
    AddAnyColorsPerCount(ManaCount),
    /// Kydele: add {C} for each `count` (a mana ability, CR 605).
    AddColorlessPerCount(ManaCount),
    /// Glimmerpost: you gain 1 life for each permanent with this subtype on the battlefield.
    GainLifePerSubtypeOnBattlefield(&'static str),
    /// Persist: return the creature card in `slot` from your graveyard to the battlefield with a
    /// -1/-1 counter on it (CR 122.1).
    ReanimateWithMinusCounter(u8),
    /// Return the creature card in `slot` from your graveyard to the battlefield; if it has
    /// `subtype`, put `counters` +1/+1 counters on it (Defy Death: Angel, 2) and create `tokens`
    /// (def, n) (Return Upon the Tide: Elf, two Elf Warriors).
    ReanimateIfSubtype {
        slot: u8,
        subtype: &'static str,
        counters: i32,
        tokens: Option<(usize, u8)>,
    },
    /// Yidris: "as you cast spells from your hand this turn, they gain cascade" (CR 702.85): until
    /// the end of this turn, each spell you cast from your hand gets the source's cascade trigger
    /// (`LpPbExt::cascade_trigger`).
    CascadeYourHandSpellsThisTurn,
    /// Well of Ideas, at the beginning of each draw step: the active player draws one more card,
    /// or two more if it's the controller.
    WellOfIdeasDraw,
    /// Sire of Insanity: each player discards their hand.
    EachPlayerDiscardsHand,
    /// Crimson Honor Guard: the source deals `n` damage to the active player unless they control
    /// a commander.
    DamageActivePlayerUnlessCommander(i32),
    /// Havoc Festival: the active player loses half their life, rounded up.
    ActivePlayerLosesHalfLife,
    /// The source deals the trigger's `amount` damage to the target in `slot` (Keeper of Secrets:
    /// the spell's mana value).
    SourceDamageSlotAmount(u8),
    /// Parasitic Impetus: the enchanted creature's controller loses `n` life and you gain `n`.
    EnchantedControllerLosesYouGain(i32),
    /// Predatory Impetus: "Enchanted creature ... must be blocked if able" (CR 509.1c), set as it
    /// attacks, the only time it matters (as Vinebred Brawler's `MustBeBlockedThisTurnSelf`).
    EnchantedMustBeBlocked,
    /// "... X ..., where X is the number of `sub`s you control" (the Hondens, Go-Shintai, Sanctums,
    /// Gates Ablaze): X = `mult` times that count, counted on resolution, then `e` runs with it.
    /// `Draw`, `GainLife`, `Discard`, `Mill` and `Counters` take X as their `n`,
    /// `AddManaOneColor` as its amount; any other effect reads X as the item's `x` (`DrawX`,
    /// `DamageX`, and the lane-PB X effects below).
    PerSubtypeYouControl {
        sub: &'static str,
        mult: u8,
        e: &'static Effect,
    },
    /// "Destroy target creature with toughness X or less" (Go-Shintai of Hidden Cruelty), X the
    /// item's `x`, checked on resolution.
    DestroySlotToughnessAtMostX(u8),
    /// "Each opponent loses X life and you gain X life" (Sanctum of Stone Fangs), X the item's
    /// `x`.
    EachOpponentLosesXYouGainX,
    /// "Return all enchantment cards from your graveyard to the battlefield" (Resurgent Belief);
    /// Auras with nothing to enchant stay in the graveyard (CR 303.4g).
    ReturnAllEnchantmentCardsFromGraveyard,
    /// "Create a `def` token for each `sub` you control" (Honden of Life's Web, Go-Shintai of
    /// Shared Purpose: Shrines).
    CreateTokensPerSubtype { def: usize, sub: &'static str },
    /// Join forces (Minds Aglow): "Starting with you, each player may pay any amount of mana.
    /// Each player draws X cards, where X is the total amount of mana paid this way." Asked as
    /// `Decision::PayAnyAmountForTokens` with `def` = `LPPB_JOIN_FORCES_DRAW`.
    JoinForcesDraw,
    /// Khorvath's Fury: "For each player, choose friend or foe. Each friend discards all cards
    /// from their hand, then draws that many cards plus one. [It] deals damage to each foe equal
    /// to the number of cards in their hand." (`Decision::LpPbAsk`, `LpPbWhy::FriendOrFoe`)
    FriendOrFoeFury,
    /// Sycorax Commander: "each opponent faces a villainous choice" (CR 701.56): discard their
    /// hand and draw that many minus one, or take damage equal to the cards in their hand.
    VillainousDiscardOrDamage,
    /// Mogis: "deals `n` damage to that player unless they sacrifice a creature of their choice"
    /// (the active player, at their upkeep).
    ActivePlayerSacrificesCreatureOrDamage(i32),
    /// Wheel of Misfortune: each player secretly chooses a number (`Decision::ChooseNumber`, APNAP
    /// order, unseen by the others), then the highest deals damage and the not-lowest wheel.
    SecretNumbersWheel,
    /// Diminishing Returns: "Each player shuffles their hand and graveyard into their library.
    /// You exile the top ten cards of your library."
    ShuffleHandGraveyardExileTen,
    /// "Then each player draws up to `n` cards": each chooses 0 to `n` (`Decision::ChooseNumber`,
    /// APNAP), then they draw.
    EachPlayerDrawsUpTo(u8),
    /// Cipher (CR 702.99a): "Then you may exile this spell card encoded on a creature you
    /// control." (`Decision::LpPbAsk`, `LpPbWhy::CipherOnto`; a copy isn't a card and isn't asked.)
    Cipher,
    /// Cipher's granted trigger resolving (CR 702.99a): its controller may cast a copy of the
    /// encoded card (the source, in exile) without paying its mana cost.
    CastCipherCopy,
    /// "Search your library and/or graveyard for a [subtype] card and put it onto the battlefield.
    /// If you search your library this way, shuffle." (Sanctum of All): one `Decision::LookPick`
    /// over both zones; the library is shuffled only if the card came from it, or nothing was found
    /// (then both were searched).
    SubtypeFromLibraryOrGraveyard(&'static [&'static str]),
    /// "You may tap any number of untapped [subtype]s you control. Draw a card for each [subtype]
    /// tapped this way." (Guild Summit; `Decision::LpPbAsk`, `LpPbWhy::TapToDraw`, one at a time.)
    TapAnyNumberOfSubtypeDraw(&'static str),
    /// "If you control `n` or more [subtype]s with different names, you win the game." (Maze's End)
    WinIfSubtypeDifferentNames(&'static str, u8),
    /// Nine-Fingers Keene: "look at the top nine cards of your library. You may put a Gate card from
    /// among them onto the battlefield. Then if you control nine or more Gates, put the rest into
    /// your hand. Otherwise, put the rest on the bottom of your library in a random order."
    /// (`Decision::LpPbAsk`, `LpPbWhy::KeeneGate`)
    KeeneLook,
    /// Dance of the Manse: return each target card (every slot) to the battlefield together; if X
    /// is `min_x` or more, each is a 4/4 creature in addition to its other types (for as long as it
    /// stays, as Storm of Souls).
    ReturnTargetsAnimatedIfX { min_x: u8 },
    /// Shuffle the controller's library (after a search that included it).
    ShuffleYourLibrary,
    /// Exile the top card of your library; you may play it until the end of your next turn
    /// (CR 611.2c), or, with `creature_subtype`, cast it only if it's a creature card of that
    /// subtype (Rundvelt Hordemaster, The Great Goblin).
    ExileTopPlayableUntilYourNextTurn { creature_subtype: Option<&'static str> },
    /// Scouring Swarm: a tapped token copy of the source if seven or more land cards are in your
    /// graveyard, else a tapped `insect` token.
    SwarmToken { insect: usize },
    /// The Soul Stone: harness the source (its ∞ abilities work from now on).
    Harness,
    /// Ultron: a token copy of the artifact in `extra`; if the token isn't a creature, it becomes a
    /// 2/2 Robot Villain creature in addition to its other types.
    TokenCopyOfExtraRobot,
    /// "Target [slot `to`] becomes a copy of [slot `of`] until end of turn", with "it's an artifact
    /// in addition" or "it isn't legendary" (Saheeli, Sublime Artificer; Shuri).
    SlotBecomesCopyEot {
        to: u8,
        of: u8,
        artifact: bool,
        nonlegendary: bool,
    },
    /// Lane PD (game/pd_vote.rs): council's dilemma, Redhorn Pass or Mines of Moria; starting with
    /// you, each player votes (`LpPbWhy::VoteRedhornOrMoria`). Followed by `PdRedhornSearch` and
    /// `PdMoriaReturn`, which read the votes.
    PdVoteRedhornOrMoria,
    /// "For each Redhorn Pass vote, search your library for a basic land card and put it onto the
    /// battlefield tapped. If you search your library this way, shuffle."
    PdRedhornSearch,
    /// "For each Mines of Moria vote, return a card from your graveyard to your hand."
    PdMoriaReturn,
    /// Secret council: each player secretly votes for a player (`LpPbWhy::SecretVotePlayer`); the
    /// votes are revealed together once all are in. Followed by `PdSecretCouncilDraw` and one
    /// `PdSecretCouncilPut` per seat.
    PdSecretCouncilVote,
    /// Círdan: "Each player draws a card for each vote they received."
    PdSecretCouncilDraw,
    /// Círdan: "Each player who received no votes may put a permanent card from their hand onto
    /// the battlefield": the `n`th player in turn order from the controller
    /// (`Decision::PermanentsFromHandUpTo`).
    PdSecretCouncilPut(u8),
    /// Grenzo: "Exile the top card of that player's library. Until end of turn, you may cast that
    /// card and you may spend mana as though it were mana of any color to cast that spell."
    ExileThatPlayersTopCastThisTurnAnyColor,
    /// Aminatou, the Fateshifter's −6: "Choose left or right. Each player gains control of all
    /// nonland permanents other than Aminatou controlled by the next player in the chosen
    /// direction." Asks `LpPbWhy::LeftOrRight` at 3+ seats (Yes = left); two seats go left.
    AminatouRotate,
    /// pool-grow r1 (Quietus Spike): `who` loses half their life, rounded up (CR 107.1a).
    GrowLoseHalfLife(Who),
    /// pool-grow r1 (Sunblast Angel): "destroy all tapped creatures."
    GrowDestroyAllTappedCreatures,
    /// pool-grow r1 (Thrasios): "reveal the top card of your library. If it's a land card, put it
    /// onto the battlefield tapped. Otherwise, draw a card." (CR 701.20, 121.1)
    GrowRevealTopLandTappedElseDraw,
    /// pool-grow r1 (Ziatora): after `MaySacrificeAnother`, the reflexive trigger `n` ("when you
    /// do", CR 603.12) with the sacrificed creature's last-known power as its amount.
    GrowReflexiveSacrificedPower(u8),
    /// pool-grow r1 (Ruthless Technomancer): after `MaySacrificeAnother`, create `def` tokens
    /// equal to the sacrificed creature's last-known power ("If you do").
    GrowTokensPerSacrificedPower { def: usize },
    /// Season of Gathering's {P}: put a +1/+1 counter on a creature you control (chosen as it
    /// resolves, `LpPbWhy::GrowCounterOnto`); it gains vigilance and trample until end of turn.
    GrowCounterOntoVigilanceTrample,
    /// Season of Gathering's {P}{P}: choose artifact or enchantment
    /// (`LpPbWhy::GrowArtifactOrEnchantment`), then destroy all permanents of that type.
    GrowDestroyAllChosenArtifactOrEnchantment,
    /// Season of Gathering's {P}{P}{P}: draw cards equal to the greatest power among creatures you
    /// control.
    GrowDrawGreatestPower,
    /// Scavenger's Talent level 3: you may sacrifice three other nonland permanents
    /// (`LpPbWhy::GrowTalentSacrifice`); if you do, return a creature card from your graveyard to
    /// the battlefield with a finality counter (`LpPbWhy::GrowTalentReturn`).
    GrowTalentSacrificeThreeReturn,
    /// Melee (CR 702.121a): the source gets +1/+1 until end of turn for each opponent you attacked
    /// this combat.
    GrowMelee,
    /// Tifa, Martial Artist: untap all creatures you control; if it's the first combat phase of your
    /// turn, there is an additional combat phase after this phase (CR 500.8).
    GrowUntapCreaturesExtraCombatIfFirst,
    /// Wedding Ring: the player in target slot `n` creates a token that's a copy of the source
    /// (CR 707.2; last known information if it left).
    GrowTargetPlayerCopiesSource(u8),
    /// pool-grow round 5 (game/grow5.rs).
    G5(G5Effect),
    /// pool-grow round 9 (game/grow9.rs).
    G9(G9Effect),
    /// pool-grow round 13 (game/grow13.rs).
    G13(G13Effect),
}

/// pool-grow round 13's effects (game/grow13.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G13Effect {
    /// Ashcoat: other creatures of this subtype you control get +X/+X until end of turn, X the
    /// number of them you control (this one included).
    PumpOthersPerSubtype(&'static str),
    /// Ashcoat: return up to `n` creature cards of this subtype from your graveyard to your hand.
    ReturnSubtypeCreaturesUpTo(&'static str, u8),
    /// Big Apple, 3 a.m.: a token (`def`) for each opponent you have.
    TokensPerOpponent(usize),
    /// Blast Zone: X charge counters (`kind_counters`) on the source.
    KindCountersSelfX,
    /// Blast Zone: destroy each nonland permanent with mana value equal to the source's charge
    /// counters (as it last existed).
    DestroyMvEqualCounters,
    /// Bloodbond March: each player returns all cards named as the trigger's spell (`extra`) from
    /// their graveyard to the battlefield.
    ReturnSpellNameFromGraveyards,
    /// Doran: the creature (`extra`) gets +X/+X until end of turn, X the difference between its
    /// power and toughness.
    PumpDifference,
    /// Doubling Chant: for each creature you control, a creature card with the same name from your
    /// library onto the battlefield, the player's picks; then shuffle.
    DoublingChant,
    /// Echoing Return: the card in this slot and every other card with its name from your graveyard
    /// to your hand.
    ReturnSameNameToHand(u8),
    /// Rat King, Verminister: the card in this slot and every other card with its name from your
    /// graveyard to the battlefield tapped.
    ReturnSameNameTapped(u8),
    /// Edge of Autumn: a basic land onto the battlefield tapped if you control this many lands or
    /// fewer.
    SearchBasicTappedIfLandsAtMost(u8),
    /// Empower Jace `n` (Reality Fracture): `n` loyalty counters on a Jace token you control, or
    /// first a Jace token (`def`) if you control none.
    EmpowerJace { n: u8, def: usize },
    /// Fix What's Broken: each artifact and creature card with mana value X from your graveyard to
    /// the battlefield.
    ReanimateArtifactsCreaturesMvX,
    /// Recruit: draw a card, then discard a card; a nonland card discarded makes this token.
    Recruit(usize),
    /// Hall of Echoes: the "legend rule" doesn't apply to your permanents this turn.
    NoLegendRuleThisTurn,
    /// Jaws of Defeat: the player in slot `player` loses life equal to the difference between the
    /// power and toughness of the creature in slot `creature`.
    LoseLifeDifference { creature: u8, player: u8 },
    /// Karumonix: look at the top five, reveal any number of Rat cards into your hand, the rest on
    /// the bottom in a random order.
    KarumonixLook,
    /// Kindred Dominance: choose a creature type; destroy all creatures that aren't of that type.
    KindredDominance,
    /// Minn: put a permanent card with mana value at most the dead Illusion's power (`amount`)
    /// from your hand onto the battlefield.
    PermanentFromHandMvAtMostAmount,
    /// Pair o' Dice Lost: roll two d6, return cards with total mana value X or less from your
    /// graveyard to your hand; exile the spell.
    PairODice,
    /// Persistent Marshstalker: return the source from your graveyard tapped and attacking.
    ReturnSelfAttacking,
    /// Plague of Vermin: the life auction, then Rat tokens (`def`).
    PlagueOfVermin(usize),
    /// Remembrance: search for a card named as the creature that died (`extra`), into your hand.
    SearchSameNameAsExtra,
    /// Spelunking: you may put a land card from your hand onto the battlefield; a Cave gains 4.
    SpelunkingLand,
    /// The Theorist's −6: X +1/+1 counters on each creature you control, X your hand size.
    CountersPerCardInHand,
    /// Emrakul, the Exigent Doom: the land in this slot gains "{T}: Add {C}{C}" until the source card
    /// (exiled as the cost) is cast from exile, which its owner may do.
    EmrakulGrant(u8),
    /// Talon Gates of Madara: put the source from your hand onto the battlefield.
    PutSelfFromHand,
    /// Rat King, Verminister's disappear: if a permanent left the battlefield under your control
    /// this turn, a token (`def`) and a +1/+1 counter on the source.
    Disappear(usize),
    /// Mudflat Village: {B}, spendable only on creature spells (game/restricted_mana.rs).
    AddBlackForCreatures,
}

/// pool-grow round 9's effects (game/grow9.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G9Effect {
    /// Alibou: X damage to the target in this slot and scry X, X the tapped artifacts you control
    /// as it resolves.
    AlibouDamageScry(u8),
    /// Craterclaw Colossus: creatures you control get +X/+0 and gain these keywords until end of
    /// turn, X the artifacts you control.
    PumpYoursPerArtifactGrant(crate::Keywords),
    /// Grand Warlord Radha: one mana of {R} or {G} for each attacking creature you control, kept
    /// until end of turn.
    RadhaMana,
    /// Savage Ventmaw: {R}{R}{R}{G}{G}{G}, kept until end of turn.
    VentmawMana,
    /// Damage to the trigger's player (`StackItem::about`, the caster): `n`, or the number of
    /// noncreature spells they've cast this turn (Magebane Lizard).
    DamageCaster { n: u8, per_noncreature: bool },
    /// Nullstone Gargoyle: counter the trigger's spell (`StackItem::extra`).
    CounterExtraSpell,
    /// Inspirit: `n` charge counters (`Object::kind_counters`) on the permanent in the slot.
    KindCountersOn(u8, u8),
    /// Domri Rade's +1: stop here unless the top card of your library is a creature card.
    StopUnlessTopCreature,
    /// Domri Rade's +1: put the top card of your library into your hand (not a draw).
    TopToHand,
    /// Cactusfolk Sureshot: other creatures you control with power `.0` or greater gain these
    /// keywords until end of turn.
    GrantOthersPowerAtLeast(i32, crate::Keywords),
}

/// pool-grow round 5's effects (game/grow5.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G5Effect {
    /// Serenity: destroy all artifacts and enchantments; they can't be regenerated.
    DestroyArtifactsEnchantmentsNoRegen,
    /// Orim's Chant: the player in `slot` can't cast spells this turn; if kicked, creatures can't
    /// attack this turn.
    CantCastKickedNoAttacks(u8),
    /// Stubborn Denial: counter the spell in `slot` unless its controller pays {1}; ferocious (you
    /// control a creature with power 4 or greater): counter it.
    StubbornDenial(u8),
    /// Sarkhan's ultimates: search your library for any number of creature cards with this subtype
    /// and put them onto the battlefield (`LpPbWhy::G5Pick`), then shuffle.
    SubtypeCreaturesToBattlefield(&'static str),
    /// Primevals' Glorious Rebirth: return all legendary permanent cards from your graveyard to the
    /// battlefield.
    ReturnLegendaryPermanents,
    /// Sivitri's +1: until your next turn, creatures can't attack you or planeswalkers you control
    /// unless their controller pays 2 life for each of those creatures (CR 508.1g-h).
    LifeAttackTaxUntilYourNextTurn,
    /// Kyodai: the permanent in `slot` gains indestructible for as long as you control the source.
    IndestructibleWhileYouControlSource(u8),
    /// Dragonlord Kolaghan: the trigger's `about` player loses this much life.
    AboutPlayerLosesLife(u8),
    /// Majestic Genesis: reveal the top X cards (X: the greatest mana value of a commander you own
    /// on the battlefield or in the command zone), put any number of permanent cards from among
    /// them onto the battlefield, the rest on the bottom in a random order.
    MajesticGenesis,
    /// Battle Angels of Tyr: about the player it dealt combat damage to: draw a card if they have
    /// more cards in hand than each other player, then a Treasure if more lands, then 3 life if
    /// more life. The Treasure is token def `.0`.
    BattleAngels(usize),
    /// Dragon Arch: you may put a multicolored creature card from your hand onto the battlefield.
    MayPutMulticoloredCreatureFromHand,
    /// Zurgo and Ojutai: you may return one of the Dragons you control that dealt combat damage to
    /// a player this turn to its owner's hand.
    MayBounceDragonThatHit,
    /// Gandalf the Grey: put the source on top of its owner's library.
    SourceOnTopOfLibrary,
    /// Aetherspouts: for each attacking creature, its owner puts it on their choice of the top or
    /// bottom of their library.
    AttackersTopOrBottom,
    /// Show and Tell: each player may put an artifact, creature, enchantment, or land card from
    /// their hand onto the battlefield (all at once, after everyone chose).
    ShowAndTell,
    /// Intuition: search for three cards; the opponent in `slot` chooses one for your hand, the
    /// rest go to your graveyard; then shuffle.
    Intuition(u8),
    /// Angel's Grace: this turn you can't lose and your opponents can't win; damage that would
    /// reduce your life total below 1 reduces it to 1 instead.
    AngelsGrace,
    /// Flare of Fortitude: your life total can't change this turn (the hexproof and indestructible
    /// are `Effect::GrantAllPermanentsYouControl`).
    LifeLockedThisTurn,
    /// Archangel of Strife: each player chooses war (`Yes`) or peace (`No`), in APNAP order.
    WarOrPeace,
    /// Patriarch's Bidding: each player chooses a creature type; each player returns all creature
    /// cards of a chosen type from their graveyard to the battlefield.
    PatriarchsBidding,
    /// Helga: add X mana of color `.0` (X: the source's power), spendable only as `.1` allows.
    AddSourcePowerRestricted(u8, RestrictedManaUse),
    /// Lorehold: the miracle cast window (`LpNsEffect::MiracleCastWindow`) for the card in
    /// `extra`, which has miracle only by the source's grant.
    MiracleCastWindowExtra,
    /// Desolation of Smaug: `.0` damage from the source to each creature without subtype `.1`.
    DamageEachCreatureExceptSubtype(u8, &'static str),
    /// Lightstall Inquisitor: each opponent exiles a card from their hand; they may play it for as
    /// long as it remains exiled, a spell for {1} more, a land entering tapped.
    InquisitorExile,
}

/// `Decision::PayAnyAmountForTokens`'s `def` for join forces' draw (no token is created).
pub const LPPB_JOIN_FORCES_DRAW: usize = usize::MAX;

/// Pool-grow round 3's effects ([`Effect::GrowPd`], lane PD), resolved in game/gr_pd.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowPdEffect {
    /// Exponential Growth: double the power of the creature in `slot` X times, until end of turn.
    DoublePowerXTimes(u8),
    /// Mindbreak Trap: exile the spell in `slot` (not a counter: an uncounterable spell goes too).
    ExileSpell(u8),
    /// Reject Imperfection: counter the spell in `slot`; if its mana value was at most `mv`,
    /// proliferate.
    CounterProliferateIfMvAtMost(u8, u32),
    /// Hunter's Insight: "Whenever [the creature in `slot`] deals combat damage to a player ... this
    /// turn, draw that many cards": trigger `trigger` (a `When::Never` one) of the source.
    SlotCombatDamageTrigger { slot: u8, trigger: usize },
    /// Leafkin Avenger: add {G} for each creature you control with power at least this.
    AddGreenPerCreaturePowerAtLeast(i32),
    /// Obscuring Haze: prevent all damage dealt this turn by creatures your opponents control.
    PreventDamageByOpponentsCreaturesThisTurn,
    /// Firemane Commando's second trigger: the attacking player (`StackItem::about`) draws a card if
    /// none of their attackers attacked you.
    AttackerDrawsIfNoneAttackedYou,
    /// Heartwood Storyteller: each opponent of the caster (`StackItem::about`, else you) may draw a
    /// card, in turn order.
    OpponentsOfCasterMayDraw,
    /// Elspeth Resplendent's −3: look at the top seven; you may put a permanent card with mana value
    /// 3 or less onto the battlefield with a shield counter; the rest on the bottom in a random order.
    ElspethLook,
    /// Grafted Exoskeleton's trigger: sacrifice the permanent it was unattached from
    /// (`StackItem::extra`, its zone-change count in `amount`).
    SacrificeUnattached,
    /// Necrogen Rotpriest: the player a toxic creature hit (`StackItem::about`) gets a poison counter.
    PoisonAboutPlayer,
    /// Gluntch, the Bestower: choose a player to put two +1/+1 counters on a creature they control, a
    /// second to draw a card, a third to create two Treasures (`def`).
    Gluntch { treasure: usize },
    /// Master of Ceremonies: each opponent chooses money, friends or secrets.
    Ceremonies { treasure: usize, citizen: usize },
    /// Tivit's council's dilemma: starting with you, each player votes evidence or bribery (you may
    /// vote an additional time); investigate per evidence vote, a Treasure per bribery vote.
    TivitVote { clue: usize, treasure: usize },
    /// Mnemonic Betrayal: "Exile all opponents' graveyards. You may cast spells from among those
    /// cards this turn, and mana of any type can be spent to cast them. At the beginning of the next
    /// end step, if any of those cards remain exiled, return them to their owners' graveyards."
    ExileOpponentsGraveyardsCastThisTurn,
    /// Serra Paragon's granted trigger: exile the card (`StackItem::extra`, still the card that went
    /// to the graveyard: zcc `amount`) and its controller gains 2 life.
    ParagonExileGainTwo,
    /// Transmute Artifact: sacrifice an artifact; if you do, search for an artifact card, put onto
    /// the battlefield if its mana value is at most the sacrificed one's, else you may pay {X} (the
    /// difference) to put it there, or it goes to the graveyard; then shuffle.
    TransmuteArtifact,
    // ---- pool-grow round 8 (lane PD) ----
    /// Ajani's Chosen: "If that enchantment is an Aura, you may attach it to the token." (the
    /// entering enchantment is the trigger's `extra`; the token the last created).
    MayAttachEnteredAuraToCreated,
    /// "Prevent the next `n` damage that would be dealt to any target this turn." (Barrenton Medic)
    PreventNextToAnyTarget { slot: u8, n: i32 },
    /// "This gets +X/+0 until end of turn, where X is the sacrificed creature's power." (Dina)
    PumpSelfBySacrificedPower,
    /// "Creatures your opponents control get +P/+T until end of turn." (Doomwake Giant: −1/−1)
    OpponentsCreaturesGet(i32, i32),
    /// "Choose up to one creature. Destroy the rest." (Duneblast)
    KeepOneDestroyRest,
    /// Gerrard's Hourglass Pendant: the artifact, creature, enchantment and land cards in your
    /// graveyard put there from the battlefield this turn return tapped.
    ReturnPermanentsDiedThisTurnTapped,
    /// The source deals the trigger's `amount` to the target in `slot` (The Sensational She-Hulk).
    DamageAmountToTarget(u8),
    /// Karn, the Great Creator's +1: until your next turn, the noncreature artifact in `slot` is an
    /// artifact creature with power and toughness each equal to its mana value.
    ArtifactBecomesCreatureMv(u8),
    /// Karn's −2: a face-up artifact card you own in exile to your hand (no sideboard: the
    /// "outside the game" half finds nothing).
    ExiledArtifactToHand,
    /// Death: return the creature card in `slot` to the battlefield; you lose life equal to its
    /// mana value.
    ReanimateLoseManaValue(u8),
    /// "You get an experience counter." (Meren of Clan Nel Toth; CR 122.1)
    ExperienceCounter,
    /// Meren: the creature card in `slot` returns to the battlefield if its mana value is at most
    /// your experience counters, else to your hand.
    ReanimateIfExperienceElseHand(u8),
    /// "Target player draws X cards and loses X life, where X is the number of artifacts you
    /// control." (Monumental Corruption)
    DrawLosePerYourArtifact(u8),
    /// Oswald Fiddlebender: search for an artifact card with mana value 1 plus the sacrificed
    /// artifact's (the `extra`), onto the battlefield.
    SearchArtifactOneMoreThanSacrificed,
    /// Seedtime: an extra turn if an opponent cast a blue spell this turn.
    ExtraTurnIfOpponentCastBlue,
    /// The Tomb of Aclazotz: you may cast a creature spell from your graveyard this turn; it enters
    /// with a finality counter.
    TombCreatureFromGraveyardThisTurn,
    /// Tezzeret, Cruel Captain's 0: untap the permanent in `slot`; a +1/+1 counter if it's an
    /// artifact creature.
    UntapCounterIfArtifactCreature(u8),
    /// Tezzeret's emblem: three +1/+1 counters on the artifact in `slot`; if it's not a creature,
    /// it becomes a 0/0 Robot artifact creature.
    ThreeCountersRobot(u8),
    /// Tragic Slip: −1/−1, or −13/−13 if a creature died this turn (morbid).
    TragicSlip(u8),
    /// Vivien on the Hunt's +2: you may sacrifice a creature; if you do, search for a creature card
    /// with mana value 1 plus the sacrificed one's, onto the battlefield.
    MaySacrificeCreatureSearchOneMore,
    /// Vivien's +1: mill five, then the creature cards milled this way into your hand.
    MillFiveCreaturesToHand,
    /// Yenna: a nonlegendary token copy of the enchantment in `slot`; if it's an Aura, untap the
    /// source, then scry 2.
    YennaCopy(u8),
    /// Innocent Blood: "Each player sacrifices a creature of their choice." Each player chooses in
    /// turn order (CR 101.4), then all the chosen creatures are sacrificed together (CR 701.21a).
    EachPlayerSacrificesCreatureTogether,
    // ---- round 12 (game/gr_pd12.rs) ----
    /// Aclazotz: "each opponent discards a card. For each opponent who can't, you draw a card."
    OpponentsDiscardDrawPerCant,
    /// Aclazotz: a `def` token if the discarded card in `slot` is a land card.
    TokenIfSlotLand { slot: u8, def: usize },
    /// Alandra: the source and the creatures you control of this subtype get +X/+X until end of
    /// turn, X the cards in your hand.
    PumpSelfAndSubtypeHandSize(&'static str),
    /// Recruit: draw a card, then discard a card; if a nonland card was discarded, a `def` token
    /// (Bard's Company, The Queen of Dale).
    Recruit { def: usize },
    /// Barrowgoyf: you may mill the trigger's `amount`; then you may put a creature card milled
    /// this way into your hand.
    MayMillAmountTakeCreature,
    /// Black Sun's Zenith: X −1/−1 counters on each creature.
    MinusCountersEachCreatureX,
    /// Blood Tribute: the player in `slot` loses half their life, rounded up; kicked, you gain the
    /// life lost.
    LosesHalfGainIfKicked(u8),
    /// Bubbling Muck: until end of turn, a Swamp tapped for mana adds an additional {B}.
    SwampsAddExtraBlackThisTurn,
    /// Chthonian Nightmare: pay energy equal to the creature card in `slot`'s mana value, return the
    /// source to its owner's hand, and return that card to the battlefield.
    ReanimatePayingEnergy(u8),
    /// Counterbalance: reveal your top card; counter the triggering spell (`extra`) if its mana
    /// value is the same.
    CounterbalanceReveal,
    /// Court of Ambition: each opponent loses 3 life unless they discard a card; if you're the
    /// monarch, 6 unless two.
    CourtOfAmbition,
    /// Dreadhorde Invasion: the attacking creature in `slot` gains lifelink until end of turn if
    /// it's a token with power 6 or greater.
    LifelinkIfTokenPowerSix(u8),
    /// Faramir: choose an opponent; at their next end step, the source's trigger `trigger` fires.
    FaramirChoose { trigger: u8 },
    /// Faramir's delayed trigger: draw a card if `about` didn't attack you that turn, else three
    /// `def` tokens.
    FaramirResolve { def: usize },
    /// Fascination: each player mills X cards.
    EachPlayerMillsX,
    /// Flash of Insight: look at the top X cards, one into your hand, the rest on the bottom.
    LookXTakeOne,
    /// Ghastly Conscription: the creature cards in the graveyard of the player in `slot` are
    /// exiled face down, shuffled, then manifested (CR 701.40).
    ManifestCreatureCardsFrom(u8),
    /// Great Unclean One: each opponent loses 2 life, then a `def` token per opponent with less
    /// life than you.
    GreatUncleanOne { def: usize },
    /// Invoke Despair: the opponent in `slot` sacrifices a creature, an enchantment and a
    /// planeswalker in turn; for each they can't, they lose 2 life and you draw a card.
    InvokeDespair(u8),
    /// Jace, Wielder of Mysteries' −8: you win if your library has no cards in it.
    WinIfLibraryEmpty,
    /// Jace, the Perfected Mind's −2: the player in `slot` mills three; draw three if a graveyard
    /// has twenty or more cards, else one.
    JaceMillThenDraw(u8),
    /// Jace, the Perfected Mind's −X: the player in `slot` mills three times X.
    MillThreeTimesX(u8),
    /// Killing Wave: for each creature, its controller sacrifices it unless they pay X life.
    KillingWave,
    /// Leveler, Paradigm Shift: exile all cards from your library.
    ExileYourLibrary,
    /// Mirko Vosk: the damaged player reveals until they reveal this many land cards; all into
    /// their graveyard.
    ThatPlayerRevealsUntilLands(u8),
    /// Psychic Rebuttal: counter the spell in `slot`; with spell mastery, you may copy it.
    CounterMasteryMayCopy(u8),
    /// Psychic Spiral: shuffle your graveyard into your library; the player in `slot` mills that
    /// many.
    ShuffleGraveyardTargetMillsThatMany(u8),
    /// Sea Gate Restoration: draw your hand size plus one; no maximum hand size for the rest of the
    /// game.
    DrawHandPlusOneNoMaxHandSize,
    /// Thought Lash: exile your top card; prevent the next 1 damage to you this turn.
    PreventNextOneToYou,
    /// Thought Lash's cumulative upkeep (exile the top card per age counter) and its "doesn't
    /// pay" trigger.
    ThoughtLashUpkeep,
    /// Teferi, Temporal Pilgrim's −12: the opponent in `slot` returns a permanent they control to
    /// its owner's hand, then shuffles each nonland permanent they control into its owner's
    /// library.
    TeferiUltimate(u8),
    /// Unstoppable Slasher: the damaged player loses half their life, rounded up.
    ThatPlayerLosesHalfLife,
    /// Unstoppable Slasher: if it had no counters, it returns tapped with two stun counters.
    ReturnTappedStunnedIfNoCounters,
    /// Urborg: the creature in `slot` loses first strike until end of turn.
    LosesFirstStrikeEot(u8),
    /// Zenos yae Galvus: choose a creature an opponent controls; other creatures get −2/−2 until
    /// end of turn; when the chosen one leaves, the source's trigger `trigger` fires.
    ZenosChoose { trigger: u8 },
    /// Zenos's leaves trigger: transform it; as it becomes Shinryu, choose an opponent.
    ZenosTransform,
    /// Infernal Darkness: "Cumulative upkeep—Pay {B} and 1 life." (an age counter, then
    /// `Decision::PayUpkeep` for {B} per age counter; the life is paid with it).
    CumulativeUpkeepBlackAndLife,
}

/// Pool-grow round 2's effects ([`Effect::GrowPc`], lane PC), resolved in game/gr_pc.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrowPcEffect {
    /// Chain Reaction: X damage to each creature, X the creatures on the battlefield.
    DamageEachCreaturePerCreature,
    /// The creature in `slot` gains infect until end of turn (Tainted Strike).
    GainsInfectEot(u8),
    /// Tap all creatures your opponents control (Cryptic Command).
    TapOpponentsCreatures,
    /// A loyalty counter on each planeswalker you control (Brokers Ascendancy).
    LoyaltyEachPlaneswalkerYouControl,
    /// Create a `def` token and put `n` +1/+1 counters on it (Additive Evolution's Fractal).
    TokenWithCounters { def: usize, n: u8 },
    /// Destiny Spinner: the land in `slot` becomes an X/X Elemental creature with trample and
    /// haste until end of turn, X the enchantments you control. It's still a land.
    LandBecomesElementalPerEnchantment(u8),
    /// Eshki, Temur's Roar's cast trigger (the creature spell is the trigger's `extra`).
    EshkiCast,
    /// Reveal from the top until a creature card (onto the battlefield tapped and attacking: Raph &
    /// Mikey) or a land card (tapped: The Regalia); the rest on the bottom in a random order.
    RevealUntilOntoBattlefield { creature: bool },
    /// Monstrous Vortex: discover X, X the triggering spell's mana value.
    DiscoverSpellManaValue,
    /// Mana Sculpt: counter the spell in `slot`; if you control a Wizard, {C} equal to the mana
    /// spent to cast it at the beginning of your next main phase.
    CounterThenSpentIfWizard(u8),
    /// Belladonna Took: count this ability's resolution this turn; the first gains 1 life, the
    /// second draws a card, the third puts a +1/+1 counter on each creature you control.
    BelladonnaResolution,
    /// Doors of Durin, after "you may reveal": the top card, if a creature card, onto the
    /// battlefield tapped and attacking; until your next turn it gains trample if you control a
    /// Dwarf and hexproof if you control an Elf.
    DoorsOfDurinReveal,
    /// Fynn, the Fangbearer: the player its trigger's creature hit (`StackItem::about`, recorded as
    /// the combat damage was dealt) gets two poison counters.
    FynnPoison,
    /// "Choose a creature type" as this resolves (`Decision::ChooseCreatureType`), then: 0 Kindred
    /// Charge (hasty token copies of each creature you control of that type, exiled at the next end
    /// step), 1 Orcrist (a `def` token, its Treasure, for each creature you control of that type).
    ChooseTypeThen { kind: u8, def: usize },
    /// March of the World Ooze: if the triggering spell's controller isn't the active player, create
    /// a `def` token.
    TokenIfCastOffTurn { def: usize },
    /// Rhino's Rampage: the creatures in slots 0 and 1 fight; if damage beyond lethal (CR 120.4a) is
    /// dealt to the one in slot 1, the source's trigger `n` (reflexive, CR 603.12).
    FightReflexiveOnExcess(u8),
    /// Everything Comes to Dust: exile all creatures except those that share a creature type with a
    /// creature that convoked it, all artifacts and all enchantments.
    ExileAllButConvokersKin,
    /// Winnowing: for each player, you choose a creature that player controls (`Decision::PickOneOf`,
    /// in turn order); then each player sacrifices all other creatures they control that don't share
    /// a creature type with their chosen one.
    Winnowing,
    // ---- round 6 (game/gr_pc6.rs) ----
    /// Add {G} for each creature you control (Evendo's 12+ ability, Itlimoc).
    AddGreenPerCreatureYouControl,
    /// Pit of Offerings: exile the target cards (up to three), remembered by the source for its
    /// mana ability.
    PitExile,
    /// Rite of Flame: add {R} for each card named like the source in each graveyard.
    RedPerNamesakeInGraveyards,
    /// "Add an amount of {B} equal to the sacrificed creature's mana value" (Sacrifice); with
    /// `red_too`, "X mana in any combination of {B} and/or {R}" (Burnt Offering). The sacrificed
    /// creature is the stack entry's `extra`.
    ManaPerSacrificedMv { red_too: bool },
    /// Twitching Doll: a `def` token for each counter on the source, every kind, as it last existed.
    TokensPerCounterOnSource { def: usize },
    /// "Target creature loses [keywords] until end of turn." (Emerald Charm: flying)
    LoseKeywordsEot { slot: u8, keywords: Keywords },
    /// "You may sacrifice a permanent. If you do, ..." (Witherbloom Charm): the rest only if one is
    /// sacrificed.
    MaySacrificePermanent,
    /// Shallow Grave: the top creature card of your graveyard onto the battlefield; it gains haste
    /// and is exiled at the beginning of the next end step.
    ShallowGrave,
    /// Stinging Study: draw X and lose X life, X the mana value of a commander you own on the
    /// battlefield or in the command zone (you choose one if there are two).
    StingingStudy,
    /// Animist's Awakening: reveal the top X; lands onto the battlefield tapped, the rest on the
    /// bottom in a random order; with spell mastery, untap those lands.
    AnimistsAwakening,
    /// Anticausal Vestige: you may put a permanent card with mana value at most the number of lands
    /// you control from your hand onto the battlefield tapped.
    PermanentFromHandMvAtMostLandsTapped,
    /// Norwood Priestess: you may put a green creature card from your hand onto the battlefield.
    GreenCreatureFromHand,
    /// Ouroboroid: X +1/+1 counters on each creature you control, X the source's power.
    CountersOnYourCreaturesSourcePower,
    /// Cavalier of Flame: X damage to each opponent and each planeswalker they control, X the land
    /// cards in your graveyard.
    DamageOpponentsAndTheirPlaneswalkersPerLandCard,
    /// Codie, Vociferous Codex: "When you next cast a spell this turn, ..." (its `When::Never`
    /// trigger, put on the stack by game/gr_pc6.rs as that spell is cast).
    CodieNextSpell,
    /// Codie's delayed trigger: exile from the top until an instant or sorcery card with lesser mana
    /// value than the spell (the item's `amount`); you may cast it free this turn; the rest on the
    /// bottom in a random order.
    CodieExileUntilLesser,
    /// Eladamri, Korvecdal: reveal a card from your hand or the top card of your library; a creature
    /// card revealed this way onto the battlefield.
    RevealCreatureFromHandOrTop,
    /// Finale of Promise: you may cast the target cards free, exiled instead of going to a graveyard;
    /// with X 10 or more, each spell cast this way is copied twice.
    FinaleCast,
    /// Stensian Sanguinist: when the creature in this slot deals combat damage to a player this
    /// combat, the source becomes prepared (game/prepare.rs).
    PrepareSourceWhenSlotHitsPlayer(u8),
    // ---- round 7 (game/gr_pc7.rs) ----
    /// Afterlife Insurance: creatures you control gain afterlife 1 until end of turn (the source's
    /// trigger `trigger` makes the Spirit).
    AfterlifeYourCreaturesEot { trigger: u8 },
    /// Ainok Strike Leader: creature tokens you control gain these keywords until end of turn.
    GrantCreatureTokensEot(Keywords),
    /// Body of Research: create a `def` token with X +1/+1 counters, X the cards in your library.
    TokenWithCountersPerLibraryCard { def: usize },
    /// Call the Coppercoats, Will of the Mardu: create a `def` token for each creature the target
    /// players (every player slot) control.
    TokensPerCreatureTargetPlayersControl { def: usize },
    /// Dragon's Approach: you may exile this spell and four cards named like it from your
    /// graveyard; if you do, a Dragon creature card from your library onto the battlefield.
    ExileNamesakesForDragon,
    /// Endrek Sahr: create X `def` tokens, X the mana value of the spell that triggered this.
    TokensPerSpellManaValue { def: usize },
    /// Feign Death: the card in `slot` returns tapped under its owner's control with a +1/+1
    /// counter.
    ReturnTappedWithCounter(u8),
    /// Gaius van Baelsar: each player sacrifices a creature token (1) or an enchantment (2) of their
    /// choice.
    EachPlayerSacrificesKind(u8),
    /// Indoraptor's enrage: a random opponent; the source deals damage equal to its power to them
    /// unless they sacrifice a nontoken creature.
    IndoraptorEnrage,
    /// Infernal Genesis: the active player mills a card, then creates X `def` tokens, X its mana
    /// value.
    MillThenTokensPerManaValue { def: usize },
    /// Knollspine Dragon: you may discard your hand and draw cards equal to the damage dealt to the
    /// player in `slot` this turn.
    DiscardHandDrawDamageToSlot(u8),
    /// Meathook Massacre II: each player sacrifices X creatures, X the source's.
    EachPlayerSacrificesSourceX,
    /// Meathook Massacre II: you may pay 3 life; if you do, the creature card (`extra`) returns under
    /// your control with a finality counter.
    MeathookYours,
    /// Meathook Massacre II: the creature's controller (`about`) may pay 3 life; if they don't, the
    /// card (`extra`) returns under your control with a finality counter.
    MeathookTheirs,
    /// Moseo: return the card in `slot` (mana value at most the life you gained this turn).
    ReanimateMvAtMostLifeGained(u8),
    /// Omenpath Journey: search for up to five land cards with different names and exile them.
    OmenpathSearch,
    /// Omenpath Journey: a random card exiled with the source onto the battlefield tapped.
    OmenpathPut,
    /// River's Rebuke: return all nonland permanents the player in `slot` controls to their owners'
    /// hands.
    BounceNonlandTargetPlayerControls(u8),
    /// Silverquill: the casualty copy of the spell in `extra` (new targets may be chosen).
    CasualtyCopy,
    /// Temporal Extortion: any player may pay half their life, rounded up; if one does, counter the
    /// source spell.
    TemporalExtortion,
    /// Tinybones, the Pickpocket: you may cast the card in `slot`, spending mana as though it were
    /// mana of any type.
    CastFromGraveyardAnyMana(u8),
    /// Valakut Awakening: put any number of cards from your hand on the bottom, then draw that many
    /// plus one.
    HandToBottomDrawPlusOne,
    /// Valakut, the Molten Pinnacle: the trigger's "if" checked again on resolution (CR 603.4).
    ValakutCheck,
    /// Veilstone Amulet: creatures you control can't be the targets of spells or abilities your
    /// opponents control this turn.
    VeilstoneShield,
    /// Veteran Explorer: the `k`th player in turn order (from the active player) may search for up
    /// to two basic land cards and put them onto the battlefield.
    EachPlayerSearchTwoBasics(u8),
    /// Zodiark: each player sacrifices half the non-God creatures they control, rounded down.
    ZodiarkSacrificeHalf,
    /// Altar of the Wretched: you may sacrifice a nontoken creature; if you do, draw X then mill X,
    /// X its power.
    AltarSacrificeDrawMill,
    /// Craft: return the source from exile transformed (Wretched Bonemass).
    CraftReturnTransformed,
    // ---- round 11 (game/gr_pc11.rs) ----
    /// Breakthrough: draw four cards, then choose X cards in your hand and discard the rest.
    DrawFourKeepX,
    /// Mind into Matter: draw X cards, then you may put a permanent card with mana value X or less
    /// from your hand onto the battlefield tapped.
    DrawXPutPermanentTapped,
    /// Final Fortune: take an extra turn after this one; at the beginning of that turn's end step,
    /// the source's `trigger` (you lose the game) triggers.
    ExtraTurnThenLose { trigger: u8 },
    /// Apple of Eden: exile the hand of the player in `slot` face down; you may play those cards
    /// this turn, with mana of any type (its `When::Never` triggers 0 and 1 draw and return them).
    AppleExileHand(u8),
    /// Apple of Eden: the owner of the card played (`StackItem::extra`) draws a card.
    AppleOwnerDraws,
    /// Apple of Eden: the exiled cards still in exile return to their owners' hands.
    AppleReturn,
    /// Commandeer: gain control of the spell in `slot`; you may choose new targets for it.
    GainControlOfSpell(u8),
    /// Sudden Substitution: exchange control of the spell in slot 0 and the creature in slot 1; the
    /// spell's controller may choose new targets for it.
    ExchangeSpellAndCreature,
    /// Remand: counter the spell in `slot`; if it's countered this way, it goes to its owner's
    /// hand instead of the graveyard.
    CounterToHand(u8),
    /// Disrupting Shoal: counter the spell in `slot` if its mana value is X.
    CounterIfManaValueX(u8),
    /// Subtlety: the owner of the spell in `slot` puts it on the top or bottom of their library.
    TuckSpell(u8),
    /// Tishana's Tidebinder: counter the ability in `slot`; its artifact, creature or planeswalker
    /// source loses all abilities while the Tidebinder remains.
    TidebinderCounter(u8),
    /// Volatile Stormdrake: exchange control of it and the creature in `slot`; if you do, get
    /// {E}{E}{E}{E}, then sacrifice that creature unless you pay energy equal to its mana value.
    StormdrakeExchange(u8),
    /// Hidden Strings: you may tap or untap the permanent in `slot`.
    MayTapOrUntap(u8),
    /// Captain Howler: the creature in `slot` gets +2/+0 for each card discarded (the trigger's
    /// amount); the source's `trigger` draws whenever it deals combat damage to a player this turn.
    PumpPerDiscardDrawOnHit { slot: u8, trigger: u8 },
    /// Inti: you may discard a card; when you do, the source's `trigger` triggers.
    MayDiscardReflexive { trigger: u8 },
    /// Inti: exile the top card of your library; you may play it until your next end step.
    ExileTopPlayableUntilNextEndStep,
    /// Demonic Counsel: search for a Demon card, or with delirium any card, to your hand.
    DemonOrDeliriumAny,
    /// Praetor's Grasp: search the library of the player in `slot` for a card, exile it face
    /// down; you may play it for as long as it remains exiled.
    PraetorsGrasp(u8),
    /// Necrodominance: you may pay any amount of life; draw that many cards.
    PayAnyLifeDraw,
}

/// Lane PC's effects ([`Effect::LaneLpPc`]), resolved in game/lp_pc.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPcEffect {
    /// "Exile each creature you control. Return those cards to the battlefield under their owner's
    /// control at the beginning of the next end step." (Ghostway; CR 603.7 delayed trigger, as
    /// `Effect::Flicker`).
    ExileYourCreaturesReturnAtEnd,
    /// "At the beginning of each combat, any opponent may sacrifice a creature of their choice. If
    /// a player does, tap this creature and put a +1/+1 counter on it." (Desecration Demon): the
    /// opponents are asked `Decision::May` in turn order from the active player (CR 101.4),
    /// starting with the `n`th, until one sacrifices.
    AnyOpponentMaySacrifice(u8),
    /// Desecration Demon: `player` accepted; they sacrifice a creature (`Decision::SacrificeCreatures`),
    /// then the Demon taps and gets a +1/+1 counter.
    OpponentSacrificesThenTapCounter(u8),
    /// "Whenever this creature attacks, defending player may have you draw a card. If they do,
    /// untap this creature and remove it from combat." (Shakedown Heavy; CR 506.4)
    DefendingPlayerMayHaveYouDraw,
    /// Shakedown Heavy: the defending player said yes.
    DrawUntapRemoveFromCombat,
    /// "At the beginning of your upkeep, exile two cards from your graveyard. If you can't,
    /// sacrifice Egon and draw a card." (Egon, God of Death): the player picks the two
    /// (`Decision::ExileFromGraveyard`, not optional).
    ExileTwoFromGraveyardElseSacrificeDraw,
    /// "Cumulative upkeep—Sacrifice a creature." (Phyrexian Soulgorger, CR 702.24a): an age
    /// counter, then `Decision::May` to sacrifice that many creatures
    /// (`Decision::SacrificeCreatures`); `No`, or too few creatures, sacrifices this.
    CumulativeUpkeepSacrificeCreature,
    /// Phyrexian Soulgorger's upkeep paid: sacrifice this many creatures.
    SacrificeCreaturesForUpkeep(u8),
    /// Phyrexian Soulgorger's upkeep not paid: sacrifice it.
    SacrificeSelf,
    /// "Whenever this creature blocks, remove an ice counter from it." (Woolly Razorback)
    RemoveKindCounterSelf,
    /// "Target player discards all the cards in their hand, then draws that many cards."
    /// (Collective Defiance; CR 701.9 discard)
    TargetPlayerDiscardsHandDrawsThatMany(u8),
    /// "Tap all creatures target player controls." (Naya Charm)
    TapAllCreaturesTargetPlayerControls(u8),
    /// "If it's night, it becomes day. Otherwise, it becomes night." (The Celestus; CR 726.2)
    ToggleDayNight,
    /// "Airbend up to one target creature." (Airbender Ascension): exile it; while it remains
    /// exiled, its owner may cast it for {2} rather than its mana cost (the keyword action's
    /// reminder text; Avatar: The Last Airbender). A token exiled this way ceases to exist (CR
    /// 111.7).
    AirbendSlot(u8),
    /// "Choose up to one target creature, then airbend all other creatures." (Avatar's Wrath)
    AirbendAllCreaturesExceptSlot(u8),
    /// "Until your next turn, your opponents can't cast spells from anywhere other than their
    /// hands." (Avatar's Wrath; as Drannith Magistrate's, CR 611.2b duration)
    OpponentsCastOnlyFromHandUntilYourNextTurn,
    /// "Put a fate counter on target permanent." (Oblivion Stone; `LpPcState::fate`)
    FateCounterSlot(u8),
    /// "Destroy each nonland permanent without a fate counter on it, then remove all fate
    /// counters from all permanents." (Oblivion Stone)
    DestroyNonlandWithoutFateThenClear,
    /// Arena of Glory's "{R}, {T}, Exert this land: Add {R}{R}. If any of that mana is spent on a
    /// creature spell, it gains haste until end of turn.": exerts the source (CR 701.43a; a mana
    /// ability's cost, CR 605.1a) and remembers the two {R} (`LpPcState::haste_red`). Runs after
    /// the ability's `AddMana`.
    ExertSelfHasteRed,
    /// Grip of Chaos's trigger: reselect the single target of the stack entry it triggered on (at
    /// `StackItem::amount`, its source in `extra`) at random among all legal targets (CR 115.7).
    GripReselect,
    /// Risky Move: "At the beginning of each player's upkeep, that player gains control of this
    /// enchantment." Then its "When you gain control of this enchantment from another player"
    /// trigger.
    RiskyMoveUpkeep,
    /// Risky Move's "choose a creature you control and an opponent. Flip a coin. If you lose the
    /// flip, that opponent gains control of that creature." (CR 705)
    RiskyMoveFlip,
    /// Wild Evocation: the active player reveals a card at random from their hand: a land onto the
    /// battlefield, otherwise cast without paying its mana cost if able.
    WildEvocationReveal,
    /// Join forces (Collective Voyage): starting with you, each player may pay any amount of mana
    /// (`Decision::PayAnyAmountForTokens`); then each player searches for up to that total of
    /// basic land cards, onto the battlefield tapped, and shuffles.
    JoinForcesBasics,
    /// Ludevic, Necro-Alchemist: the active player ("that player") may draw a card.
    ActivePlayerMayDraw,
    /// Hive Mind: each player other than the caster of the spell in `extra` copies it, and may
    /// choose new targets for their copy (CR 707.10c).
    EachOtherPlayerCopiesSpell,
    /// Curse of Verbosity: you draw a card; the attacking player does the same if they're your
    /// opponent.
    YouAndAttackingOpponentDraw,
    /// Karazikar: you and the attacking (active) player each draw a card and lose 1 life.
    YouAndAttackerDrawLoseOne,
    /// Aeon Engine: reverse the game's turn order (`LpPcState::reversed`, CR 101.4).
    ReverseTurnOrder,
    /// Possibility Storm: the caster (`about`) exiles the spell in `extra`, then exiles from the top
    /// until a card that shares a card type with it, which they may cast free; then everything
    /// exiled this way goes to the bottom in a random order.
    PossibilityStormExile,
    /// Chaos Wand: the target opponent (slot 0) exiles from the top until an instant or sorcery
    /// card; you may cast it free; the rest go to the bottom of that library in a random order.
    ChaosWandExile,
    /// Rashmi: reveal your top card; cast it free if it's a spell with mana value less than the
    /// triggering spell's (`amount`), else (or if not cast) put it into your hand.
    RashmiReveal,
    /// Ian Malcolm: the player who drew their second card (`about`) exiles their top card, linked.
    IanExileTop,
    /// Share the Spoils: exile the top card of each player's library, linked.
    SpoilsExileEachTop,
    /// Share the Spoils' "When they do": the player who played a linked card (`about`) exiles
    /// their top card, linked.
    SpoilsExileTop,
    /// Struggle for Project Purity's Brotherhood: each opponent draws a card; you draw one for each
    /// card drawn this way.
    OpponentsDrawYouDrawThatMany,
    /// Struggle for Project Purity's Enclave: the attacking player gets twice `amount` rad
    /// counters; the source's trigger `rad` is their rad trigger (as Nuclear Fallout's).
    AttackerGetsTwiceRad { rad: u8 },
    /// Warp World (game/lp_pc_l.rs): each player shuffles the permanents they own into their
    /// library and reveals that many; artifact, creature and land cards enter together, then
    /// enchantment cards, then the rest go to the bottom in the order their owner chooses.
    WarpWorld,
    /// Warp World's next step: an Aura's host, the enchantments entering, a bottom order.
    WarpWorldNext,
    /// Collision of Realms: each player shuffles the creatures they own into their library; each
    /// who shuffled in a nontoken creature reveals until a creature card, which enters, the rest
    /// to the bottom in a random order.
    CollisionOfRealms,
    /// Order of Succession: "Choose left or right" (`Decision::May`: `Yes` left, `No` right;
    /// two players: not asked, both directions are the one opponent); then the picks, left.
    OrderOfSuccessionChoose,
    /// Order of Succession's picks in direction `left`: starting with you, each player chooses a
    /// creature controlled by the next player that way (`Decision::PickOneOf`); then each gains
    /// control of the creature they chose.
    OrderOfSuccession { left: bool },
    /// Order of Succession's next pick, or the control changes once all have chosen.
    OrderOfSuccessionNext,
    /// Thieves' Auction: exile all nontoken permanents; starting with you, each player in turn
    /// picks one of the exiled cards (`Decision::PickOneOf`) to put onto the battlefield tapped
    /// under their control, until all have been chosen.
    ThievesAuction,
    /// Thieves' Auction's next pick.
    ThievesAuctionNext,
    /// Lane PA (game/pa_ctl.rs): you control the player in slot 0 during that player's next turn
    /// (CR 722: Mindslaver); with `extra_turn`, after that turn that player takes an extra turn
    /// (Emrakul, the Promised End).
    PaControlTargetNextTurn { extra_turn: bool },
    /// Eon Frolicker: the target opponent (slot 0) takes an extra turn after this one; until your
    /// next turn, you and planeswalkers you control have protection from that player.
    ExtraTurnForOpponentProtectionFrom,
    /// Cruel Entertainment: target player (slot 0) controls target player (slot 1) during the
    /// second's next turn, and the second controls the first during the first's next turn (CR 722).
    ControlEachOthersNextTurn,
}

/// Push 3 core lane B ([`Effect::LaneW3cB`], game/w3c_b.rs): a branch taken as the effect resolves
/// (CR 608.2c). The chosen branch's effects run next, in order, before the rest of the ability,
/// with the same targets. Every choice is the player's: "may" asks `Decision::May` (or
/// `Decision::MayPay` for mana), and a sacrifice or discard picks with the usual decisions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cBEffect {
    /// "If `cond`, `then`. Otherwise, `otherwise`." `cond` is checked now; a negated condition is
    /// [`W3cBCond::Not`].
    If {
        cond: &'static W3cBCond,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// "`who` may `act`. If they do, `then`. If they don't, `otherwise`." "Unless `who` `act`s,
    /// `otherwise`" is this with `then` empty. If `who` can't `act` now (can't pay, nothing to
    /// sacrifice), there is no question: `otherwise` runs.
    May {
        who: W3cBWho,
        act: W3cBAct,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// "`who` `act`s. If they do, `then`." (no choice whether): `act` happens if it can, then
    /// `then`; if it can't, `otherwise`.
    Must {
        who: W3cBWho,
        act: W3cBAct,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// "Put X +1/+1 counters on the creature in `slot`", X the item's X (Repulsive Mutation).
    CountersX(u8),
}

/// Cards push 3, core lane F's effects ([`Effect::LaneW3cF`]), resolved in game/w3c_f.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cFEffect {
    /// Squad (CR 702.157a): create the trigger's amount of tokens that are copies of the source.
    SquadCopies,
    /// "Each creature you control named [name] gets +P/+T until end of turn." (Gary Clone)
    PumpYoursNamed {
        name: &'static str,
        power: i32,
        toughness: i32,
    },
    /// Heartfire Hero, as it died: "it deals damage equal to its power to each opponent" (its power
    /// as it last existed on the battlefield, CR 603.10a).
    LastPowerToEachOpponent,
    /// Whiskervale Forerunner: "look at the top five cards of your library. You may reveal a
    /// creature card with mana value 3 or less from among them. You may put it onto the battlefield
    /// if it's your turn. If you don't put it onto the battlefield, put it into your hand. Put the
    /// rest on the bottom of your library in a random order."
    ForerunnerLook,
    /// Aid from the Cowl: "reveal the top card of your library. If it's a permanent card, you may put
    /// it onto the battlefield. Otherwise, you may put it on the bottom of your library." (By its
    /// ruling, "otherwise" is also a permanent card you choose not to put onto the battlefield.)
    CowlReveal,
    /// Exploit (CR 702.110a): "you may sacrifice a creature."
    Exploit,
    /// Legion Loyalist: the creatures you control "can't be blocked by creature tokens this turn".
    YoursCantBeBlockedByTokens,
    /// "you may put a creature card with mana value X or less from your hand onto the battlefield
    /// tapped and attacking, where X is [this creature]'s power" (Paladin Elizabeth Taggerdy). You
    /// choose the player, planeswalker or battle it attacks (CR 508.4).
    CreatureFromHandAttackingMvAtMostPower,
    /// The source deals damage equal to the number of artifacts you control to the player in `slot`.
    DamagePerYourArtifact { slot: u8 },
    /// Sontaran General: goad the creature in `slot` until your next turn; it can't block this turn.
    GoadCantBlockThisTurn { slot: u8 },
    /// Encore (CR 702.141a), an ability of the card in a graveyard (`Activated::from_graveyard`,
    /// `exile_self`, `sorcery`): "For each opponent, create a token that's a copy of this card that
    /// attacks that opponent this turn if able. The tokens gain haste. Sacrifice them at the
    /// beginning of the next end step."
    Encore,
    /// Encore's delayed trigger: sacrifice the tokens of the trigger's amount (which activation).
    EncoreSacrifice,
    /// Coastline Marauders, attacking: "it gets +1/+0 until end of turn for each land defending
    /// player controls."
    PumpSelfPerDefendersLand,
    /// Kangee's Lieutenant: "attacking creatures with flying get +1/+1 until end of turn", every
    /// player's.
    PumpAttackersWithFlying,
    /// Partner with [name] (CR 702.124j): the player in `slot` "may put [name] into their hand from
    /// their library, then shuffle."
    PartnerWith { slot: u8, name: &'static [&'static str] },
    /// The creature in `slot` connives (CR 701.50a), its controller drawing and discarding.
    Connive { slot: u8 },
    /// The creature in the trigger's `extra` connives, or `by_amount` connives the trigger's amount
    /// (CR 701.50d).
    ConniveExtra { by_amount: bool },
    /// "you may have it connive. Do this only once each turn." (Baron Strucker), the one in `slot`.
    MayConniveOnceEachTurn { slot: u8 },
    /// Kamiz: "choose another attacking creature with lesser power [than the creature in `slot`].
    /// That creature gains double strike until end of turn."
    LesserAttackerDoubleStrike { slot: u8 },
    /// "The owner of [the creature in `slot`] puts it into their library second from the top or on
    /// the bottom" (Trickster's Stratagem).
    OwnerPutsSecondOrBottom { slot: u8 },
    /// Backup (CR 702.165a): "Put N +1/+1 counters on target creature. If that's another creature,
    /// it also gains the non-backup abilities of this creature printed below this one until end of
    /// turn.": `keywords`, and the source's triggered abilities other than backup.
    Backup {
        slot: u8,
        n: i32,
        keywords: crate::Keywords,
    },
    /// "That creature can't be blocked by creatures with power `power` or less this turn."
    /// (Bright-Palm)
    CantBeBlockedByPowerAtMost { slot: u8, power: i32 },
    /// "Look at the top X cards of your library, where X is its power. You may put a permanent card
    /// with mana value X or less from among them onto the battlefield. Put the rest on the bottom of
    /// your library in a random order." (Emergent Woodwurm)
    TopPowerPutPermanent,
    /// "For each attacking modified creature you control, create a tapped and attacking token that's
    /// a copy of that creature. Exile those tokens at end of combat." (Mirror-Style Master)
    CopyAttackingModified,
    /// Demonstrate (CR 702.144a), as the spell it's on is cast (`When::YouCastThis`): "you may copy
    /// it and you may choose new targets for the copy. If you copy the spell, choose an opponent. That
    /// player copies the spell and may choose new targets for that copy."
    Demonstrate,
    /// "Return [the card in `slot`] from your graveyard to your hand. You gain life equal to that
    /// card's mana value. Exile [this spell]." (Healing Technique)
    ReturnGainManaValueExileThis { slot: u8 },
    /// "Return a creature card from your graveyard to the battlefield." (Incarnation Technique)
    ReturnACreatureCard,
    /// "Shuffle your library, then reveal cards from the top of it until you reveal a nonland card.
    /// Exile that card and put the rest on the bottom of your library in a random order. You may cast
    /// the exiled card without paying its mana cost." (Creative Technique)
    ShuffleRevealNonlandCastFree,
    /// "Destroy [slot]. If that permanent is destroyed this way, its controller exiles cards from the
    /// top of their library until they exile a nonland card, then they may cast that card without
    /// paying its mana cost." (Transforming Flourish)
    DestroyControllerCastsFree { slot: u8 },
    /// Each of the targets connives, one at a time in the order their controller chooses (CR
    /// 701.50c). (Change of Plans)
    ConniveTargets,
    /// Each creature that convoked this spell connives, likewise (Lethal Scheme, with
    /// `GrPcExt::remembers_convokers`).
    ConniveConvokers,
    /// Not scripted: the next of the creatures told to connive.
    ConniveQueued,
    /// "You may have any number of them phase out.", the targets (Change of Plans).
    MayPhaseOutTargets,
    /// "Until end of turn, target creature loses all abilities and has base power and toughness
    /// `power`/`toughness`." (Obscura Confluence)
    LoseAbilitiesBasePtEot { slot: u8, power: i32, toughness: i32 },
    /// "Target player returns a creature card from their graveyard to their hand." (Obscura
    /// Confluence), their choice.
    PlayerReturnsCreatureCard { slot: u8 },
    /// "Sacrifice it. If you do, exile the top N cards of your library. You may cast any number of
    /// spells from among them without paying their mana costs. Put the rest into your hand."
    /// (Glorious Purpose)
    SacrificeThenCastFromTop { n: u8 },
    /// "Instant and sorcery spells you cast this turn cost {1} less to cast." (Spellbinding Soprano)
    SpellsCostLessThisTurn,
    /// "You and defending player each discard a card or sacrifice a permanent. You draw a card for
    /// each land card put into a graveyard this way." (Eumidian Wastewaker)
    DiscardOrSacrificeEach,
}

/// A condition for [`W3cBEffect::If`], checked as it resolves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum W3cBCond {
    /// An existing [`Condition`], as `Game::condition_holds` reads it for the source and its
    /// controller.
    Holds(Condition),
    /// The negation ("unless", "if ... didn't", "if not").
    Not(&'static W3cBCond),
    /// The controller is the monarch (CR 724).
    YouAreMonarch,
    /// The object in target slot `slot` (a legal target) has this subtype.
    SlotHasSubtype { slot: u8, sub: &'static str },
    /// The object in target slot `slot` is a creature (card or permanent).
    SlotIsCreature(u8),
    /// The object in target slot `slot` is a land (card or permanent).
    SlotIsLand(u8),
    /// The top card of the controller's library has this subtype ("if it's a Zombie card").
    TopOfLibraryHasSubtype(&'static str),
    /// The controller's graveyard has at least `n` cards with subtype `sub` ("three or more Lesson
    /// cards in your graveyard").
    GraveyardSubtypeAtLeast { sub: &'static str, n: u8 },
}

/// Who answers a [`W3cBEffect::May`] or does a [`W3cBEffect::Must`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cBWho {
    /// The ability's controller.
    You,
    /// The controller of the object in target slot `.0` (a spell's or a permanent's).
    ControllerOfSlot(u8),
    /// "That player" of a triggered ability (`Game::that_player`: the player it's about; two
    /// players: the opponent).
    ThatPlayer,
    /// The player in target slot `.0`.
    TargetPlayer(u8),
}

/// What a player may (or must) do for a [`W3cBEffect`] branch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cBAct {
    /// Nothing to pay: the choice itself ("you may reveal it and put it into your hand").
    Choose,
    /// Pay this mana cost.
    PayMana(crate::mana::ManaCost),
    /// Pay this much life (only with at least that much, CR 119.4).
    PayLife(i32),
    /// Pay {N}, N the greatest power among creatures the ability's controller controls (Repulsive
    /// Mutation; 0 with none).
    PayGenericGreatestPowerYouControl,
    /// Pay {N}, N the mana value of the card in target slot `.0` ("pay {X} ... with mana value X":
    /// only X equal to it does anything, so that's the X offered).
    PayGenericSlotManaValue(u8),
    /// Sacrifice the source.
    SacrificeSource,
    /// Sacrifice the permanent in target slot `.0`.
    SacrificeSlot(u8),
    /// Sacrifice a creature of their choice (`Decision::SacrificeOneOf`), one with this subtype
    /// if `Some` ("unless you sacrifice a Pegasus").
    SacrificeCreature(Option<&'static str>),
    /// Discard this many cards of their choice (`Decision::Discard`).
    Discard(u8),
    /// Push 5 core, lane attack's payments (game/w5c_attack.rs).
    W5cAttack(crate::game::w5c_attack::W5cAttackAct),
}

/// What a copy is "except" (CR 707.9b): changes the copied card's definition into the copy's. The
/// changes are part of the copy's copiable values. The script's own builders (`on`, `activated`,
/// `static_on`) work in it, so "and it has this ability" is the function that gives the card itself
/// that ability. Helpers: `w3c_also`, `w3c_set_pt` and the rest in game/w3c_c.rs.
#[derive(Clone, Copy)]
pub struct W3cRider(pub fn(&mut crate::card::CardDef));

impl PartialEq for W3cRider {
    fn eq(&self, other: &W3cRider) -> bool {
        std::ptr::fn_addr_eq(self.0, other.0)
    }
}

impl Eq for W3cRider {}

impl std::fmt::Debug for W3cRider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("W3cRider")
    }
}

/// Core lane C's copy effects ([`Effect::LaneW3cC`]), resolved in game/w3c_c.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cCEffect {
    /// "Create a token that's a copy of ..., except ...", and what happens to it.
    Tokens(W3cTokens),
    /// `who` become a copy of the first of `of`, except `rider`, until `until` (CR 707.2). With
    /// `of: Found`, a permanent exiled just before is copied as it last was.
    Become {
        who: W3cObjs,
        of: W3cObjs,
        rider: Option<W3cRider>,
        until: W3cUntil,
    },
    /// Exile these; they're `W3cObjs::Found` for the rest of the resolution. With `stop`, if none
    /// was exiled the rest of the ability doesn't happen ("If you do"). `Extra` is the card of the
    /// creature that died, still in the graveyard.
    Exile { what: W3cObjs, stop: bool },
    /// More than two players: this token was created attacking; its controller chooses which
    /// opponent (CR 508.4). Queued by `Tokens`.
    ChooseAttacked(crate::game::ObjId),
    /// Copy a spell on the stack `n` times; you may choose new targets for each copy (CR 707.10). A
    /// copy of a permanent spell becomes a token (CR 707.10f), and it alone takes these: `rider` is
    /// what it's "except" and `gains` what it gains, which a copy of it won't have.
    CopySpell {
        of: W3cSpell,
        n: W3cTimes,
        rider: Option<W3cRider>,
        gains: Option<W3cRider>,
    },
    /// "Copy that spell for each other ... that the spell could target. Each copy targets a different
    /// one of those." Its controller controls the copies.
    CopyForEach { of: W3cSpell, each: W3cEach },
    /// Exile an instant or sorcery card at random from your graveyard, "exiled with" the source
    /// (`W3cObjs::Linked`).
    ExileRandomSpell,
    /// Copy each of these cards. You (or with `caster` the player who cast the trigger's spell) may
    /// cast any number of the copies without paying their mana costs.
    CastCopies { of: W3cObjs, caster: bool },
    /// Exile the trigger's spell, "exiled with" the source (`W3cObjs::Linked`).
    ExileSpell,
    /// "Each other player may copy that spell and may choose new targets for the copy they control":
    /// each player but the caster of the trigger's spell, in turn order.
    OthersMayCopy,
    /// `OthersMayCopy` once all have answered.
    OthersCopy,
    /// The rest happens only if this is so as it resolves.
    OnlyIf(W3cIf),
    /// Exile the source, then return it to the battlefield under its owner's control.
    BlinkSource,
    /// The rest happens only if this much mana was spent to cast the trigger's spell.
    OnlyIfSpent(i32),
    /// "You may pay this any number of times. When you pay this cost one or more times, ...": the
    /// source's trigger `first` if it's paid once, the one after that if twice, up to `most` times.
    PayRepeatedly {
        cost: crate::mana::ManaCost,
        first: usize,
        most: u8,
    },
    /// The rest of `PayRepeatedly`, once more paid.
    PaidRepeatedly {
        cost: crate::mana::ManaCost,
        first: usize,
        most: u8,
    },
    /// Tempting offer, after your own copy: each opponent may create a token that's a copy of the
    /// permanent in this slot; you create another for each who does (Tempt with Reflections).
    Tempt(u8),
    /// The rest of `Tempt`, more than two players: every opponent has answered.
    Tempted(u8),
    /// The source and the creature in `slot` each get +`power`/+0 and these keywords until end of
    /// turn.
    PumpBoth {
        slot: u8,
        power: i32,
        keywords: crate::card::Keywords,
    },
}

/// Some objects a copy effect is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cObjs {
    Source,
    Slot(u8),
    /// Every legal target, in slot order.
    Slots,
    /// The trigger's object (`StackItem::extra`): "that creature".
    Extra,
    /// What the source is attached to.
    Attached,
    /// What this resolution's last [`W3cCEffect::Exile`] exiled.
    Found,
    /// The cards exiled "until this leaves the battlefield" by the source (`Game::links`).
    Linked,
    /// The creatures the player in this slot controls.
    CreaturesOf(u8),
    /// Each creature but the one in slot 0 (or, for an Aura with no target, the enchanted one).
    OtherCreatures {
        yours: bool,
        nontoken: bool,
    },
    /// Each artifact you control but the one in slot 0.
    YourOtherArtifacts,
    YourArtifacts,
    /// Each token you control with this subtype.
    YourSubtypeTokens(&'static str),
    /// Each token you control that entered this turn: a creature, or of the source's chosen type.
    YourTokensEnteredThisTurn {
        creature: bool,
        chosen_type: bool,
    },
    /// Each attacking creature you control but the source.
    YourOtherAttackers,
}

/// How long a permanent is a copy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cUntil {
    ForGood,
    EndOfTurn,
    YourNextTurn,
    /// "For as long as that creature remains tapped."
    CopiedUntaps,
}

/// How many copies of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cCount {
    N(u8),
    X,
    /// The cards you've discarded this turn.
    DiscardedThisTurn,
    /// The creatures the source's defending player controls.
    DefendersCreatures,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHaste {
    No,
    /// "It gains haste": for as long as it's on the battlefield (not a copiable value).
    Gains,
    UntilEndOfTurn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cAttack {
    No,
    /// "Tapped and attacking": its controller chooses which opponent.
    Choose,
    /// Tapped and attacking the player the trigger is about, else the source's defending player.
    ThatPlayer,
    /// One for each opponent but the player the source is attacking, attacking that opponent; none
    /// if it's attacking a planeswalker.
    EachOtherOpponent,
}

/// A target restriction ([`Filter::w3cc`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum W3cOnly {
    #[default]
    Any,
    NonAura,
    WithACounter,
    /// "With the same name as this creature."
    SameName,
}

/// What happens to a token later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cThen {
    Stays,
    /// "... at the beginning of the next end step."
    SacrificeAtEnd,
    ExileAtEnd,
    SacrificeAtEndOfCombat,
    ExileAtEndOfCombat,
}

/// [`W3cCEffect::Tokens`]. Start from [`W3cTokens::of`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cTokens {
    /// For each of these, `n` token copies of it.
    pub of: W3cObjs,
    pub n: W3cCount,
    pub rider: Option<W3cRider>,
    pub who: W3cWho,
    /// Copy the permanent as it last was on the battlefield (a creature that died), not its card.
    pub lki: bool,
    pub tapped: bool,
    pub attacking: W3cAttack,
    pub haste: W3cHaste,
    pub then: W3cThen,
    /// +1/+1 counters each enters with.
    pub counters: u8,
    /// "Put this many +1/+1 counters on it", once it's there.
    pub then_counters: u8,
}

impl W3cTokens {
    /// One token that's a copy of each of `of`.
    pub const fn of(of: W3cObjs) -> W3cTokens {
        W3cTokens {
            of,
            n: W3cCount::N(1),
            rider: None,
            who: W3cWho::You,
            lki: false,
            tapped: false,
            attacking: W3cAttack::No,
            haste: W3cHaste::No,
            then: W3cThen::Stays,
            counters: 0,
            then_counters: 0,
        }
    }

    pub const fn effect(self) -> Effect {
        Effect::LaneW3cC(W3cCEffect::Tokens(self))
    }
}

/// What else happens as a permanent enters as a copy ([`crate::card::W3cEnter`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEnterExtra {
    None,
    /// "Enter tapped as a copy".
    Tapped,
    /// "If it's a creature, it enters with N additional +1/+1 counters on it."
    CountersIfCreature(u8),
    /// "When you do, tap the copied creature and it doesn't untap during its controller's untap
    /// step for as long as you control this creature."
    TapCopiedHoldsWhileYouControl,
}

/// Who creates the tokens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cWho {
    You,
    These(Who),
    /// "Each player other than its controller": the controller of what was just exiled.
    NotFoundsController,
    /// "That creature's controller": of the trigger's object, or as it was when it triggered.
    ExtrasController,
}

/// "Whenever another nontoken creature you control dies" and the like ([`When::W3cC`]): the
/// permanent is the trigger's `extra`, so the ability still resolves (and copies it as it last was)
/// once it's gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cWhen {
    Enters(W3cWhich),
    Dies(W3cWhich),
    /// "Whenever a nontoken creature you control deals combat damage to a player".
    HitsAPlayer(W3cWhich),
    /// "When enchanted creature dies".
    AttachedDies(W3cWhich),
    /// "When you cast this spell while ...": checked as it's cast, not again as it resolves.
    YouCastThisWhile(W3cIf),
    /// "Whenever you cast [such a spell]": the spell is `extra`.
    YouCast(W3cCast),
    /// "Whenever you discard a creature card" (`yours` is ignored).
    YouDiscard(W3cWhich),
}

/// Which permanent. Each `true` must hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cWhich {
    /// "Another": not the source.
    pub other: bool,
    pub nontoken: bool,
    pub creature: bool,
    pub artifact: bool,
    pub legendary: bool,
    /// `Some(true)`: you control it; `Some(false)`: an opponent does.
    pub yours: Option<bool>,
    pub subtype: Option<&'static str>,
}

impl W3cWhich {
    /// Any creature.
    pub const CREATURE: W3cWhich = W3cWhich {
        other: false,
        nontoken: false,
        creature: true,
        artifact: false,
        legendary: false,
        yours: None,
        subtype: None,
    };
    /// "Another nontoken creature you control".
    pub const YOUR_OTHER_NONTOKEN_CREATURE: W3cWhich = W3cWhich {
        other: true,
        nontoken: true,
        yours: Some(true),
        ..W3cWhich::CREATURE
    };
}

/// An ability's condition ([`Condition::W3cC`]), checked as it triggers and as it resolves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cIf {
    /// "If it isn't a token."
    NotAToken,
    /// "If you don't control a planeswalker."
    NoPlaneswalker,
    /// "If you've cast a noncreature spell this turn."
    CastNoncreatureThisTurn,
    /// Its power is this or greater.
    PowerAtLeast(i32),
    PermanentCardsInYourGraveyard(u8),
    GainedLifeThisTurn,
    ControlCommander,
    ControlCreature,
}

/// The spell [`W3cCEffect::CopySpell`] copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cSpell {
    /// The source, by "when you cast this spell", as it was cast (it may have left the stack).
    This,
    /// The trigger's spell, while it's on the stack.
    Extra,
    Slot(u8),
}

/// How many times.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cTimes {
    N(u8),
    /// "For each time you've cast your commander from the command zone this game."
    CommanderCasts,
    /// The spell's X.
    X,
    /// Once, or twice if this spell was cast from a graveyard.
    TwiceFromGraveyard,
}

/// What [`W3cCEffect::CopyForEach`] copies the spell for: each one other than its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cEach {
    /// Creatures the spell's controller controls.
    CreatureItsControllerControls,
    PermanentOrPlayer,
}

/// The kinds of spell in a [`W3cCast`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cKind {
    Any,
    InstantOrSorcery,
    Creature,
}

/// The spells "whenever you cast ..." counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cCast {
    pub kind: W3cKind,
    /// With one of these subtypes; empty: any.
    pub subtypes: &'static [&'static str],
    /// Cast from there (your graveyard).
    pub from: Option<crate::game::Zone>,
    /// With {X} in its mana cost.
    pub has_x: bool,
    pub flying: bool,
    /// Its only target is this permanent.
    pub targets_only_this: bool,
    /// The first one that fits this turn.
    pub first: bool,
    /// Whoever casts it.
    pub anyone: bool,
    /// Cast by the player this is attached to.
    pub enchanted_player: bool,
    /// A card, not a copy of one.
    pub card: bool,
    pub nonlegendary: bool,
    /// An artifact, legendary or Saga spell (CR 700.6).
    pub historic: bool,
    /// It targets an artifact or land.
    pub targets_artifact_or_land: bool,
    /// Its mana value (X included) is this creature's power.
    pub mana_value_is_power: bool,
}

impl W3cCast {
    pub const fn of(kind: W3cKind) -> W3cCast {
        W3cCast {
            kind,
            subtypes: &[],
            from: None,
            has_x: false,
            flying: false,
            targets_only_this: false,
            first: false,
            anyone: false,
            enchanted_player: false,
            card: false,
            nonlegendary: false,
            historic: false,
            targets_artifact_or_land: false,
            mana_value_is_power: false,
        }
    }
}

/// Core lane H: which kinds of counters (CR 122.1) something means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHKinds {
    /// Counters of every kind.
    Any,
    /// The kind with this number in `Game::counter_kinds_on`.
    One(u8),
    /// A keyword counter (CR 122.1b).
    Keyword(Keywords),
}

impl W3cHKinds {
    pub const PLUS: W3cHKinds = W3cHKinds::One(0);
    pub const MINUS: W3cHKinds = W3cHKinds::One(1);
    pub const STUN: W3cHKinds = W3cHKinds::One(2);
    pub const QUEST: W3cHKinds = W3cHKinds::One(8);
    /// The card's own named kind (`Object::kind_counters`: charge, corpse, flood, ...).
    pub const OWN: W3cHKinds = W3cHKinds::One(9);
    pub const TIME: W3cHKinds = W3cHKinds::One(11);
    pub const SHIELD: W3cHKinds = W3cHKinds::One(12);
    pub const LOYALTY: W3cHKinds = W3cHKinds::One(13);
}

/// Core lane H: a group of permanents an effect names without targeting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHSet {
    /// Those a filter matches (its `other` leaves out the source).
    Filter(&'static Filter),
    /// Modified creatures you control (CR 700.9).
    YourModifiedCreatures,
    YourColorlessCreatures,
    /// Creatures you control with power equal to the {E} just paid.
    YourCreaturesWithPowerPaid,
    /// Your commanders that are creatures you control.
    YourCommanderCreatures,
    /// Creatures you control that didn't attack or enter this turn.
    YourCreaturesThatStayedBack,
}

/// Core lane H: where counters are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHFrom {
    Source,
    Slot(u8),
    Among(W3cHSet),
    /// What the source is attached to.
    Attached,
}

/// Core lane H: a number an effect or condition reads as it needs it. A permanent that has left the
/// battlefield counts as it last existed there (CR 608.2h).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHCount {
    OnSource(W3cHKinds),
    OnSlot(u8, W3cHKinds),
    /// On the object the trigger is about (`StackItem::extra`).
    OnEventObject(W3cHKinds),
    SourcePower,
    /// Your experience counters.
    Experience,
    /// Your energy counters.
    Energy,
    /// Rad counters "that player" has.
    RadOfThatPlayer,
    /// The spell's or ability's X.
    X,
    HalfXRoundedUp,
    /// The counters removed, moved or paid by this resolution's last such effect.
    Removed,
    /// The trigger's amount.
    EventAmount,
    /// How many permanents are in the set.
    Size(W3cHSet),
    CountersAmong(W3cHSet, W3cHKinds),
    ManaValueOfSlot(u8),
    /// The attacking creatures less the quest counters on the source.
    AttackersPastQuestCounters,
    /// 1 if a counter was put on the source this turn.
    CounterPutOnSourceThisTurn,
    CreaturesEnteredUnderYouThisTurn,
    /// Always this number.
    Fixed(i32),
    /// The slot's power, its last if it left the battlefield (CR 608.2h).
    PowerOfSlot(u8),
    /// 1 if the slot's permanent has this subtype.
    SlotHasSubtype(u8, &'static str),
    /// 1 if a held search (`SearchTo::LpPaHold`) found a card and an opponent controls more lands
    /// than you.
    FoundAndOpponentHasMoreLands,
    /// Suspended cards you own and other permanents you control with a time counter.
    SuspendedAndOtherTimed,
    /// 1 if you put a counter on a creature this turn.
    YouPutCounterOnCreatureThisTurn,
}

/// Core lane H's triggers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHWhen {
    /// "Whenever a [nontoken] creature [whose] controls with a [kind] counter on it dies", the
    /// source included. The creature is `StackItem::extra` (and a `triggering` first slot), the
    /// number of those counters the amount.
    CreatureDiesWith {
        whose: Controller,
        nontoken: bool,
        kinds: W3cHKinds,
    },
    /// "Whenever another permanent you control leaves the battlefield, if it had counters on it".
    AnotherPermanentYouControlLeavesWithCounters,
    /// "Whenever a creature you control with a [kind] counter on it attacks".
    YourCreatureWithAttacks(W3cHKinds),
    /// "Whenever an artifact creature you control attacks" ("that creature": a `triggering` slot).
    YourArtifactCreatureAttacks,
    /// "Whenever you put one or more +1/+1 counters on a creature you control"; the amount is how
    /// many, `StackItem::extra` the creature.
    YouPutPlusCountersOnYourCreature,
    /// "Whenever a creature you control with power N or less enters", the source included.
    YourCreatureEntersWithPowerAtMost(i32),
    /// "Whenever you put a counter on a creature you control. ... only once each turn."
    YouPutCounterOnYourCreatureOnceEachTurn,
    /// "When you remove the last [its own kind of] counter from this".
    YouRemoveLastOwnCounter,
}

/// Core lane H's effects ([`Effect::LaneW3cH`], game/w3c_h.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W3cHEffect {
    /// `e` with its amount (or X) the count as this resolves; nothing if that's zero.
    With { count: W3cHCount, e: &'static Effect },
    /// `e`, as many times as the count.
    Repeat { count: W3cHCount, e: &'static Effect },
    /// "If [count] is at least N, `then`. Otherwise, `otherwise`."
    If {
        count: W3cHCount,
        at_least: i32,
        then: &'static [Effect],
        otherwise: &'static [Effect],
    },
    /// "You may [then]", offered while the count is at least N; the effects after go on either way.
    May {
        count: W3cHCount,
        at_least: i32,
        then: &'static [Effect],
    },
    /// "You may pay N {E}. If you do, `then`."
    MayPayEnergy { n: W3cHCount, then: &'static [Effect] },
    /// "You may pay one or more {E}. If you do, `then`" (`W3cHCount::Removed`: how much).
    MayPayAnyEnergy { then: &'static [Effect] },
    /// Put `n` counters of one kind.
    Put { on: W3cHFrom, kind: W3cHKinds, n: i32 },
    /// "Put your choice of a ... counter on" it.
    PutChoice {
        on: W3cHFrom,
        kinds: &'static [W3cHKinds],
    },
    /// `n` +1/+1 counters on each permanent in the set; `untap`: then untap those.
    PutEach { set: W3cHSet, n: i32, untap: bool },
    /// Each permanent in the set gets +P/+T and gains the keywords until end of turn.
    PumpEach {
        set: W3cHSet,
        power: i32,
        toughness: i32,
        keywords: Keywords,
    },
    /// Remove all counters of these kinds. A player in the slot loses all of theirs.
    RemoveAll { from: W3cHFrom, kinds: W3cHKinds },
    /// Remove `n` counters, or up to `n`: you choose which.
    Remove {
        from: W3cHFrom,
        kinds: W3cHKinds,
        n: u8,
        up_to: bool,
    },
    /// "Remove a [kind] counter from each of any number of" the set.
    RemoveOneFromEachOfAny { set: W3cHSet, kinds: W3cHKinds },
    /// "Remove all but `keep` [kind] counters from" the source.
    RemoveAllBut { kinds: W3cHKinds, keep: i32 },
    /// "Move all counters from [slot] onto [slot]" (CR 122.5).
    MoveAll { from: u8, to: u8 },
    /// "Move any number of [kind] counters from [set] onto" the source.
    MoveAnyOntoSource { set: W3cHSet, kind: W3cHKinds },
    /// "Move a [kind] counter from" the source "onto" the slot, where that kind is numbered
    /// `becomes` (a loyalty counter on a noncreature artifact is its own named kind).
    MoveOneFromSource {
        kind: W3cHKinds,
        to: u8,
        becomes: W3cHKinds,
    },
    /// "Double the number of each kind of counter on" it.
    DoubleEachKind { on: W3cHFrom },
    /// "Double the number of each kind of counter you have."
    DoubleYourOwn,
    /// Create that many `def` tokens; `attacking`: tapped and attacking.
    Tokens {
        count: W3cHCount,
        def: usize,
        attacking: bool,
    },
    /// "That player loses the game" (CR 104.3e).
    ThatPlayerLoses,
    /// "The game is a draw" (CR 104.4a).
    GameIsDraw,
    /// "... at end of combat": the source's trigger number `n` then (CR 603.7).
    AtEndOfCombat(usize),
    /// Put that many +1/+1 counters on one permanent of the set, which you choose.
    PutOnChosen { set: W3cHSet, count: W3cHCount },
    /// "Shuffle your hand and graveyard into your library, then draw `n` cards."
    ShuffleHandAndGraveyardThenDraw(u8),
    /// "Exile all tokens."
    ExileAllTokens,
    /// "Exile it with N time counters on it and it gains suspend" (CR 702.62), from the graveyard.
    ExileSourceSuspended(u8),
    /// The card a `SearchTo::LpPaHold` search found goes onto the battlefield tapped, or into your
    /// hand.
    PutFound { battlefield: bool },
}

/// Cards push 4, core lane p910's trigger events ([`When::W4cP910`]), fired in game/w4c_p910.rs. "That
/// player" is always `StackItem::about`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP910When {
    /// "Whenever a [what] creature (you control) attacks (one of your opponents / enchanted
    /// player)", once for each: the attacker is `extra`, and slot 0 if `triggering`; its defending
    /// player is `about`. `another`: not the source.
    Attacks {
        yours: bool,
        at: W4cP910At,
        what: W4cP910What,
        another: bool,
    },
    /// "Whenever (this creature or) a [what] creature you control attacks alone" (CR 506.5): the only
    /// creature declared, by any player.
    AttacksAlone { what: W4cP910What, or_this: bool },
    /// "Whenever you attack with N or more [what] creatures", "whenever one or more [what] creatures
    /// you control attack": once each combat.
    YouAttackWith {
        what: W4cP910What,
        at_least: u8,
        once_each_turn: bool,
    },
    /// "Whenever you attack while creatures you control have total power N or greater": checked only
    /// as attackers are declared (not an intervening "if").
    YouAttackWhileTotalPower(i32),
    /// "Whenever a player / an opponent attacks you (while you're the monarch)": once for each combat,
    /// about that player.
    PlayerAttacksYou { while_monarch: bool },
    /// "Whenever one or more of your opponents are attacked", by any player; of a Class at this level.
    OpponentsAttacked { level: u8 },
    /// "Whenever you attack enchanted player", about that player.
    YouAttackEnchantedPlayer,
    /// "Whenever equipped creature attacks or blocks": the creature is `extra`, and its zone-change
    /// count the amount.
    EquippedAttacksOrBlocks,
    /// "Whenever you sacrifice a creature" (`creature`) and/or a permanent with one of `subtypes`,
    /// as it last existed, once for each, the source itself included.
    YouSacrifice {
        creature: bool,
        subtypes: &'static [&'static str],
        once_each_turn: bool,
    },
    /// "Whenever an artifact an opponent controls is put into a graveyard from the battlefield"; of
    /// a Class at this level.
    OpponentArtifactDies { level: u8 },
    /// "Whenever one or more land cards are put into your graveyard from anywhere for the first time
    /// each turn".
    FirstLandsToYourGraveyardEachTurn,
    /// "Whenever you create one or more creature tokens".
    YouCreateCreatureTokens,
    /// "Whenever an opponent commits a crime" (CR 700.13), about them.
    OpponentCommitsCrime,
    /// "Whenever an opponent activates an ability of an artifact, creature, or land on the
    /// battlefield" (or, with `any_permanent`, of a permanent), "if it isn't a mana ability", about
    /// them.
    OpponentActivates {
        any_permanent: bool,
        once_each_turn: bool,
    },
    /// "Whenever this becomes the target of a spell an opponent controls": `extra` is the spell,
    /// `about` its controller, as in the next two.
    ThisTargetedByOpponentsSpell,
    /// "Whenever this becomes the target of a spell or ability an opponent controls".
    ThisTargetedByOpponent,
    /// "Whenever a [what] you control becomes the target of a spell or ability an opponent
    /// controls".
    YoursTargetedByOpponent(W4cP910What),
    /// Repartee: "Whenever you cast an instant or sorcery spell that targets a creature".
    YouCastSpellTargetingCreature,
    /// "Whenever you cast your first spell with {X} in its mana cost each turn", with X as the amount.
    YouCastFirstXSpellEachTurn,
    /// "Whenever an opponent casts a creature spell", about them.
    OpponentCastsCreatureSpell,
    /// "Whenever a player casts a spell" (its controller too), about them.
    PlayerCastsSpell,
    /// "{T}: Add ... When you next cast a spell with {X} in its mana cost this turn, ...": set up
    /// each time the source is tapped for mana, with X as the amount (Brass Infiniscope).
    NextXSpellAfterThisMana,
    /// "Whenever a creature you control fights": it's `extra`, and slot 0 if `triggering`.
    YourCreatureFights,
    /// "Whenever this Vehicle becomes crewed" (CR 702.122e).
    ThisBecomesCrewed,
    /// "Whenever one or more opponents each lose exactly 1 life", in one event.
    OpponentsLoseExactlyOneLife,
    /// "Whenever an opponent casts their first noncreature spell each turn", about them, with its mana
    /// value as the amount.
    OpponentCastsFirstNoncreature,
    /// "Whenever you cast an artifact or creature spell", once for one that's both.
    YouCastArtifactOrCreature,
    /// "Whenever you cast a spell with cascade", from the graveyard (Aurora Phoenix).
    YouCastCascadeFromGraveyard,
    /// "Whenever your commander enters or attacks", from the graveyard (Endless Ranks of HYDRA).
    YourCommanderFromGraveyard,
    /// "Whenever you discard a creature / land card", or with neither, "a noncreature, nonland card".
    YouDiscard { creature: bool, land: bool },
    /// "When the Nth +1/+1 counter is put on this".
    PlusCountersReach(i32),
    /// "When this card is put into your graveyard from your library".
    ThisMilled,
    /// Set up by another ability of the source (`W4cP910Effect::AtNextEndStep`); never triggers by
    /// itself.
    Delayed,
}

/// Whom [`W4cP910When::Attacks`]' creature attacks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP910At {
    /// Any player, planeswalker or battle.
    Anything,
    /// One of your opponents, not their planeswalkers or battles.
    YourOpponent,
    /// The player the source Aura enchants, likewise.
    EnchantedPlayer,
}

/// What a permanent must be for one of [`W4cP910When`]'s triggers, as it is at the event.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP910What {
    Any,
    Nontoken,
    Flying,
    /// CR 700.9.
    Modified,
    PowerAtMost(i32),
    /// WUBRG index.
    Color(u8),
    /// With a +1/+1 counter on it.
    PlusCounter,
    /// A creature with any of these subtypes.
    CreatureOf(&'static [&'static str]),
    /// A commander you control.
    Commander,
    CreatureOrPlaneswalker,
    /// "With a counter on it", of any kind.
    AnyCounter,
}

/// Cards push 4, core lane p910's intervening "if" conditions ([`Condition::W4cP910`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP910Condition {
    /// Formidable: "if creatures you control have total power N or greater".
    YourTotalPowerAtLeast(i32),
    /// Pack tactics: "if you attacked with creatures with total power N or greater this combat", their
    /// power as they were declared.
    AttackedWithTotalPowerAtLeast(i32),
}

/// Cards push 4, core lane p910's effects ([`Effect::LaneW4cP910`]), resolved in game/w4c_p910.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cP910Effect {
    /// Create a `def` token that's tapped and attacking; you choose the player, planeswalker or
    /// battle it attacks (CR 508.4; `Decision::LpPaReselectAttack`).
    TokenAttackingYourChoice {
        def: usize,
    },
    /// You may put a creature card with one of these subtypes from your hand onto the battlefield
    /// tapped and attacking (`Decision::CreatureFromHandAttacking`), what you choose, as above.
    MayPutFromHandAttackingYourChoice(&'static [&'static str]),
    /// The rest of those two: what each creature attacking from the `from`th on attacks.
    ChooseWhatNewAttackersAttack {
        from: u16,
    },
    /// Exile the top N cards of your library, choose one of them (`Decision::ChooseExiledToPlay`);
    /// until the end of your next turn, you may play it.
    ExileTopChooseOneUntilEndOfYourNextTurn(u8),
    /// The end of the last one.
    ChosenPlayableUntilEndOfYourNextTurn,
    /// Exile the top card of your library; until your next end step, you may play it.
    ExileTopPlayableUntilYourNextEndStep,
    /// The source deals damage to that player equal to the number of cards in their hand.
    DamageThatPlayerByTheirHand,
    /// Attach the source, an Aura, to that player.
    AttachThisToThatPlayer,
    /// Counter the spell or ability of `extra` unless its controller pays {N}
    /// (`Decision::PayOrCountered`).
    CounterItUnlessPays(u8),
    UntapYourModifiedCreatures,
    /// "If it's the first combat phase of the turn, there is an additional combat phase after this
    /// phase."
    AdditionalCombatIfFirst,
    /// At the beginning of the next end step, the source's trigger number `trigger`, with the
    /// creature in `extra` as its slot 0 (CR 603.7).
    AtNextEndStep {
        trigger: u8,
    },
    /// "It and [sub]s you control gain [keywords] until end of turn", "it" being `extra` with the
    /// amount as its zone-change count.
    ItAndYourSubtypeGain {
        sub: &'static str,
        keywords: Keywords,
    },
    /// The source explores (CR 701.44), as it last existed if it left (`Decision::May`).
    ThisExplores,
    /// The creature in the slot gets +X/+X until end of turn, X the cards in your hand.
    PumpSlotByYourHand(u8),
    EachPlayerCreates {
        def: usize,
    },
    CreateTappedToken {
        def: usize,
    },
    /// The Vehicle in the slot becomes an artifact creature until end of turn.
    SlotBecomesArtifactCreature(u8),
    /// The controller of `extra` gains life.
    ItsControllerGainsLife(i32),
    ThatPlayerLosesLife(i32),
    /// That player loses that much life.
    ThatPlayerLosesAmount,
    /// You may cast the card in the slot from your graveyard this turn, as usual otherwise (lane E's
    /// permission, game/w3c_e.rs).
    MayCastSlotThisTurn(u8),
    /// The player in slot 0 shuffles the cards in the other slots from their graveyard into their
    /// library (they shuffle even if there are none).
    ShufflesTargetsIntoLibrary,
    /// Put a stun counter on the permanent in the slot.
    StunCounter(u8),
    /// That player loses 1 life for each spell they've cast this turn.
    ThatPlayerLosesLifePerSpellCast,
    /// You gain life equal to half the amount, rounded down.
    GainHalfAmount,
    /// Investigate that many times (`def`: the Clue).
    InvestigateAmount {
        def: usize,
    },
    /// The source deals N damage to the player or planeswalker `extra` is attacking, or was attacking
    /// before it left combat.
    DamageWhatItAttacks(i32),
    /// The end of `ThisExplores`: the revealed card into the graveyard, which isn't milling it.
    ExploredToGraveyard,
}
/// Core lane mass (cards push 4): effects on everything that passes a list of tests
/// ([`Effect::LaneW4cMass`]), resolved in game/w4c_mass.rs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassEffect {
    /// Every permanent that passes `tests`, worked out once as this happens; then each of `acts` in
    /// order, on that same set, at the same time for all of it.
    All {
        who: W4cMassWho,
        tests: &'static [W4cMassTest],
        acts: &'static [W4cMassAct],
    },
    /// The source deals this much damage to each player.
    DamageEachPlayer(W4cMassNum),
    /// Cards from graveyards onto the battlefield under your control, together.
    Reanimate(W4cMassCards),
    /// Every card of your graveyard that passes `tests` goes to your hand.
    GraveyardToHand { tests: &'static [W4cMassTest] },
    /// You have no maximum hand size for the rest of the game.
    NoMaximumHandSize,
    /// "Until end of turn, whenever a [subtype] attacks": the source's trigger `trigger` (a
    /// `When::Never` one) for each such attacker, whoever controls it.
    WatchAttacks {
        subtypes: &'static [&'static str],
        trigger: usize,
    },
    /// "Choose a creature type" as this resolves (`Decision::ChooseCreatureType`), for
    /// `W4cMassTest::NotChosenType`.
    ChooseCreatureType,
    /// "The color of your choice" as this resolves (`Decision::ChooseColor`), for
    /// `W4cMassTest::ChosenColor`.
    ChooseColor,
    /// "Choose odd or even" (`Decision::LpPbAsk`, `LpPbWhy::W4cMassOddOrEven`), for
    /// `W4cMassTest::ChosenParity`.
    ChooseOddOrEven,
    /// Internal: the next owner orders the cards `W4cMassAct::LibraryBottom` put on the bottom of
    /// their library (`Decision::BottomOrder`).
    OrderTucked,
    /// Cascade for a spell with {X} in its mana cost.
    CascadeWithX,
}

/// Whose permanents a [`W4cMassEffect::All`] looks at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassWho {
    Everyone,
    You,
    /// Every opponent's.
    Opponents,
}

/// What a permanent or card is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassKind {
    /// A permanent card (for cards in a graveyard).
    Permanent,
    Creature,
    Planeswalker,
    Artifact,
    Enchantment,
    Land,
    BasicLand,
    Legendary,
    Subtype(&'static str),
    /// WUBRG, 0-4.
    Color(u8),
    Multicolored,
    AllColors,
    /// A creature with flying.
    Flier,
    /// A creature without flying.
    NonFlier,
    Token,
    Commander,
}

/// How a number compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassCmp {
    Less,
    AtMost,
    Equal,
    AtLeast,
    More,
}

/// A number in a mass effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassNum {
    N(i32),
    /// X, plus this much.
    XPlus(i32),
    /// The power of the target in this slot now; an illegal target gives none.
    SlotPower(u8),
    /// The mana value of the card revealed as a cost (`StackItem::extra`).
    RevealedManaValue,
    /// The cards in your hand.
    CardsInHand,
}

/// One test of a mass effect; a permanent or card must pass them all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassTest {
    /// It is at least one of these.
    OneOf(&'static [W4cMassKind]),
    /// It is none of these.
    NoneOf(&'static [W4cMassKind]),
    Power(W4cMassCmp, W4cMassNum),
    Toughness(W4cMassCmp, W4cMassNum),
    ManaValue(W4cMassCmp, W4cMassNum),
    /// "Other": not the source.
    NotSource,
    /// "Other": not the creature `Effect::Reanimate` of this slot put onto the battlefield. Passes
    /// nothing if that creature isn't there.
    NotReturned(u8),
    /// It didn't enter this turn.
    NotEnteredThisTurn,
    /// The target in this slot, or a permanent with the same name.
    NamedLikeSlot(u8),
    /// It has the color chosen by `W4cMassEffect::ChooseColor`.
    ChosenColor,
    /// It isn't of the type chosen by `W4cMassEffect::ChooseCreatureType`.
    NotChosenType,
    /// Its mana value is odd or even, as chosen by `W4cMassEffect::ChooseOddOrEven`.
    ChosenParity,
}

/// What a [`W4cMassEffect::All`] does to the permanents it affects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum W4cMassAct {
    Destroy,
    /// "They can't be regenerated."
    DestroyNoRegeneration,
    Exile,
    /// Until the source leaves the battlefield.
    ExileUntilSourceLeaves,
    /// To its owner's hand.
    ReturnToHand,
    /// On the bottom of its owner's library, each owner ordering their own.
    LibraryBottom,
    /// The source deals this much damage to each.
    Damage(W4cMassNum),
    /// Each deals damage equal to its power to itself.
    DamageItselfByPower,
    /// The creature `Effect::Reanimate` of this slot put onto the battlefield deals damage equal to
    /// its power to each.
    DamageByReturned(u8),
    /// +power/+toughness until end of turn.
    Pump(i32, i32),
    /// Haste until end of turn.
    Haste,
    Tap,
    Untap,
    /// One stun counter on each.
    StunCounter,
    GainControlUntilEot,
    /// For good.
    GainControl,
    /// Until end of turn.
    LoseAbilities,
}

/// The cards a [`W4cMassEffect::Reanimate`] puts onto the battlefield, and how they enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W4cMassCards {
    /// Every graveyard, not only yours.
    pub all_graveyards: bool,
    pub tests: &'static [W4cMassTest],
    pub tapped: bool,
    /// They gain haste until end of turn.
    pub haste: bool,
    /// They're black Zombies in addition to their other colors and types.
    pub black_zombies: bool,
}
