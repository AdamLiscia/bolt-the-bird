//! Card definitions: the printed characteristics an engine needs (CR 200-209).

use crate::effect::{Ability, Condition, Static, Trigger};
use crate::mana::{ManaCost, ManaSource};

/// Keyword abilities as a bit set (CR 702). Only the evergreen combat keywords exist so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Keywords(u32);

macro_rules! keywords {
    ($($name:ident = $bit:expr, $text:expr;)*) => {
        impl Keywords {
            $(pub const $name: Keywords = Keywords(1 << $bit);)*

            /// Every keyword the engine implements, with its rules-text name.
            pub const ALL: &'static [(Keywords, &'static str)] = &[$((Keywords::$name, $text)),*];
        }
    };
}

keywords! {
    FLYING = 0, "Flying";
    REACH = 1, "Reach";
    FIRST_STRIKE = 2, "First strike";
    DOUBLE_STRIKE = 3, "Double strike";
    DEATHTOUCH = 4, "Deathtouch";
    LIFELINK = 5, "Lifelink";
    TRAMPLE = 6, "Trample";
    VIGILANCE = 7, "Vigilance";
    HASTE = 8, "Haste";
    MENACE = 9, "Menace";
    DEFENDER = 10, "Defender";
    INDESTRUCTIBLE = 11, "Indestructible";
    HEXPROOF = 12, "Hexproof";
    FLASH = 13, "Flash";
    UNBLOCKABLE = 14, "Can't be blocked";
    CANT_BLOCK = 15, "Can't block";
    ISLANDWALK = 16, "Islandwalk";
    SHROUD = 17, "Shroud";
    FORESTWALK = 18, "Forestwalk";
    FEAR = 19, "Fear";
    INTIMIDATE = 20, "Intimidate";
    SHADOW = 21, "Shadow";
    SWAMPWALK = 22, "Swampwalk";
    UNDYING = 23, "Undying";
}

impl Keywords {
    pub const NONE: Keywords = Keywords(0);

    pub fn has(self, k: Keywords) -> bool {
        self.0 & k.0 == k.0
    }

    pub fn with(self, k: Keywords) -> Keywords {
        Keywords(self.0 | k.0)
    }

    /// Looks up a keyword by its rules-text name, ignoring case.
    pub fn named(name: &str) -> Option<Keywords> {
        Keywords::ALL
            .iter()
            .find(|(_, n)| n.eq_ignore_ascii_case(name))
            .map(|&(k, _)| k)
    }
}

/// What a permanent becomes at a stage: its creature subtypes, base power and toughness, and
/// keywords gained (kept at later stages).
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub subtypes: &'static [&'static str],
    pub base_pt: Option<(i32, i32)>,
    pub keywords: Keywords,
}

/// Card types and supertypes (CR 205).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Types {
    pub land: bool,
    pub creature: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub instant: bool,
    pub sorcery: bool,
    pub planeswalker: bool,
    pub legendary: bool,
    pub basic: bool,
    /// The snow supertype (CR 205.4g): its mana is {S} when spent.
    pub snow: bool,
    /// The battle card type (CR 310).
    pub battle: bool,
}

impl Types {
    /// Parses the part of a type line before the em dash, e.g. `Legendary Creature`.
    pub fn parse(type_line: &str) -> Types {
        let main = type_line.split('—').next().unwrap_or("");
        let mut t = Types::default();
        for word in main.split_whitespace() {
            match word {
                "Land" => t.land = true,
                "Creature" => t.creature = true,
                "Artifact" => t.artifact = true,
                "Enchantment" => t.enchantment = true,
                "Instant" => t.instant = true,
                "Sorcery" => t.sorcery = true,
                "Planeswalker" => t.planeswalker = true,
                "Legendary" => t.legendary = true,
                "Basic" => t.basic = true,
                "Snow" => t.snow = true,
                "Battle" => t.battle = true,
                _ => {}
            }
        }
        t
    }

    /// A permanent card enters the battlefield when it resolves (CR 110.4).
    pub fn is_permanent(&self) -> bool {
        !(self.instant || self.sorcery)
    }
}

/// An additional cost to cast a spell (CR 601.2b, 601.2h).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExtraCost {
    SacrificeCreature,
    /// Discard a card other than the spell.
    Discard,
    /// Sacrifice a creature, or pay this mana instead.
    SacrificeCreatureOrPay(ManaCost),
    /// Sacrifice an artifact or creature (Deadly Dispute).
    SacrificeArtifactOrCreature,
    /// Sacrifice a land (Harrow); cast with `Action::CastWith` naming it. It may tap for the
    /// spell's mana first.
    SacrificeLand,
    /// Sacrifice a creature of this color (WUBRG index) (Natural Order: green); cast with
    /// `Action::CastWith` naming it.
    SacrificeCreatureOfColor(u8),
    /// "As an additional cost to cast this spell, forage or pay [mana]." (Feed the Cycle): cast
    /// with `Action::Cast` paying the mana, or `Action::CastWith` naming a Food to sacrifice or a
    /// card in your graveyard (it and two more, the engine's picks, are exiled).
    ForageOrPay(ManaCost),
    /// "As an additional cost to cast this spell, reveal a colorless creature card from your hand."
    /// (Titan's Presence): cast with `Action::CastWith` naming it; it stays in your hand, and is the
    /// spell's `extra`.
    RevealColorlessCreature,
    /// Casualty N (CR 702.153): "As you cast this spell, you may sacrifice a creature with power N
    /// or greater." Cast with `Action::Cast` (none) or `Action::CastWith` naming it (it's the
    /// spell's `extra`); `Effect::CopySourceSpellIfCasualty` makes the copy.
    Casualty(u8),
    /// "As an additional cost to cast this spell, blight N or pay [mana]." (Bogslither's Embrace:
    /// 1, {3}; Wild Unraveling: 2, {1}): `Action::Cast` pays the mana, `Action::CastWith` names a
    /// creature you control to put N -1/-1 counters on (to blight N).
    BlightOrPay(u8, ManaCost),
    /// "As an additional cost to cast this spell, discard a card or pay N life." (Bitter Triumph:
    /// 3): `Action::Cast` pays the life (with at least that much), `Action::CastWith` names the card
    /// to discard.
    DiscardOrPayLife(i32),
    /// "As an additional cost to cast this spell, sacrifice an artifact or discard a card." (Demand
    /// Answers): `Action::CastWith` names an artifact you control or a card in your hand.
    SacrificeArtifactOrDiscard,
    /// "As an additional cost to cast this spell, discard N cards." (Cathartic Reunion: 2; Sazacap's
    /// Brew: 1, with its gift): `Action::Cast` (or `CastKicked`, a gift promised), then the player
    /// picks the cards with `Decision::DiscardCardsForCost` before it's cast.
    DiscardCards(u8),
    /// Sacrifice a creature or enchantment (Vile Mutilator); cast with `Action::CastWith` naming it.
    SacrificeCreatureOrEnchantment,
    /// "As an additional cost to cast this spell, tap an untapped [subtype] you control." (New
    /// Blood: Vampire; lane JN, game/lp_jn.rs): cast with `Action::CastWith` naming it; it's tapped
    /// as the cost is paid and can't also tap for the spell's mana.
    TapUntappedSubtype(&'static str),
    /// "As an additional cost to cast this spell, behold an Elf and exile it." (Champions of the
    /// Perfect; lane PA, game/lp_pa.rs): cast with `Action::CastWith` naming a [subtype] you
    /// control or a [subtype] card in your hand (behold); it is exiled as the cost is
    /// paid and remembered for "return the exiled card".
    LpPaBeholdAndExile(&'static str),
    /// pool-grow round 4 (Dragon's Fire): "As an additional cost to cast this spell, you may reveal a
    /// [subtype] card from your hand or choose a [subtype] you control." Cast plainly, or with
    /// `Action::CastWith` naming it (the named object as the spell's `extra`).
    LpPaMayBehold(&'static str),
    /// Lane PA: "As an additional cost to cast this spell, sacrifice an artifact." on an {X} spell
    /// (Reshape): `Action::CastX` names X, then the artifact is picked with
    /// `Decision::PayWithObjects` (`ObjectsCost::LpPaSacrificeForX`) before it's cast.
    LpPaSacrificeArtifactX,
    /// Lane PA: "Kicker—Sacrifice a creature." (Primal Growth): `Action::Cast` unkicked, or
    /// `Action::CastWith` naming the creature, which casts it kicked (CR 702.33a).
    LpPaKickerSacrificeCreature,
    /// Lane PA: bargain (CR 702.166): "You may sacrifice an artifact, enchantment, or token as you
    /// cast this spell." `Action::Cast` doesn't, `Action::CastWith` names the permanent (the
    /// spell's `extra`: bargained).
    LpPaBargain,
    /// Pool-grow round 8 (lane PD): "As an additional cost to cast this spell, sacrifice a
    /// creature or discard a card." (Bone Shards), paid as `SacrificeArtifactOrDiscard` is.
    GrPdSacrificeCreatureOrDiscard,
    /// Pool-grow round 12 (lane PD): "Kicker—Tap an untapped Vampire you control." (Blood
    /// Tribute): `Action::CastWith` names the Vampire, tapped as the spell is cast; kicked.
    GrPdKickerTapVampire,
}

/// "This spell costs {N} less to cast if ..." (CR 601.2f).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reduction {
    /// ... you control a permanent with this subtype.
    IfYouControl(String, u8),
    /// ... it targets a tapped creature.
    IfTargetsTapped(u8),
    /// ... {1} less for each permanent you control with this subtype (affinity).
    PerYouControl(&'static str),
    /// ... {1} less for each instant and sorcery card in your graveyard.
    PerInstantSorceryInGraveyard,
    /// ... {X} less, X the total power of creatures you control.
    TotalPowerOfYourCreatures,
    /// ... {1} less for each attacking creature you control.
    PerAttackingCreature,
    /// ... {n} less if you've cast another spell this turn.
    IfCastAnotherSpell(u8),
    /// ... {1} less for each attacking creature, anyone's (Static Snare).
    PerAnyAttackingCreature,
    /// ... {1} less for each creature you control (affinity for creatures).
    PerCreatureYouControl,
    /// ... {n} MORE if it targets a permanent with this subtype (Dragon's Prey).
    MoreIfTargetsSubtype(&'static str, u8),
    /// ... {1} less for each creature you control with power N or greater (Spectral Denial).
    PerCreatureYouControlPowerAtLeast(i32),
    /// ... {1} less for each creature on the battlefield (Blasphemous Act).
    PerCreatureOnBattlefield,
    /// ... {1} less for each token you control (affinity for tokens).
    PerTokenYouControl,
    /// ... {1} less for each creature that attacked this turn (Rowdy Research).
    PerCreatureAttackedThisTurn,
    /// Delirium: ... {n} less with four or more card types among cards in your graveyard.
    Delirium(u8),
    /// ... {X} less, X the greatest power among creatures you control (The Great Henge).
    GreatestPowerAmongYourCreatures,
    /// ... {X} less, X the greatest number of artifacts an opponent controls (Cavern-Hoard Dragon).
    GreatestArtifactsAnOpponentControls,
    /// ... {n} less (the second number) if an opponent has at least this many cards (the first) in
    /// their graveyard (Into the Story: seven, {3}).
    IfOpponentGraveyardAtLeast(u8, u8),
    /// {X} less, X the noncombat damage dealt to your opponents this turn (Chandra's Incinerator).
    NoncombatDamageToOpponentsThisTurn,
    /// {1} less for each creature card in your graveyard (Karador, Ghost Chieftain).
    PerCreatureCardInYourGraveyard,
    /// Affinity for artifacts (CR 702.41): {1} less for each artifact you control (Emry, Lurker of
    /// the Loch).
    PerArtifactYouControl,
    /// {n} less if it targets a spell or ability that targets a creature you control with power
    /// `power` or greater (Not of This World: 7, {7}).
    IfTargetsItemTargetingYourCreaturePowerAtLeast(i32, u8),
    /// "This spell costs {N} less to cast if an opponent controls a [color] permanent." (Oakhame
    /// Adversary: green (WUBRG 4), 2)
    IfOpponentControlsColor(u8, u8),
    /// Lane W: "This spell costs {N} less to cast if an opponent controls no basic lands." (Hagra
    /// Mauling: 1)
    IfOpponentControlsNoBasicLand(u8),
    /// pool-grow round 4 (Scion of Draco): domain, {N} less for each basic land type among lands you
    /// control.
    LpPaDomain(u8),
    /// Lane F: "This spell costs {X} less to cast, where X is the total mana value of historic
    /// permanents you control." (Excalibur, Sword of Eden; artifacts, legendaries and Sagas)
    LpFHistoricManaValue,
    /// Lane GU: affinity for artifact creatures (CR 702.41a): {1} less for each artifact creature
    /// you control (Urza, Chief Artificer).
    LpGuPerArtifactCreatureYouControl,
    /// Lane PA: "{1} less to cast for each card type among cards in your graveyard." (Emrakul, the
    /// Promised End)
    PaPerCardTypeInYourGraveyard,
    /// Lane PD: "{1} less to cast for each creature in your party." (CR 700.8; Coveted Prize,
    /// Thwart the Grave)
    LpPdPerPartyMember,
    /// Lane PD: "This spell costs {N} less to cast if a creature is attacking you." (Heroic Return)
    LpPdIfCreatureAttackingYou(u8),
    /// pool-grow round 10 (Mystical Dispute): `n` less if it targets a blue spell.
    LpPaIfTargetsBlueSpell(u8),
}

/// An activated ability: "[cost]: [effect]" (CR 602).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Activated {
    pub mana: ManaCost,
    /// {T} in the cost.
    pub tap: bool,
    /// "Sacrifice this ..." in the cost.
    pub sacrifice_self: bool,
    /// "Sacrifice another creature" in the cost.
    pub sacrifice_other_creature: bool,
    /// "Activate only as a sorcery."
    pub sorcery: bool,
    /// Activated from the graveyard ("Return this card from your graveyard ...").
    pub from_graveyard: bool,
    /// Remove this many incubation counters from the source as a cost.
    pub remove_incubation: i32,
    /// "Pay N life" in the cost (fetch lands).
    pub life: i32,
    /// "Activate only once."
    pub once: bool,
    /// Exhaust (CR 702.177a): "Exhaust — [cost]: [effect]" means "[cost]: [effect]. Activate this
    /// ability only once." Each exhaust ability counts on its own (reminder text: "Activate each
    /// exhaust ability only once"), per object: a permanent that leaves and returns is a new object
    /// (CR 400.7). Lane PD (game/lp_pd.rs).
    pub exhaust: bool,
    /// "Tap N untapped [subtype] you control" (other than the source) as a cost.
    pub tap_untapped: Option<(&'static str, u8)>,
    /// Tap the creature this is attached to as part of the cost (Fishing Pole).
    pub tap_attached: bool,
    /// "Exile this card from your graveyard" in the cost (renew).
    pub exile_self: bool,
    pub ability: Ability,
    /// "Sacrifice a token" in the cost.
    pub sacrifice_token: bool,
    /// "Exile a creature card from your graveyard" in the cost.
    pub exile_creature_card: bool,
    /// An Aura's ability its enchanted creature has ("Enchanted creature has \"{5}: Untap this
    /// creature.\""): activated by that creature's controller, with the creature in `extra`.
    pub granted_to_attached: bool,
    /// "Sacrifice a creature you control with mana value X other than this": activated as
    /// `ActivateX` with that victim and X its mana value plus 1, the mana value its target needs
    /// (Sidisi; see `Filter::mana_value_is_x`).
    pub sacrifice_mv_x: bool,
    /// "Discard your hand" in the cost.
    pub discard_hand: bool,
    /// "Pay X life" in the cost of an ability with {X} (Krumar Initiate).
    pub life_x: bool,
    /// "Activate only during your turn."
    pub your_turn_only: bool,
    /// "Activate only if a card left your graveyard this turn."
    pub if_card_left_graveyard: bool,
    /// "This ability costs {1} less to activate for each color of the creature it targets."
    pub less_per_target_color: bool,
    /// "Tap X untapped tokens you control" in the cost (activated with `Action::ActivateX`).
    pub tap_x_untapped_tokens: bool,
    /// Activated from your hand, discarding this card as a cost (cycling: "{cost}, Discard this
    /// card: Draw a card.").
    pub from_hand_discard: bool,
    /// The stack item's amount is the sacrificed creature's power (Greater Good).
    pub amount_from_victim_power: bool,
    /// "Sacrifice a [subtype]" in the cost (Siege-Gang Commander: "Sacrifice a Goblin"); the source
    /// itself counts if it has the subtype. Activated with `Action::ActivateWith`.
    pub sacrifice_subtype: Option<&'static str>,
    /// "Sacrifice a creature" in the cost: any creature you control, this one included.
    pub sacrifice_creature: bool,
    /// "Activate only if you created a token this turn."
    pub if_created_token_this_turn: bool,
    /// "Activate only once each turn."
    pub once_each_turn: bool,
    /// Remove this many of the source's own kind of counters as a cost (Hoofprints of the Stag).
    pub remove_kind_counters: i32,
    /// With `sacrifice_subtype`: "Sacrifice another [subtype]" (not the source; Koma).
    pub sacrifice_another: bool,
    /// "Activate only if you control N or more permanents." (Temple of Cultivation)
    pub min_permanents: u8,
    /// Crew N (CR 702.122): tap any number of other untapped creatures you control with total power
    /// N or more (`Action::ActivateWith` names the first; `Decision::CrewTap` picks the rest when it
    /// isn't enough alone).
    pub crew: u8,
    /// Only while it's a copy that keeps its own abilities (Sakashima the Impostor's "{2}{U}{U}:
    /// Return ..."): the printed card itself doesn't have it.
    pub copy_only: bool,
    /// "Activate only if it's not your turn." (Ghost Town)
    pub not_your_turn_only: bool,
    /// "This ability costs {1} less to activate for each legendary creature you control." (Otawara)
    pub less_per_legendary_creature: bool,
    /// "Activate only if there are four or more card types among cards in your graveyard."
    /// (delirium)
    pub needs_delirium: bool,
    /// "Activate only if an opponent controls N or more lands." (Tectonic Edge)
    pub opponent_min_lands: u8,
    /// "Discard a creature card" in the cost: activated with `Action::ActivateWith`, that card the
    /// victim (Fauna Shaman).
    pub discard_creature_card: bool,
    /// "Put a -1/-1 counter on this creature" in the cost (Devoted Druid).
    pub minus_counter_cost: bool,
    /// "Discard a card" in the cost: activated as `ActivateWith` naming the card (Yawgmoth).
    pub discard_cost: bool,
    /// "Discard a card" in the cost: activated with `Action::ActivateWith`, that card the victim.
    pub discard_any_card: bool,
    /// "Sacrifice two other creatures" in the cost: the victim, then the engine sacrifices another
    /// (the one with the least power) (Zopandrel).
    pub sacrifice_two_others: bool,
    /// Phyrexian pips in `mana` by color: each is paid with 2 life when the mana can't be (the
    /// engine's choice: mana first).
    pub phyrexian: [u8; 5],
    /// The sacrificed creature is kept as the stack entry's `extra` (Birthing Pod).
    pub victim_in_extra: bool,
    /// "Sacrifice two other artifacts and/or creatures" in the cost (Mondrak): the first named by
    /// `ActivateWith`, the second the engine's choice (a token, else the lowest mana value).
    pub sacrifice_two_artifacts_or_creatures: bool,
    /// With `sacrifice_subtype`: sacrifice this many of them ("Sacrifice four Foods"): the victim, then
    /// the engine picks the rest; 0 or 1: one.
    pub sacrifice_subtype_count: u8,
    /// "Tap an untapped legendary creature you control" in the cost (Dungeon Descent); the engine
    /// picks which (the first such creature).
    pub tap_untapped_legendary: bool,
    /// {Q} in a granted ability of the creature this is attached to (Umbral Mantle: "Equipped
    /// creature has '{3}, {Q}: ...'"): the creature must be tapped and able to use {Q} (CR
    /// 302.6), and untaps as the cost.
    pub untap_attached: bool,
    /// "Return a land you control to its owner's hand" in the cost (Meloku): activated with
    /// `Action::ActivateWith`, that land the victim. It may tap for the ability's mana first.
    pub return_land: bool,
    /// "Discard a land card" in the cost (Trade Routes): activated with `Action::ActivateWith`,
    /// that card the victim.
    pub discard_land_card: bool,
    /// "Sacrifice a land" in the cost (Sylvan Safekeeper): activated with `Action::ActivateWith`,
    /// that land the victim.
    pub sacrifice_land: bool,
    /// Threshold: "Activate only if there are seven or more cards in your graveyard." (Barbarian Ring)
    pub needs_threshold: bool,
    /// "Activate only if you attacked with N or more creatures this turn." (Minas Tirith: 2)
    pub min_attackers_this_turn: u8,
    /// "Sacrifice X [subtype]s" in the cost (Chatterfang: Squirrels): `Action::ActivateX`, X up to
    /// how many you control; the engine picks which (tokens first, then the lowest mana value,
    /// the source last).
    pub sacrifice_x_of_subtype: Option<&'static str>,
    /// pool-grow: "Sacrifice X artifacts" in the cost, X at least 1 (Ruthless Technomancer):
    /// `Action::ActivateX`, then the player picks the artifacts
    /// (`Decision::GrowSacrificeArtifactsForCost`) before the ability is activated.
    pub grow_sacrifice_x_artifacts: bool,
    /// "Forage" in the cost (Camellia): exile three cards from your graveyard or sacrifice a Food.
    /// The engine picks: a Food if you have one, else three graveyard cards (as for delve).
    pub forage: bool,
    /// A Class's level-up ("{1}{R}: Level 2", CR 716.2): activatable only at the level before this
    /// one (and as a sorcery, `sorcery`); its effect is `Effect::ClassLevelUp`.
    pub level_up_to: u8,
    /// Activatable only while its Class is at this level or higher (0: always).
    pub min_class_level: u8,
    /// "Activate only if you control N or more artifacts." (Metallurgic Summonings: 6)
    pub min_artifacts: u8,
    /// Plot (CR 702.170): activated from your hand at sorcery speed; as the cost the card is exiled,
    /// plotted. On a later turn its owner may cast it from exile as a sorcery without paying its
    /// mana cost (`Object::plotted`).
    pub plot: bool,
    /// "Sacrifice N nonland permanents" in the cost (Bolas's Citadel: 10): the engine picks which
    /// (tokens first, then the lowest mana value, the source last).
    pub sacrifice_nonland_n: u8,
    /// Foretell's "During your turn, you may pay {2} and exile this card from your hand": an
    /// ability of the card in your hand (with `your_turn_only`); it's cast later for
    /// `ManaExt::foretell`. (A special action in the rules, CR 702.143a; here it uses the stack.)
    pub foretell: bool,
    /// Forecast (CR 702.57): "[cost], Reveal this card from your hand: [effect]. (Activate only
    /// during your upkeep and only once each turn.)" The card stays in your hand; set
    /// `once_each_turn` too.
    pub forecast: bool,
    /// "Pay life equal to the number of colors in your commanders' color identity" in the cost
    /// (War Room).
    pub life_per_commander_color: bool,
    /// "Sacrifice an artifact" in the cost: any artifact you control, kept out of the mana payment
    /// (Goblin Engineer). Activated with `Action::ActivateWith`.
    pub sacrifice_artifact: bool,
    /// "Exile a creature you control" in the cost (Food Chain): one `Action::ActivateWith` per
    /// creature you control; with `victim_in_extra` the effect sees the exiled card.
    pub exile_creature_you_control: bool,
    /// "Activate only during combat." (Najeela, the Blade-Blossom)
    pub only_during_combat: bool,
    /// "Sacrifice a [first] and a [second]" in the cost: two different permanents you control,
    /// one with each subtype (Jarad, Golgari Lich Lord: a Swamp and a Forest); the engine picks,
    /// keeping permanents that have both subtypes when it can.
    pub sacrifice_two_subtypes: Option<[&'static str; 2]>,
    /// Saddle N (CR 702.171): tap any number of other untapped creatures you control with total
    /// power N or more, as a sorcery: crew's cost (`Action::ActivateWith` names the first,
    /// `Decision::CrewTap` the rest). Scripted with `sorcery` and `victim_in_extra`;
    /// `Effect::BecomeSaddled` records the riders.
    pub saddle: u8,
    /// "Activate only if you've cast N or more instant and/or sorcery spells this turn." (Urabrask:
    /// 3), from `Game::instants_sorceries_cast`.
    pub min_instants_sorceries_this_turn: u8,
    /// "Activate only if an opponent has N or more cards in their graveyard." (Sheoldred // The
    /// True Scriptures: 8)
    pub opponent_min_graveyard: u8,
    /// "Remove N +1/+1 counters from this creature" in the cost (Walking Ballista: 1, Karlov of
    /// the Ghost Council: 6).
    pub remove_plus_counters: u8,
    /// The stack item's amount is the sacrificed creature's toughness (Miren, the Moaning Well).
    pub amount_from_victim_toughness: bool,
    /// "Remove N counters from among other artifacts, creatures, and planeswalkers you control" in
    /// the cost (Tekuthal, Inquiry Dominus: 3): the player picks each permanent
    /// (`Decision::RemoveCountersFromOthers`) before the ability is activated. Demo rule for the
    /// kind (until it's a Mode pick): the kind with the most counters on that permanent, never
    /// loyalty (or lore) while another kind is present (`Game::remove_any_counter`).
    pub remove_counters_from_others: u8,
    /// "Sacrifice an artifact or creature" in the cost (Ravenous Squirrel): one
    /// `Action::ActivateWith` per artifact or creature you control (the player's pick), kept out of
    /// the mana payment.
    pub sacrifice_artifact_or_creature: bool,
    /// Activated only while the card is in the command zone, by its owner (Derevi: "{1}{G}{W}{U}:
    /// Put Derevi onto the battlefield from the command zone.").
    pub from_command_zone: bool,
    /// Activated from your hand, exiling this card as a cost (Elvish Spirit Guide: "Exile this
    /// card from your hand: Add {G}.").
    pub from_hand_exile: bool,
    /// "Sacrifice N creatures" in the cost (Westvale Abbey: five): the player picks each one
    /// (`Decision::SacrificeCreaturesForCost`) before the ability is activated; they're
    /// sacrificed as it's activated, before its mana is paid.
    pub sacrifice_n_creatures: u8,
    /// "Remove N counters from this creature" in the cost (Glen Elendra Guardian: 1, Reaping Willow:
    /// 2): any kind; with more than one kind on it, `Game::remove_any_counter`'s demo rule picks (as
    /// Tekuthal's).
    pub remove_counters_self: u8,
    /// "Return a [subtype] you control to its owner's hand" in the cost (Quirion Ranger: a Forest;
    /// Wirewood Symbiote: an Elf): activated with `Action::ActivateWith`, that permanent the victim.
    pub return_own_subtype: Option<&'static str>,
    /// "Tap an untapped [permanent matching this filter] you control" in the cost, the player naming
    /// it: activated with `Action::ActivateWith`, that permanent the victim (Earthcraft, The Shire:
    /// a creature; Urza, Lord High Artificer: an artifact). Summoning sickness doesn't matter (it
    /// isn't the permanent's own {T}); it's tapped before the mana is paid, so it can't also tap for
    /// that mana. Matched with `Game::target_ok` (it isn't targeted, but your own permanents pass).
    pub tap_named_permanent: Option<crate::effect::Filter>,
    /// With `sacrifice_other_creature`: only a creature of this color (WUBRG index) (Ayara, First
    /// of Locthwain: "Sacrifice another black creature"), named via `Action::ActivateWith`.
    pub sacrifice_other_color: Option<u8>,
    /// With `tap_named_permanent`: how many to tap (The Cabbage Merchant: "Tap two untapped Foods you
    /// control"). The first is named with `Action::ActivateWith`, the rest one at a time with
    /// `Decision::TapNamedForCost`; 0 or 1: just the one. With `tap_named_includes_source`, the
    /// source itself may be one of them.
    pub tap_named_count: u8,
    /// With `tap_named_permanent`: the source itself may be one of the permanents tapped, when the
    /// card's text allows it (Heritage Druid: "Tap three untapped Elves you control"; Captivating
    /// Vampire). Default false: the source is excluded.
    pub tap_named_includes_source: bool,
    /// "Activate only if you have N or more cards in hand." (Jin-Gitaxias: 7)
    pub min_cards_in_hand: u8,
    /// "Activate only if you have exactly N cards in hand." (Magus of the Library: 7; 0: no limit)
    pub exact_cards_in_hand: u8,
    /// "Activate only if an opponent has N or more poison counters." (Glistening Sphere's
    /// corrupted: 3; 1v1, the opponent)
    pub opponent_min_poison: u8,
    /// Activatable only while the source has this many of its kind counters (`Object::kind_counters`)
    /// or more: a Spacecraft's "N+ |" station ability (Hearthhull, the Worldseed: 2).
    pub min_kind_counters: u8,
    /// With `sacrifice_creature`: only a creature of this color (WUBRG index) or an artifact
    /// creature (Soldevi Adnate: "Sacrifice a black or artifact creature").
    pub sacrifice_creature_color_or_artifact: Option<u8>,
    /// "Activate only if you control a creature with power N or greater." (Bonders' Enclave: 4)
    pub min_power_creature: u8,
    /// The discarded card's mana value is the ability's X, for a `mana_value_is_x` target
    /// (Kozilek, the Great Distortion: "Discard a card with mana value X: Counter target spell
    /// with mana value X."). Only discards with a legal target are offered.
    pub x_from_victim_mana_value: bool,
    /// "Blight N" in the cost (Dawnhand Dissident: 1, 2): N -1/-1 counters on a creature you control
    /// (the source too), the player naming it with `Action::ActivateWith`.
    pub blight: u8,
    /// Lane Q: "Remove a +1/+1 counter from a creature you control" in the cost (Ghave, Guru of
    /// Spores): any creature you control with one (the source too), the player naming it with
    /// `Action::ActivateWith`.
    pub lpq_remove_plus_counter_from_yours: bool,
    /// "Discard N cards" in the cost (Nezahal, Primal Tide: 3): `Action::ActivateWith` names the
    /// first card, `Decision::PayWithObjects` picks the rest (game/s16.rs).
    pub discard_cards: u8,
    /// "Exile a card from your graveyard" in the cost (Titans' Nest), the card named with
    /// `Action::ActivateWith`.
    pub exile_graveyard_card: bool,
    /// Lane J, formidable: "Activate only if creatures you control have total power N or greater."
    /// (Shaman of Forgotten Ways: 8; 0: no limit), see `Game::lpj_total_power`.
    pub lpj_min_total_power: u8,
    /// Lane A: "Activate only if ..." for a condition the fields above don't cover (Arch of
    /// Orazca: the city's blessing; Speaker of the Heavens: 7 life more than your starting life
    /// total; Endless Atlas: three lands with the same name), checked as `Game::condition_holds`.
    pub lpa_only_if: Option<crate::effect::Condition>,
    /// Lane A: "Put a [kind] counter on this artifact" in the cost (Mazemind Tome's page
    /// counters): one more of the source's kind counters (`Object::kind_counters`).
    pub lpa_add_kind_counter: bool,
    /// Lane PB: "This ability costs {1} less to activate for each [subtype] you control."
    /// (Sanctum of Tranquil Light: Shrines), generic mana only.
    pub lppb_less_per_subtype: Option<&'static str>,
    /// Temple of Power: "Activate only if red sources you controlled dealt `n` or more noncombat
    /// damage this turn" (0: no such condition).
    pub lppb_min_red_noncombat_damage: u8,
    /// "Discard a land card or [subtype] card" in the cost (Sanctum of Shattered Heights):
    /// activated with `Action::ActivateWith`, that card the victim.
    pub lppb_discard_land_or_subtype: Option<&'static str>,
    /// "Return this land to its owner's hand" in the cost (Maze's End), paid after {T}.
    pub lppb_return_self: bool,
    /// Lane V's activation restrictions and costs (game/lp_v.rs), all off by default.
    pub lp_v: LpVActivated,
    /// Lane CL, ninjutsu (CR 702.49): "[cost], Return an unblocked attacker you control to hand:
    /// Put this card onto the battlefield from your hand tapped and attacking." Activated from
    /// hand once blockers are declared, as `Action::ActivateWith` naming the attacker returned
    /// (the player's choice); see game/lp_cl.rs.
    pub lpcl_ninjutsu: bool,
    /// Cards push 4, core lane addcost: ninjutsu as `lpcl_ninjutsu`, but from the zone the ability
    /// says otherwise (`from_command_zone`; `LpPbExt::g13_from_hand` for the hand).
    pub w4c_ninjutsu: bool,
    /// Cards push 4, core lane addcost: "Sacrifice another enchantment" in the cost.
    pub w4c_sacrifice_enchantment: bool,
    /// Lane PA: "Put this creature on the bottom of its owner's library" in the cost (Timestream
    /// Navigator).
    pub lppa_bottom_self: bool,
    /// Lane PA: "Sacrifice up to N permanents" in the cost (Baba Lysaga: 3): `Action::Activate`
    /// sacrifices none, `Action::ActivateWith` names the first, `Decision::PayWithObjects` picks
    /// more (`Yes` when done). The resolving item's `amount` is the number of card types among them.
    pub lppa_sacrifice_up_to: u8,
    /// Lane PA: `sacrifice_n_creatures` counts other creatures only ("Sacrifice three other
    /// creatures": Elesh Norn).
    pub lppa_sacrifice_others: bool,
    /// Lane PA: "Sacrifice all lands you control" in the cost (Tomb of Urami), after the mana (so
    /// they may tap for it first).
    pub lppa_sacrifice_all_lands: bool,
    /// Lane PA: "This ability costs {1} more to activate for each card in your hand." (Loreseeker's
    /// Stone)
    pub lppa_more_per_card_in_hand: bool,
    /// pool-grow round 4 (Demon of Dark Schemes): "Pay {E}{E}{E}{E}" in the cost: this many energy
    /// counters (CR 122.1).
    pub lppa_energy: u8,
    /// pool-grow round 10 (Barrin, Master Wizard): with `sacrifice_artifact_or_creature`, "Sacrifice
    /// a permanent": any permanent you control.
    pub lppa_sacrifice_any_permanent: bool,
    /// Cards push 4, lane actcost: the unusual parts of its cost (game/w4c_actcost.rs).
    pub w4c_actcost: crate::game::w4c_actcost::W4cActcostCost,
    /// Cards push 4, lane actcost2: X, {Q} and boast in it (game/w4c_actcost2.rs).
    pub w4c_actcost2: crate::game::w4c_actcost::W4cActcost2Cost,
    /// Push 3 core lane D: "This ability costs {N} less to activate ..." (game/w3c_d.rs).
    pub w3c_d_less: Option<crate::game::w3c_d::W3cDAmount>,
    /// Core lane H: counters and energy in the cost (game/w3c_h.rs).
    pub w3c_h: W3cHCost,
    /// Core lane fromexile: "Put a card an opponent owns from exile into that player's graveyard" is
    /// part of the cost (game/w4c_fromexile.rs).
    pub w4c_fromexile_process: bool,
    /// Push 4 core, lane batch: "Activate only if an opponent was dealt combat damage by a [group]
    /// this turn." (Blitzball: a legendary creature; `Game::w4cbatch_may_activate`)
    pub w4c_batch_opponent_hit_by: Option<&'static crate::game::w4c_batch::W4cBatchGroup>,
    /// Push 4 core, lane P3: "Tap N untapped [subtype] you control" in the cost, this permanent
    /// included, the player choosing which (`Decision::W4cP3TapForCost`, game/w4c_p3.rs). Goes with
    /// `lpa_only_if: Condition::W4cP3UntappedSubtypeAtLeast`.
    pub w4c_p3_tap: Option<(&'static str, u8)>,
}

/// A loyalty ability's cost of −X (CR 606.4, 107.3): `loyalty_abilities` uses this as the cost,
/// and X is chosen as it's activated (`Decision::ChooseLoyaltyX`), up to the loyalty.
pub const LOYALTY_MINUS_X: i32 = i32::MIN;

/// The printed card. Shared by every copy; per-copy state lives on the game object.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardDef {
    pub name: String,
    pub cost: ManaCost,
    pub types: Types,
    pub subtypes: Vec<String>,
    pub power: i32,
    pub toughness: i32,
    pub keywords: Keywords,
    /// What the permanent taps for, if it is a mana source (lands, for now).
    pub mana: Option<ManaSource>,
    /// What an instant or sorcery does when it resolves.
    pub spell: Option<Ability>,
    /// A modal spell's modes ("Choose one —"); the mode is chosen as it's cast (CR 700.2).
    pub modes: Vec<Ability>,
    /// An Aura: cast with a target (its `spell` ability) and attached to it on entering (CR 303.4).
    pub aura: bool,
    /// Triggered abilities.
    pub triggers: Vec<Trigger>,
    /// Kicker cost (CR 702.33).
    pub kicker: Option<ManaCost>,
    /// A token, which ceases to exist outside the battlefield (CR 111.7, 704.5d).
    pub token: bool,
    pub activated: Vec<Activated>,
    /// A mana source that is sacrificed when used, like a Treasure.
    pub sac_for_mana: bool,
    pub extra_cost: Option<ExtraCost>,
    pub reduction: Option<Reduction>,
    /// Flashback cost (CR 702.34).
    pub flashback: Option<ManaCost>,
    pub statics: Vec<Static>,
    /// "This ... enters tapped."
    pub enters_tapped: bool,
    /// "This creature can't block."
    pub cant_block: bool,
    /// "This creature doesn't untap during your untap step."
    pub doesnt_untap: bool,
    /// "Instant and sorcery spells you cast cost {N} less to cast."
    pub spell_discount: u8,
    /// "The second spell you cast each turn costs {n} less to cast." (Highspire Bell-Ringer)
    pub second_spell_discount: u8,
    /// "{1}: Add {A}, {B}, or {C}. Activate only once each turn." (the Devotees): the colors.
    pub filter_mana: Option<[bool; 5]>,
    /// Harmonize (Tarkir: Dragonstorm): cast from the graveyard for `flashback` (the harmonize cost),
    /// optionally tapping an untapped creature you control to pay {X} less, X its power; then exile.
    pub harmonize: bool,
    /// The Omen half (Tarkir: Dragonstorm): cast instead as this instant or sorcery; it then shuffles
    /// into its owner's library.
    pub omen: Option<Omen>,
    /// A prepare card (Secrets of Strixhaven): `omen` holds its spell half, which is cast only as a
    /// copy while this permanent is prepared, never from hand (game/prepare.rs).
    pub prepare: Prepare,
    /// "You may cast sorcery spells and Dragon spells as though they had flash." (Whirlwing Stormbrood)
    pub flash_sorceries_and_dragons: bool,
    /// Doubling Season: tokens you'd create and counters you'd put on your permanents are doubled
    /// (CR 614.1a).
    pub doubles_tokens_and_counters: bool,
    /// Twinflame Tyrant: damage your sources would deal to an opponent or their permanents is
    /// doubled.
    pub doubles_damage_to_opponents: bool,
    /// Omniscience: you may cast spells from your hand without paying their mana costs.
    pub free_from_hand: bool,
    /// Protection from everything (CR 702.16j).
    pub protection_from_everything: bool,
    /// "If this would be put into a graveyard from anywhere, shuffle it into its owner's library
    /// instead."
    pub shuffle_instead_of_graveyard: bool,
    /// "Enters with N +1/+1 counters if ..." (a replacement effect, CR 614.1c).
    pub enters_counters: Option<(i32, Condition)>,
    /// Ward {cost} (CR 702.21).
    pub ward: Option<ManaCost>,
    /// "Attacks each combat if able" (CR 508.1d).
    pub must_attack: bool,
    /// "Can't be blocked by [subtype]".
    pub not_blocked_by: Option<&'static str>,
    /// "Creatures your opponents control enter tapped."
    pub opponents_creatures_enter_tapped: bool,
    /// "You can't lose the game and your opponents can't win the game."
    pub cant_lose: bool,
    /// "Ward—Pay N life."
    pub ward_life: Option<i32>,
    /// "This spell can't be countered."
    pub uncounterable: bool,
    /// "You have no maximum hand size."
    pub no_max_hand_size: bool,
    /// With kicker paid, this replaces `spell` (different targets).
    pub kicked_spell: Option<Ability>,
    /// "You may play an additional land on each of your turns."
    pub extra_land_drops: u8,
    /// Power and toughness each equal to the number of cards in opponents' graveyards.
    pub pt_opponents_graveyards: bool,
    /// "Hexproof from instants".
    pub hexproof_from_instants: bool,
    /// "You may pay {cost} rather than pay this spell's mana cost if there are N or more creatures
    /// on the battlefield."
    pub alt_cost: Option<(ManaCost, u8)>,
    /// "If this card is in your opening hand, you may begin the game with it on the battlefield."
    pub leyline: bool,
    /// "You may cast spells as though they had flash."
    pub grants_flash: bool,
    /// Colors, WUBRG (CR 105).
    pub colors: [bool; 5],
    /// "Enters with eight revival counters on it if you cast it."
    pub revival_on_cast: bool,
    /// "As this enters, choose a color", and "{T}: Add one mana of the chosen color".
    pub choose_color: bool,
    /// "As this enters, choose a creature type" (CR 614.12); also gives it a fellowship counter for
    /// each creature you control of that type (Banner of Kinship).
    pub choose_creature_type: bool,
    /// Vivid: one activation adds one mana of each color among permanents you control.
    pub vivid_mana: bool,
    /// Its mana can be spent only to cast spells with this subtype.
    pub mana_only_for_subtype: Option<&'static str>,
    /// "Each other [subtype] you control enters with an additional +1/+1 counter on it for each
    /// [subtype] you already control" (Giada).
    pub other_subtype_enter_bonus: Option<&'static str>,
    /// "You may cast this card from your graveyard by removing N counters from among creatures you
    /// control in addition to paying its other costs."
    pub graveyard_cast_remove_counters: u8,
    /// Its "{T}: Add one mana of any color" can pay only for creature spells of its chosen
    /// creature type or abilities of creature sources of that type (Secluded Courtyard). Its plain
    /// mana is in `mana`.
    pub any_color_for_chosen_type: bool,
    /// Muldrotha: during each of your turns, play a land and cast a permanent spell of each
    /// permanent type from your graveyard.
    pub graveyard_permanents: bool,
    /// Stages it can "become" (Kellan): stage `n` (1-based) uses `stages[n - 1]`.
    pub stages: Vec<Stage>,
    pub mana_of_chosen_color: bool,
    /// Its controller may play opponents' stashed cards from exile during their turn (Tinybones).
    pub stash_player: bool,
    /// "You have hexproof."
    pub player_hexproof: bool,
    /// "Prevent all noncombat damage that would be dealt to other creatures you control."
    pub prevent_noncombat_to_others: bool,
    /// "{T}: Add {C} for each [subtype] you control": the source makes this many of its mana.
    pub mana_per_subtype: Option<&'static str>,
    /// "This creature enters with X +1/+1 counters on it."
    pub enters_with_x_counters: bool,
    /// "+1/+1 for each creature card in your graveyard."
    pub pt_per_graveyard_creature: bool,
    /// Starting loyalty (CR 306.5b) and loyalty abilities as (cost, ability) (CR 606).
    pub loyalty: Option<i32>,
    pub loyalty_abilities: Vec<(i32, Ability)>,
    /// Behold a Dragon (Tarkir: Dragonstorm): choose a Dragon you control or reveal a Dragon card from
    /// your hand, as an optional additional cost. Cast with it, the spell is "kicked" (`kicked_spell`).
    pub behold: Behold,
    /// "Each <subtype> you control enters with an additional +1/+1 counter on it" (Dragonstorm Globe).
    pub subtype_enters_with_counter: Option<&'static str>,
    /// "This land enters tapped unless you control a [type] or a [type]."
    pub enters_tapped_unless: Option<[&'static str; 2]>,
    /// "Creatures with power less than this creature's power can't block it."
    pub not_blocked_by_lesser_power: bool,
    /// "Activated abilities of artifacts, creatures, and planeswalkers can't be activated."
    pub stops_activated_abilities: bool,
    /// "As this enters, choose [A] or [B]": a mode, 0 or 1, chosen as it resolves (the Sieges).
    pub enter_modes: bool,
    /// In this chosen mode: "If a creature attacking causes a triggered ability of a permanent you
    /// control to trigger, that ability triggers an additional time." (Windcrag Siege)
    pub attack_triggers_again_in_mode: Option<u8>,
    /// In this chosen mode: "You may play lands from your graveyard." (Glacierwood Siege)
    pub graveyard_lands_in_mode: Option<u8>,
    /// Its mana ability works only while you control a permanent with this subtype ("Activate only
    /// if you control a Dragon", Mox Jasper).
    pub mana_only_if_you_control: Option<&'static str>,
    /// "{T}: Add an amount of {G} equal to this creature's power" (one activation, that many mana).
    pub mana_equal_power: bool,
    /// "You may cast [subtype] spells without paying their mana costs" (Dracogenesis).
    pub free_subtype_spells: Option<&'static str>,
    /// "Enchanted creature doesn't untap during its controller's untap step."
    pub enchanted_doesnt_untap: bool,
    /// "Spend this mana only to cast a creature spell."
    pub mana_only_for_creatures: bool,
    /// Neriv: "If a creature you control that entered this turn would deal damage, it deals twice
    /// that much damage instead."
    pub doubles_damage_of_new_creatures: bool,
    /// "If one or more tokens would be created under your control, twice that many of those tokens
    /// are created instead." (tokens only, not counters)
    pub doubles_tokens: bool,
    /// "You may cast this card from your graveyard. If you do, it enters with a finality counter on
    /// it."
    pub cast_from_graveyard_finality: bool,
    /// "During your turn, spells you cast cost {1} less to cast for each creature you control with
    /// power 4 or greater." (Temur Battlecrier)
    pub your_turn_discount_per_big_creature: bool,
    /// Its mana ability also costs "Tap an untapped creature you control" (Dragonbroods' Relic). The
    /// payer taps an untapped creature that isn't itself a mana source.
    pub mana_taps_creature: bool,
    /// "{T}: Add one mana of any color. Spend this mana only to cast a Dragon spell or an Omen
    /// spell." Its plain mana is in `mana` (Maelstrom of the Spirit Dragon).
    pub any_color_for_dragon_or_omen: bool,
    /// "Your opponents can't cast spells during your turn." (Voice of Victory)
    pub opponents_cant_cast_your_turn: bool,
    /// "During your end step, Warrior tokens you control have 'This token can't be sacrificed.'"
    pub warrior_tokens_unsacrificeable_end_step: bool,
    /// "Creature spells you cast cost {N} less to cast." (The Sibsig Ceremony)
    pub creature_spell_discount: u8,
    /// Its color identity (CR 903.4), WUBRG: set from the rules text when the set loads.
    pub color_identity: [bool; 5],
    /// "{T}: Add one mana of any color in your commander's color identity." (no commander: no mana)
    pub mana_commander_identity: bool,
    /// "{T}: Add one mana of any color that a land an opponent controls could produce."
    pub mana_opponent_land_colors: bool,
    /// One activation of its mana ability makes this many mana (Sol Ring: 2); 0 means 1.
    pub mana_amount: u8,
    /// Bello: "During your turn, each non-Equipment artifact and non-Aura enchantment you control
    /// with mana value 4 or greater is a 4/4 Elemental creature in addition to its other types and
    /// has indestructible, haste, and \"Whenever this creature deals combat damage to a player, draw
    /// a card.\"" (its trigger number 0 is that draw)
    pub animates_big_noncreatures_your_turn: bool,
    /// "Equipped creature ... has hexproof from monocolored." (Dragonfire Blade)
    pub equipped_hexproof_from_monocolored: bool,
    /// "This land enters tapped unless you control N or more basic lands." (0: no such rule)
    pub enters_tapped_unless_basics: u8,
    /// "This land enters tapped unless you control N or fewer other lands."
    pub enters_tapped_unless_at_most_lands: Option<u8>,
    /// "Offspring {cost}": an optional additional cost (cast with `Action::CastKicked`); if paid,
    /// when it enters, create a 1/1 token copy of it.
    pub offspring: Option<ManaCost>,
    /// Zinnia: "Creature spells you cast gain offspring {cost} as you cast them."
    pub grants_offspring: Option<ManaCost>,
    /// Decayed (CR 702.147): it can't block; when it attacks, sacrifice it at end of combat.
    pub decayed: bool,
    /// "Ward—Discard a card." (Scavenger Regent)
    pub ward_discard: bool,
    /// "Spells you cast have delve." (Teval)
    pub spells_have_delve: bool,
    /// "You may have this creature enter as a copy of any creature on the battlefield."
    pub enter_as_copy: bool,
    /// A pain land: "{T}: Add [A] or [B]. This land deals 1 damage to you." ({C} is free).
    pub pain_colored: bool,
    /// The Thriving lands: "As it enters, choose a color other than {this}. {T}: Add {this} or one
    /// mana of the chosen color."
    pub thriving_color: Option<crate::Color>,
    /// Gratuitous Violence: "If a creature you control would deal damage to a permanent or player,
    /// it deals double that damage instead."
    pub doubles_your_creatures_damage: bool,
    /// "{cost}, {T}: Add [two mana]." (Signets, filter lands): the cost and the two mana it makes.
    pub paid_mana: Option<(ManaCost, [ManaSource; 2])>,
    /// The snarls: "As this land enters, you may reveal a [A] or [B] card from your hand. If you don't, it
    /// enters tapped." (revealed whenever there is one).
    pub enters_tapped_unless_reveal: Option<[&'static str; 2]>,
    /// "Power and toughness are each equal to the number of cards in your hand."
    pub pt_hand_size: bool,
    /// "Creatures you control with power or toughness 1 or less can't be blocked." (Tetsuko)
    pub small_creatures_unblockable: bool,
    /// Vanishing N (CR 702.63): enters with N time counters (the upkeep removal is a trigger).
    pub vanishing: u8,
    /// "Creature spells you cast with power 4 or greater cost {N} less to cast." (Goreclaw)
    pub big_creature_spell_discount: u8,
    /// "Each other non-[subtype] creature you control enters with an additional +1/+1 counter on
    /// it." (Grumgully: "Human")
    pub other_non_subtype_enters_with_counter: Option<&'static str>,
    /// "Each creature you control with a counter on it has \"{T}: Add {G}.\"" (Rishkar)
    pub counter_creatures_tap_for_green: bool,
    /// "Your maximum hand size is N." (0: the usual seven)
    pub max_hand_size: u8,
    /// "This creature enters with a number of +1/+1 counters on it equal to one plus the number of
    /// other creatures you control." (Boss's Chauffeur)
    pub enters_counters_one_plus_others: bool,
    /// Ascend (CR 702.131): with ten or more permanents, you get the city's blessing for the game.
    pub ascend: bool,
    /// "Each player may play an additional land on each of their turns." (Rites of Flourishing)
    pub extra_land_drop_each_player: bool,
    /// Its colored mana works only while you control a permanent with this subtype (Tainted Wood:
    /// "{T}: Add {B} or {G}. Activate only if you control a Swamp."); its {C} always works.
    pub colored_mana_only_if_you_control: Option<&'static str>,
    /// Its mana ability also deals this much damage to you each time it's activated (Ancient Tomb).
    pub mana_tap_damage: u8,
    /// Fiery Emancipation: damage a source you control would deal is tripled.
    pub triples_your_damage: bool,
    /// "Each spell you cast that's red or green costs {N} less to cast." (Goblin Anarchomancer)
    pub red_green_spell_discount: u8,
    /// "As this land enters, you may pay 2 life. If you don't, it enters tapped." (shock lands)
    pub shock_land: bool,
    /// "You may play lands from your graveyard."
    pub lands_from_graveyard: bool,
    /// "You may play lands from the top of your library."
    pub lands_from_top: bool,
    /// "You may cast spells with mana value N or greater from the top of your library." (Glarb: 4)
    pub top_spells_min_mana_value: Option<u32>,
    /// "You may cast [subtype] spells from the top of your library." (Traveling Chocobo: Bird)
    pub top_spells_subtype: Option<&'static str>,
    /// "If a [kind] entering causes a triggered ability of a permanent you control to trigger, that
    /// ability triggers an additional time."
    pub entering_triggers_again: Option<EntryDoubler>,
    /// "Untap all permanents you control during each other player's untap step." (Seedborn Muse)
    pub untaps_on_others_untap: bool,
    /// Power and toughness each equal to the number of lands you control.
    pub pt_lands: bool,
    /// The Theros gods: "As long as your devotion to [colors] is less than N, this isn't a creature."
    pub creature_unless_devotion: Option<([bool; 5], u8)>,
    /// Its mana ability also gains you this much life each time it's activated (The Great Henge).
    pub mana_tap_life: i32,
    /// Its mana can also be this color while you control a permanent with one of these subtypes (Thornspire Verge).
    pub extra_color_if_you_control: Option<(crate::Color, [&'static str; 2])>,
    /// "{T}: Add one mana of any type that a land you control could produce." (Reflecting Pool)
    pub mana_own_land_colors: bool,
    /// Power and toughness each equal to half the highest life total among your opponents, rounded up (Malignus).
    pub pt_half_highest_opponent_life: bool,
    /// "Damage that would be dealt by this creature can't be prevented."
    pub damage_cant_be_prevented: bool,
    /// "Combat damage that would be dealt by creatures you control can't be prevented." (Questing Beast)
    pub your_combat_damage_cant_be_prevented: bool,
    /// "Can't be blocked by creatures with power N or less."
    pub not_blocked_by_power_at_most: Option<i32>,
    /// Zilortha: lethal damage to creatures you control is determined by their power.
    pub lethal_damage_by_power: bool,
    /// "This creature can't attack a player it has already attacked this turn." (two players: it attacks once a turn)
    pub cant_attack_twice_per_turn: bool,
    /// "Each land is a Forest in addition to its other land types." (lands with plain mana also tap for {G})
    pub lands_are_forests: bool,
    /// Unleash (CR 702.98): "you may have this creature enter with a +1/+1 counter on it" (asked as
    /// the spell resolves, like the Sieges' modes); it can't block while it has one (its script).
    pub unleash: bool,
    /// "This creature can't attack or block unless you have the city's blessing."
    pub fights_only_with_blessing: bool,
    /// "Lands you control are every basic land type in addition to their other types."
    pub lands_every_basic_type: bool,
    /// `enter_as_copy` of any nonland permanent, not just a creature (Clever Impersonator).
    pub enter_as_copy_nonland: bool,
    /// "Protection from planeswalkers and from [subtype]" (Greensleeves: Wizards).
    pub protection_from_planeswalkers_and: Option<&'static str>,
    /// Entwine {cost} (CR 702.42): the last of its modes is all the others, for this much more.
    pub entwine: Option<ManaCost>,
    /// "Cast this spell only during combat on your turn."
    pub cast_only_during_your_combat: bool,
    /// Ferocious mana: one activation makes this many mana while you control a creature with power 4
    /// or greater (Fanatic of Rhonas: {G}{G}{G}{G}); otherwise its plain `mana_amount`.
    pub ferocious_mana_amount: u8,
    /// "Each creature you control gets +1/+0 for each time it has attacked this turn." (Moraug)
    pub power_per_attack_this_turn: bool,
    /// Defiler of Vigor: "As an additional cost to cast green permanent spells, you may pay 2 life. Those
    /// spells cost {G} less": cast with `Action::CastAlternative`.
    pub green_permanents_pay_life_for_g: bool,
    /// Roaming Throne: "This creature is the chosen type in addition to its other types" and "If a
    /// triggered ability of another creature you control of the chosen type triggers, it triggers an
    /// additional time."
    pub doubles_chosen_type_triggers: bool,
    /// "{T}: Add one mana of any color. Spend this mana only to cast a legendary spell, and that
    /// spell can't be countered." Its plain mana is in `mana` (Delighted Halfling).
    pub any_color_for_legendary: bool,
    /// "Flashback—Sacrifice N creatures." (Dread Return; `flashback` is then {0}).
    pub flashback_sacrifice: u8,
    /// "If it's not your turn, you may exile a [color] card from your hand rather than pay this
    /// spell's mana cost." (Force of Vigor: green, WUBRG index 4); cast with `Action::CastWith`.
    pub pitch_not_your_turn: Option<u8>,
    /// Its last mode (both modes together) can be chosen only while you control a commander
    /// (Will of the Abzan).
    pub last_mode_needs_commander: bool,
    /// A transforming double-faced card's back face (CR 712): what the permanent is while it's
    /// transformed (`Object::transformed`). Its own `back` is `None`.
    pub back: Option<Box<CardDef>>,
    /// `alt_cost` is offered only while you control a commander (Deflecting Swat: "If you control a
    /// commander, you may cast this spell without paying its mana cost.").
    pub alt_cost_needs_commander: bool,
    /// "You may pay N {E} rather than pay the mana cost for permanent spells you cast." (Nissa,
    /// Worldsoul Speaker: 8); cast with `Action::CastWith(card, this permanent)`.
    pub permanents_for_energy: u8,
    /// Phyrexian pips in its mana cost, by color (CR 107.4f): counted in `cost.colored`, and each
    /// may be paid with 2 life instead, all of them at once with `Action::CastAlternative`.
    pub phyrexian: [u8; 5],
    /// Enters as a copy of an artifact or creature, "except it's an artifact in addition to its
    /// other types" (Phyrexian Metamorph).
    pub copy_artifact: bool,
    /// As a copy it keeps its own name and is legendary, and has its `copy_only` activated
    /// abilities (Sakashima the Impostor).
    pub copy_keeps_name: bool,
    /// Enters as a copy of another creature you control only (Sakashima of a Thousand Faces).
    pub copy_only_yours: bool,
    /// As a copy it keeps its own other abilities: `no_legend_rule` and `copy_only` activated
    /// abilities (Sakashima of a Thousand Faces).
    pub copy_keeps_abilities: bool,
    /// "The \"legend rule\" doesn't apply to permanents you control."
    pub no_legend_rule: bool,
    /// Split second (CR 702.61): while it's on the stack, players can't cast spells or activate
    /// abilities that aren't mana abilities.
    pub split_second: bool,
    /// "Activated abilities of artifacts can't be activated." (Collector Ouphe)
    pub stops_artifact_abilities: bool,
    /// "{T}: Add one mana of any color among legendary creatures and planeswalkers you control." (Mox
    /// Amber; none: no mana)
    pub mana_legendary_colors: bool,
    /// "You don't lose unspent green mana as steps and phases end." and "+1/+1 for each unspent
    /// green mana you have." (Omnath, Locus of Mana)
    pub keeps_green_mana: bool,
    /// Spree (CR 702.172): the additional cost of each mode in `modes` (a mode there is one
    /// combination of the chosen + modes).
    pub mode_costs: Vec<ManaCost>,
    /// Plaza of Heroes: "{T}: Add one mana of any color. Spend this mana only to cast a legendary
    /// spell." and "{T}: Add one mana of any color among legendary permanents you control." (its
    /// {C} is in `mana`).
    pub plaza_mana: bool,
    /// Umbra armor (CR 702.89): if the enchanted creature would be destroyed, instead remove all
    /// damage from it and destroy this Aura.
    pub umbra_armor: bool,
    /// A modal double-faced card (CR 712.12): its `back` is played or cast instead of its front (a
    /// land back is played as a land, with `Object::transformed` set as it enters).
    pub modal_back: bool,
    /// Soulbond (CR 702.95) with "As long as this is paired with another creature, each of those
    /// creatures has \"{1}{U}: Exile this creature, then return it to the battlefield under your
    /// control.\"" (Deadeye Navigator): the granted ability (see `Game::activated_of`).
    pub soulbond_flicker: bool,
    /// "Green spells you cast cost {N} less to cast." (Emerald Medallion)
    pub green_spell_discount: u8,
    /// "Whenever you tap a Forest for mana, add an additional {G}." (Nissa, Who Shakes the World)
    pub forests_add_g: bool,
    /// Buyback by sacrificing N permanents with this subtype (Walk the Aeons: three Islands), cast
    /// with `Action::CastKicked`; it returns to its owner's hand as it resolves.
    pub buyback_sacrifice: Option<(&'static str, u8)>,
    /// X is the amount of {S} spent to cast it (Blessing of Frost): stored as the stack entry's X.
    pub x_is_snow_spent: bool,
    /// "{T}: Add {G} for each creature you control." (Circle of Dreams Druid)
    pub mana_per_creature: bool,
    /// Its mana ability works only while you control at least this many lands (Temple of the False
    /// God: 5); 0: always.
    pub mana_only_with_lands: u8,
    /// "Shuffle this card into its owner's library" as it resolves (Green Sun's Zenith).
    pub shuffle_on_resolve: bool,
    /// "Ward—Sacrifice N permanents." (Ulamog, the Defiler: 2); 0: none.
    pub ward_sacrifice: u8,
    /// "Enters with a number of +1/+1 counters on it equal to the greatest mana value among cards
    /// in exile." (Ulamog, the Defiler)
    pub enters_counters_greatest_exiled_mv: bool,
    /// Infect (CR 702.90), printed (Blightsteel Colossus).
    pub infect: bool,
    /// "As a historic permanent you control enters, it becomes a 7/7 Dinosaur creature in addition
    /// to its other types." (Displaced Dinosaurs)
    pub historic_become_dinosaurs: bool,
    /// Vorinclex, Voice of Hunger: your lands make twice the mana, and an opponent's land tapped for
    /// mana doesn't untap during its controller's next untap step.
    pub vorinclex: bool,
    /// "Spells your opponents cast that target this creature cost an additional N life to cast."
    /// (Terror of the Peaks: 3)
    pub targeted_life_tax: i32,
    /// "Red spells you cast cost {N} less to cast." (The Fire Crystal)
    pub red_spell_discount: u8,
    /// Vigor: "If damage would be dealt to another creature you control, prevent that damage. Put
    /// a +1/+1 counter on that creature for each 1 damage prevented this way."
    pub damage_to_yours_becomes_counters: bool,
    /// Its mana ability makes one mana for each enchantment you control (Serra's Sanctum, Sanctum
    /// Weaver), instead of one.
    pub mana_per_enchantment: bool,
    /// "During your turn, your opponents can't ... activate abilities of artifacts, creatures, or
    /// enchantments." (Grand Abolisher; the casting half is `opponents_cant_cast_your_turn`)
    pub opponents_cant_activate_your_turn: bool,
    /// "Protection from <subtype>s" (Yawgmoth: Humans).
    pub protection_from_subtype: Option<&'static str>,
    /// "As long as your life total is less than or equal to half your starting life total, this
    /// has indestructible." (Myrkul)
    pub indestructible_at_half_life: bool,
    /// "Creatures your opponents control have base toughness 1." (Maha)
    pub opponents_creatures_base_toughness_one: bool,
    /// With `enter_as_copy`: the copy lasts until end of turn and has haste (Cursed Mirror).
    pub copy_until_eot_haste: bool,
    /// "You may cast creature spells from the top of your library." (Vivien, Monsters' Advocate)
    pub top_spells_creatures: bool,
    /// Blitz (CR 702.152), its cost in `alt_cost`: cast for it, the permanent gains haste and "When
    /// this creature dies, draw a card" (its trigger number `.0`), and is sacrificed at the next
    /// end step.
    pub blitz: Option<usize>,
    /// Soulbond with "each of those creatures has 'At the beginning of combat on your turn, create a
    /// token that's a copy of this creature, except it has haste and loses soulbond. Exile it at end
    /// of combat.'" (Mirage Phalanx; the pairing works as for `soulbond_flicker`).
    pub soulbond_combat_copies: bool,
    /// "Creatures you control have \"{T}: Add one mana of any color.\"" (Enduring Vitality)
    pub creatures_tap_any_color: bool,
    /// "Tokens you control have \"{T}: Add {G}.\"" (Jaheira, Friend of the Forest)
    pub tokens_tap_for_green: bool,
    /// "Whenever you tap a land for mana, add one mana of any type that land produced." (Mirari's Wake)
    pub lands_add_same: bool,
    /// "If you would lose the game, instead exile this and your life total becomes 1." (The Golden
    /// Throne)
    pub lose_replacement: bool,
    /// Warp (Exalted Sunborn): cast from your hand for this with `Action::CastAlternative`; exiled at
    /// the next end step, then castable from exile.
    pub warp: Option<ManaCost>,
    /// Morph (CR 702.37): cast face down for {3} with `Action::CastAlternative`; turned face up for
    /// this cost.
    pub morph: Option<ManaCost>,
    /// Changeling: every creature type (CR 702.73).
    pub changeling: bool,
    /// An adventurer card (CR 715): its Adventure is cast as the `omen` half; on resolving it's exiled,
    /// and its owner may cast the card itself from exile later.
    pub adventure: bool,
    /// "Enchanted permanent's activated abilities can't be activated." (Hold for Questioning)
    /// "As this enters, choose a card type." and "You and creatures you control have protection
    /// from the chosen card type." (Serra's Emissary).
    pub protection_chosen_card_type: bool,
    pub enchanted_stops_activations: bool,
    /// "If one or more +1/+1 counters would be put on a creature you control, that many plus one
    /// ... instead." (Hardened Scales)
    pub counters_plus_one: bool,
    /// "If an opponent would lose life during your turn, they lose twice that much life instead."
    /// (Bloodletter of Aclazotz)
    pub opponents_lose_double_your_turn: bool,
    /// "If you would gain life, you gain twice that much life instead." (Alhammarret's Archive)
    pub life_gain_doubled: bool,
    /// "If you would draw a card except the first one you draw in each of your draw steps, draw two
    /// cards instead." (Alhammarret's Archive, Teferi's Ageless Insight)
    pub extra_draws_doubled: bool,
    /// "If one or more tokens would be created under your control, those tokens plus an additional
    /// [token] are created instead": this token definition, once per creation (Peregrin Took, Quina).
    pub tokens_plus_one: Option<usize>,
    /// "... those tokens plus that many [tokens] are created instead": one of this token for each
    /// (Chatterfang).
    pub tokens_plus_each: Option<usize>,
    /// "If a card would be put into an opponent's graveyard from anywhere, instead exile it with a
    /// void counter on it." (Dauthi Voidwalker)
    pub opponents_cards_exiled_with_void: bool,
    /// "Nonbasic lands are Mountains." (Blood Moon, CR 613.1d, 305.7)
    pub nonbasic_lands_are_mountains: bool,
    /// "Each land is a Swamp in addition to its other land types." (Urborg, Tomb of Yawgmoth)
    pub lands_are_swamps: bool,
    /// "You may activate abilities of creatures you control as though those creatures had haste."
    /// (Thousand-Year Elixir)
    pub creatures_abilities_haste: bool,
    /// `ward_sacrifice` counts nonland permanents only (Valgavoth: "Ward—Sacrifice three nonland
    /// permanents.").
    pub ward_sacrifice_nonland: bool,
    /// Animate Dead, Dance of the Dead, Necromancy: it reanimates its target creature card as it
    /// enters (an Aura spell's target, or its enters trigger's) and is attached to it; when it
    /// leaves the battlefield, that creature's controller sacrifices the creature.
    pub reanimating_aura: bool,
    /// The reanimated creature enters tapped (Dance of the Dead).
    pub reanimates_tapped: bool,
    /// "If you cast it any time a sorcery couldn't have been cast, ... sacrifices it at the
    /// beginning of the next cleanup step." (Necromancy: at the next end step here)
    pub flash_cast_sacrificed: bool,
    /// Mana, costs and keywords (the d1 theme), grouped so adding one touches only [`ManaExt`].
    pub mana_ext: ManaExt,
    /// "... don't cause abilities to trigger" (Hushbringer, Doorkeeper Thrull, Elesh Norn).
    pub suppresses_triggers: Option<Suppression>,
    /// "If a triggered ability of [a kind of source] you control triggers, that ability triggers an
    /// additional time" (Harmonic Prodigy, Delney).
    pub doubles_triggers_of: Option<TriggerDoubler>,
    /// "Skip your draw step." (Damia, Sage of Stone)
    pub skip_draw_step: bool,
    /// "Untap all creatures you control during each other player's untap step." (Drumbellower)
    pub creatures_untap_on_others_untap: bool,
    /// "Noncreature spells with mana value 4 or greater can't be cast. Noncreature spells with {X} in
    /// their mana costs can't be cast." (Gaddock Teeg)
    pub teeg_lock: bool,
    /// "Your maximum hand size is increased by N." (Trusted Advisor)
    pub max_hand_plus: u8,
    /// "Each opponent's maximum hand size is reduced by N." (Jin-Gitaxias, Core Augur)
    pub opponents_max_hand_minus: u8,
    /// "If you would draw a card while your library has no cards in it, you win the game instead."
    /// (Laboratory Maniac)
    pub win_on_empty_draw: bool,
    /// An Aura with "Enchant player" whose enchanted player gets an additional upkeep step after
    /// their first upkeep each turn (Paradox Haze).
    pub extra_upkeep_for_enchanted: bool,
    /// The d4 subsystems' pieces (dungeons, Backgrounds, split cards), grouped so adding one
    /// touches only [`SubsystemExt`].
    pub subsystems: SubsystemExt,
    /// "All Swamps are 1/1 black creatures that are still lands." (Kormus Bell; give it an empty
    /// static too, so it's among the static sources)
    pub swamps_are_creatures: bool,
    /// "Creatures can't attack you unless their controller pays {N} for each creature they
    /// control that's attacking you." (Ghostly Prison, Propaganda: 2), see `Game::attack_tax`.
    pub attack_tax: u8,
    /// The attack tax is {X} per creature, X the enchantments you control (Sphere of Safety).
    pub attack_tax_per_enchantment: bool,
    /// Academy Manufactor: "If you would create a Clue, Food, or Treasure token, instead create one of
    /// each." (the three token definitions)
    pub clue_food_treasure: Option<[usize; 3]>,
    /// Kira: "Creatures you control have 'Whenever this creature becomes the target of a spell or
    /// ability for the first time each turn, counter that spell or ability.'" (its trigger number)
    pub kira_trigger: Option<usize>,
    /// A modal trigger's modes can each be chosen once each turn ("choose one that hasn't been
    /// chosen this turn", Monument to Endurance); see `Game::modes_chosen`.
    pub modes_once_each_turn: bool,
    /// "If you would lose unspent mana, that mana becomes colorless instead." (Kruphix, Horizon Stone)
    pub unspent_mana_becomes_colorless: bool,
    /// "Cast this spell only during your end step." (Necrologia)
    pub cast_only_during_your_end_step: bool,
    /// The attack tax applies only to attacks on you, not on your planeswalkers (Ghostly Prison,
    /// Propaganda: "Creatures can't attack you unless ...").
    pub attack_tax_player_only: bool,
    /// "Cast this spell only during the declare blockers step on an opponent's turn."
    /// (Illusionist's Gambit)
    pub cast_only_during_opponents_declare_blockers: bool,
    /// "Foods you control have all activated abilities of all creature cards exiled with this
    /// creature." (Hazel's Brewmaster); see `Game::exiled_with`.
    pub foods_have_exiled_abilities: bool,
    /// The Mac C objects-and-zones pieces (copy exceptions, ...), grouped so adding one touches
    /// only [`ZonesExt`].
    pub zones: ZonesExt,
    /// "Your opponents can't cast spells with even mana values." and "Your opponents can't block
    /// with creatures with even mana values." (Void Winnower)
    pub opponents_even_locked: bool,
    /// "Enchanted creature ... is goaded." (Martial Impetus): see `Game::is_goaded`.
    pub goads_enchanted: bool,
    /// Activated abilities lands you control have (Bootleggers' Stash: "{T}: Create a Treasure
    /// token.").
    pub lands_you_control_have: Vec<Activated>,
    /// Activated abilities creatures of this subtype you control have (The Odd Acorn Gang:
    /// Squirrels).
    pub subtype_you_control_has: Option<(&'static str, Vec<Activated>)>,
    /// Aftermath (CR 702.127): the split card's right half (`omen`) is cast only from the
    /// graveyard, and exiled as it resolves; the left half isn't cast from the graveyard.
    pub aftermath: bool,
    /// Bolas's Citadel: "You may play lands and cast spells from the top of your library. If you
    /// cast a spell this way, pay life equal to its mana value rather than pay its mana cost."
    pub citadel: bool,
    /// "[This] can't attack unless you control N or more artifacts." (Gadrak: 4)
    pub attacks_only_with_artifacts: u8,
    /// Xorn: "If you would create one or more Treasure tokens, instead create those tokens plus an
    /// additional Treasure token." (the Treasure definition)
    pub treasures_plus_one: Option<usize>,
    /// Silent Arbiter: "No more than one creature can attack each combat. No more than one creature
    /// can block each combat."
    pub one_attacker_one_blocker: bool,
    /// "Colorless spells you cast cost {N} less to cast." (Ugin, the Ineffable: 2), in `spell_cost`.
    pub colorless_spell_discount: u8,
    /// Toxic N (CR 702.164): a player dealt combat damage by it also gets N poison counters
    /// (Bloodroot Apothecary: 2).
    pub toxic: u8,
    /// An Aura or Equipment: "Enchanted creature has ward {N}." (Sheltered by Ghosts: {2}), in
    /// `Game::ward_check` with the creature's own ward.
    pub enchanted_ward: Option<ManaCost>,
    /// Gisa, Glorious Resurrector: "If a creature an opponent controls would die, exile it
    /// instead." (in `move_to`; the card is recorded in `Game::exiled_with`).
    pub opponents_creatures_die_exiled: bool,
    /// A Class's token replacements, as (the level it needs, the token it replaces, the token made
    /// instead), each applied once in order (Fisher's Talent: level 2 Fish to Shark, level 3 Shark
    /// to Octopus), in `Game::create_token`.
    pub class_token_replacements: Vec<(u8, usize, usize)>,
    /// The Immortal Sun: "Players can't activate planeswalkers' loyalty abilities." (in
    /// `Game::loyalty_actions`).
    pub players_cant_activate_loyalty: bool,
    /// "Your opponents can't gain life." (Archfiend of Despair), in `Game::gain_life`.
    pub opponents_cant_gain_life: bool,
    /// Gisela, Blade of Goldnight: "If a source would deal damage to an opponent or a permanent an
    /// opponent controls, that source deals double that damage to that player or permanent instead.
    /// If a source would deal damage to you or a permanent you control, prevent half that damage,
    /// rounded up." Any source, in `Game::deal_damage` after the other doublers.
    pub prevents_half_damage_to_you_and_yours: bool,
    /// Sower of Discord, with both players chosen (two players): "Whenever damage is dealt to one of
    /// the chosen players, the other chosen player also loses that much life." (its trigger number)
    pub damage_to_a_player_other_loses: Option<usize>,
    /// Cavern of Souls, with `any_color_for_chosen_type`: its any-color mana is only for creature
    /// spells of the chosen type (not abilities), and a spell it pays for can't be countered.
    pub chosen_type_mana_uncounterable: bool,
    /// Nyxbloom Ancient: "If you tap a permanent for mana, it produces three times as much of that
    /// mana instead." (in `untapped_sources`; abilities that add mana without tapping aren't).
    pub triples_mana_tapped: bool,
    /// Gourmand's Talent: "During your turn, artifacts you control are Foods in addition to their
    /// other types" (see `Game::has_subtype`; the Food ability is its `subtype_you_control_has`).
    pub your_artifacts_are_food_your_turn: bool,
    /// Ygra, Eater of All: "Other creatures are Food artifacts in addition to their other types"
    /// (`Game::with_kormus_bell` and `Game::has_subtype`). Give the card a static too, so it's among
    /// the static sources.
    pub other_creatures_are_food_artifacts: bool,
    /// Sigarda, Host of Herons: "Spells and abilities your opponents control can't cause you to
    /// sacrifice permanents." (`Game::forced_sacrifice_blocked`, in `cant_be_sacrificed`).
    pub opponents_cant_make_you_sacrifice: bool,
    /// Valgavoth, Terror Eater: "If a card you didn't control would be put into an opponent's
    /// graveyard from anywhere, exile it instead. During your turn, you may play cards exiled with
    /// Valgavoth. If you cast a spell this way, pay life equal to its mana value rather than pay its
    /// mana cost." (`move_to`, `Game::exiled_with`, `Game::valgavoth_exiled`).
    pub exiles_opponents_cards_to_play: bool,
    /// "You may activate loyalty abilities of [this] on any player's turn any time you could cast an
    /// instant." (Teferi, Master of Time), in `Game::loyalty_actions`.
    pub loyalty_at_instant_speed: bool,
    /// Activated abilities every other creature has, whoever controls it (Ygra, Eater of All: "{2},
    /// {T}, Sacrifice this permanent: You gain 3 life."), in `Game::borrowed_activated`.
    pub other_creatures_have: Vec<Activated>,
    /// "Creature spells you control can't be countered." (Rhythm of the Wild, Surrak Dragonclaw), in
    /// `Game::uncounterable`.
    pub your_creature_spells_uncounterable: bool,
    /// "[Color] spells you control can't be countered." (Allosaurus Shepherd: green, WUBRG index 4).
    pub your_color_spells_uncounterable: Option<u8>,
    /// "Nontoken creatures you control have riot." (Rhythm of the Wild): a nontoken creature spell
    /// you control resolving onto the battlefield asks `Decision::Riot`.
    pub your_nontoken_creatures_have_riot: bool,
    /// Plague Drone: "If an opponent would gain life, that player loses that much life instead."
    pub opponents_life_gain_becomes_loss: bool,
    /// Narset, Parter of Veils: "Each opponent can't draw more than one card each turn." (in `draw`)
    pub opponents_draw_at_most_one: bool,
    /// Overload (CR 702.96): the spell cast for its `alt_cost` (with no creature requirement) does
    /// this instead ("each" for "target"; Damn). With `ManaExt::bestow`, the bestowed Aura spell's
    /// target (CR 702.103b).
    pub overload_spell: Option<crate::effect::Ability>,
    /// Metallic Mimic: "Each other creature you control of the chosen type enters with an
    /// additional +1/+1 counter on it." (its `chosen_type`, in the enter path)
    pub others_of_chosen_type_enter_with_counter: bool,
    /// Ojer Taq: "If one or more creature tokens would be created under your control, three times
    /// that many of those tokens are created instead." (`Game::creature_token_tripling`)
    pub triples_creature_tokens: bool,
    /// The Necrobloom: "Land cards in your graveyard have dredge N." (2), see `Game::dredge_options`.
    pub lands_in_graveyard_have_dredge: Option<u8>,
    /// Mirrormind Crown: "As long as this Equipment is attached to a creature, the first time you
    /// would create one or more tokens each turn, you may instead create that many tokens that are
    /// copies of equipped creature." (`Game::mirrormind_crown`; the engine always takes the copies)
    pub first_tokens_copy_equipped: bool,
    /// "[This] can't attack or block unless a creature died under your control this turn." (Bontu
    /// the Glorified), from `Game::creature_died_under`.
    pub fights_only_if_creature_died: bool,
    /// Tandem Lookout: while paired (soulbond), each of the pair has "Whenever this creature deals
    /// damage to an opponent, draw a card.": this card's `When::PairedDealsDamageToOpponent` trigger.
    pub soulbond_damage_draw: bool,
    /// "Each [subtype] and [subtype] you control has \"{T}: Add {G}.\"" (Brightcap Badger:
    /// Fungus, Saproling), in the mana-source pass.
    pub your_subtypes_tap_for_green: &'static [&'static str],
    /// "If you would proliferate, proliferate twice instead." (Tekuthal, Inquiry Dominus), in
    /// `Effect::Proliferate`.
    pub proliferate_twice: bool,
    /// "[This] can't be the target of abilities your opponents control." (Shanna, Sisay's
    /// Legacy), in `target_legal`.
    pub untargetable_by_opponents_abilities: bool,
    /// An Aura: "Enchanted creature ... is a [type]" losing all other creature types (Noggle the
    /// Mind: "Noggle"), in `Game::has_subtype`; its static gives the rest.
    pub enchanted_creature_type_becomes: Option<&'static str>,
    /// "Creatures you control are every creature type. The same is true for creature spells you
    /// control and creature cards you own that aren't on the battlefield." (Maskwood Nexus)
    pub your_creatures_every_creature_type: bool,
    /// "Your opponents can't cast spells from anywhere other than their hands." (Drannith
    /// Magistrate), in the priority and free-cast actions.
    pub opponents_cast_only_from_hand: bool,
    /// "If one or more -1/-1 counters would be put on a creature you control, that many -1/-1
    /// counters minus one are put on it instead." (Vizier of Remedies), `Game::minus_counters_for`.
    pub your_minus_counters_minus_one: bool,
    /// Opposition Agent: "While an opponent is searching their library, they exile each card they
    /// find. You may play those cards for as long as they remain exiled, and you may spend mana as
    /// though it were mana of any color to cast them." (`SearchTo::ExiledForOpponent`), and
    /// "You control your opponents while they're searching their libraries": game/oa.rs.
    pub opponents_searches_exiled_for_you: bool,
    /// Loyalty abilities planeswalkers you control have (Ichormoon Gauntlet: "[0]: Proliferate" and
    /// "[−12]: Take an extra turn after this one."), after their own (`Game::loyalty_ability`).
    pub your_planeswalkers_have_loyalty: Vec<(i32, crate::effect::Ability)>,
    /// Stridehangar Automaton: "If one or more artifact tokens would be created under your control,
    /// those tokens plus an additional [Thopter] are created instead." (the token, once per event)
    pub artifact_tokens_plus_one: Option<usize>,
    /// Gemstone Caverns (CR 103.6): "If [this] is in your opening hand and you're not the starting
    /// player, you may begin the game with [this] on the battlefield with a luck counter on it. If
    /// you do, exile a card from your hand." Asked in `Game::pregame_actions`
    /// (`Decision::GemstoneCaverns`); the luck counter is `Object::kind_counters`.
    pub begins_game_with_luck_counter: bool,
    /// "[This] enters with an additional loyalty counter on [it] for each instant and sorcery spell
    /// you've cast this turn." (Ral, Leyline Prodigy), from `Game::instants_sorceries_cast`.
    pub loyalty_plus_instants_sorceries_cast: bool,
    /// "If one or more +1/+1 counters would be put on a creature you control, twice that many are
    /// put on it instead." (The Earth Crystal), in `Game::add_counters` and entering with counters.
    /// Each one doubles again, after Hardened Scales' +1 (the order its controller would pick).
    pub doubles_plus_counters_on_your_creatures: bool,
    /// "Enchanted creature can't become untapped" (Blossombind): no untap step and no untap effect
    /// untaps it (`Game::enchanted_doesnt_untap`, `Game::untap_by_effect`).
    pub enchanted_cant_become_untapped: bool,
    /// "Enchanted creature ... can't have counters put on it" (Blossombind): in `add_counters`,
    /// `add_counter_kind` and `minus_counters_for`.
    pub enchanted_cant_have_counters: bool,
    /// "[This] can't attack during extra turns." (Medomai the Ageless), from `Game::in_extra_turn`.
    pub cant_attack_during_extra_turns: bool,
    /// "As this enters, choose a number between `min` and `max`" (Talion, the Kindly Lord: 1 and
    /// 10), as `Decision::ChooseNumber` while the spell resolves; kept as `Object::chosen_number`.
    pub choose_number: Option<(u8, u8)>,
    /// An Aura: "Enchanted creature is an [Insect] artifact creature ... and it loses all other
    /// ... card types" (Darksteel Mutation: artifact and creature; Kenrith's Transformation:
    /// creature), in `Game::types_of`: its card types are these only (supertypes stay).
    /// `enchanted_creature_type_becomes` and its static give the rest.
    pub enchanted_card_types_become: Option<Types>,
    /// "Nontoken creatures you control are Forest lands in addition to their other types." (Ashaya,
    /// Soul of the Wild), in `Game::types_of` and `Game::has_subtype`; it needs a static (a static
    /// source) so the check is cheap.
    pub your_nontoken_creatures_are_forest_lands: bool,
    /// An Aura or Equipment: the permanent it's attached to is these colors and no others (Nim
    /// Deathmantle: "is a black Zombie"; the Zombie is `enchanted_creature_type_becomes`, which
    /// works for Equipment too), in `Game::colors_of`.
    pub attached_colors_become: Option<[bool; 5]>,
    /// A battle's printed defense (CR 310): it enters with that many defense counters
    /// (`Object::defense`). Scryfall's oracle rows don't carry it, so the script sets it.
    pub defense: Option<i32>,
    /// "While you're searching your library, you may cast [this] from your library." (Panglacial
    /// Wurm): offered as `Action::Cast` inside `Decision::Search` when payable; the search is asked
    /// again once it's cast (`Game::cast_return`).
    pub castable_while_searching: bool,
    /// With `ward_sacrifice`: only creatures can pay it (Evin, Waterdeep Opportunist: "Ward—Sacrifice
    /// a creature."), in `Game::ward_sacrifice_candidate`.
    pub ward_sacrifice_creature: bool,
    /// Paradigm: "Then exile this spell. After you first resolve a spell with this name, you may
    /// cast a copy of it from exile without paying its mana cost at the beginning of each of your
    /// first main phases." Kept in `Game::paradigms`; asked as `Decision::ParadigmCast`.
    pub paradigm: bool,
    /// "You may activate the loyalty abilities of planeswalkers you control twice each turn rather
    /// than only once." (Oath of Teferi), counted in `Game::loyalty_uses`.
    pub loyalty_twice_each_turn: bool,
    /// A modal trigger's "choose one that hasn't been chosen" (Henrika Domnathi): each mode once
    /// for this object (a new object starts over, CR 400.7); see `Game::modes_chosen_ever`.
    pub modes_once_ever: bool,
    /// "Each opponent can't cast noncreature spells with mana value greater than the number of
    /// lands that player controls." (Lavinia, Azorius Renegade; in `cast_modes`)
    pub opponents_noncreature_mv_at_most_lands: bool,
    /// Station (CR 702.184): a Spacecraft that's an artifact creature while it has this many charge
    /// counters (`Object::kind_counters`) or more, on the battlefield (Hearthhull, the Worldseed: 8).
    /// 0: not a Spacecraft.
    pub station_creature_at: u8,
    /// "Enchanted creature has protection from [card types]": `Game::type_protection_grants`'s bits
    /// (0 artifact, 1 creature, 2 enchantment, 3 instant, 4 land, 5 planeswalker, 6 sorcery)
    /// (Unquestioned Authority: creatures).
    pub attached_type_protection: u8,
    /// "Prevent all damage that would be dealt to attacking creatures you control." (Iroas, God of
    /// Victory), in `Game::prevent_damage_replacements`.
    pub prevents_damage_to_your_attackers: bool,
    /// "Creatures don't untap during their controllers' untap steps." (Intruder Alarm), in
    /// `Game::enchanted_doesnt_untap`.
    pub creatures_dont_untap: bool,
    /// An Aura's "You control enchanted creature." (Treachery): its controller controls the
    /// creature while it stays attached (`Game::aura_control`, then `Game::control_while`).
    pub controls_enchanted: bool,
    /// An Equipment's "Equipped creature ... is all creature types." (Stalactite Dagger), in
    /// `Game::maskwood_every_type`.
    pub attached_all_creature_types: bool,
    /// "Each other creature you control has hexproof from each of its colors." (Tam, Mindful
    /// First-Year), in `Game::hexproof_from_colors_blocks`.
    pub others_hexproof_from_own_colors: bool,
    /// With `enter_as_copy`: "except it has changeling" (Omni-Changeling), as
    /// `Object::copy_changeling`.
    pub copy_adds_changeling: bool,
    /// With `choose_creature_type`: the only types it may name (Dawn-Blessed Pennant); empty: any.
    pub creature_type_choices: &'static [&'static str],
    /// Lane B's pieces (Sythis, Y'shtola, Baylen), grouped so adding one touches only [`LpBExt`].
    pub lp_b: LpBExt,
    /// Lane R's pieces (K'rrik, Son of Yawgmoth), grouped so adding one touches only [`LpRExt`].
    pub lp_r: LpRExt,
    /// Lane P's pieces (Phenax mill, NL 65), grouped so adding one touches only [`LpPExt`].
    pub lp_p: LpPExt,
    /// Lane F's pieces (Cloud Strife equipment, NL 398), grouped so adding one touches only
    /// [`LpFExt`].
    pub lp_f: LpFExt,
    /// Lane X's pieces (meld: Brisela, Titania, Gaea Incarnate), grouped so adding one touches only
    /// [`LpXExt`].
    pub lp_x: LpXExt,
    /// Lane A's pieces (Adam's Angels, NL 101), grouped so adding one touches only [`LpAExt`].
    pub lp_a: LpAExt,
    /// Lane O's pieces (RuricMo's goad deck, NL 1602), grouped so adding one touches only
    /// [`LpOExt`].
    pub lp_o: LpOExt,
    /// Lane U's pieces (The Ur-Dragon, NL 100), grouped so adding one touches only [`LpUExt`].
    pub lp_u: LpUExt,
    /// Lane Q's pieces (Counter Proliferation, NL 102), grouped so adding one touches only
    /// [`LpQExt`].
    pub lp_q: LpQExt,
    /// Lane V's pieces (Edgar Markov's Vampires, NL 96), grouped so adding one touches only
    /// [`LpVExt`].
    pub lp_v: LpVExt,
    /// Lane MILL's pieces (mill replacements), grouped so adding one touches only [`LpMillExt`].
    pub lp_mill: LpMillExt,
    /// Lane PB's multiplayer pieces (phase 2), grouped so adding one touches only [`MpPbExt`];
    /// read in game/mp_pb.rs, and only in games of more than two players.
    pub mp_pb: MpPbExt,
    /// Lane TAX's attack and block taxes (Norn's Annex, Archangel of Tithes), grouped so adding
    /// one touches only [`LpTaxExt`]; read in game/lp_tax.rs.
    pub lp_tax: LpTaxExt,
    /// Lane DK's pieces (disturb, granted foretell), grouped so adding one touches only
    /// [`LpDkExt`].
    pub lp_dk: LpDkExt,
    /// Lane CL's pieces (ninjutsu, must-block, The Aetherspark), grouped so adding one touches
    /// only [`LpClExt`].
    pub lp_cl: LpClExt,
    /// Lane JN's pieces (Jinnie Fay), grouped so adding one touches only [`LpJnExt`].
    pub lp_jn: LpJnExt,
    /// Lane NS's pieces (miracle), grouped so adding one touches only [`LpNsExt`].
    pub lp_ns: LpNsExt,
    /// Lane HZ's pieces (Thornvault Forager), grouped so adding one touches only [`LpHzExt`].
    pub lp_hz: LpHzExt,
    /// Lane GU's pieces (Gears of Urza), grouped so adding one touches only [`LpGuExt`].
    pub lp_gu: LpGuExt,
    /// Lane PD's pieces (multiplayer fixes, The Goat), grouped so adding one touches only
    /// [`LpPdExt`].
    pub lp_pd: LpPdExt,
    /// Multiplayer phase 2, lane PA's pieces, grouped so adding one touches only [`MpPaExt`].
    pub mp_pa: MpPaExt,
    /// Lane PA's playgroup pieces, grouped so adding one touches only [`LpPaExt`].
    pub lp_pa: LpPaExt,
    /// Lane PB's pieces (The Lich King, Wheel of Snakes), grouped so adding one touches only
    /// [`LpPbExt`]; read in game/lp_pb.rs.
    pub lp_pb: LpPbExt,
    /// Lane PC's multiplayer pieces (phase 2), read only with more than two players
    /// (game/mp_pc.rs).
    pub mp_pc: MpPcExt,
    /// Lane PC's pieces (DonSpider's Hoo'se Turn is it?, NL 487), read in game/lp_pc.rs.
    pub lp_pc: LpPcExt,
    /// Pool-grow round 2's pieces (lane PC), read in game/gr_pc.rs.
    pub gr_pc: GrowPcExt,
    /// Pool-grow round 3's pieces (lane PD), read in game/gr_pd.rs.
    pub gr_pd: GrowPdExt,
    /// Multiplayer lane MB's pieces, read only with more than two players.
    pub mp_mb: MpMbExt,
}

/// A card's core lane copy2 pieces (see [`GrowPcExt::w4c_copy2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cCopy2Ext {
    /// "Each red or green instant or sorcery spell you cast has conspire." (Wort, the Raidmother)
    pub grants_conspire: bool,
    /// "Artifact spells you cast have replicate" with this cost (Hugh, First of Many).
    pub grants_replicate: Option<&'static ManaCost>,
    /// With `W3cCExt::enter`: a copy of a creature card in exile with a takeover counter on it (The
    /// Master, Formed Anew), instead of a permanent.
    pub enter_from_takeover: bool,
    /// "Cast this spell only during the declare blockers step", on anyone's turn (Mirror Match).
    pub only_declare_blockers: bool,
}

/// A card's core lane C2 pieces (see [`GrowPcExt::w4c_c2`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W4cC2Ext {
    /// "The \"legend rule\" doesn't apply to [these] you control."
    pub no_legend_rule: Option<crate::effect::W4cC2Legends>,
    /// With `W3cCExt::enter`: "it enters with additional counters on it equal to the same number and
    /// kinds of counters the copied permanent has on it" (Dominion Saboteur).
    pub enters_with_copied_counters: bool,
    /// "Whenever you or a permanent you control becomes the target of a spell or ability an opponent
    /// controls, counter that spell or ability unless that player pays N life" (Parnesse); 0: none.
    pub targeting_yours_costs_life: u8,
}

/// A card's core lane C pieces (see [`GrowPcExt::w3c_c`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W3cCExt {
    pub enter: Option<W3cEnter>,
    /// Equipment: equipped creature has protection from instants and from sorceries.
    pub equipped_protected_from_spells: bool,
}

/// "You may have this enter as a copy of [a permanent], except ..." (CR 707.5, 614.12): asked as
/// `Decision::EnterAsCopy` before a resolving spell enters, so it enters as the copy; a permanent
/// that enters another way is asked before anything else can happen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct W3cEnter {
    /// It may copy one of these kinds of permanent (`any`: any permanent; an enchantment: not an
    /// Aura, which would enter with nothing to enchant).
    pub creature: bool,
    pub artifact: bool,
    pub land: bool,
    pub enchantment: bool,
    pub any: bool,
    /// `Some(true)`: one you control; `Some(false)`: one an opponent controls.
    pub yours: Option<bool>,
    pub min_power: Option<i32>,
    /// Instead: a creature card in your graveyard put there from the battlefield this turn.
    pub died_this_turn: bool,
    pub rider: crate::effect::W3cRider,
    pub extra: crate::effect::W3cEnterExtra,
}

impl W3cEnter {
    /// A copy of any creature on the battlefield, except `rider`.
    pub fn creature(rider: fn(&mut CardDef)) -> W3cEnter {
        W3cEnter {
            creature: true,
            artifact: false,
            land: false,
            enchantment: false,
            any: false,
            yours: None,
            min_power: None,
            died_this_turn: false,
            rider: crate::effect::W3cRider(rider),
            extra: crate::effect::W3cEnterExtra::None,
        }
    }
}

/// A card's multiplayer lane MB pieces (see [`CardDef::mp_mb`]). A two-player game never reads
/// them.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MpMbExt {
    /// More than two players: these replace the card's own activated abilities, one for one
    /// (`Game::activated_of`): the same costs, with the real targets a two-player script left out
    /// (Gleaming Splendor's "two target players"). Empty: the card's own.
    pub activated: Vec<Activated>,
}

/// A card's pieces from the d4 subsystems (see [`CardDef::subsystems`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SubsystemExt {
    /// A split card (CR 709): `omen` holds its right half, cast like an Omen's, and either half goes
    /// to its owner's graveyard as it resolves.
    pub split_card: bool,
    /// "Room abilities of dungeons you own trigger an additional time." (Hama Pashar)
    pub rooms_trigger_again: bool,
    /// "Commander creatures you own have 'Room abilities of dungeons you own trigger an additional
    /// time.'" (Dungeon Delver)
    pub commanders_rooms_trigger_again: bool,
    /// A split card's left half's own mana cost, which casting it pays; `cost` is both halves'
    /// together, its mana value off the stack (CR 709.4).
    pub left_cost: Option<ManaCost>,
    /// A Saga's chapter grants (Urza's Saga: "II — This Saga gains \"{2}, {T}: ...\""): (chapter,
    /// index into `activated`) for each activated ability it has only once that chapter's
    /// `SubsystemEffect::GainChapterAbilities` has resolved (see `Game::lacks_chapter_activated`).
    pub chapter_activated: Vec<(u8, usize)>,
    /// The chapter whose resolving grants its `mana` ability (Urza's Saga: "I — This Saga gains
    /// \"{T}: Add {C}.\""; see `Game::lacks_chapter_mana`).
    pub chapter_mana: Option<u8>,
    /// "Commander creatures you own have \"[trigger n]\"" (a Background: Agent of the Iron Throne).
    /// The trigger is on this card's own `triggers`; `Game::fire_subsystems` makes it trigger once
    /// for each commander creature its controller owns and controls (with none, not at all).
    pub commanders_have_trigger: Option<usize>,
    /// Push 3 core, lane A's pieces (`*` power and toughness, counted enters-with counters), read
    /// in game/w3c_a.rs.
    pub w3c_a: Box<crate::game::w3c_a::W3cAExt>,
}

/// A card's mana, cost and keyword pieces added by the d1 theme (see [`CardDef::mana_ext`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ManaExt {
    /// Cards push 3, core lane F: keyword-trigger pieces, read in game/w3c_f.rs. Kept here, not in
    /// `CardDef` itself, because bolt-cards builds that struct field by field.
    pub w3c_f: W3cFExt,
    /// Myriad instances (CR 702.116; Scurry of Squirrels: 2). Multiplayer only: no other
    /// opponent exists in a two-player game.
    pub myriad: u8,
    /// "Equipped creature has myriad." (Blade of Selves)
    pub equipped_myriad: bool,
    /// "Nonlegendary artifact creatures you control have myriad." (Cybermen Squadron)
    pub artifact_creatures_myriad: bool,
    /// Its mana ability's only cost is sacrificing it, no {T} (Eldrazi Spawn: "Sacrifice this
    /// creature: Add {C}."), so it works tapped or the turn it enters. Needs `sac_for_mana`.
    pub sac_mana_no_tap: bool,
    /// "Enchantment spells you cast cost {N} less to cast." (Jukai Naturalist)
    pub enchantment_spell_discount: u8,
    /// "Black creature spells you cast cost {N} less to cast." (Bontu's Monument)
    pub black_creature_spell_discount: u8,
    /// "Creature spells you cast cost {1} less to cast for each +1/+1 counter on [this]." (Animar)
    pub creature_discount_per_counter: bool,
    /// "Instant and sorcery spells you cast cost {1} less to cast for each creature token you
    /// control." (Magnus the Red)
    pub instant_sorcery_discount_per_creature_token: bool,
    /// "This land enters tapped unless you control N or more other lands." (Haunted Ridge: 2)
    pub enters_tapped_unless_other_lands: u8,
    /// "This land enters tapped unless you have N or more opponents." (the Battlebond lands: 2). Counts
    /// opponents still in the game (CR 102.3, 800.4a), so it changes with eliminations.
    pub enters_tapped_unless_opponents: u8,
    /// "As an additional cost to cast this spell, pay X life." Cast with `Action::CastX`, X up to
    /// your life total (Toxic Deluge).
    pub pay_x_life: bool,
    /// An Aura: "Whenever enchanted land is tapped for mana, its controller adds an additional one
    /// mana of any color." (Fertile Ground)
    pub enchanted_land_extra_any: bool,
    /// "Whenever you tap a [subtype] for mana, add an additional [color]." (Crypt Ghast: Swamp, {B})
    pub your_subtype_lands_add: Option<(&'static str, crate::Color)>,
    /// "Lands you control have '{T}: Add one mana of any color.'" (Chromatic Lantern)
    pub lands_tap_any_color: bool,
    /// Its colored mana makes each opponent gain 1 life (Grove of the Burnwillows: "{T}: Add {R} or
    /// {G}. Each opponent gains 1 life."); its {C} doesn't.
    pub colored_gives_opponent_life: bool,
    /// Evoke (CR 702.74): `alt_cost` is its evoke cost, and a cast paying it is recorded so its
    /// "sacrificed when it enters" trigger ([`crate::Effect::SacrificeIfEvoked`]) knows.
    pub evoke: bool,
    /// Convoke (CR 702.51): each untapped creature you control can tap to pay {1} or one mana of
    /// its color while you cast this spell.
    pub convoke: bool,
    /// "You may pay N life and exile a [color] card from your hand rather than pay this spell's mana
    /// cost." (Force of Will: blue, 1): (WUBRG index, life). Cast with `Action::CastWith` naming
    /// the card.
    pub pitch_with_life: Option<(u8, i32)>,
    /// "[Color] spells (and [color] spells) you cast cost {N} less to cast": spells of any of these
    /// colors (WUBRG), once each (Jet Medallion: black; Stormscape Familiar: white and black).
    pub colored_spell_discount: Option<([bool; 5], u8)>,
    /// "Whenever a player taps a land for mana, that player adds one mana of any type that land
    /// produced." (Dictate of Karametra)
    pub all_lands_add_same: bool,
    /// "Whenever you tap a creature for mana, add an additional [color]." (Leyline of Abundance)
    pub your_creatures_add: Option<crate::Color>,
    /// Escape (CR 702.138): (cost, other graveyard cards to exile, +1/+1 counters it escapes with).
    /// Cast from your graveyard with `Action::CastAlternative`; the engine picks the exiled cards,
    /// as for delve.
    pub escape: Option<(ManaCost, u8, i32)>,
    /// "This creature can't be blocked as long as it's attacking alone." (Yuan-Ti Malison)
    pub unblockable_attacking_alone: bool,
    /// "Creatures you control can't be blocked except by legendary creatures." (Midnight
    /// Pathlighter)
    pub your_creatures_blocked_only_by_legendary: bool,
    /// "Spells you cast cost {N} less to cast." (The Immortal Sun)
    pub spell_discount_all: u8,
    /// An alternative cost of mana plus life, sacrifices or taps (Demon of Death's Gate, Sephara):
    /// cast with `Action::CastAlternative`; the engine picks the creatures.
    pub alt_cost_ext: Option<AltCostExt>,
    /// "Abilities you activate that aren't mana abilities cost {N} less to activate. This effect
    /// can't reduce the mana in that cost to less than one mana." (Zirda, the Dawnwaker: 2)
    pub ability_discount: u8,
    /// "The first creature spell you cast each turn costs {N} less to cast." (Shadow in the Warp)
    pub first_creature_spell_discount: u8,
    /// Its mana of these colors (WUBRG) deals 1 damage to you; its other mana doesn't (Murmuring
    /// Bosk: "{T}: Add {W} or {B}. This land deals 1 damage to you.", and its Forest {G}).
    pub pain_colors: [bool; 5],
    /// "Whenever you tap a nonland permanent for mana, add one additional mana of any type that
    /// permanent produced." (Kinnan, Bonder Prodigy)
    pub nonland_add_same: bool,
    /// "{T}, Pay N life: Add ..." (Mana Confluence: 1): its mana costs this much life, and it
    /// can't be tapped for mana with less life than that.
    pub mana_life_cost: i32,
    /// "If you control an Urza's Power-Plant and an Urza's Tower, add {C}{C} instead." (the Urza
    /// lands): it makes this much mana while you control all three of Urza's Mine, Power-Plant
    /// and Tower.
    pub tron_amount: u8,
    /// "For each {B} in a cost, you may pay 2 life rather than pay that mana." (K'rrik): the engine
    /// pays mana first and only the {B} it can't pay with life.
    pub black_pips_for_life: bool,
    /// "Creature spells with flying you cast cost {N} less to cast." (Watcher of the Spheres)
    pub flying_creature_spell_discount: u8,
    /// "The first non-Lemur creature spell with flying you cast during each of your turns costs
    /// {N} less to cast." (Momo, Friendly Flier)
    pub first_flier_discount_your_turn: u8,
    /// "This land enters tapped unless you control a legendary creature." (The Shire, Minas
    /// Tirith)
    pub enters_tapped_unless_legendary_creature: bool,
    /// Improvise (CR 702.126): each untapped artifact you control can tap to pay {1} while you
    /// cast this spell (Kappa Cannoneer).
    pub improvise: bool,
    /// "Nonartifact spells you cast have improvise." (Inspiring Statuary)
    pub nonartifact_spells_improvise: bool,
    /// "{T}: Add {W}. Activate only if you control an Island." (Nimbus Maze): each color (WUBRG)
    /// it adds only while you control a permanent with that subtype, on top of `mana`.
    pub colors_if_you_control: [Option<&'static str>; 5],
    /// "{T}: Add {C}{C}. Spend this mana only to cast colorless Eldrazi spells or activate
    /// abilities of colorless Eldrazi." (Eldrazi Temple): it makes this much {C} for those.
    pub colorless_eldrazi_amount: u8,
    /// Multikicker (CR 702.33c): cast with `Action::CastX`, X the times kicked, paying this that
    /// many times (for a card without {X} in its cost).
    pub multikicker: Option<ManaCost>,
    /// "This artifact enters with a charge counter on it for each time it was kicked." (Everflowing
    /// Chalice): its kind counters.
    pub charge_per_kick: bool,
    /// "{T}: Add {C} for each charge counter on this artifact.": its mana, once per kind counter.
    pub mana_per_kind_counter: bool,
    /// "If that mana is spent on a creature spell, it gains haste." (Hall of the Bandit Lord). The
    /// payer spends it automatically (it isn't tapped by hand), so a creature spell it pays for
    /// gains haste as it enters.
    pub creature_spell_haste: bool,
    /// Delve (CR 702.66): each card exiled from your graveyard while casting it pays for {1}.
    pub delve: bool,
    /// "{T}: Add {C}{C}. Spend this mana only to cast colorless spells. Activate only if you
    /// control seven or more lands." (Shrine of the Forsaken Gods): (amount, lands needed).
    pub colorless_spell_amount_with_lands: Option<(u8, u8)>,
    /// "{T}, Pay 1 life: Add one mana of any color." (Spire of Industry): its colored mana costs 1
    /// life (paid like a pain land's damage: only when the payment needs that color).
    pub colored_life_cost: bool,
    /// "Activate only if you control an artifact." on its colored mana (Spire of Industry); without
    /// one it makes only its {C}.
    pub colored_only_with_artifact: bool,
    /// Foretell's cost (CR 702.143): cast from exile for it on a later turn, after an
    /// `Activated::foretell` ability exiled the card from your hand.
    pub foretell: Option<ManaCost>,
    /// "Colorless Eldrazi spells you cast cost {N} less to cast." (Eye of Ugin: 2)
    pub colorless_eldrazi_spell_discount: u8,
    /// "Colorless spells you cast with mana value N or greater cost {M} less to cast." as (N, M)
    /// (It That Heralds the End: (7, 1)).
    pub colorless_big_spell_discount: Option<(u8, u8)>,
    /// "Treasures you control have '{T}, Sacrifice this artifact: Add two mana of any one color.'"
    /// (Alchemist's Talent, level 2): while this permanent is at this Class level or higher (1:
    /// always), each Treasure you control makes two mana instead of one. 0: none.
    pub treasures_add_two_at_level: u8,
    /// "Spells you cast from anywhere other than your hand cost {N} less to cast." (Fortune
    /// Teller's Talent, level 3): (Class level needed, 1 for always; N).
    pub not_from_hand_discount: Option<(u8, u8)>,
    /// "Once each turn, you may pay {0} rather than pay the mana cost for a colorless spell you
    /// cast from your hand." (Darksteel Monolith): cast with `Action::CastAlternative`.
    pub colorless_free_once_each_turn: bool,
    /// Retrace (CR 702.81): cast this card from your graveyard by discarding a land card in
    /// addition to its other costs (`Action::CastWith` naming the land; it goes back to the
    /// graveyard as it resolves, not to exile).
    pub retrace: bool,
    /// `CardDef::ward_sacrifice` counts only permanents with this subtype (Ygra, Eater of All:
    /// "Ward—Sacrifice a Food.", with `ward_sacrifice: 1`).
    pub ward_sacrifice_subtype: Option<&'static str>,
    /// "This land enters tapped unless you control N or more other [subtype]." (Witch's Cottage:
    /// ("Swamp", 3)).
    pub enters_tapped_unless_other_subtype: Option<(&'static str, u8)>,
    /// Freerunning (CR 702.173): "You may cast this spell for its freerunning cost if you dealt
    /// combat damage to a player this turn with an Assassin or commander." Cast with
    /// `Action::CastAlternative` (Overpowering Attack: {2}{R}).
    pub freerunning: Option<ManaCost>,
    /// "{T}, Remove a charge counter from this land: Add one mana of any color." (Tendo Ice
    /// Bridge): its colored mana (its `mana` has `colorless` and the colors) needs one of its own
    /// kind of counter (`Object::kind_counters`), removed when the payment needs a color.
    pub colored_removes_kind_counter: bool,
    /// "This creature can only attack alone." (Master of Cruelties)
    pub attacks_only_alone: bool,
    /// "Once during each of your turns, you may cast a creature spell from your graveyard."
    /// (Karador, Ghost Chieftain): `Action::CastFromGraveyardAs(card, KARADOR_CAST)`.
    pub creature_from_graveyard_once_each_turn: bool,
    /// "You can spend mana of any type to cast creature spells." (Vizier of the Menagerie): your
    /// creature spells' colored, hybrid and {C} pips are paid as generic.
    pub creature_spells_any_type_mana: bool,
    /// "Creatures with power less than this creature's power can't block creatures you control."
    /// (Champion of Lambholt)
    pub smaller_cant_block_yours: bool,
    /// Compleated (CR 702.150): for each Phyrexian pip paid with life (its
    /// `Action::CastAlternative`), it enters with two fewer loyalty counters.
    pub compleated: bool,
    /// Path of Ancestry: when its mana is spent on a creature spell that shares a creature type
    /// with your commander, `When::ManaSpentOnCommanderTypeCreature` fires on it.
    pub scry_if_commander_type_creature: bool,
    /// Cleave (CR 702.148): cast for this cost with `Action::CastAlternative`; the spell's effect
    /// reads the item's `alt` (Wash Away: {1}{U}{U}).
    pub cleave: Option<ManaCost>,
    /// Sorcerer Class, level 2: "Creatures you control have '{T}: Add {U} or {R}. Spend this mana
    /// only to cast an instant or sorcery spell or to gain a Class level.'" as (Class level
    /// needed, colors): each untapped creature you control that could tap is a source of those
    /// colors when paying for an instant or sorcery spell or a Class's level-up.
    pub creatures_tap_for_instant_sorcery: Option<(u8, [bool; 5])>,
    /// "Whenever a player taps a basic land for mana, that player adds one mana of any type that
    /// land produced." (Lavaleaper): each basic land makes one more of its mana.
    pub basic_lands_add_extra: bool,
    /// "Lands you control enter untapped." (Horizon Explorer): overrides every "enters tapped".
    pub your_lands_enter_untapped: bool,
    /// "Instant and sorcery spells you cast cost {N} less to cast." (Case of the Ransacked Lab: 1)
    pub instant_sorcery_discount: u8,
    /// With `ExtraCost::BlightOrPay` on a modal spell: "If this spell's additional cost was paid,
    /// choose both instead." (Pyrrhic Strike). `Action::CastModal` offers every mode but the last
    /// (both); `Action::CastWith` naming a creature to blight casts the last mode.
    pub blight_chooses_last_mode: bool,
    /// "Creatures you control with power 2 or less can't be blocked by creatures with power 3 or
    /// greater." (Delney, Streetwise Lookout)
    pub small_creatures_evade_big: bool,
    /// "{T}: Add one mana of any of the exiled card's colors." (Chrome Mox): its `mana` is limited
    /// to the colors of its imprinted card (`Object::hideaway`); none: no mana.
    pub mana_imprinted_colors: bool,
    /// "If this artifact would enter, you may discard a land card instead. If you do, put this
    /// artifact onto the battlefield. If you don't, put it into its owner's graveyard." (Mox
    /// Diamond): a replacement (CR 614.1c) asked as the spell resolves, before it would enter, as
    /// `Decision::DiscardLandOrGraveyard`; declined, it goes from the stack to the graveyard.
    pub enters_discard_land_or_graveyard: bool,
    /// "Enchanted creature can attack as though it had haste." (Instill Energy)
    pub enchanted_attacks_as_haste: bool,
    /// "This creature enters with N -1/-1 counters on it." (Glen Elendra Guardian, Flitterwing
    /// Nuisance: 1)
    pub enters_with_minus_counters: u8,
    /// "You may sacrifice a nontoken [color] creature rather than pay this spell's mana cost."
    /// (Flare of Malice: black): `Action::CastWith` names the creature (the player's pick), as a
    /// pitch spell names its card.
    pub alt_sacrifice_nontoken_color: Option<u8>,
    /// With `enchanted_land_extra_any`: the additional mana is one of this color (WUBRG 0-4; Wild
    /// Growth: green), or 5 for the Aura's chosen color (Utopia Sprawl), instead of any color.
    pub enchanted_land_extra_color: Option<u8>,
    /// Its mana ability has no {T}: its cost is "Remove a [kind] counter from this" (Druids'
    /// Repository: "Remove a charge counter from this enchantment: Add one mana of any color.").
    /// Set with `mana` and `mana_per_kind_counter`: one mana per counter, each removing one, usable
    /// while tapped; a manual activation makes one mana.
    pub counter_mana_no_tap: bool,
    /// "You may cast this card from your graveyard as long as you control a [subtype]."
    /// (Gravecrawler: a Zombie): from there with its normal cost and timing.
    pub cast_from_graveyard_if_control: Option<&'static str>,
    /// "You may cast this card from your graveyard using its warp ability." (Timeline Culler): from
    /// there only for its `CardDef::warp` cost (`Action::CastAlternative`).
    pub warp_from_graveyard: bool,
    /// The life its warp cost also asks for (Timeline Culler: "Warp—{B}, Pay 2 life."): payable
    /// only with at least that much life (CR 119.4).
    pub warp_life: i32,
    /// "This creature gets +1/+1 for each land you control but don't own." (Herald of Leshrac)
    pub pt_per_land_controlled_not_owned: bool,
    /// "{T}: Add {C}. If [this] has a luck counter on it, instead add one mana of any color."
    /// (Gemstone Caverns): with a kind counter (`Object::kind_counters`) its `mana` is any color.
    pub any_color_with_kind_counter: bool,
    /// "Creature spells of the chosen type cost {N} less to cast." (Urza's Incubator: 2), the type
    /// chosen as it enters (`CardDef::choose_creature_type`, `Object::chosen_type`).
    pub chosen_type_creature_discount: u8,
    /// "Spells you cast of the chosen type cost {N} less to cast." (Gathering Stone: 1): every spell
    /// with the chosen creature type, Kindred noncreature spells included (CR 205.3d, 308.4).
    pub chosen_type_spell_discount: u8,
    /// "{T}: Add one mana of any color. Spend this mana only to cast a [subtype] creature spell."
    /// (Haven of the Spirit Dragon: Dragon); its plain mana is in `mana`.
    pub any_color_for_subtype_creature: Option<&'static str>,
    /// "Noncreature spells cost {N} more to cast." (Thalia, Guardian of Thraben: 1), every player's.
    pub noncreature_spell_tax: u8,
    /// "[Subtype] spells you cast cost {N} less to cast." (Nogi, Draco-Zealot: Dragon, 1)
    pub subtype_spell_discount: Option<(&'static str, u8)>,
    /// Devour N (CR 702.82): "As this enters, you may sacrifice any number of creatures. It enters
    /// with N times that many +1/+1 counters on it." Asked as `Decision::Devour` before anyone gets
    /// priority again (`Game::devour_pending`), one creature at a time.
    pub devour: u8,
    /// Prototype (CR 702.160): cast from hand with `Action::CastAlternative` for this cost; the
    /// permanent is then this power, toughness and colors (`Object::prototyped`) (Cradle
    /// Clearcutter: {2}{G}, 1/3, green).
    pub prototype: Option<(crate::mana::ManaCost, i32, i32, [bool; 5])>,
    /// "Noncreature spells you cast cost {N} less to cast." (Valeria Richards, Precocious: 1)
    pub noncreature_spell_discount: u8,
    /// "As long as you've cast N or more noncreature spells this turn, [this] has double strike."
    /// (Lyse Hext: 2), from `Game::noncreature_casts`.
    pub double_strike_after_noncreature_casts: u8,
    /// With `evoke` and `pitch_with_life`: the evoke cost is the pitch ("Evoke—Exile a green card
    /// from your hand.", Endurance: `pitch_with_life` (green, 0 life)); a cast pitching a card is
    /// evoked.
    pub evoke_by_pitch: bool,
    /// "Artifacts your opponents control enter tapped." (Manglehorn)
    pub opponents_artifacts_enter_tapped: bool,
    /// "Each nonland card in your graveyard has escape. The escape cost is equal to the card's mana
    /// cost plus exile N other cards from your graveyard." (Underworld Breach: 3): cast with
    /// `Action::CastFromGraveyard` (a modal spell: `Action::CastModal`), the cards picked first with
    /// `Decision::EscapeExile`, then X (if any) with `Decision::ChooseCastX`.
    pub graveyard_nonland_escape: u8,
    /// Level up (CR 702.87): level counters are its `Object::kind_counters` (the level-up ability
    /// is an activated `Effect::KindCounterSelf(1)` at sorcery speed). Its level tiers' base P/T as
    /// (level needed, power, toughness); a 0 level is no tier (Joraga Treespeaker: 1: 1/2, 5: 1/4).
    pub level_pt: [(u8, i32, i32); 2],
    /// Its own `mana` ability works only with at least this many kind counters on it (Joraga
    /// Treespeaker's "LEVEL 1-4 ... {T}: Add {G}{G}": 1).
    pub mana_min_kind_counters: u8,
    /// "[Subtype]s you control have '{T}: Add {G}{G}.'" while this has at least N kind counters
    /// (Joraga Treespeaker, LEVEL 5+: ("Elf", 5)). One with no mana ability gains it; one whose own
    /// ability makes only {G} makes {G}{G} instead (a simplification: an Elf with another mana
    /// ability keeps just its own).
    pub your_subtype_taps_for_two_green_at: Option<(&'static str, u8)>,
    /// Spectacle (CR 702.137): `alt_cost` is offered only if an opponent lost life this turn
    /// (Light Up the Stage: {R}).
    pub spectacle: bool,
    /// "If you would lose unspent mana, that mana becomes red instead." (Ozai, the Phoenix King)
    pub unspent_mana_becomes_red: bool,
    /// "[This] has flying and indestructible as long as you have N or more unspent mana." (Ozai: 6)
    pub flying_indestructible_with_unspent_mana: u8,
    /// "Whenever you tap a permanent for {C}, add an additional {C}." (Forsaken Monument): for a
    /// permanent whose mana is colorless only.
    pub colorless_adds_c: bool,
    /// "This land enters tapped unless you control a legendary green creature." (Argoth, Sanctum of
    /// Nature)
    pub enters_tapped_unless_legendary_green_creature: bool,
    /// "As this land enters, choose a basic land type. This land is the chosen type in addition to
    /// its other types." (Thran Portal): asked as `Decision::ChooseBasicLandType` however it enters
    /// (`Game::give_priority`), kept in `Object::chosen_type`; it taps for that type's mana (CR
    /// 305.6).
    pub choose_basic_land_type: bool,
    /// "Spells you cast from exile have convoke." (Hoarding Broodlord; see `Object::from_exile`)
    pub exile_spells_convoke: bool,
    /// "Spells you cast cost {1} less to cast for each card your opponents have drawn this turn."
    /// (Heliod, the Warped Eclipse)
    pub discount_per_card_opponents_drew: bool,
    /// Dash (CR 702.109), its cost in `alt_cost`: cast for it, the permanent gains haste and returns
    /// from the battlefield to its owner's hand at the beginning of the next end step
    /// (`Game::return_to_hand_at_end`).
    pub dash: bool,
    /// With `choose_color`: "Whenever a land's ability causes you to add one or more mana of the
    /// chosen color, add an additional one mana of that color." (Caged Sun: your lands)
    pub chosen_color_lands_add: bool,
    /// With `choose_color`: "Whenever a basic land is tapped for mana of the chosen color, its
    /// controller adds an additional one mana of that color." (Gauntlet of Power: anyone's)
    pub chosen_color_basics_add: bool,
    /// "Whenever a land with the same name as the exiled card is tapped for mana, its controller
    /// adds one mana of any type that land produced." (Extraplanar Lens: the source's `hideaway`)
    pub imprinted_name_lands_add_same: bool,
    /// Its `When::YouActivateNonManaAbility` triggers fire only for abilities of the creature it's
    /// attached to (Illusionist's Bracers: "Whenever an ability of equipped creature is activated").
    pub copies_equipped_abilities: bool,
    /// Madness (CR 702.35): discarded, it's exiled instead and its `When::MadnessExiled` trigger
    /// lets its owner cast it for this cost (`Effect::MadnessCastWindow`).
    pub madness: Option<ManaCost>,
    /// "Protection from spells and from permanents that were cast this turn" (Emrakul, the World
    /// Anew), in `Game::protected_from`.
    pub protection_from_spells_and_cast_this_turn: bool,
    /// "Protection from instants" (Emrakul, the Promised End; lane PA, game/pa_ctl.rs).
    pub pa_protection_from_instants: bool,
    /// Bestow (CR 702.103): cast with `Action::CastAlternative` for `CardDef::alt_cost` (with no
    /// creature requirement), targeting with `CardDef::overload_spell`'s creature filter. The spell
    /// and the permanent are then an Aura enchantment, not a creature (`Object::bestowed`), until
    /// it's unattached (Springheart Nantuko).
    pub bestow: bool,
    /// "This creature can't be blocked except by N or more creatures." (Pathrazer of Ulamog: 3);
    /// menace is 2 (CR 702.111b).
    pub min_blockers: u8,
    /// "You may cast colorless spells as though they had flash." (Skittering Cicada)
    pub colorless_spells_flash: bool,
    /// With `CardDef::behold`: the subtype beheld when it isn't a Dragon (Lys Alana Dignitary:
    /// "behold an Elf"). `None`: a Dragon.
    pub behold_subtype: Option<&'static str>,
    /// Its `mana` ability: "Activate only if there is a [subtype] card in your graveyard." (Lys
    /// Alana Dignitary: an Elf)
    pub mana_only_if_graveyard_subtype: Option<&'static str>,
    /// "During your turn, you may cast creature spells from among cards you own exiled with this
    /// creature by removing N counters from among creatures you control in addition to paying their
    /// other costs." (Dawnhand Dissident: 3; `Game::exiled_with`, as `Effect::ExileCardWithSource`
    /// records it): `Action::CastFromGraveyardAs(card, DISSIDENT_CAST)`, the counters picked as
    /// Quilled Greatwurm's (`Pending::RemoveCounters`).
    pub cast_exiled_creatures_removing_counters: u8,
    /// Its text depends on the colors spent to cast it (Wistfulness): offered only when mana already
    /// in the pool pays the whole cost and every mana there is one color (or colorless), so what was
    /// spent is exact (CR 601.2g-h: chosen while paying). The auto-payer doesn't record which color
    /// a flexible source made, so it isn't offered there (needs_core: cast choices per color pattern).
    pub cast_only_from_single_color_pool: bool,
    /// "Activated abilities of creatures you control cost {N} less to activate. This effect can't
    /// reduce the mana in that cost to less than one mana." (Training Grounds, Biomancer's
    /// Familiar: 2; game/s13.rs)
    pub creature_ability_discount: u8,
    /// The same, with N the source's power (Agatha of the Vile Cauldron).
    pub creature_ability_discount_power: bool,
    /// "Each opponent can cast spells only any time they could cast a sorcery." (Teferi, Time
    /// Raveler)
    pub opponents_cast_only_as_sorcery: bool,
    /// "You may spend mana as though it were mana of any color." (Chromatic Orrery): colored pips
    /// of your spells and abilities are paid as generic.
    pub spend_mana_as_any_color: bool,
    /// Lane T: hybrid Phyrexian pips ({G/W/P}, CR 107.4g) by color pair (`mana::pair_index`), parsed
    /// as hybrid pips in `CardDef::cost`; cast for the Phyrexian alternative, each is paid with 2
    /// life (Ajani, Sleeper Agent).
    pub phyrexian_hybrid: [u8; 10],
    /// Lane T: "This artifact enters with X charge counters on it." (Astral Cornucopia): its kind
    /// counters, X as cast.
    pub enters_with_x_kind_counters: bool,
    /// Lane T: Vorinclex, Monstrous Raider: counters you'd put on a permanent or player are doubled,
    /// an opponent's are halved, rounded down (`Game::vorinclex_scale`).
    pub doubles_your_counters_halves_theirs: bool,
    /// Lane T: "During your turn, nonland permanent cards in your graveyard have retrace." (Six,
    /// `Game::t8_has_retrace`)
    pub your_turn_graveyard_permanents_retrace: bool,
    /// Lane T: Descend N, "can't attack or block unless there are N or more permanent cards in your
    /// graveyard" (The Ancient One: 8; `Game::t8_descend_ok`). 0: none.
    pub fights_only_with_descend: u8,
    /// Lane T: "If damage would be dealt to you, prevent that damage and mill twice that many
    /// cards." (Angel of Suffering, `Game::t8_damage_becomes_mill`)
    pub damage_to_you_becomes_double_mill: bool,
    /// Lane S (Arwen, Weaver of Hope): each other creature you control enters with additional
    /// +1/+1 counters equal to this permanent's toughness.
    pub others_enter_with_toughness_counters: bool,
    /// Lane T: "If you would draw a card while your library has no cards in it, instead return a
    /// creature card from your graveyard to the battlefield. If you can't, you lose the game." (Out
    /// of the Tombs, game/t9.rs)
    pub empty_library_draw_returns_creature: bool,
    /// Lane C: "Nonbasic lands don't untap during their controllers' untap steps." (Back to
    /// Basics; give it an empty static too, so it's among the static sources; game/lp_c.rs)
    pub nonbasic_lands_dont_untap: bool,
    /// Lane C: "Activated abilities of creatures can't be activated." (Cursed Totem; with an empty
    /// static, game/lp_c.rs)
    pub stops_creature_abilities: bool,
    /// Lane C: "Creatures lose all abilities." (Dress Down; with an empty static, game/lp_c.rs)
    pub creatures_lose_all_abilities: bool,
    /// Lane C: "If an opponent would draw a card except the first one they draw in each of their
    /// draw steps, instead that player skips that draw and you draw a card." (Notion Thief,
    /// game/lp_c.rs)
    pub steals_opponents_extra_draws: bool,
    /// Lane C: "As an additional cost to cast this spell, you may exile any number of blue cards
    /// from your hand. This spell costs {2} less to cast for each card exiled this way." (March of
    /// Swirling Mist; `Decision::ExileBlueCardsForCost`, game/lp_c.rs)
    pub exile_blue_cards_for_two_less: bool,
    /// Lane D: prowl (CR 702.76): `alt_cost` is the prowl cost, offered only if you dealt combat
    /// damage to a player this turn with a creature that shares a creature type with this card
    /// (Latchkey Faerie: Faerie or Rogue; `Game::lpd_prowl_ok`).
    pub prowl: bool,
    /// Lane D: "Creatures you control with flying have 'Spells your opponents cast that target this
    /// creature cost {N} more to cast.'" (Jubilant Skybonder: 2; `Game::lpd_targeted_tax`)
    pub your_fliers_targeted_tax: u8,
    /// Push 4 core lane restrict's rules on attacking, blocking, casting and drawing, read in
    /// game/w4c_restrict.rs.
    pub w4c_restrict: crate::game::w4c_restrict::W4cRestrictExt,
    /// Push 3 core lane D's cost reductions and discounts, read in game/w3c_d.rs. Kept here because
    /// bolt-cards builds `CardDef` itself field by field.
    pub w3c_d: crate::game::w3c_d::W3cDExt,
    /// Cards push 4, core lane addcost: extra and alternative casting costs, read in
    /// game/w4c_addcost.rs. Kept here because bolt-cards builds `CardDef` field by field.
    pub w4c_addcost: crate::game::w4c_addcost::W4cAddcostExt,
    /// Push 4 core, lane p2: abilities this card gives to others (game/w4c_p2.rs).
    pub w4c_p2: crate::game::w4c_p2::W4cP2Ext,
    /// Push 4 lane "tokpieces": attack requirements and crewing (game/w4c_tokpieces.rs).
    pub w4c_tok: Option<&'static crate::game::w4c_tokpieces::W4cTokExt>,
    /// Core lane W4 mana (game/w4c_mana.rs).
    pub w4c_mana: W4cManaExt,
    /// Push 4, lane p4: game/w4c_p4.rs.
    pub w4c_p4: crate::game::w4c_p4::W4cP4Ext,
    /// Push 4 core lane convoke (game/w4c_convoke.rs).
    pub w4c_convoke: crate::game::w4c_convoke::W4cConvokeExt,
    /// Push 4 core, lane type: continuous type changes (game/w4c_type.rs).
    pub w4c_type: crate::game::w4c_type::W4cTypeExt,
}

/// "You may pay [mana], [life] and sacrifice or tap [creatures] rather than pay this spell's mana
/// cost." (see [`ManaExt::alt_cost_ext`])
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AltCostExt {
    pub mana: ManaCost,
    pub life: i32,
    /// Sacrifice this many creatures you control (of this WUBRG color, if any): tokens first, then
    /// the lowest mana value.
    pub sacrifice: u8,
    pub sacrifice_color: Option<u8>,
    /// Tap this many untapped creatures you control with these keywords (Sephara: four with
    /// flying).
    pub tap: u8,
    pub tap_keywords: Keywords,
    /// Return this many permanents you control with `return_subtype` to their owner's hand (Gush:
    /// two Islands): tapped ones first, the engine's choice.
    pub return_lands: u8,
    pub return_subtype: Option<&'static str>,
    /// Only while you haven't cast a spell this game (Once Upon a Time: "If this spell is the first
    /// spell you've cast this game, you may cast it without paying its mana cost.").
    pub first_spell_this_game: bool,
    /// Only while you control a permanent with this subtype (Snuff Out: "If you control a Swamp").
    pub if_you_control: Option<&'static str>,
    /// Instead of paying, the opponent gains this much life (Invigorate: "you may have an opponent
    /// gain 3 life"; one opponent).
    pub opponent_gains: i32,
    /// Lane PD: only while you have no land cards in hand; you reveal your hand (Land Grant).
    pub no_land_cards_in_hand: bool,
}

/// Which events don't cause abilities to trigger (see [`CardDef::suppresses_triggers`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suppression {
    /// "Creatures entering or dying don't cause abilities to trigger." (Hushbringer)
    CreaturesEnteringOrDying,
    /// "Artifacts and creatures entering don't cause abilities to trigger." (Doorkeeper Thrull)
    ArtifactsOrCreaturesEntering,
    /// "Permanents entering don't cause abilities of permanents your opponents control to
    /// trigger." (Elesh Norn, Mother of Machines)
    PermanentsEnteringForOpponents,
    /// "Creatures entering don't cause abilities to trigger." (Torpor Orb; CR 603.2g)
    CreaturesEntering,
}

/// Whose triggered abilities trigger an additional time (see [`CardDef::doubles_triggers_of`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerDoubler {
    /// "a Shaman or another Wizard you control" (Harmonic Prodigy).
    ShamanOrOtherWizard,
    /// "a creature you control with power N or less" (Delney).
    CreaturePowerAtMost(i32),
    /// "If a triggered ability of equipped creature triggers, that ability triggers an additional
    /// time." (Wizard's Staff): the creature it's attached to, and its own granted prowess trigger
    /// while attached (standing in for the creature's).
    EquippedCreature,
    /// "a colorless spell you control or another colorless permanent you control" (Echoes of
    /// Eternity).
    ColorlessSpellOrOtherColorlessPermanent,
    /// Lane F: "As long as [this] is equipped, if a triggered ability of [this] or an Equipment
    /// attached to it triggers, that ability triggers an additional time." (Cloud, Midgar Mercenary)
    LpFSelfOrItsEquipmentWhileEquipped,
    /// Lane PB: "If a triggered ability of another [subtype] you control triggers while you control
    /// `n` or more [subtype]s, that ability triggers an additional time." (Sanctum of All)
    LpPbOtherSubtypeWhileAtLeast(&'static str, u8),
    /// pool-grow round 10 (Veyran, Voice of Duality): a trigger of a permanent you control caused by
    /// your casting or copying an instant or sorcery spell (game/lp_pa.rs).
    LpPaInstantSorceryCastOrCopy,
}

/// What entering makes triggers happen again (see [`CardDef::entering_triggers_again`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryDoubler {
    /// Any permanent (Yarok).
    Permanent,
    /// A land (Ancient Greenwarden).
    Land,
    /// A land or a permanent with this subtype (Traveling Chocobo: Bird).
    LandOrSubtype(&'static str),
    /// An artifact or a creature, anyone's (Panharmonicon).
    ArtifactOrCreature,
    /// Lane PA: a permanent with this subtype you control (Naban: Wizard).
    LpPaSubtypeYouControl(&'static str),
    /// A legendary permanent or an artifact, anyone's (Gandalf the White; its leaving half is
    /// `LpPdExt::gandalf` in game/lp_pd.rs).
    LegendaryOrArtifact,
}

/// An Omen spell half: its name, cost, whether it's an instant, and what it does.
#[derive(Clone, Debug, PartialEq)]
pub struct Omen {
    pub name: String,
    pub cost: ManaCost,
    pub instant: bool,
    pub spell: Ability,
}

/// Prepare (Secrets of Strixhaven): "While it's prepared, you may cast a copy of its spell. Doing
/// so unprepares it." The spell half is the card's `omen`. Shared core piece (game/prepare.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Prepare {
    /// The card has a prepare spell (its `omen`).
    pub card: bool,
    /// "This creature enters prepared." (Studious First-Year)
    pub enters_prepared: bool,
}

/// How a card uses behold (see [`CardDef::behold`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Behold {
    #[default]
    No,
    /// "As an additional cost ..., you may behold a Dragon."
    May,
    /// "You may cast this spell as though it had flash if you behold a Dragon ..." (Molten Exhale).
    MayForFlash,
    /// "... behold a Dragon or pay {cost}." (Caustic Exhale)
    OrPay(ManaCost),
}

impl CardDef {
    /// A vanilla creature, mostly for tests.
    pub fn creature(name: &str, cost: &str, power: i32, toughness: i32, keywords: Keywords) -> CardDef {
        CardDef {
            name: name.to_string(),
            cost: ManaCost::parse(cost).expect("valid cost"),
            types: Types {
                creature: true,
                ..Types::default()
            },
            subtypes: Vec::new(),
            power,
            toughness,
            keywords,
            mana: None,
            spell: None,
            modes: Vec::new(),
            aura: false,
            triggers: Vec::new(),
            kicker: None,
            token: false,
            activated: Vec::new(),
            sac_for_mana: false,
            extra_cost: None,
            reduction: None,
            flashback: None,
            statics: Vec::new(),
            enters_tapped: false,
            cant_block: false,
            doesnt_untap: false,
            spell_discount: 0,
            doubles_tokens_and_counters: false,
            doubles_damage_to_opponents: false,
            free_from_hand: false,
            protection_from_everything: false,
            shuffle_instead_of_graveyard: false,
            enters_counters: None,
            ward: None,
            must_attack: false,
            not_blocked_by: None,
            opponents_creatures_enter_tapped: false,
            cant_lose: false,
            ward_life: None,
            uncounterable: false,
            no_max_hand_size: false,
            kicked_spell: None,
            extra_land_drops: 0,
            pt_opponents_graveyards: false,
            hexproof_from_instants: false,
            alt_cost: None,
            leyline: false,
            grants_flash: false,
            colors: [false; 5],
            revival_on_cast: false,
            choose_color: false,
            choose_creature_type: false,
            vivid_mana: false,
            mana_only_for_subtype: None,
            other_subtype_enter_bonus: None,
            graveyard_cast_remove_counters: 0,
            any_color_for_chosen_type: false,
            graveyard_permanents: false,
            stages: Vec::new(),
            mana_of_chosen_color: false,
            stash_player: false,
            player_hexproof: false,
            prevent_noncombat_to_others: false,
            mana_per_subtype: None,
            enters_with_x_counters: false,
            pt_per_graveyard_creature: false,
            loyalty: None,
            loyalty_abilities: Vec::new(),
            behold: Behold::No,
            second_spell_discount: 0,
            filter_mana: None,
            harmonize: false,
            omen: None,
            prepare: crate::card::Prepare {
                card: false,
                enters_prepared: false,
            },
            flash_sorceries_and_dragons: false,
            subtype_enters_with_counter: None,
            enters_tapped_unless: None,
            not_blocked_by_lesser_power: false,
            stops_activated_abilities: false,
            enter_modes: false,
            attack_triggers_again_in_mode: None,
            graveyard_lands_in_mode: None,
            mana_only_if_you_control: None,
            mana_equal_power: false,
            free_subtype_spells: None,
            enchanted_doesnt_untap: false,
            mana_only_for_creatures: false,
            doubles_damage_of_new_creatures: false,
            doubles_tokens: false,
            cast_from_graveyard_finality: false,
            your_turn_discount_per_big_creature: false,
            mana_taps_creature: false,
            any_color_for_dragon_or_omen: false,
            opponents_cant_cast_your_turn: false,
            warrior_tokens_unsacrificeable_end_step: false,
            creature_spell_discount: 0,
            color_identity: [false; 5],
            mana_commander_identity: false,
            mana_opponent_land_colors: false,
            mana_amount: 0,
            animates_big_noncreatures_your_turn: false,
            equipped_hexproof_from_monocolored: false,
            enters_tapped_unless_basics: 0,
            enters_tapped_unless_at_most_lands: None,
            offspring: None,
            grants_offspring: None,
            decayed: false,
            ward_discard: false,
            spells_have_delve: false,
            enter_as_copy: false,
            pain_colored: false,
            thriving_color: None,
            doubles_your_creatures_damage: false,
            paid_mana: None,
            enters_tapped_unless_reveal: None,
            pt_hand_size: false,
            small_creatures_unblockable: false,
            vanishing: 0,
            big_creature_spell_discount: 0,
            other_non_subtype_enters_with_counter: None,
            counter_creatures_tap_for_green: false,
            max_hand_size: 0,
            enters_counters_one_plus_others: false,
            ascend: false,
            extra_land_drop_each_player: false,
            colored_mana_only_if_you_control: None,
            mana_tap_damage: 0,
            triples_your_damage: false,
            red_green_spell_discount: 0,
            shock_land: false,
            lands_from_graveyard: false,
            lands_from_top: false,
            top_spells_min_mana_value: None,
            top_spells_subtype: None,
            entering_triggers_again: None,
            untaps_on_others_untap: false,
            pt_lands: false,
            creature_unless_devotion: None,
            mana_tap_life: 0,
            extra_color_if_you_control: None,
            mana_own_land_colors: false,
            pt_half_highest_opponent_life: false,
            damage_cant_be_prevented: false,
            your_combat_damage_cant_be_prevented: false,
            not_blocked_by_power_at_most: None,
            lethal_damage_by_power: false,
            cant_attack_twice_per_turn: false,
            lands_are_forests: false,
            unleash: false,
            fights_only_with_blessing: false,
            lands_every_basic_type: false,
            enter_as_copy_nonland: false,
            protection_from_planeswalkers_and: None,
            entwine: None,
            cast_only_during_your_combat: false,
            ferocious_mana_amount: 0,
            power_per_attack_this_turn: false,
            green_permanents_pay_life_for_g: false,
            doubles_chosen_type_triggers: false,
            any_color_for_legendary: false,
            flashback_sacrifice: 0,
            pitch_not_your_turn: None,
            last_mode_needs_commander: false,
            back: None,
            alt_cost_needs_commander: false,
            permanents_for_energy: 0,
            phyrexian: [0; 5],
            copy_artifact: false,
            copy_keeps_name: false,
            copy_only_yours: false,
            copy_keeps_abilities: false,
            no_legend_rule: false,
            split_second: false,
            stops_artifact_abilities: false,
            mana_legendary_colors: false,
            keeps_green_mana: false,
            mode_costs: Vec::new(),
            plaza_mana: false,
            umbra_armor: false,
            modal_back: false,
            soulbond_flicker: false,
            green_spell_discount: 0,
            forests_add_g: false,
            buyback_sacrifice: None,
            x_is_snow_spent: false,
            mana_per_creature: false,
            mana_only_with_lands: 0,
            shuffle_on_resolve: false,
            ward_sacrifice: 0,
            enters_counters_greatest_exiled_mv: false,
            infect: false,
            historic_become_dinosaurs: false,
            vorinclex: false,
            targeted_life_tax: 0,
            red_spell_discount: 0,
            damage_to_yours_becomes_counters: false,
            mana_per_enchantment: false,
            opponents_cant_activate_your_turn: false,
            protection_from_subtype: None,
            indestructible_at_half_life: false,
            opponents_creatures_base_toughness_one: false,
            copy_until_eot_haste: false,
            top_spells_creatures: false,
            blitz: None,
            soulbond_combat_copies: false,
            creatures_tap_any_color: false,
            tokens_tap_for_green: false,
            lands_add_same: false,
            lose_replacement: false,
            warp: None,
            morph: None,
            changeling: false,
            adventure: false,
            enchanted_stops_activations: false,
            counters_plus_one: false,
            opponents_lose_double_your_turn: false,
            life_gain_doubled: false,
            extra_draws_doubled: false,
            tokens_plus_one: None,
            tokens_plus_each: None,
            opponents_cards_exiled_with_void: false,
            nonbasic_lands_are_mountains: false,
            lands_are_swamps: false,
            creatures_abilities_haste: false,
            ward_sacrifice_nonland: false,
            reanimating_aura: false,
            reanimates_tapped: false,
            flash_cast_sacrificed: false,
            mana_ext: ManaExt::default(),
            suppresses_triggers: None,
            doubles_triggers_of: None,
            subsystems: Default::default(),
            swamps_are_creatures: false,
            attack_tax: 0,
            attack_tax_per_enchantment: false,
            clue_food_treasure: None,
            kira_trigger: None,
            modes_once_each_turn: false,
            unspent_mana_becomes_colorless: false,
            cast_only_during_your_end_step: false,
            attack_tax_player_only: false,
            cast_only_during_opponents_declare_blockers: false,
            foods_have_exiled_abilities: false,
            opponents_even_locked: false,
            goads_enchanted: false,
            lands_you_control_have: Vec::new(),
            subtype_you_control_has: None,
            aftermath: false,
            citadel: false,
            attacks_only_with_artifacts: 0,
            treasures_plus_one: None,
            one_attacker_one_blocker: false,
            colorless_spell_discount: 0,
            toxic: 0,
            enchanted_ward: None,
            opponents_creatures_die_exiled: false,
            class_token_replacements: Vec::new(),
            players_cant_activate_loyalty: false,
            opponents_cant_gain_life: false,
            prevents_half_damage_to_you_and_yours: false,
            damage_to_a_player_other_loses: None,
            chosen_type_mana_uncounterable: false,
            triples_mana_tapped: false,
            your_artifacts_are_food_your_turn: false,
            other_creatures_are_food_artifacts: false,
            opponents_cant_make_you_sacrifice: false,
            exiles_opponents_cards_to_play: false,
            loyalty_at_instant_speed: false,
            other_creatures_have: Vec::new(),
            your_creature_spells_uncounterable: false,
            your_color_spells_uncounterable: None,
            your_nontoken_creatures_have_riot: false,
            opponents_life_gain_becomes_loss: false,
            opponents_draw_at_most_one: false,
            overload_spell: None,
            others_of_chosen_type_enter_with_counter: false,
            triples_creature_tokens: false,
            lands_in_graveyard_have_dredge: None,
            first_tokens_copy_equipped: false,
            fights_only_if_creature_died: false,
            soulbond_damage_draw: false,
            your_subtypes_tap_for_green: &[],
            proliferate_twice: false,
            untargetable_by_opponents_abilities: false,
            enchanted_creature_type_becomes: None,
            your_creatures_every_creature_type: false,
            opponents_cast_only_from_hand: false,
            your_minus_counters_minus_one: false,
            opponents_searches_exiled_for_you: false,
            your_planeswalkers_have_loyalty: Vec::new(),
            artifact_tokens_plus_one: None,
            begins_game_with_luck_counter: false,
            loyalty_plus_instants_sorceries_cast: false,
            doubles_plus_counters_on_your_creatures: false,
            enchanted_cant_become_untapped: false,
            enchanted_cant_have_counters: false,
            cant_attack_during_extra_turns: false,
            castable_while_searching: false,
            ward_sacrifice_creature: false,
            paradigm: false,
            loyalty_twice_each_turn: false,
            enchanted_card_types_become: None,
            your_nontoken_creatures_are_forest_lands: false,
            attached_colors_become: None,
            protection_chosen_card_type: false,
            skip_draw_step: false,
            creatures_untap_on_others_untap: false,
            teeg_lock: false,
            max_hand_plus: 0,
            opponents_max_hand_minus: 0,
            win_on_empty_draw: false,
            extra_upkeep_for_enchanted: false,
            zones: ZonesExt::default(),
            choose_number: None,
            defense: None,
            modes_once_ever: false,
            opponents_noncreature_mv_at_most_lands: false,
            station_creature_at: 0,
            attached_type_protection: 0,
            prevents_damage_to_your_attackers: false,
            creatures_dont_untap: false,
            controls_enchanted: false,
            attached_all_creature_types: false,
            others_hexproof_from_own_colors: false,
            copy_adds_changeling: false,
            creature_type_choices: &[],
            lp_b: LpBExt::default(),
            lp_r: LpRExt::default(),
            lp_p: LpPExt::default(),
            lp_f: LpFExt::default(),
            lp_x: LpXExt::default(),
            lp_a: LpAExt::default(),
            lp_o: LpOExt::default(),
            lp_u: LpUExt::default(),
            lp_q: LpQExt::default(),
            lp_v: LpVExt::default(),
            lp_mill: LpMillExt::default(),
            mp_pb: MpPbExt::default(),
            lp_tax: LpTaxExt::default(),
            lp_dk: LpDkExt::default(),
            lp_cl: LpClExt::default(),
            lp_jn: LpJnExt::default(),
            lp_ns: LpNsExt::default(),
            lp_hz: LpHzExt::default(),
            lp_gu: LpGuExt::default(),
            lp_pd: LpPdExt::default(),
            mp_pa: MpPaExt::default(),
            lp_pa: LpPaExt::default(),
            lp_pb: LpPbExt::default(),
            mp_pc: MpPcExt::default(),
            lp_pc: LpPcExt::default(),
            gr_pc: GrowPcExt::default(),
            gr_pd: GrowPdExt::default(),
            mp_mb: MpMbExt::default(),
        }
    }

    /// An instant or sorcery, mostly for tests.
    pub fn spell(name: &str, cost: &str, instant: bool, ability: Ability) -> CardDef {
        CardDef {
            name: name.to_string(),
            cost: ManaCost::parse(cost).expect("valid cost"),
            types: Types {
                instant,
                sorcery: !instant,
                ..Types::default()
            },
            subtypes: Vec::new(),
            power: 0,
            toughness: 0,
            keywords: Keywords::NONE,
            mana: None,
            spell: Some(ability),
            modes: Vec::new(),
            aura: false,
            triggers: Vec::new(),
            kicker: None,
            token: false,
            activated: Vec::new(),
            sac_for_mana: false,
            extra_cost: None,
            reduction: None,
            flashback: None,
            statics: Vec::new(),
            enters_tapped: false,
            cant_block: false,
            doesnt_untap: false,
            spell_discount: 0,
            doubles_tokens_and_counters: false,
            doubles_damage_to_opponents: false,
            free_from_hand: false,
            protection_from_everything: false,
            shuffle_instead_of_graveyard: false,
            enters_counters: None,
            ward: None,
            must_attack: false,
            not_blocked_by: None,
            opponents_creatures_enter_tapped: false,
            cant_lose: false,
            ward_life: None,
            uncounterable: false,
            no_max_hand_size: false,
            kicked_spell: None,
            extra_land_drops: 0,
            pt_opponents_graveyards: false,
            hexproof_from_instants: false,
            alt_cost: None,
            leyline: false,
            grants_flash: false,
            colors: [false; 5],
            revival_on_cast: false,
            choose_color: false,
            choose_creature_type: false,
            vivid_mana: false,
            mana_only_for_subtype: None,
            other_subtype_enter_bonus: None,
            graveyard_cast_remove_counters: 0,
            any_color_for_chosen_type: false,
            graveyard_permanents: false,
            stages: Vec::new(),
            mana_of_chosen_color: false,
            stash_player: false,
            player_hexproof: false,
            prevent_noncombat_to_others: false,
            mana_per_subtype: None,
            enters_with_x_counters: false,
            pt_per_graveyard_creature: false,
            loyalty: None,
            loyalty_abilities: Vec::new(),
            behold: Behold::No,
            second_spell_discount: 0,
            filter_mana: None,
            harmonize: false,
            omen: None,
            prepare: crate::card::Prepare {
                card: false,
                enters_prepared: false,
            },
            flash_sorceries_and_dragons: false,
            subtype_enters_with_counter: None,
            enters_tapped_unless: None,
            not_blocked_by_lesser_power: false,
            stops_activated_abilities: false,
            enter_modes: false,
            attack_triggers_again_in_mode: None,
            graveyard_lands_in_mode: None,
            mana_only_if_you_control: None,
            mana_equal_power: false,
            free_subtype_spells: None,
            enchanted_doesnt_untap: false,
            mana_only_for_creatures: false,
            doubles_damage_of_new_creatures: false,
            doubles_tokens: false,
            cast_from_graveyard_finality: false,
            your_turn_discount_per_big_creature: false,
            mana_taps_creature: false,
            any_color_for_dragon_or_omen: false,
            opponents_cant_cast_your_turn: false,
            warrior_tokens_unsacrificeable_end_step: false,
            creature_spell_discount: 0,
            color_identity: [false; 5],
            mana_commander_identity: false,
            mana_opponent_land_colors: false,
            mana_amount: 0,
            animates_big_noncreatures_your_turn: false,
            equipped_hexproof_from_monocolored: false,
            enters_tapped_unless_basics: 0,
            enters_tapped_unless_at_most_lands: None,
            offspring: None,
            grants_offspring: None,
            decayed: false,
            ward_discard: false,
            spells_have_delve: false,
            enter_as_copy: false,
            pain_colored: false,
            thriving_color: None,
            doubles_your_creatures_damage: false,
            paid_mana: None,
            enters_tapped_unless_reveal: None,
            pt_hand_size: false,
            small_creatures_unblockable: false,
            vanishing: 0,
            big_creature_spell_discount: 0,
            other_non_subtype_enters_with_counter: None,
            counter_creatures_tap_for_green: false,
            max_hand_size: 0,
            enters_counters_one_plus_others: false,
            ascend: false,
            extra_land_drop_each_player: false,
            colored_mana_only_if_you_control: None,
            mana_tap_damage: 0,
            triples_your_damage: false,
            red_green_spell_discount: 0,
            shock_land: false,
            lands_from_graveyard: false,
            lands_from_top: false,
            top_spells_min_mana_value: None,
            top_spells_subtype: None,
            entering_triggers_again: None,
            untaps_on_others_untap: false,
            pt_lands: false,
            creature_unless_devotion: None,
            mana_tap_life: 0,
            extra_color_if_you_control: None,
            mana_own_land_colors: false,
            pt_half_highest_opponent_life: false,
            damage_cant_be_prevented: false,
            your_combat_damage_cant_be_prevented: false,
            not_blocked_by_power_at_most: None,
            lethal_damage_by_power: false,
            cant_attack_twice_per_turn: false,
            lands_are_forests: false,
            unleash: false,
            fights_only_with_blessing: false,
            lands_every_basic_type: false,
            enter_as_copy_nonland: false,
            protection_from_planeswalkers_and: None,
            entwine: None,
            cast_only_during_your_combat: false,
            ferocious_mana_amount: 0,
            power_per_attack_this_turn: false,
            green_permanents_pay_life_for_g: false,
            doubles_chosen_type_triggers: false,
            any_color_for_legendary: false,
            flashback_sacrifice: 0,
            pitch_not_your_turn: None,
            last_mode_needs_commander: false,
            back: None,
            alt_cost_needs_commander: false,
            permanents_for_energy: 0,
            phyrexian: [0; 5],
            copy_artifact: false,
            copy_keeps_name: false,
            copy_only_yours: false,
            copy_keeps_abilities: false,
            no_legend_rule: false,
            split_second: false,
            stops_artifact_abilities: false,
            mana_legendary_colors: false,
            keeps_green_mana: false,
            mode_costs: Vec::new(),
            plaza_mana: false,
            umbra_armor: false,
            modal_back: false,
            soulbond_flicker: false,
            green_spell_discount: 0,
            forests_add_g: false,
            buyback_sacrifice: None,
            x_is_snow_spent: false,
            mana_per_creature: false,
            mana_only_with_lands: 0,
            shuffle_on_resolve: false,
            ward_sacrifice: 0,
            enters_counters_greatest_exiled_mv: false,
            infect: false,
            historic_become_dinosaurs: false,
            vorinclex: false,
            targeted_life_tax: 0,
            red_spell_discount: 0,
            damage_to_yours_becomes_counters: false,
            mana_per_enchantment: false,
            opponents_cant_activate_your_turn: false,
            protection_from_subtype: None,
            indestructible_at_half_life: false,
            opponents_creatures_base_toughness_one: false,
            copy_until_eot_haste: false,
            top_spells_creatures: false,
            blitz: None,
            soulbond_combat_copies: false,
            creatures_tap_any_color: false,
            tokens_tap_for_green: false,
            lands_add_same: false,
            lose_replacement: false,
            warp: None,
            morph: None,
            changeling: false,
            adventure: false,
            enchanted_stops_activations: false,
            counters_plus_one: false,
            opponents_lose_double_your_turn: false,
            life_gain_doubled: false,
            extra_draws_doubled: false,
            tokens_plus_one: None,
            tokens_plus_each: None,
            opponents_cards_exiled_with_void: false,
            nonbasic_lands_are_mountains: false,
            lands_are_swamps: false,
            creatures_abilities_haste: false,
            ward_sacrifice_nonland: false,
            reanimating_aura: false,
            reanimates_tapped: false,
            flash_cast_sacrificed: false,
            mana_ext: ManaExt::default(),
            suppresses_triggers: None,
            doubles_triggers_of: None,
            subsystems: Default::default(),
            swamps_are_creatures: false,
            attack_tax: 0,
            attack_tax_per_enchantment: false,
            clue_food_treasure: None,
            kira_trigger: None,
            modes_once_each_turn: false,
            unspent_mana_becomes_colorless: false,
            cast_only_during_your_end_step: false,
            attack_tax_player_only: false,
            cast_only_during_opponents_declare_blockers: false,
            foods_have_exiled_abilities: false,
            opponents_even_locked: false,
            goads_enchanted: false,
            lands_you_control_have: Vec::new(),
            subtype_you_control_has: None,
            aftermath: false,
            citadel: false,
            attacks_only_with_artifacts: 0,
            treasures_plus_one: None,
            one_attacker_one_blocker: false,
            colorless_spell_discount: 0,
            toxic: 0,
            enchanted_ward: None,
            opponents_creatures_die_exiled: false,
            class_token_replacements: Vec::new(),
            players_cant_activate_loyalty: false,
            opponents_cant_gain_life: false,
            prevents_half_damage_to_you_and_yours: false,
            damage_to_a_player_other_loses: None,
            chosen_type_mana_uncounterable: false,
            triples_mana_tapped: false,
            your_artifacts_are_food_your_turn: false,
            other_creatures_are_food_artifacts: false,
            opponents_cant_make_you_sacrifice: false,
            exiles_opponents_cards_to_play: false,
            loyalty_at_instant_speed: false,
            other_creatures_have: Vec::new(),
            your_creature_spells_uncounterable: false,
            your_color_spells_uncounterable: None,
            your_nontoken_creatures_have_riot: false,
            opponents_life_gain_becomes_loss: false,
            opponents_draw_at_most_one: false,
            overload_spell: None,
            others_of_chosen_type_enter_with_counter: false,
            triples_creature_tokens: false,
            lands_in_graveyard_have_dredge: None,
            first_tokens_copy_equipped: false,
            fights_only_if_creature_died: false,
            soulbond_damage_draw: false,
            your_subtypes_tap_for_green: &[],
            proliferate_twice: false,
            untargetable_by_opponents_abilities: false,
            enchanted_creature_type_becomes: None,
            your_creatures_every_creature_type: false,
            opponents_cast_only_from_hand: false,
            your_minus_counters_minus_one: false,
            opponents_searches_exiled_for_you: false,
            your_planeswalkers_have_loyalty: Vec::new(),
            artifact_tokens_plus_one: None,
            begins_game_with_luck_counter: false,
            loyalty_plus_instants_sorceries_cast: false,
            doubles_plus_counters_on_your_creatures: false,
            enchanted_cant_become_untapped: false,
            enchanted_cant_have_counters: false,
            cant_attack_during_extra_turns: false,
            castable_while_searching: false,
            ward_sacrifice_creature: false,
            paradigm: false,
            loyalty_twice_each_turn: false,
            enchanted_card_types_become: None,
            your_nontoken_creatures_are_forest_lands: false,
            attached_colors_become: None,
            protection_chosen_card_type: false,
            skip_draw_step: false,
            creatures_untap_on_others_untap: false,
            teeg_lock: false,
            max_hand_plus: 0,
            opponents_max_hand_minus: 0,
            win_on_empty_draw: false,
            extra_upkeep_for_enchanted: false,
            zones: ZonesExt::default(),
            choose_number: None,
            defense: None,
            modes_once_ever: false,
            opponents_noncreature_mv_at_most_lands: false,
            station_creature_at: 0,
            attached_type_protection: 0,
            prevents_damage_to_your_attackers: false,
            creatures_dont_untap: false,
            controls_enchanted: false,
            attached_all_creature_types: false,
            others_hexproof_from_own_colors: false,
            copy_adds_changeling: false,
            creature_type_choices: &[],
            lp_b: LpBExt::default(),
            lp_r: LpRExt::default(),
            lp_p: LpPExt::default(),
            lp_f: LpFExt::default(),
            lp_x: LpXExt::default(),
            lp_a: LpAExt::default(),
            lp_o: LpOExt::default(),
            lp_u: LpUExt::default(),
            lp_q: LpQExt::default(),
            lp_v: LpVExt::default(),
            lp_mill: LpMillExt::default(),
            mp_pb: MpPbExt::default(),
            lp_tax: LpTaxExt::default(),
            lp_dk: LpDkExt::default(),
            lp_cl: LpClExt::default(),
            lp_jn: LpJnExt::default(),
            lp_ns: LpNsExt::default(),
            lp_hz: LpHzExt::default(),
            lp_gu: LpGuExt::default(),
            lp_pd: LpPdExt::default(),
            mp_pa: MpPaExt::default(),
            lp_pa: LpPaExt::default(),
            lp_pb: LpPbExt::default(),
            mp_pc: MpPcExt::default(),
            lp_pc: LpPcExt::default(),
            gr_pc: GrowPcExt::default(),
            gr_pd: GrowPdExt::default(),
            mp_mb: MpMbExt::default(),
        }
    }

    /// A basic land that taps for one color.
    pub fn basic_land(name: &str, color: crate::Color) -> CardDef {
        CardDef {
            name: name.to_string(),
            cost: ManaCost::default(),
            types: Types {
                land: true,
                basic: true,
                ..Types::default()
            },
            subtypes: vec![name.to_string()],
            power: 0,
            toughness: 0,
            keywords: Keywords::NONE,
            mana: Some(ManaSource::of(&[color])),
            spell: None,
            modes: Vec::new(),
            aura: false,
            triggers: Vec::new(),
            kicker: None,
            token: false,
            activated: Vec::new(),
            sac_for_mana: false,
            extra_cost: None,
            reduction: None,
            flashback: None,
            statics: Vec::new(),
            enters_tapped: false,
            cant_block: false,
            doesnt_untap: false,
            spell_discount: 0,
            doubles_tokens_and_counters: false,
            doubles_damage_to_opponents: false,
            free_from_hand: false,
            protection_from_everything: false,
            shuffle_instead_of_graveyard: false,
            enters_counters: None,
            ward: None,
            must_attack: false,
            not_blocked_by: None,
            opponents_creatures_enter_tapped: false,
            cant_lose: false,
            ward_life: None,
            uncounterable: false,
            no_max_hand_size: false,
            kicked_spell: None,
            extra_land_drops: 0,
            pt_opponents_graveyards: false,
            hexproof_from_instants: false,
            alt_cost: None,
            leyline: false,
            grants_flash: false,
            colors: [false; 5],
            revival_on_cast: false,
            choose_color: false,
            choose_creature_type: false,
            vivid_mana: false,
            mana_only_for_subtype: None,
            other_subtype_enter_bonus: None,
            graveyard_cast_remove_counters: 0,
            any_color_for_chosen_type: false,
            graveyard_permanents: false,
            stages: Vec::new(),
            mana_of_chosen_color: false,
            stash_player: false,
            player_hexproof: false,
            prevent_noncombat_to_others: false,
            mana_per_subtype: None,
            enters_with_x_counters: false,
            pt_per_graveyard_creature: false,
            loyalty: None,
            loyalty_abilities: Vec::new(),
            behold: Behold::No,
            second_spell_discount: 0,
            filter_mana: None,
            harmonize: false,
            omen: None,
            prepare: crate::card::Prepare {
                card: false,
                enters_prepared: false,
            },
            flash_sorceries_and_dragons: false,
            subtype_enters_with_counter: None,
            enters_tapped_unless: None,
            not_blocked_by_lesser_power: false,
            stops_activated_abilities: false,
            enter_modes: false,
            attack_triggers_again_in_mode: None,
            graveyard_lands_in_mode: None,
            mana_only_if_you_control: None,
            mana_equal_power: false,
            free_subtype_spells: None,
            enchanted_doesnt_untap: false,
            mana_only_for_creatures: false,
            doubles_damage_of_new_creatures: false,
            doubles_tokens: false,
            cast_from_graveyard_finality: false,
            your_turn_discount_per_big_creature: false,
            mana_taps_creature: false,
            any_color_for_dragon_or_omen: false,
            opponents_cant_cast_your_turn: false,
            warrior_tokens_unsacrificeable_end_step: false,
            creature_spell_discount: 0,
            color_identity: [false; 5],
            mana_commander_identity: false,
            mana_opponent_land_colors: false,
            mana_amount: 0,
            animates_big_noncreatures_your_turn: false,
            equipped_hexproof_from_monocolored: false,
            enters_tapped_unless_basics: 0,
            enters_tapped_unless_at_most_lands: None,
            offspring: None,
            grants_offspring: None,
            decayed: false,
            ward_discard: false,
            spells_have_delve: false,
            enter_as_copy: false,
            pain_colored: false,
            thriving_color: None,
            doubles_your_creatures_damage: false,
            paid_mana: None,
            enters_tapped_unless_reveal: None,
            pt_hand_size: false,
            small_creatures_unblockable: false,
            vanishing: 0,
            big_creature_spell_discount: 0,
            other_non_subtype_enters_with_counter: None,
            counter_creatures_tap_for_green: false,
            max_hand_size: 0,
            enters_counters_one_plus_others: false,
            ascend: false,
            extra_land_drop_each_player: false,
            colored_mana_only_if_you_control: None,
            mana_tap_damage: 0,
            triples_your_damage: false,
            red_green_spell_discount: 0,
            shock_land: false,
            lands_from_graveyard: false,
            lands_from_top: false,
            top_spells_min_mana_value: None,
            top_spells_subtype: None,
            entering_triggers_again: None,
            untaps_on_others_untap: false,
            pt_lands: false,
            creature_unless_devotion: None,
            mana_tap_life: 0,
            extra_color_if_you_control: None,
            mana_own_land_colors: false,
            pt_half_highest_opponent_life: false,
            damage_cant_be_prevented: false,
            your_combat_damage_cant_be_prevented: false,
            not_blocked_by_power_at_most: None,
            lethal_damage_by_power: false,
            cant_attack_twice_per_turn: false,
            lands_are_forests: false,
            unleash: false,
            fights_only_with_blessing: false,
            lands_every_basic_type: false,
            enter_as_copy_nonland: false,
            protection_from_planeswalkers_and: None,
            entwine: None,
            cast_only_during_your_combat: false,
            ferocious_mana_amount: 0,
            power_per_attack_this_turn: false,
            green_permanents_pay_life_for_g: false,
            doubles_chosen_type_triggers: false,
            any_color_for_legendary: false,
            flashback_sacrifice: 0,
            pitch_not_your_turn: None,
            last_mode_needs_commander: false,
            back: None,
            alt_cost_needs_commander: false,
            permanents_for_energy: 0,
            phyrexian: [0; 5],
            copy_artifact: false,
            copy_keeps_name: false,
            copy_only_yours: false,
            copy_keeps_abilities: false,
            no_legend_rule: false,
            split_second: false,
            stops_artifact_abilities: false,
            mana_legendary_colors: false,
            keeps_green_mana: false,
            mode_costs: Vec::new(),
            plaza_mana: false,
            umbra_armor: false,
            modal_back: false,
            soulbond_flicker: false,
            green_spell_discount: 0,
            forests_add_g: false,
            buyback_sacrifice: None,
            x_is_snow_spent: false,
            mana_per_creature: false,
            mana_only_with_lands: 0,
            shuffle_on_resolve: false,
            ward_sacrifice: 0,
            enters_counters_greatest_exiled_mv: false,
            infect: false,
            historic_become_dinosaurs: false,
            vorinclex: false,
            targeted_life_tax: 0,
            red_spell_discount: 0,
            damage_to_yours_becomes_counters: false,
            mana_per_enchantment: false,
            opponents_cant_activate_your_turn: false,
            protection_from_subtype: None,
            indestructible_at_half_life: false,
            opponents_creatures_base_toughness_one: false,
            copy_until_eot_haste: false,
            top_spells_creatures: false,
            blitz: None,
            soulbond_combat_copies: false,
            creatures_tap_any_color: false,
            tokens_tap_for_green: false,
            lands_add_same: false,
            lose_replacement: false,
            warp: None,
            morph: None,
            changeling: false,
            adventure: false,
            enchanted_stops_activations: false,
            counters_plus_one: false,
            opponents_lose_double_your_turn: false,
            life_gain_doubled: false,
            extra_draws_doubled: false,
            tokens_plus_one: None,
            tokens_plus_each: None,
            opponents_cards_exiled_with_void: false,
            nonbasic_lands_are_mountains: false,
            lands_are_swamps: false,
            creatures_abilities_haste: false,
            ward_sacrifice_nonland: false,
            reanimating_aura: false,
            reanimates_tapped: false,
            flash_cast_sacrificed: false,
            mana_ext: ManaExt::default(),
            suppresses_triggers: None,
            doubles_triggers_of: None,
            subsystems: Default::default(),
            swamps_are_creatures: false,
            attack_tax: 0,
            attack_tax_per_enchantment: false,
            clue_food_treasure: None,
            kira_trigger: None,
            modes_once_each_turn: false,
            unspent_mana_becomes_colorless: false,
            cast_only_during_your_end_step: false,
            attack_tax_player_only: false,
            cast_only_during_opponents_declare_blockers: false,
            foods_have_exiled_abilities: false,
            opponents_even_locked: false,
            goads_enchanted: false,
            lands_you_control_have: Vec::new(),
            subtype_you_control_has: None,
            aftermath: false,
            citadel: false,
            attacks_only_with_artifacts: 0,
            treasures_plus_one: None,
            one_attacker_one_blocker: false,
            colorless_spell_discount: 0,
            toxic: 0,
            enchanted_ward: None,
            opponents_creatures_die_exiled: false,
            class_token_replacements: Vec::new(),
            players_cant_activate_loyalty: false,
            opponents_cant_gain_life: false,
            prevents_half_damage_to_you_and_yours: false,
            damage_to_a_player_other_loses: None,
            chosen_type_mana_uncounterable: false,
            triples_mana_tapped: false,
            your_artifacts_are_food_your_turn: false,
            other_creatures_are_food_artifacts: false,
            opponents_cant_make_you_sacrifice: false,
            exiles_opponents_cards_to_play: false,
            loyalty_at_instant_speed: false,
            other_creatures_have: Vec::new(),
            your_creature_spells_uncounterable: false,
            your_color_spells_uncounterable: None,
            your_nontoken_creatures_have_riot: false,
            opponents_life_gain_becomes_loss: false,
            opponents_draw_at_most_one: false,
            overload_spell: None,
            others_of_chosen_type_enter_with_counter: false,
            triples_creature_tokens: false,
            lands_in_graveyard_have_dredge: None,
            first_tokens_copy_equipped: false,
            fights_only_if_creature_died: false,
            soulbond_damage_draw: false,
            your_subtypes_tap_for_green: &[],
            proliferate_twice: false,
            untargetable_by_opponents_abilities: false,
            enchanted_creature_type_becomes: None,
            your_creatures_every_creature_type: false,
            opponents_cast_only_from_hand: false,
            your_minus_counters_minus_one: false,
            opponents_searches_exiled_for_you: false,
            your_planeswalkers_have_loyalty: Vec::new(),
            artifact_tokens_plus_one: None,
            begins_game_with_luck_counter: false,
            loyalty_plus_instants_sorceries_cast: false,
            doubles_plus_counters_on_your_creatures: false,
            enchanted_cant_become_untapped: false,
            enchanted_cant_have_counters: false,
            cant_attack_during_extra_turns: false,
            castable_while_searching: false,
            ward_sacrifice_creature: false,
            paradigm: false,
            loyalty_twice_each_turn: false,
            enchanted_card_types_become: None,
            your_nontoken_creatures_are_forest_lands: false,
            attached_colors_become: None,
            protection_chosen_card_type: false,
            skip_draw_step: false,
            creatures_untap_on_others_untap: false,
            teeg_lock: false,
            max_hand_plus: 0,
            opponents_max_hand_minus: 0,
            win_on_empty_draw: false,
            extra_upkeep_for_enchanted: false,
            zones: ZonesExt::default(),
            choose_number: None,
            defense: None,
            modes_once_ever: false,
            opponents_noncreature_mv_at_most_lands: false,
            station_creature_at: 0,
            attached_type_protection: 0,
            prevents_damage_to_your_attackers: false,
            creatures_dont_untap: false,
            controls_enchanted: false,
            attached_all_creature_types: false,
            others_hexproof_from_own_colors: false,
            copy_adds_changeling: false,
            creature_type_choices: &[],
            lp_b: LpBExt::default(),
            lp_r: LpRExt::default(),
            lp_p: LpPExt::default(),
            lp_f: LpFExt::default(),
            lp_x: LpXExt::default(),
            lp_a: LpAExt::default(),
            lp_o: LpOExt::default(),
            lp_u: LpUExt::default(),
            lp_q: LpQExt::default(),
            lp_v: LpVExt::default(),
            lp_mill: LpMillExt::default(),
            mp_pb: MpPbExt::default(),
            lp_tax: LpTaxExt::default(),
            lp_dk: LpDkExt::default(),
            lp_cl: LpClExt::default(),
            lp_jn: LpJnExt::default(),
            lp_ns: LpNsExt::default(),
            lp_hz: LpHzExt::default(),
            lp_gu: LpGuExt::default(),
            lp_pd: LpPdExt::default(),
            mp_pa: MpPaExt::default(),
            lp_pa: LpPaExt::default(),
            lp_pb: LpPbExt::default(),
            mp_pc: MpPcExt::default(),
            lp_pc: LpPcExt::default(),
            gr_pc: GrowPcExt::default(),
            gr_pd: GrowPdExt::default(),
            mp_mb: MpMbExt::default(),
        }
    }
}

/// A card's objects-and-zones pieces added by the Mac C theme (see [`CardDef::zones`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ZonesExt {
    /// As a clone that entered as a copy (`enter_as_copy`): these creature types in addition to the
    /// copied ones (Glasspool Mimic: Shapeshifter Rogue; Phantasmal Image: Illusion; Mockingbird:
    /// Bird).
    pub copy_adds_subtypes: &'static [&'static str],
    /// As a clone that entered as a copy: these keywords too (Mockingbird: flying).
    pub copy_adds_keywords: Keywords,
    /// As a clone that entered as a copy: "When this creature becomes the target of a spell or
    /// ability, sacrifice it." (Phantasmal Image)
    pub copy_sacrifice_when_targeted: bool,
    /// As a clone that entered as a copy: "At the beginning of your upkeep, if this creature isn't
    /// a token, create a token that's a copy of this creature." (Progenitor Mimic,
    /// `Object::upkeep_copy_token`)
    pub copy_adds_upkeep_token_copy: bool,
    /// "This creature enters with X +1/+1 counters on it, where X is the greatest power among other
    /// creatures you control." (Prime Speaker Zegana)
    pub enters_with_greatest_other_power_counters: bool,
    /// It may copy only a creature with mana value at most the mana spent to cast it (Mockingbird).
    pub copy_mv_at_most_spent: bool,
    /// With `shock_land`: the life it asks for instead of 2 (Volcanic Fissure: 3).
    pub shock_life: i32,
    /// With `enter_as_copy`: it may copy an artifact or a non-Aura enchantment only (Mirrormade).
    pub copy_artifact_or_enchantment: bool,
    /// "You may have this land enter tapped as a copy of any land on the battlefield." (Vesuva): asked
    /// as it enters, however it enters (`Object::land_copy_pending`).
    pub enters_as_land_copy_tapped: bool,
    /// The card has no mana cost (CR 202.1b): it can't be cast unless something lets it be cast
    /// without paying its mana cost (Glimpse of Tomorrow: suspend).
    pub no_mana_cost: bool,
    /// "You may cast artifact spells and colorless spells from the top of your library." (Mystic
    /// Forge)
    pub top_spells_artifact_or_colorless: bool,
    /// "You may cast this card from your graveyard or from exile." (Squee, the Immortal): its owner
    /// may cast it from either zone, with its normal timing and cost.
    pub cast_from_graveyard_or_exile: bool,
    /// "You may cast spells with flash or flying from the top of your library." (Errant and Giada):
    /// printed flash or flying.
    pub top_spells_flash_or_flying: bool,
    /// "As long as you've cast a spell this turn, you may play cards from the top of your library."
    /// (Fortune Teller's Talent, level 2): while this permanent is at this Class level or higher (1:
    /// always). 0: none.
    pub top_cards_if_cast_spell_at_level: u8,
    /// "This artifact enters with N [kind] counters on it." (Wishclaw Talisman: three wish counters,
    /// `Object::kind_counters`).
    pub enters_with_kind_counters: u8,
    /// "For each non-Human creature you control, you may have that creature assign its combat
    /// damage as though it weren't blocked." (Zilortha, Apex of Ikoria; `Decision::AssignAsThoughUnblocked`)
    pub nonhuman_assign_as_unblocked: bool,
    /// Spark Double: with `enter_as_copy`, it copies a creature or planeswalker you control, enters
    /// with an additional +1/+1 counter (a creature) or loyalty counter (a planeswalker), and isn't
    /// legendary.
    pub copy_spark_double: bool,
    /// With `enter_as_copy`: it may copy an artifact only (Sculpting Steel), or with
    /// `copy_equipment_only` an Equipment only (Masterwork of Ingenuity).
    pub copy_artifact_only: bool,
    pub copy_equipment_only: bool,
    /// "This spell can't be copied." (See Double): a copy of it is never put on the stack
    /// (CR 707.10).
    pub cant_be_copied: bool,
    /// "Choose one. If an opponent has `n` or more cards in their graveyard, you may choose both
    /// instead." (See Double: 8): the last mode (both) is offered only then, checked as it's cast.
    pub last_mode_needs_opponent_graveyard: u8,
    /// "Spells you control can't be countered." (Chimil, the Inner Sun)
    pub your_spells_uncounterable: bool,
    /// "This land is every nonbasic land type." (Planar Nexus, CR 205.3i), a characteristic-defining
    /// ability (CR 604.3): `has_subtype` is true for each nonbasic land type.
    pub every_nonbasic_land_type: bool,
    /// "Metalcraft — {T}: Add {C} for each [subtype] you control. Activate only if you control N or
    /// more artifacts." (Urza's Workshop: ("Urza's", 3)): while you control N artifacts, one tap makes
    /// one mana per permanent with the subtype; otherwise its plain `mana`.
    pub mana_per_subtype_with_artifacts: Option<(&'static str, u8)>,
    /// "This mana can't be spent to cast a nonartifact spell." (the Powerstone token)
    pub mana_not_for_nonartifact_spells: bool,
    /// "You may cast colorless spells and artifact spells as though they had flash." (Liberator,
    /// Urza's Battlethopter)
    pub colorless_and_artifact_flash: bool,
    /// With `ImprintNonartifactNonlandFromHand`: it imprints a colorless card with mana value at
    /// least this instead (Ugin's Labyrinth: 7).
    pub imprint_colorless_mv_at_least: u8,
    /// "{T}: Add {C}. If a card is exiled with this land, add {C}{C} instead." (Ugin's Labyrinth):
    /// two mana while its imprinted card (`Object::hideaway`) is still in exile.
    pub mana_two_if_imprinted: bool,
    /// "If this land would enter, sacrifice two untapped lands instead. If you do, put this land
    /// onto the battlefield. If you don't, put it into its owner's graveyard." (Scorched Ruins): as it
    /// is played, `Decision::SacrificeTwoUntappedLands`; without two other untapped lands it goes to
    /// the graveyard.
    pub enters_sacrificing_two_untapped_lands: bool,
    /// A Room (CR 709.5): a split enchantment whose halves are doors. Casting a half puts it onto
    /// the battlefield with that door unlocked (`Game::room_doors`); a locked door is unlocked as a
    /// sorcery-speed special action for its mana cost (`Action::Activate(room, ROOM_UNLOCK + door)`).
    /// The left door's abilities (`CardDef`'s own) apply only while it's unlocked; the right door's
    /// are "when you unlock this door" triggers (`When::UnlockThisDoor(1)`).
    pub room: bool,
    /// The Mimeoplasm: "As this enters, you may exile two creature cards from graveyards. If you do,
    /// it enters as a copy of one of those cards with a number of additional +1/+1 counters on it
    /// equal to the power of the other card." (`Decision::EnterAsCopy`, asked twice: the card to
    /// copy, then the other; game/s13.rs)
    pub enters_as_copy_of_exiled_graveyard_creature: bool,
    /// Conspire (CR 702.78): "As you cast this spell, you may tap two untapped creatures you control
    /// that share a color with it. When you do, copy it and you may choose a new target for the
    /// copy." `Action::CastWith` names the first creature, `Decision::PayWithObjects` the second;
    /// `S16Effect::CopyIfConspired` (on `When::YouCastThis`) makes the copy (game/s16.rs).
    pub conspire: bool,
    /// Lae'zel, Vlaakith's Champion: counters you'd put on a creature or planeswalker you control or
    /// on yourself are that many plus one of each kind (`Game::s16_laezel_plus`).
    pub your_counters_plus_one: bool,
    /// Lane S (Light-Paws, game/lp_s.rs): "Enchanted creature is legendary" (On Serra's Wings).
    pub enchanted_is_legendary: bool,
    /// "Prevent all damage that would be dealt by enchanted creature." (Temporal Isolation)
    pub enchanted_deals_no_damage: bool,
    /// "Enchanted creature can't attack or block." Its abilities granted to the creature
    /// (`Activated::granted_to_attached`) still work if the creature lost all abilities (Heliod's
    /// Punishment: "It loses all abilities and has ...").
    pub enchanted_cant_attack_or_block: bool,
    /// "You may cast Aura and Equipment spells as though they had flash." (Sigarda's Aid)
    pub aura_equipment_flash: bool,
    /// "You may cast this spell as though it had flash if it targets a commander." (Timely Ward,
    /// with `Filter::commander_unless_sorcery_timing` on its target)
    pub flash_if_targets_commander: bool,
    /// Umbra Mystic: "Auras attached to permanents you control have umbra armor." (read by
    /// `Game::use_umbra_armor` through `Game::lpt_granted_umbra_armor`, game/lp_t.rs)
    pub auras_have_umbra_armor: bool,
    /// Pariah: "All damage that would be dealt to you is dealt to enchanted creature instead."
    /// (on the Aura; `Game::lp_e_redirect`, game/lp_e.rs)
    pub damage_to_you_to_enchanted: bool,
    /// Solid Footing: "As long as enchanted creature has vigilance, it assigns combat damage equal
    /// to its toughness rather than its power." (on the Aura; `Game::combat_damage_amount`)
    pub vigilant_enchanted_assigns_by_toughness: bool,
    /// "As this Aura enters, choose a color. Enchanted creature has protection from the chosen
    /// color." with what that protection doesn't remove (CR 702.16d's exception): Cho-Manno's
    /// Blessing, Benevolent Blessing (`Game::lp_e_protection`, game/lp_e.rs). Needs `choose_color`.
    pub enchanted_protection_from_chosen_color: Option<ProtectionSpares>,
    /// Lane H: "This creature can't be blocked by more than one creature." (Hungering Hydra; read
    /// by `Game::can_block` through `Game::lph_blocker_limit_reached`, game/lp_h.rs)
    pub lph_max_one_blocker: bool,
    /// Lane H: "If damage would be dealt to this creature, prevent that damage and remove that many
    /// +1/+1 counters from it." (Protean Hydra; `Game::lph_protean_prevents`, called from
    /// `deal_damage` with the other preventions)
    pub lph_protean: bool,
    /// Lane W (game/lp_w.rs): "You may cast this card from exile." (Eternal Scourge): its owner may
    /// cast it from exile with its normal timing and cost.
    pub cast_from_exile: bool,
    /// Lane W: "Instant and sorcery spells you cast have affinity for creatures." (Witherbloom, the
    /// Balancer): each costs {1} less for each creature you control, once per such permanent.
    pub instant_sorcery_affinity_for_creatures: bool,
    /// Lane W: the spell's amount is the greatest power among creatures its caster controls as it's
    /// cast (Lifestream's Blessing's "as you cast this spell"; `Game::cast_now`).
    pub amount_greatest_power_on_cast: bool,
    /// Lane W: buyback for mana (CR 702.27; Sprout Swarm): `kicker` is the buyback cost, and a spell
    /// cast kicked goes to its owner's hand as it resolves.
    pub buyback_mana: bool,
    /// Lane W: "This token saddles Mounts and crews Vehicles as though its power were N greater."
    /// (Defend the Rider's Pilot: 2), in `Game::crew_power`.
    pub crews_as_power_plus: i32,
    /// Lane W: "As an additional cost to cast this spell, you may sacrifice one or more creatures."
    /// (Plumb the Forbidden, with `ExtraCost::Casualty(0)` offering the first one): after
    /// `Action::CastWith` names one, `Decision::LpWSacrificeMoreCreatures` picks the rest; the spell's
    /// X records how many (its own cost has no {X}).
    pub sacrifice_any_number_for_copies: bool,
    /// Lane J: "Your opponents can't cast spells during combat." (Marisi, Breaker of the Coil), in
    /// `Game::cant_cast_now` through `Game::lpj_cant_cast_in_combat`.
    pub lpj_opponents_cant_cast_during_combat: bool,
    /// Lane G: dredge N on the card itself (CR 702.52; Life from the Loam: 3), offered in a graveyard
    /// by `Game::dredge_options` with The Necrobloom's.
    pub lpg_dredge: u8,
    /// Lane G: "Creatures you control can't attack." (Glacial Chasm; with an empty static, read in
    /// `Game::attack_candidates` through `Game::lpg_creatures_cant_attack`, game/lp_g.rs)
    pub lpg_your_creatures_cant_attack: bool,
    /// Lane G: "Prevent all damage that would be dealt to you." (Glacial Chasm; with an empty
    /// static, read in `deal_damage` through `Game::lpg_damage_to_you_prevented`, game/lp_g.rs)
    pub lpg_prevent_damage_to_you: bool,
    /// Lane N: "X can't be 0." (Mind Grind), in `Game::x_castable`.
    pub lpn_x_cant_be_zero: bool,
    /// Lane N: "Creatures you control have \"...\"" (Phenax, God of Deception), in
    /// `Game::borrowed_activated`: each creature its controller controls has these abilities.
    pub lpn_creatures_you_control_have: Vec<Activated>,
    /// Push 4 core, dmgmod: effects that change damage, and its other statics (game/w4c_dmgmod.rs).
    pub w4c_dmgmod: crate::game::w4c_dmgmod::W4cDmgmodExt,
    /// Push 4 core, dmgtrig: "As this creature enters, choose a player." (Stuffy Doll,
    /// game/w4c_dmgtrig.rs)
    pub w4c_dmgtrig_choose_player: bool,
    /// Push 3 core, lane E's pieces: ways to cast cards from graveyards and exile (game/w3c_e.rs).
    pub w3c_e: crate::game::w3c_e::W3cEExt,
    /// Push 4 core, lane becomes2's piece: a static ability that changes types (game/w4c_becomes2.rs).
    pub w4c_becomes2: crate::game::w4c_becomes2::W4cBecomes2Ext,
}

/// What an Aura's "Enchanted creature has protection from the chosen color" doesn't remove
/// ([`ZonesExt::enchanted_protection_from_chosen_color`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionSpares {
    /// "This effect doesn't remove this Aura." (Cho-Manno's Blessing, Flickering Ward, Ward of
    /// Lights)
    ThisAura,
    /// "This effect doesn't remove Auras and Equipment you control that are already attached to
    /// it." (Benevolent Blessing: those attached when it began, itself included)
    YoursAlreadyAttached,
}

impl Keywords {
    /// These keywords taken away (Shadowspear: "lose hexproof and indestructible").
    pub fn without(self, k: Keywords) -> Keywords {
        Keywords(self.0 & !k.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyword_set_ops() {
        let k = Keywords::FLYING.with(Keywords::LIFELINK);
        assert!(k.has(Keywords::FLYING) && k.has(Keywords::LIFELINK));
        assert!(!k.has(Keywords::TRAMPLE));
        assert_eq!(Keywords::named("first strike"), Some(Keywords::FIRST_STRIKE));
        assert_eq!(Keywords::named("Ward"), None);
    }

    #[test]
    fn parses_type_lines() {
        let t = Types::parse("Legendary Creature — Human Soldier");
        assert!(t.legendary && t.creature && !t.land && t.is_permanent());
        let b = Types::parse("Basic Land — Forest");
        assert!(b.basic && b.land);
        assert!(!Types::parse("Instant").is_permanent());
    }
}

/// A card's lane R pieces (see [`CardDef::lp_r`]), read in game/lp_r.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpRExt {
    /// "This creature enters with a [kind] counter on it if you cast it from your hand." (Myojin of
    /// Night's Reach: a divinity counter, as `Object::kind_counters`), in `Game::zone_triggers_once`.
    pub enters_with_kind_counter_if_cast_from_hand: bool,
    /// Wither (CR 702.80): damage it deals to creatures is dealt as -1/-1 counters (Midnight
    /// Banshee), in `Game::deal_damage`.
    pub wither: bool,
    /// "If this land would enter, sacrifice a Swamp instead. If you do, put this land onto the
    /// battlefield. If you don't, put it into its owner's graveyard." (Lake of the Dead): as it is
    /// played (as Scorched Ruins), `Decision::LpRSacrificeSwamp`; without a Swamp it goes to the
    /// graveyard.
    pub enters_sacrificing_a_swamp: bool,
    /// With `mana_of_chosen_color`: "Spend this mana only to cast monocolored spells of that color."
    /// (Throne of Eldraine), in `Game::payment_sources`; its sources stay automatic.
    pub mana_only_monocolored_chosen_color: bool,
    /// With `choose_color`: "Spend only mana of the chosen color to activate this ability." (Throne of
    /// Eldraine's one ability with a mana cost), in `Game::payment_sources`.
    pub abilities_chosen_color_mana_only: bool,
}

/// A card's lane B pieces (see [`CardDef::lp_b`]), read in game/lp_b.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpBExt {
    /// "Activated abilities of creatures your opponents control can't be activated." (Linvala,
    /// Keeper of Silence), in `Game::activation_stopped`.
    pub opponents_creature_abilities_stopped: bool,
    /// An Aura's "Enchanted creature ... assigns combat damage equal to its toughness rather than
    /// its power." (Gauntlets of Light), in `Game::combat_damage_amount`.
    pub enchanted_assigns_by_toughness: bool,
    /// "If a nontoken creature would enter and it wasn't cast, exile it instead." (Containment
    /// Priest), in `Game::move_to`.
    pub exiles_uncast_creatures: bool,
    /// An Equipment's "Equipped creature ... is a [subtype] in addition to its other types."
    /// (Black Mage's Rod: Wizard), in `Game::has_subtype`.
    pub equipped_subtype: Option<&'static str>,
    /// "Creature tokens you control have \"{T}: Add one mana of any color.\"" (Springleaf
    /// Parade), in `Game::single_sources`.
    pub creature_tokens_tap_any_color: bool,
    /// "Nonland permanents you control and permanent spells you control are enchantments in
    /// addition to their other types." (Secret Arcade, a Room's left door: only while it's
    /// unlocked), in `Game::types_of`.
    pub your_permanents_are_enchantments: bool,
}

/// A card's lane JN pieces (see [`CardDef::lp_jn`]), read in game/lp_jn.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpJnExt {
    /// "If you would create one or more tokens, you may instead create that many 2/2 green Cat
    /// creature tokens with haste or that many 3/1 green Dog creature tokens with vigilance."
    /// (Jinnie Fay, Jetmir's Second): the (Cat, Dog) token definitions, asked as
    /// `Decision::LpJnTokensInstead` for each token-creation event (CR 614.1a, 616.1).
    pub tokens_instead_cat_or_dog: Option<(usize, usize)>,
}

/// A card's lane HZ pieces (see [`CardDef::lp_hz`]), read in game/lp_hz.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpHzExt {
    /// Its abilities' forage costs (CR 701.61a: exile three cards from your graveyard or sacrifice
    /// a Food) are paid with what the player names (Thornvault Forager): `Action::ActivateWith`
    /// names a Food to sacrifice or the first of three graveyard cards to exile, and
    /// `Decision::PayWithObjects` picks the other two. Without it the engine picks (`Game::forage`).
    pub forage_named: bool,
}

/// A card's lane P pieces (see [`CardDef::lp_p`]), read in game/lp_p.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpPExt {
    /// "You may have this creature enter as a copy of any creature card in a graveyard." (Body
    /// Double), asked as it resolves, as `Decision::EnterAsCopy` (`Game::lpp_body_double_asks`).
    pub enters_as_copy_of_graveyard_creature: bool,
    /// "Spells your opponents cast that target [this] cost {N} more to cast." (Charix, the Raging
    /// Isle), in `Game::lpp_targeted_tax`.
    pub targeted_tax: u8,
    /// Lazav, Dimir Mastermind's "Whenever a creature card is put into an opponent's graveyard from
    /// anywhere, you may have Lazav become a copy of that card, except ...": read from the card
    /// itself (`Object::printed_def` while it's a copy), so the copy keeps the ability.
    pub lazav: bool,
}

/// A card's lane F pieces (see [`CardDef::lp_f`]), read in game/lp_f.rs (Cloud Strife equipment).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpFExt {
    /// "[Subtype] spells you cast cost {1} less to cast", for any of these subtypes, once per spell
    /// (Bureau Headmaster: Equipment; Cid: Equipment and Vehicle; Danitha: Aura and Equipment).
    pub spell_discount_subtypes: &'static [&'static str],
    /// "Equip abilities you activate cost {N} less to activate." (Bureau Headmaster: 1)
    pub equip_discount: u8,
    /// With `equip_discount_class_level`: the discount applies only while the Class is at least
    /// this level (Fighter Class: level 2).
    pub equip_discount_class_level: u8,
    /// "Equip abilities you activate that target [this] cost {N} less to activate." (Cloud,
    /// Planet's Champion: 2)
    pub equip_discount_targeting_self: u8,
    /// "You may pay {0} rather than pay the equip cost of the first equip ability you activate each
    /// turn." (Bruenor Battlehammer). The engine always takes the {0}.
    pub first_equip_free_each_turn: bool,
    /// The same, "during each of your turns" (Forge Anew).
    pub first_equip_free_your_turn: bool,
    /// "During your turn, you may activate equip abilities any time you could cast an instant."
    /// (Forge Anew)
    pub instant_equip_your_turn: bool,
    /// "Metalcraft — Equipment you control have equip {0} as long as you control three or more
    /// artifacts." (Puresteel Paladin)
    pub metalcraft_equip_zero: bool,
    /// "Commanders you control have ward {N}." (Codsworth, Handy Helper: 2)
    pub commanders_ward: u8,
    /// Its mana can be spent only to cast Aura and/or Equipment spells (Codsworth).
    pub mana_only_aura_equipment: bool,
    /// "This land enters tapped unless it's your first, second, or third turn of the game."
    /// (Starting Town)
    pub enters_tapped_after_third_turn: bool,
}

/// A card's lane X pieces (see [`CardDef::lp_x`]), read in game/lp_x.rs (meld).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpXExt {
    /// A meld card's back half (Brisela, Voice of Nightmares; Titania, Gaea Incarnate): it exists only
    /// as a melded permanent, so it can't be cast (CR 712.4c); in `Game::priority_actions`.
    pub meld_result: bool,
    /// "Your opponents can't cast spells with mana value N or less." (Brisela: 3), in
    /// `Game::priority_actions`, per way of casting for an X spell (`Game::lpx_mv_locked`).
    pub opponents_cant_cast_mv_at_most: Option<u32>,
}

/// A card's attack and block taxes from lane TAX (see [`CardDef::lp_tax`]), read in game/lp_tax.rs.
/// Each adds to the cost of declaring attackers (CR 508.1d, 508.1g-h) or blockers (CR 509.1c-d)
/// alongside `CardDef::attack_tax` (Ghostly Prison, Propaganda, Sphere of Safety).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpTaxExt {
    /// "Creatures can't attack you or planeswalkers you control unless their controller pays
    /// {W/P} for each of those creatures." (Norn's Annex: 1). Each {W/P} is paid with {W} or 2
    /// life, the attacking player's choice (CR 107.4f).
    pub attack_tax_phyrexian_white: u8,
    /// "As long as this creature is untapped, creatures can't attack you or planeswalkers you
    /// control unless their controller pays {N} for each of those creatures." (Archangel of
    /// Tithes: 1)
    pub attack_tax_while_untapped: u8,
    /// "As long as this creature is attacking, creatures can't block unless their controller pays
    /// {N} for each of those creatures." (Archangel of Tithes: 1)
    pub block_tax_while_attacking: u8,
}

/// A card's lane A pieces (see [`CardDef::lp_a`]), read in game/lp_a.rs (Adam's Angels, NL 101).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpAExt {
    /// "If you would gain life, you gain that much life plus 1 instead." (Angel of Vitality), in
    /// `Game::gain_life` before Alhammarret's Archive's doubling (the player orders replacement
    /// effects, CR 616.1; adding first is never worse for them).
    pub life_gain_plus_one: bool,
    /// "White creature spells you cast cost {N} less to cast." (Oketra's Monument: 1)
    pub white_creature_spell_discount: u8,
    /// Breathkeeper Seraph: while paired (soulbond), each of the pair has "When this creature
    /// dies, you may return it to the battlefield under its owner's control at the beginning of
    /// your next upkeep." (`When::LpAPairedDies` on this card, `Game::lpa_creature_died`)
    pub soulbond_dies_return: bool,
}

/// A card's lane CL pieces (see [`CardDef::lp_cl`]), read in game/lp_cl.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpClExt {
    /// "As long as [this] is attached to a creature, [this] can't be attacked" (The Aetherspark):
    /// left out of the attack targets in `Game::legal_actions` (CR 508.1b).
    pub cant_be_attacked_while_attached: bool,
}

/// A card's lane NS pieces (see [`CardDef::lp_ns`]), read in game/lp_ns.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpNsExt {
    /// Miracle [cost] (CR 702.94a): revealed as it's drawn, if it's the first card its owner drew
    /// this turn, its `When::LpNsMiracle` trigger lets them cast it for this cost.
    pub miracle: Option<ManaCost>,
}

/// A card's lane O pieces (see [`CardDef::lp_o`]), read in game/lp_o.rs (RuricMo's goad deck).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpOExt {
    /// "If a source would deal damage to an opponent, it deals double that damage to that player
    /// instead." (Fiendish Duo: any source, the player only), in `Game::damage_doubling`.
    pub doubles_any_damage_to_opponents: bool,
    /// "Enchanted creature ... can't attack you or planeswalkers you control." (Vow of Duty, Vow
    /// of Lightning), in `Game::attack_candidates`.
    pub enchanted_cant_attack_you: bool,
    /// "Creatures named [this] can't attack you or planeswalkers you control." (Rite of the
    /// Raging Storm: Lightning Rager)
    pub named_cant_attack_you: Option<&'static str>,
    /// "If an opponent would begin an extra turn, that player skips that turn instead." (Trouble
    /// in Pairs), in `Game::begin_next_turn`.
    pub opponents_skip_extra_turns: bool,
    /// "Cast this spell only during combat on an opponent's turn." (Take the Bait)
    pub cast_only_during_opponents_combat: bool,
}

/// A card's lane U pieces (see [`CardDef::lp_u`]), read in game/lp_u.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpUExt {
    /// "{T}: Add {R}. If that mana is spent on a Dragon creature spell, it gains haste until end of
    /// turn." (Carnelian Orb of Dragonkind), as `ManaExt::creature_spell_haste` for Dragons only.
    pub dragon_spell_haste: bool,
    /// Eminence: "As long as [this] is in the command zone or on the battlefield, other [subtype]
    /// spells you cast cost {N} less to cast." (The Ur-Dragon: Dragon, 1)
    pub eminence_subtype_discount: Option<(&'static str, u8)>,
    /// "Spells of the chosen type you cast cost {W}{U}{B}{R}{G} less to cast. This effect reduces
    /// only the amount of colored mana you pay." (Morophon, the Boundless)
    pub chosen_type_wubrg_discount: bool,
}

/// A card's lane Q pieces (see [`CardDef::lp_q`]), read in game/lp_q.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpQExt {
    /// Primal Vigor: "If one or more tokens would be created, twice that many of those tokens are
    /// created instead. If one or more +1/+1 counters would be put on a creature, twice that many
    /// +1/+1 counters are put on that creature instead." (anyone's tokens and creatures), in
    /// `Game::token_doubling` and `Game::creature_counter_doubling`.
    pub doubles_all_tokens_and_creature_counters: bool,
    /// Master Biomancer: "Each other creature you control enters with a number of additional +1/+1
    /// counters on it equal to this creature's power and as a Mutant in addition to its other
    /// types." (`Game::lpq_enter_bonus`)
    pub others_enter_with_power_counters_as_mutant: bool,
    /// Custodi Soulbinders: "This creature enters with X +1/+1 counters on it, where X is the number
    /// of other creatures on the battlefield." (`Game::lpq_enter_bonus`)
    pub enters_with_other_creatures_counters: bool,
    /// Phyrexian Hydra: "If damage would be dealt to this creature, prevent that damage. Put a -1/-1
    /// counter on this creature for each 1 damage prevented this way." (`Game::lpq_damage_replaced`)
    pub damage_becomes_minus_counters: bool,
    /// Sekki, Seasons' Guide: "If damage would be dealt to [this], prevent that damage, remove that
    /// many +1/+1 counters from [it], and create that many [token]s." (`Game::lpq_damage_replaced`)
    pub damage_removes_counters_makes_tokens: Option<usize>,
    /// Ajani Goldmane's Avatar: "This token's power and toughness are each equal to your life
    /// total." (a characteristic-defining ability on a 0/0, in `Game::opponents_graveyard_bonus`)
    pub pt_controller_life: bool,
    /// Corrupted Conscience: "Enchanted creature has infect." (on the Aura, in `Game::has_infect`)
    pub enchanted_has_infect: bool,
    /// Predator Ooze: remember the creatures it deals damage to this turn, for
    /// `When::LpQCreatureDealtDamageByThisDies` (`LpQState::damaged`).
    pub tracks_creatures_damaged: bool,
    /// Darksteel Reactor: "When this artifact has N or more charge counters on it" (its kind
    /// counters; `When::LpQKindCountersAtLeast`).
    pub state_trigger_kind_counters: i32,
}

/// A card's lane V pieces (see [`CardDef::lp_v`]), read in game/lp_v.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpVExt {
    /// Bloodthirst N (CR 702.54): "If an opponent was dealt damage this turn, this creature enters
    /// with N +1/+1 counters on it." (Bloodlord of Vaasgoth: 3)
    pub bloodthirst: u8,
    /// Nighthawk Scavenger: "This creature's power is equal to 1 plus the number of card types
    /// among cards in your opponents' graveyards." Read in `Game::power` (`Game::lpv_power_bonus`).
    pub power_one_plus_opponents_graveyard_types: bool,
}

/// An activated ability's lane V restrictions and costs (see [`Activated::lp_v`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LpVActivated {
    /// "Activate only if you control N or more [subtype]s." (Bloodline Keeper: five Vampires)
    pub min_subtype: Option<(&'static str, u8)>,
    /// Activatable only while the source has at most this many kind counters (a leveler's LEVEL
    /// 2-3 ability: 3). 0: no limit.
    pub max_kind_counters: u8,
    /// With `sacrifice_creature`: only a creature of the source's chosen creature type
    /// (`Object::chosen_type`; Etchings of the Chosen).
    pub sacrifice_of_chosen_type: bool,
}

/// A card's lane MILL pieces (see [`CardDef::lp_mill`]), read in game/lp_mill.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpMillExt {
    /// "If an opponent would mill one or more cards, they mill twice that many cards instead."
    /// (Bruvac the Grandiloquent), in `Game::mill_count` (CR 614.1a).
    pub opponents_mill_doubled: bool,
}

/// A card's lane PB multiplayer pieces (see [`CardDef::mp_pb`]), read in game/mp_pb.rs. Each is
/// read only in games of more than two players, so two-player games play exactly as before.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MpPbExt {
    /// "Whenever an opponent [draws, casts, discards] ... that player" / "deals combat damage to a
    /// player, that player ...": this card's triggered abilities' "each opponent" means the player
    /// the trigger is about (`StackItem::about`, or the attacker's defending player).
    pub that_player: bool,
}

/// A card's lane DK pieces (see [`CardDef::lp_dk`]), read in game/lp_dk.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpDkExt {
    /// Disturb (CR 702.146a): "You may cast this card transformed from your graveyard by paying
    /// [cost] rather than its mana cost." On the front face; the back face is the spell.
    pub disturb: Option<ManaCost>,
    /// "If this would be put into a graveyard from anywhere, exile it instead." (a disturb card's
    /// back face, Katilda's Rising Dawn), in `Game::move_to`.
    pub exile_instead_of_graveyard: bool,
    /// An Aura's "Enchanted creature has ... protection from [subtype]" (Katilda's Rising Dawn:
    /// Vampire), in `Game::protected_from_but`.
    pub grants_protection_from_subtype: Option<&'static str>,
    /// "Each nonland card in your hand without foretell has foretell. Its foretell cost is equal to
    /// its mana cost reduced by {2}." (Dream Devourer, CR 702.143).
    pub grants_foretell: bool,
}

/// A card's lane PA playgroup pieces (see [`CardDef::lp_pa`]), read in game/lp_pa.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpPaExt {
    /// Harmonized Crescendo: the creature type chosen as it resolves draws a card for each
    /// permanent you control of that type.
    pub draw_per_chosen_type: bool,
    /// Trystan, Penitent Culler: its "exile an Elf card from your graveyard" offers Elf cards only.
    pub exile_elf_card: bool,
    /// Maralen, Fae Ascendant: cards exiled with it may be cast this turn (once each turn, mana
    /// value at most the Elves and Faeries you control, without paying the mana cost).
    pub maralen: bool,
    /// Eclipsed Realms: its chosen-type mana pays for any spell of the chosen type (a Kindred
    /// spell too) or an ability of any source of that type, not only creatures.
    pub chosen_type_any_spell_or_source: bool,
    /// "If this creature would die, exile it instead." (Gloomshrieker; CR 614.1a)
    pub exile_if_would_die: bool,
    /// Kaya's Ghostform: its `When::Never` trigger, put on the stack when the enchanted permanent
    /// dies or is put into exile (the card in `extra`).
    pub ghostform_trigger: Option<usize>,
    /// Not Dead After All: its `When::Never` trigger, the granted "when this creature dies".
    pub not_dead_trigger: Option<usize>,
    /// Rendmaw: its `When::Never` trigger for "whenever you play a card with two or more card
    /// types".
    pub play_two_types_trigger: Option<usize>,
    /// The Kindred card type (CR 308), which `Types` doesn't keep: set from the type line.
    pub kindred: bool,
    /// Impending (CR 702.176a): its alternative cost (`ManaExt::alt_cost_ext`) is the impending
    /// cost; cast that way it enters with this many time counters and isn't a creature while it
    /// has one.
    pub impending: u8,
    /// "This creature enters with X +1/+1 counters on it, where X is the number of instant and
    /// sorcery cards in all graveyards." (Academy Elite)
    pub enters_counters_per_graveyard_spells: bool,
    /// Flame of Anor: modes from this index on (the combinations of two) need a permanent of this
    /// subtype you control as you cast it.
    pub modes_from_need_subtype: Option<(usize, &'static str)>,
    /// Reflections of Littjara: its `When::Never` trigger for "whenever you cast a spell of the
    /// chosen type" (the spell in `extra`).
    pub copy_chosen_type_spell_trigger: Option<usize>,
    /// Inalla's eminence: its `When::Never` trigger for "whenever another nontoken Wizard you
    /// control enters" (from the command zone or the battlefield), that Wizard its target.
    pub eminence_wizard_enters_trigger: Option<usize>,
    /// With `ghostform_trigger`: only when the enchanted creature dies (Necrogen Communion), not
    /// when it's exiled.
    pub ghostform_dies_only: bool,
    /// "Equipped/Enchanted creature has toxic N." (Prosthetic Injector: 1, Necrogen Communion: 2),
    /// added in `Game::toxic_of`.
    pub attached_toxic: u8,
    /// Brimaz: its `When::Never` trigger (index) for "whenever you cast a [subtype] creature
    /// spell" (the spell in `extra`).
    pub cast_subtype_creature_trigger: Option<(usize, &'static str)>,
    /// Norn's Inquisitor: its `When::Never` trigger (index) for "whenever a permanent you control
    /// transforms into a Phyrexian" (that permanent its target).
    pub transforms_into_phyrexian_trigger: Option<usize>,
    /// Mirrex: "{T}: Add one mana of any color. Activate only if this land entered this turn." (its
    /// plain mana is in `mana`).
    pub any_color_if_entered_this_turn: bool,
    /// "Creatures your opponents control with power less than [this]'s power are goaded."
    /// (Baeloth Barrityl), in `Game::is_goaded` and `Game::goaders`.
    pub goads_lesser_power_opponents: bool,
    /// Baeloth: its `When::Never` trigger (index) for "whenever a goaded attacking or blocking
    /// creature dies".
    pub goaded_combat_dies_trigger: Option<usize>,
    /// "Goaded creatures your opponents control can't block." (Bothersome Quasit), in
    /// `Game::can_block`.
    pub goaded_opponents_cant_block: bool,
    /// Gahiji: its `When::Never` trigger (index) for "whenever a creature attacks one of your
    /// opponents or a planeswalker an opponent controls" (that creature its target).
    pub creature_attacks_your_opponent_trigger: Option<usize>,
    /// "As long as [this] is tapped, no more than one creature can attack you each combat." (Mirri,
    /// Weatherlight Duelist), in `Game::attack_candidates`.
    pub one_attacker_at_you_while_tapped: bool,
    /// Kutzil: its `When::Never` trigger (index) for "whenever one or more creatures you control
    /// each with power greater than its base power deals combat damage to a player".
    pub pumped_creatures_hit_trigger: Option<usize>,
    /// "Creatures you control are artifacts in addition to their other types. The same is true for
    /// creature spells you control and creature cards you own that aren't on the battlefield."
    /// (Biotransference), in `Game::types_of`.
    pub creatures_are_artifacts: bool,
    /// Reconfigure (CR 702.151): while this Equipment is attached to a creature it isn't a creature
    /// (CR 702.151b, even if it later loses reconfigure), in `Game::types_of`.
    pub reconfigure: bool,
    /// Odric, Master Tactician: its `When::Never` trigger (index) for "Whenever Odric and at least
    /// three other creatures attack", pushed as attackers are declared.
    pub chooses_blocks_trigger: Option<usize>,
    /// Marchesa, the Black Rose: its `When::Never` trigger (index) for dethrone on each attacking
    /// creature you control (its own and "other creatures you control have dethrone", CR 702.105).
    pub grants_dethrone_trigger: Option<usize>,
    /// Marchesa: its `When::Never` trigger (index) for "whenever a creature you control with a
    /// +1/+1 counter on it dies" (the card in slot 0).
    pub counter_creature_dies_trigger: Option<usize>,
    /// Phyrexian Censor: "Each player can't cast more than one non-Phyrexian spell each turn."
    pub nonphyrexian_spell_limit: bool,
    /// Phyrexian Censor: "Non-Phyrexian creatures enter tapped."
    pub nonphyrexian_creatures_enter_tapped: bool,
    /// Elesh Norn: its `When::Never` trigger (index) for "whenever a source an opponent controls
    /// deals damage to you or a permanent you control" (`about`: that source's controller).
    pub opp_source_damage_trigger: Option<usize>,
    /// Two "any number of target" words in one triggered ability (Filigree Vector): (that trigger's
    /// index, the slots of the first word). `No` while choosing the first word moves on to the
    /// second (its unused slots are filled with placeholders that are never legal).
    pub target_word_break: Option<(usize, u8)>,
    /// "{T}: Add ... [this] deals `mana_tap_damage` damage to you if you don't control a
    /// [subtype]." (Tomb of Urami: Ogre)
    pub tap_damage_unless_subtype: Option<&'static str>,
    /// "During your turn, spells your opponents cast cost {N} more to cast and abilities your
    /// opponents activate cost {N} more to activate unless they're mana abilities." (Tithe Taker: 1)
    pub opp_tax_your_turn: u8,
    /// Earthbend's granted "When it dies or is exiled, return it to the battlefield tapped": this
    /// card's `When::Never` trigger, put on the stack with the card in `extra` (Ba Sing Se).
    pub earthbend_return_trigger: Option<usize>,
    /// Melira, Sylvok Outcast: "You can't get poison counters. Creatures you control can't have
    /// -1/-1 counters put on them. Creatures your opponents control lose infect."
    pub melira: bool,
    /// pool-grow (Magda, Brazen Outlaw): "Whenever a [subtype] you control becomes tapped", its
    /// trigger number (written with `When::Never`); `Game::lppa_became_tapped`.
    pub subtype_tapped_trigger: Option<(&'static str, usize)>,
    /// pool-grow (Leader's Talent): this card's `When::CreatureYouControlLeavesBattlefield` triggers
    /// only if the creature had a counter on it (an intervening "if", CR 603.4):
    /// `Game::lppa_drop_counterless_leaves`.
    pub leaves_if_had_counter: bool,
    /// pool-grow (Master Chef): "Commander creatures you own have 'This creature enters with an
    /// additional +1/+1 counter on it' and 'Other creatures you control enter with an additional
    /// +1/+1 counter on them.'" (`Game::lppa_enter_bonus`).
    pub commanders_enter_counters: bool,
    /// pool-grow (Krang, the All-Powerful): "If a player drawing a card causes a triggered ability
    /// of a permanent you control to trigger, that ability triggers an additional time."
    pub draw_triggers_twice: bool,
    /// pool-grow (Kess, Dissident Mage): "Once during each of your turns, you may cast an instant or
    /// sorcery spell from your graveyard. If a spell cast this way would be put into your graveyard,
    /// exile it instead." (`KESS_CAST`; game/lp_pa.rs)
    pub kess: bool,
    /// Mycosynth Lattice: "All permanents are artifacts in addition to their other types. All cards
    /// that aren't on the battlefield, spells, and permanents are colorless. Players may spend mana
    /// as though it were mana of any color." (`LpPaState::lattices`, read by `Game::types_of`,
    /// `Game::colors_of` and the any-color spending check)
    pub mycosynth: bool,
    /// pool-grow round 4 (Dolmen Gate): "Prevent all combat damage that would be dealt to
    /// attacking creatures you control." (`Game::lppa_prevents`)
    pub prevent_combat_damage_to_your_attackers: bool,
    /// pool-grow round 4 (Energy Field): "Prevent all damage that would be dealt to you by sources
    /// you don't control." (`Game::lppa_prevents`)
    pub prevent_damage_to_you_from_others: bool,
    /// pool-grow round 4 (Energy Field): "When a card is put into your graveyard from anywhere":
    /// this trigger number (`Game::lppa_card_to_graveyard`).
    pub card_to_your_graveyard_trigger: Option<usize>,
    /// pool-grow round 4 (Torbran, Thane of Red Fell): "If a red source you control would deal
    /// damage to an opponent or a permanent an opponent controls, it deals that much damage plus 2
    /// instead." (`Game::lppa_plus_two`)
    pub red_damage_plus_two: bool,
    /// pool-grow round 4 (The Lord of Pain): "Whenever a player casts their first spell each
    /// turn": this trigger number, its amount the spell's mana value and `about` the caster.
    pub first_spell_each_turn_trigger: Option<usize>,
    /// pool-grow round 4 (Lozhan, Dragons' Legacy): "Whenever you cast an Adventure or [subtype]
    /// spell": the subtype and trigger number, its amount the spell's mana value.
    pub cast_adventure_or_subtype_trigger: Option<(&'static str, usize)>,
    /// pool-grow round 4 (Wrathful Red Dragon): "Whenever a [subtype] you control is dealt damage":
    /// the subtype and trigger number, its amount the damage and `extra` the damaged permanent.
    pub subtype_dealt_damage_trigger: Option<(&'static str, usize)>,
    /// pool-grow round 4 (Renari, Merchant of Marvels): "You may cast [subtype] spells and artifact
    /// spells as though they had flash."
    pub flash_subtype_and_artifacts: Option<&'static str>,
    /// pool-grow round 4 (Spit Flame): "Whenever a [subtype] you control enters", while this card is
    /// in your graveyard: the subtype and trigger number (`LpPaState::graveyard_triggers`).
    pub graveyard_subtype_enters_trigger: Option<(&'static str, usize)>,
    /// pool-grow round 4 (Stasis): "Players skip their untap steps."
    pub players_skip_untap: bool,
    /// pool-grow round 4 (Rith, Liberated Primeval): "Other [subtype]s you control have ward {N}."
    pub others_subtype_ward: Option<(&'static str, u8)>,
    /// pool-grow round 4 (Rith): track excess damage dealt to creatures this turn
    /// (`Condition::LpPaOpponentDealtExcessThisTurn`).
    pub tracks_excess_damage: bool,
    /// pool-grow round 4 (Boseiju, Who Shelters All): "If that mana is spent on an instant or
    /// sorcery spell, that spell can't be countered." (`Game::note_haste_mana`)
    pub mana_uncounterable_instant_sorcery: bool,
    /// pool-grow round 4 (Meteor Crater): "{T}: Choose a color of a permanent you control. Add one
    /// mana of that color." (`Game::lppa_crater_mana`)
    pub color_of_your_permanents_mana: bool,
    /// pool-grow round 4 (The World Tree): "As long as you control six or more lands, lands you
    /// control have '{T}: Add one mana of any color.'"
    pub lands_any_color_with_six_lands: bool,
    /// pool-grow round 4 (Scion of Draco): "Each creature you control has vigilance if it's white,
    /// hexproof if it's blue, lifelink if it's black, first strike if it's red, and trample if it's
    /// green." (`Game::lppa_keywords`)
    pub color_keywords: bool,
    /// pool-grow round 4 (Winter Orb): "As long as this artifact is untapped, players can't untap
    /// more than one land during their untap steps." (Winter Moon's `Decision::GrowUntapOneNonbasic`)
    pub untap_one_land_while_untapped: bool,
    /// pool-grow round 4 (Fist of Suns): "You may pay {W}{U}{B}{R}{G} rather than pay the mana cost
    /// for spells you cast." (`Game::lppa_fist_alt`: an extra `Action::CastAlternative` mode)
    pub wubrg_rather_than_mana_cost: bool,
    /// pool-grow round 4 (Rivaz of the Claw): "Once during each of your turns, you may cast a
    /// Dragon creature spell from your graveyard." (`RIVAZ_CAST`) and, for spells cast that way,
    /// "it gains 'When this creature dies, exile it.'" (this card's trigger number, `When::Never`).
    pub rivaz: Option<usize>,
    /// pool-grow round 10 (Baral): "Whenever a spell or ability you control counters a spell" (this
    /// card's trigger number).
    pub counters_a_spell_trigger: Option<usize>,
    /// pool-grow round 10 (Prismari, the Inspiration): "Instant and sorcery spells you cast have
    /// storm." (this card's storm trigger number: `LpPaEffect::StormCopyExtra`).
    pub grants_storm_trigger: Option<usize>,
    /// pool-grow round 10 (Samut, Tyrant of Naktamun): "Instant and sorcery spells you control have
    /// split second."
    pub instants_sorceries_split_second: bool,
    /// pool-grow round 10 (Sigil of Sleep): "Whenever enchanted creature deals damage to a player"
    /// (this card's trigger number; that player is the trigger's `about`).
    pub enchanted_damages_player_trigger: Option<usize>,
    /// pool-grow round 10 (Verity Circle): "Whenever a creature an opponent controls becomes tapped,
    /// if it isn't being declared as an attacker" (this card's trigger number).
    pub opponent_creature_tapped_trigger: Option<usize>,
    /// pool-grow round 10 (Generous Patron): "Whenever you put one or more counters on a creature
    /// you don't control" (this card's trigger number).
    pub counters_on_others_trigger: Option<usize>,
    /// pool-grow round 10 (Cavalcade of Calamity): "Whenever a creature you control with power 1 or
    /// less attacks" (this card's trigger number; the attacker as `extra`).
    pub small_attacker_trigger: Option<usize>,
    /// pool-grow round 10 (Phyrexian Revoker): "As this creature enters, choose a nonland card name."
    pub revoker: bool,
    /// pool-grow round 10 (Ral, Crackling Wit): the storm trigger its emblem uses (this card's
    /// trigger number; not a static of Ral itself).
    pub storm_emblem_trigger: Option<usize>,
    /// pool-grow round 10 (Veyran, Voice of Duality): records which triggers casting or copying an
    /// instant or sorcery caused (`TriggerDoubler::LpPaInstantSorceryCastOrCopy`).
    pub veyran: bool,
    /// 12-14 wanted batch (Phyrexian Vindicator): damage that would be dealt to it is prevented, and
    /// its `When::Never` trigger 0 deals that much damage to any other target (`Game::deal_damage`).
    pub prevent_damage_redirect: bool,
    /// 12-14 wanted batch (Trailblazer's Boots): the equipped creature has nonbasic landwalk.
    pub equipped_nonbasic_landwalk: bool,
}

/// A card's multiplayer pieces from phase 2 lane PA (see [`CardDef::mp_pa`]), read in
/// game/mp_pa.rs. None of them does anything in a two-player game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MpPaExt {
    /// "Whenever you attack a player": this `YouAttack` trigger (its index) triggers once for each
    /// player attacked, about them (Horizon Explorer, Soaring Lightbringer).
    pub attack_a_player_trigger: Option<usize>,
    /// "Whenever one or more creatures you control deal combat damage to one or more players":
    /// this `YourCreaturesDealCombatDamageToPlayer` trigger triggers once a step, not once for
    /// each player dealt damage (Contaminant Grafter).
    pub once_for_all_players: Option<usize>,
    /// "As this enters, choose a player" (Saskia): enter mode 0 ("an opponent") is the chosen
    /// opponent, asked with `Decision::ChoosePlayer` instead of `ChooseEnterMode`.
    pub choose_player_as_enters: bool,
    /// Kediss's "Whenever a commander you control deals combat damage to an opponent, it deals that
    /// much damage to each other opponent.": this `When::Never` trigger (its index).
    pub commander_damage_each_other_opponent: Option<usize>,
    /// Breena's "Whenever a player attacks one of your opponents, if that opponent has more life
    /// than another of your opponents, ...": this `When::Never` trigger (its index), put on the
    /// stack once for each of your opponents attacked.
    pub player_attacks_your_opponent: Option<usize>,
}

/// A card's lane GU pieces (see [`CardDef::lp_gu`]), read in game/lp_gu.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpGuExt {
    /// "Artifact spells you cast cost {N} less to cast." (Etherium Sculptor, Foundry Inspector: 1),
    /// read in `Game::mana_ext_discount` through `Game::lpgu_spell_discount_from`.
    pub artifact_spell_discount: u8,
    /// "Artifact creature spells you cast have affinity for artifacts." (Mycosynth Golem): {1} less
    /// for each artifact you control (CR 702.41a; instances are cumulative, CR 702.41b).
    pub artifact_creature_spells_affinity: bool,
    /// "Artifact spells you cast have convoke." (Chief Engineer), read in `Game::convoke_sources`
    /// through `Game::lpgu_artifact_convoke`.
    pub artifact_spells_convoke: bool,
    /// "Other artifacts you control have ward {N}." (Bronze Guardian: 2), read in
    /// `Game::ward_check` through `Game::lpgu_granted_ward`.
    pub other_artifacts_ward: u8,
    /// "Untap all artifacts you control during each other player's untap step." (Unwinding
    /// Clock), applied by `Game::lpgu_untap_artifacts_on_others_untap`.
    pub untaps_artifacts_on_others_untap: bool,
    /// "At the beginning of each player's first main phase, if this artifact is untapped, ..."
    /// (Blinkmoth Urn): its trigger number (written with `When::Never`), put on the stack by
    /// `Game::lpgu_first_main` as any player's precombat main phase begins.
    pub each_first_main_trigger: Option<usize>,
    /// "Each player who has cast a nonartifact spell this turn can't cast additional nonartifact
    /// spells." (Ethersworn Canonist), checked in `Game::cast_modes` through
    /// `Game::lpgu_nonartifact_locked`.
    pub nonartifact_spell_limit: bool,
    /// "Prevent all combat damage that would be dealt to attacking artifact creatures you
    /// control." (Losheel, Clockwork Scholar), checked in `Game::deal_damage` through
    /// `Game::lpgu_prevents_combat_damage_to`.
    pub prevent_combat_damage_to_attacking_artifact_creatures: bool,
    /// "{T}: Add {U}. If you played a land this turn, add {B} instead." (River of Tears), with
    /// `CardDef::mana` the {U}: `Game::single_sources` asks `Game::lpgu_land_mana`.
    pub black_instead_if_land_played: bool,
    /// Activated ability numbers with a cost the player names objects for (CR 601.2h, 602.2b),
    /// read by `Game::lpgu_cost` in `Game::activations`, the `ActivateWith` arm,
    /// `Game::s16_cost_objects` and `Game::pay_activation`.
    pub named_cost: Option<(usize, LpGuCost)>,
}

/// A cost lane GU's cards pay with objects the player names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpGuCost {
    /// "Sacrifice three artifacts" (Kuldotha Forgemaster): the source may be one of them.
    SacrificeArtifacts(u8),
    /// "Return an artifact you control to its owner's hand" (Master Transmuter): the source may be
    /// it.
    ReturnArtifact,
}

/// A card's lane PD pieces (see [`CardDef::lp_pd`]), read in game/mp_pd.rs and game/lp_pd.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpPdExt {
    /// "As this creature enters, choose a player." scripted as `enter_modes` (mode 0: an opponent,
    /// 1: you; Sewer Nemesis). More than two players: after mode 0 the controller chooses which
    /// opponent (`Decision::ChooseOpponent`), kept in `MpPdState::chosen_opponent`.
    pub enter_mode_opponent_chosen: bool,
    /// "You can't play lands." (Aggressive Mining)
    pub cant_play_lands: bool,
    /// "You can't cast creature spells." (Grid Monitor)
    pub cant_cast_creature_spells: bool,
    /// "You may cast noncreature spells as though they had flash." (Valley Floodcaller)
    pub noncreature_flash: bool,
    /// "Other creatures have base power and toughness 1/1." (Godhead of Awe, CR 613.4b)
    pub other_creatures_base_one_one: bool,
    /// Its `Effect::SacrificeAnotherPermanent` sacrifices another artifact (Rust Elemental).
    pub sacrifice_another_is_artifact: bool,
    /// "This artifact enters under the control of an opponent of your choice." (Pendant of
    /// Prosperity, CR 614.12)
    pub enters_under_chosen_opponent: bool,
    /// Its `When::OpponentDraws` triggers only "if it isn't that player's turn" and "only once each
    /// turn" (Tataru Taru, CR 603.4).
    pub opponent_draws_off_turn_once: bool,
    /// "This artifact can't be sacrificed." (Hithlain Rope)
    pub cant_be_sacrificed: bool,
    /// Nine Lives: "If a source would deal damage to you, prevent that damage and put an incarnation
    /// counter on this enchantment." and "When there are nine or more incarnation counters on this
    /// enchantment, exile it." (`Game::lppd_nine_lives`)
    pub prevents_damage_to_you_counting: bool,
    /// "This land enters tapped unless you control a planeswalker." (the Strixhaven Annexes and
    /// Commons, CR 614.1d)
    pub enters_tapped_unless_planeswalker: bool,
    /// "[Color] creature spells you cast cost {1} less to cast." (Kefnet's, Hazoret's and Rhonas's
    /// Monuments): the color's WUBRG index.
    pub creature_spell_discount_color: Option<u8>,
    /// Soulless Jailer: "Permanent cards in graveyards can't enter the battlefield." and "Players
    /// can't cast noncreature spells from graveyards or exile." (`Game::lppd_jailed`)
    pub jailer: bool,
    /// Pramikon, Sky Rampart: "Each player may attack only the nearest opponent in the chosen
    /// direction and planeswalkers controlled by that opponent." The direction is its enter mode
    /// (`enter_modes`; 0 left, 1 right). (`Game::lppd_attack_barred`)
    pub attack_nearest_only: bool,
    /// The Second Doctor: "Players have no maximum hand size."
    pub players_no_max_hand_size: bool,
    /// Sokrates, Athenian Teacher: "[This] has hexproof as long as it's untapped."
    pub hexproof_while_untapped: bool,
    /// Khârn the Betrayer: "If damage would be dealt to [this], prevent that damage and an opponent
    /// of your choice gains control of it." and "[This] attacks or blocks each combat if able."
    /// (with `must_attack`), and its `When::Never` trigger is "When you lose control of [this]"
    /// (`Game::lppd_kharn_watch`).
    pub betrayer: bool,
    /// Its "as this enters, choose" (`enter_modes`, `choose_color`) is a replacement (CR 614.12)
    /// asked however it enters: put onto the battlefield by an effect too, before the next
    /// priority (`Game::lppd_ask_enter_choice`), when the cast or land-play path didn't ask.
    pub as_enters_any_way: bool,
    /// Confusion in the Ranks: "Whenever an artifact, creature, or enchantment enters, its
    /// controller chooses target permanent another player controls that shares a card type with
    /// it. Exchange control of those permanents." Its `When::Never` trigger (slot 0 the entering
    /// permanent, slot 1 the target) is put on the stack by `Game::lppd_entered`; the entering
    /// permanent's controller chooses the target (`Game::lppd_target_chooser`).
    pub confusion_in_the_ranks: bool,
    /// Leonin Arbiter: "Players can't search libraries. Any player may pay {2} for that player to
    /// ignore this effect until end of turn." (`Game::lppd_arbiter_stashes`)
    pub leonin_arbiter: bool,
    /// Sanctum Prelate: "Noncreature spells with mana value equal to the chosen number can't be
    /// cast." (the number: `Obj::chosen_number`)
    pub sanctum_prelate: bool,
    /// Ratadrabik of Urborg: "Other legendary creatures ... dies" copies (its `When::Never`
    /// trigger, put on the stack by `Game::lppd_legend_died`), and "Other Zombies you control have
    /// vigilance" through its lord static.
    pub ratadrabik: bool,
    /// Gandalf the White: legendary and artifact spells as though they had flash, and a legendary
    /// permanent or artifact leaving the battlefield doubles your permanents' triggers (entering:
    /// `EntryDoubler::LegendaryOrArtifact`).
    pub gandalf: bool,
    /// Tenuous Truce: "When you attack enchanted opponent ... or when they attack you ..." (its
    /// `When::Never` trigger, put on the stack by `Game::lppd_truce_attacks`).
    pub tenuous_truce: bool,
    /// Mines of Moria: its named "exile three cards from your graveyard" cost (the forage machinery
    /// of `LpHzExt::forage_named` with `Activated::forage`, but no Food may be sacrificed).
    pub forage_cards_only: bool,
    /// Temple of the Dragon Queen: "As this land enters, you may reveal a [subtype] card from your
    /// hand. This land enters tapped unless you revealed a [subtype] card this way or you control
    /// a [subtype]." (revealed whenever there is one)
    pub enters_tapped_unless_reveal_or_control: Option<&'static str>,
    /// Thunderherd Migration: its behold (`mana_ext.behold_subtype`) is "reveal a [subtype] card
    /// from your hand" only, not a permanent you control.
    pub behold_reveal_only: bool,
    /// Realm of Koh's Spirit token: "This token can't block or be blocked by non-Spirit creatures."
    pub spirit_only_combat: bool,
    /// "This spell has flash as long as there are N or more mana values among cards in your
    /// graveyard." (Graveyard Shift: 5)
    pub flash_if_graveyard_mana_values: u8,
    /// "Cast this spell only during combat." (Cauldron Dance; either player's turn)
    pub cast_only_during_combat: bool,
    /// Teysa Karlov: "If a creature dying causes a triggered ability of a permanent you control to
    /// trigger, that ability triggers an additional time." (`SEEN2_TEYSA`)
    pub teysa: bool,
    /// Alena, Kessig Trapper: "{T}: Add an amount of {R} equal to the greatest power among creatures
    /// you control that entered this turn."
    pub mana_greatest_power_entered_this_turn: bool,
    /// Orochi Merge-Keeper: "As long as this creature is modified, it has \"{T}: Add {G}{G}.\""
    /// (CR 700.9: an Equipment or Aura its controller controls attached, or a counter on it)
    pub mana_two_if_modified: bool,
    /// Catalyst Stone: "Flashback costs you pay cost {2} less. Flashback costs your opponents pay
    /// cost {2} more." (`SEEN2_CATALYST`)
    pub catalyst_stone: bool,
    /// Toxicrene's Hypertoxic Miasma: "All lands have \"{T}: Add one mana of any color\" and lose all
    /// other abilities." (layer 6, CR 613.1f; `SEEN2_TOXICRENE`)
    pub toxicrene: bool,
}

/// A card's lane PB pieces (see [`CardDef::lp_pb`]), read in game/lp_pb.rs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LpPbExt {
    /// Solphim, Mayhem Dominus: noncombat damage a source you control would deal to an opponent or
    /// a permanent an opponent controls is doubled (CR 614.1a).
    pub doubles_noncombat_damage_to_opponents: bool,
    /// Nightscape Familiar: "Blue spells and red spells you cast cost {N} less to cast."
    pub blue_red_spell_discount: u8,
    /// Sosuke, Son of Seshiro: "Whenever a Warrior you control deals combat damage to a creature,
    /// destroy that creature at end of combat." The index of its delayed trigger (`When::Never`).
    pub warrior_hits_destroy_trigger: Option<usize>,
    /// Folio of Fancies: "Players have no maximum hand size."
    pub players_no_max_hand_size: bool,
    /// Wheel and Deal: "any number of target opponents" is one "target" (CR 115.3): each player
    /// at most once among the spell's player slots.
    pub distinct_player_targets: bool,
    /// "Spend this mana only to ..." on its mana ability (CR 106.6): what its mana can pay for
    /// (Hargilde, Smokebraider, Ixalli's Lorekeeper and other part-3 mana dorks).
    pub mana_only_for: Option<LpPbManaUse>,
    /// A mana ability it grants (CR 613.1f): which permanents have it (Citanul Hierophants, the
    /// Slivers, Great Divide Guide).
    pub grants_mana: Option<LpPbGrant>,
    /// Havoc Festival: "Players can't gain life." (CR 119.7)
    pub players_cant_gain_life: bool,
    /// Yidris: the index of its cascade trigger (`When::Never`, `Effect::Cascade`), given to the
    /// spells you cast from your hand after its combat damage trigger resolves this turn.
    pub cascade_trigger: Option<usize>,
    /// "{T}: Add one mana of any color (`Some(false)`) / any type (`Some(true)`) that a Gate you
    /// control could produce." (Gond Gate, Plaza of Harmony; CR 106.7), folded into the land's own
    /// `{T}: Add {C}` as one source.
    pub mana_gate_types: Option<bool>,
    /// Gond Gate: "Gates you control enter untapped."
    pub gates_enter_untapped: bool,
    /// Crawlspace: "No more than two creatures can attack you each combat." (CR 508.1c)
    pub at_most_two_attack_you: bool,
    /// Assist (CR 702.132a): another player may pay any amount of the spell's generic mana.
    pub assist: bool,
    /// Ojer Axonil: "If a red source you control would deal an amount of noncombat damage less
    /// than [its] power to an opponent, that source deals damage equal to [its] power instead."
    pub noncombat_damage_at_least_power: bool,
    /// Nardole: "{T}: Add {U} for each counter on [this]." (any kind of counter)
    pub mana_per_counter: bool,
    /// Overgrown Zealot: "{T}: Add two mana of any one color. Spend this mana only to turn
    /// permanents face up." beside its unrestricted one-mana ability: paying to turn a permanent
    /// face up, it offers a second mana of any color.
    pub face_up_extra_any: bool,
    /// Primal Beyond: its "{T}: Add one mana of any color. Spend this mana only to cast a
    /// [subtype] spell or activate an ability of a [subtype]." beside `mana` ({C}).
    pub any_color_for_subtype: Option<&'static str>,
    /// "When you spend this mana to cast ..." (CR 106.6, 603.2): the source's
    /// `When::LpPbManaSpent` trigger, if the spell qualifies (Scaled Nurturer, Gilanra).
    pub spend_trigger: Option<LpPbSpend>,
    /// Chocobo Camp: "{T}: Add {G}. When you next cast a Bird creature spell this turn, it enters
    /// with an additional +1/+1 counter on it."
    pub next_bird_counter: bool,
    /// Nexos: "Basic lands you control have \"{T}: Add {C}{C}. Spend this mana only on costs that
    /// contain {X}.\"" (CR 106.6, 613.1f).
    pub basics_cc_for_x: bool,
    /// Sneak (CR 702.190): cast it for this cost and by returning an unblocked attacker you control
    /// to its owner's hand, any time you could cast an instant during your declare blockers step.
    /// (Instants and sorceries only: a sneaked permanent's "tapped and attacking" isn't modelled.)
    pub sneak: Option<ManaCost>,
    /// Rest in Peace: "If a card or token would be put into a graveyard from anywhere, exile it
    /// instead." (CR 614.1a)
    pub all_graveyard_exiled: bool,
    /// Leyline of the Void: "If a card would be put into an opponent's graveyard from anywhere,
    /// exile it instead." (CR 614.1a)
    pub opponents_cards_exiled: bool,
    /// Rule of Law, Archon of Emeria: "Each player can't cast more than one spell each turn."
    pub one_spell_each_turn: bool,
    /// Deafening Silence: "Each player can't cast more than one noncreature spell each turn."
    pub one_noncreature_spell_each_turn: bool,
    /// Archon of Emeria: "Nonbasic lands your opponents control enter tapped." (CR 614.1c)
    pub opponents_nonbasics_enter_tapped: bool,
    /// Grafdigger's Cage: "Creature cards in graveyards and libraries can't enter the battlefield.
    /// Players can't cast spells from graveyards or libraries."
    pub graveyard_library_cage: bool,
    /// Elrond, Moon-Reader: "Whenever you activate an ability of a creature, ... This ability
    /// triggers only once each turn." (its `When::LpPbCreatureAbilityActivated` trigger)
    pub on_creature_ability: bool,
    /// The Great Goblin: "Whenever you put one or more counters on a [subtype] you control" (its
    /// `When::LpPbCountersOnSubtype` trigger).
    pub counters_on_subtypes: Option<&'static [&'static str]>,
    /// The Great Goblin: "Whenever another [subtype] you control dies" (its
    /// `When::LpPbAnotherSubtypeDies` trigger).
    pub another_dies_subtypes: Option<&'static [&'static str]>,
    /// Ultron: "Whenever another nontoken artifact you control enters" (its
    /// `When::LpPbAnotherNontokenArtifactEnters` trigger; the artifact as `extra`).
    pub on_nontoken_artifact: bool,
    /// Aven Mindcensor: "If an opponent would search a library, that player searches the top four
    /// cards of that library instead." (CR 701.19, 614.1a)
    pub opponents_search_top_four: bool,
    /// As a copy it keeps only its own name ("except his name is ...": Chameleon, Master of
    /// Disguise; CR 707.9b).
    pub copy_keeps_name_only: bool,
    /// Mayhem (CR 702.187): "You may cast this card from your graveyard for [cost] if you
    /// discarded it this turn. Timing rules still apply."
    pub mayhem: Option<ManaCost>,
    /// Grenzo, Havoc Raiser: see `When::LpPbYourCreatureHitsPlayer`.
    pub on_creature_hits_player: bool,
    /// Winter, Misanthropic Guide (pool-grow): with delirium, "each opponent's maximum hand size
    /// is equal to seven minus the number of those card types" (CR 402.2).
    pub opponents_hand_seven_minus_types: bool,
    /// Winter Moon (pool-grow): "Players can't untap more than one nonbasic land during their
    /// untap steps." (`Decision::GrowUntapOneNonbasic`)
    pub untap_one_nonbasic_land: bool,
    /// Scavenger's Talent (pool-grow): its "Whenever one or more creatures you control die" trigger
    /// (`When::CreatureYouControlDies`) triggers only once each turn (`Object::once_each_turn`).
    pub dies_once_each_turn: bool,
    /// Tifa, Martial Artist (pool-grow): "Whenever one or more creatures you control with power 7
    /// or greater deal combat damage to a player": this trigger (a `When::Never` one), once per
    /// player dealt damage (CR 603.2c).
    pub power7_hits_trigger: Option<usize>,
    /// Wedding Ring (pool-grow): its two mirror triggers (`When::Never`, numbers 1 and 2): an
    /// opponent who controls an artifact named Wedding Ring draws a card, or gains life (the
    /// amount), during their turn.
    pub wedding_ring: bool,
    /// City of Traitors (pool-grow r5): "When you play another land, sacrifice this land." This
    /// trigger (a `When::Never` one), put on the stack by `Game::g5_land_played`.
    pub g5_on_other_land_played: Option<usize>,
    /// Pool-grow r5: a `When::Never` trigger (index `.1`) that game/grow5.rs puts on the stack
    /// when `.0` happens.
    pub g5_hook: Option<(G5Hook, usize)>,
    /// Zurgo and Ojutai (pool-grow r5): hexproof as long as it entered this turn.
    pub g5_hexproof_entered_turn: bool,
    /// Leyline of the Guildpact (pool-grow r5): "Each nonland permanent you control is all colors."
    pub g5_nonland_all_colors: bool,
    /// Lorehold (pool-grow r5): "Each instant and sorcery card in your hand has miracle {2}." The
    /// index of its `When::Never` trigger that opens a revealed card's cast window.
    pub g5_miracle_grant: Option<usize>,
    /// Tannuk (pool-grow r5): "Artifact cards and red creature cards in your hand have warp {2}{R}."
    pub g5_warp_grant: bool,
    /// Leyline of Mutation (pool-grow r5): "You may pay {W}{U}{B}{R}{G} rather than pay the mana
    /// cost for spells you cast."
    pub g5_alt_wubrg: bool,
    /// Pool-grow r9: a `When::Never` trigger (index `.1`) that game/grow9.rs puts on the stack
    /// when `.0` happens.
    pub g9_hook: Option<(G9Hook, usize)>,
    /// The Archetypes (pool-grow r9): "Creatures your opponents control lose [these] and can't have
    /// or gain [them]."
    pub g9_opp_lose: Keywords,
    /// Giant Ankheg (pool-grow r9): "Other creatures you control have ward {N}."
    pub g9_others_ward: u8,
    /// Augur of Autumn (pool-grow r9): coven: creature spells from the top of your library.
    pub g9_coven_top_creatures: bool,
    /// Radagast of Rhosgobel (pool-grow r9): the first creature spell each turn has flash.
    pub g9_first_creature_flash: bool,
    /// Yeva, Nature's Herald (pool-grow r9): green creature spells have flash.
    pub g9_green_creature_flash: bool,
    /// Nikya of the Old Ways (pool-grow r9): "You can't cast noncreature spells."
    pub g9_cant_cast_noncreature: bool,
    /// Draconic Visitor (pool-grow r9): artifact tokens are created as this token instead.
    pub g9_artifact_tokens_instead: Option<usize>,
    /// Spellbreaker Behemoth (pool-grow r9): your creature spells with power 5 or greater can't be
    /// countered.
    pub g9_power5_uncounterable: bool,
    /// Topiary Stomper (pool-grow r9): it can't attack or block unless you control this many lands.
    pub g9_fight_min_lands: u8,
    /// Pool-grow r13: a `When::Never` trigger (index `.1`) that game/grow13.rs puts on the stack
    /// when `.0` happens.
    pub g13_hook: Option<(G13Hook, usize)>,
    /// Karumonix, the Rat King (pool-grow r13): "Other Rats you control have toxic 1."
    pub g13_other_rats_toxic: bool,
    /// Doran, Besieged by Time (pool-grow r13): "Each creature spell you cast with toughness greater
    /// than its power costs {1} less to cast."
    pub g13_doran_discount: bool,
    /// Mirror Box (pool-grow r13): "Each legendary creature you control gets +1/+1. Each nontoken
    /// creature you control gets +1/+1 for each other creature you control with the same name."
    pub g13_mirror_box: bool,
    /// Porcelain Gallery (pool-grow r13, a Room's right door): "Creatures you control have base power
    /// and toughness each equal to the number of creatures you control."
    pub g13_gallery: bool,
    /// Realmwalker (pool-grow r13): creature spells of the chosen type from the top of your library.
    pub g13_top_chosen_type: bool,
    /// Rat King, Pale Piper (pool-grow r13): its `When::CreatureYouControlLeavesBattlefield`
    /// triggers ignore tokens other than itself ("Rat King or another nontoken creature").
    pub g13_leaves_nontoken_only: bool,
    /// Echoing Deeps (pool-grow r13): with `enters_as_land_copy_tapped`, it copies a land card in a
    /// graveyard instead of a land on the battlefield.
    pub g13_copy_graveyard_land: bool,
    /// Excavation (pool-grow r13): "Any player may activate this ability." (all its abilities)
    pub g13_any_player_activates: bool,
    /// Talon Gates of Madara (pool-grow r13): its activated ability with this index is activated from
    /// your hand ("{4}: Put this card from your hand onto the battlefield.").
    pub g13_from_hand: Option<usize>,
    /// Rat King, Verminister (pool-grow r13): its disappear trigger checks whether a permanent left
    /// the battlefield under your control this turn.
    pub g13_disappear: bool,
    /// Minn, Wily Illusionist (pool-grow r13): its "Whenever an Illusion you control dies" trigger
    /// learns that creature's power as it last existed (the trigger's amount).
    pub g13_minn: bool,
    /// Cards push 4, lane actcost: its ward costs (game/w4c_actcost.rs).
    pub w4c_actcost: crate::game::w4c_actcost::W4cActcostExt,
    /// Cards push 4, lane actcost2's static text (game/w4c_actcost2.rs).
    pub w4c_actcost2: crate::game::w4c_actcost::W4cActcost2Ext,
    /// Push 3 core lane G's pieces (coins, dice, random picks), read in game/w3c_g.rs.
    pub w3c_g: crate::game::w3c_g::W3cGExt,
    /// Core lane H: counter operations (game/w3c_h.rs).
    pub w3c_h: W3cHExt,
    /// Core lane fromexile (game/w4c_fromexile.rs).
    pub w4c_fromexile: crate::game::w4c_fromexile::W4cFromexileExt,
    /// Push 4 core, lane SINGLES (game/w4c_singles.rs).
    pub w4c_singles: crate::game::w4c_singles::W4cSinglesExt,
    /// Push 4 core, lane GYRETURN (game/w4c_gyreturn.rs).
    pub w4c_gyreturn: crate::game::w4c_gyreturn::W4cGyreturnExt,
    /// Push 4 core, lane TYPES2 (game/w4c_types2.rs).
    pub w4c_types2: crate::game::w4c_types2::W4cTypes2Ext,
    /// Push 4 core, lane P3 (Shadrix Silverquill): "you may choose" its modal trigger's modes: none is
    /// a choice (`No` to `Decision::ChooseMode`, game/w4c_p3.rs).
    pub w4c_p3_may_decline: bool,
}

/// What a [`LpPbExt::g13_hook`] trigger waits for (game/grow13.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G13Hook {
    /// Bloodbond March: a player casts a creature spell (the spell as `extra`).
    PlayerCastsCreature,
    /// Dollmaker's Shop: one or more non-Toy creatures you control attack a player (once for each
    /// player attacked).
    NonToyAttackPlayer,
    /// Doran, Besieged by Time: a creature you control attacks or blocks (the creature as `extra`).
    CreatureYouControlAttacksOrBlocks,
    /// Persistent Marshstalker (from your graveyard): you attack with one or more Rats.
    RatsAttackFromGraveyard,
}

/// What a [`LpPbExt::g9_hook`] trigger waits for (game/grow9.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G9Hook {
    /// Alibou: one or more artifact creatures you control attack.
    ArtifactCreaturesAttack,
    /// Magebane Lizard, Ruric Thar: a player casts a noncreature spell (that player as `about`).
    PlayerCastsNoncreature,
    /// Scytheclaw Raptor: a player casts a spell during a turn that isn't theirs.
    PlayerCastsOffTurn,
    /// Nullstone Gargoyle: the first noncreature spell of a turn is cast (the spell as `extra`).
    FirstNoncreatureOfTurn,
    /// Runic Armasaur: an opponent activates a non-mana ability of a creature or land.
    OpponentActivatesCreatureOrLand,
}

/// What a [`LpPbExt::g5_hook`] trigger waits for (game/grow5.rs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum G5Hook {
    /// Smaug the Impenetrable: it is dealt noncombat damage (the amount as the trigger's).
    NoncombatDamaged,
    /// Imoti: its controller casts a spell with mana value 6 or greater (cascade, the spell as
    /// `extra`).
    YourSpellMvSixCascade,
    /// Dragonlord Kolaghan: an opponent casts a creature or planeswalker spell with the same name
    /// as a card in their graveyard (that player as `about`).
    OpponentCastsGraveyardName,
    /// Helga: its controller casts a creature spell with mana value 4 or greater.
    YouCastCreatureMvFour,
}

/// Which spells a lane-PB "when you spend this mana" trigger wants ([`LpPbExt::spend_trigger`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPbSpend {
    /// "to cast a Dragon creature spell" (Scaled Nurturer).
    DragonCreatureSpell,
    /// "to cast a spell with mana value `n` or greater" (Gilanra).
    SpellMvAtLeast(u32),
}

/// Who has the mana ability a lane-PB permanent grants ([`LpPbExt::grants_mana`]). As the
/// engine's other grants, a permanent with a mana ability of its own keeps just its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPbGrant {
    /// "Creatures you control have '{T}: Add {G}.'" (Citanul Hierophants)
    YourCreaturesGreen,
    /// "[Subtype] creatures you control have '{T}: Add one mana of any color.'" (Manaweft Sliver)
    YourSubtypeAnyColor(&'static str),
    /// "All [subtype]s have '{T}: Add one mana of any color.'", anyone's (Gemhide Sliver)
    EverySubtypeAnyColor(&'static str),
    /// "Each land and [subtype] you control has '{T}: Add one mana of any color.'" (Great Divide
    /// Guide: Ally)
    YourLandsAndSubtypeAnyColor(&'static str),
}

/// What a lane-PB restricted mana source's mana can be spent on ([`LpPbExt::mana_only_for`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LpPbManaUse {
    /// "to cast artifact spells or activate abilities of artifacts" (Hargilde, Oaken Siren).
    ArtifactSpellsOrAbilities,
    /// "to cast [subtype] spells or activate abilities of [subtype]s" (Smokebraider,
    /// Flamebraider: Elemental; Ixalli's Lorekeeper: Dinosaur).
    SubtypeSpellsOrAbilities(&'static str),
    /// "to cast an Elemental spell or a Chandra planeswalker spell" (Chandra's Embercat).
    ElementalOrChandraPlaneswalkerSpell,
    /// "to cast noncreature spells" (Nardole).
    NoncreatureSpells,
    /// "to cast creature spells or activate abilities of creature sources" (Gwenna, Eyes of Gaea).
    CreatureSpellsOrAbilities,
}

/// A card's lane PC multiplayer pieces (see [`CardDef::mp_pc`]), read only in games of more than
/// two players (game/mp_pc.rs). A two-player game never looks at them, so it plays exactly as the
/// card's script says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MpPcExt {
    /// What "each opponent" (and an opponent's permanent as a target) means in this card's text
    /// at a table of more than two players.
    pub role: MpPcRole,
}

/// How a lane PC card reads at more than two players (see [`MpPcExt`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MpPcRole {
    /// Its script is right at any table.
    #[default]
    Plain,
    /// "Defending player" / "that player": the script's `Who::EachOpponent` (and "each creature
    /// they control", "each artifact that player controls") is the one player the ability is about
    /// (`Game::mppc_that_player`), and a target an opponent controls must be theirs (annihilator,
    /// The Haunt of Hightower, Bloodroot Apothecary, Balefire Dragon, Hellkite Tyrant, Deus of
    /// Calamity, Kogla, Questing Beast, The Great Work).
    ThatPlayer,
    /// "Gift ..." (CR 702.174a): the script's `Who::EachOpponent` is the one opponent the gift was
    /// promised to, chosen with `Decision::ChooseOpponent` (Dawn's Truce, Peerless Recycling,
    /// Octomancer).
    GiftOpponent,
    /// Cut a Deal: "you draw a card for each opponent who drew a card this way".
    DrawPerOpponentWhoDrew,
    /// Echoing Assault: "Whenever you attack a player" triggers once for each player attacked
    /// (CR 508.3a, 603.2c); its target attacks that player, and so does the token.
    EachPlayerAttacked,
    /// Sower of Discord: "As this creature enters, choose two players."
    ChooseTwoPlayers,
    /// Illusionist's Gambit: the removed creatures "can't attack you or planeswalkers you control
    /// that combat", and attack another player if able.
    CantAttackCasterNextCombat,
}

/// Which lane PC Chaos-deck hook a card needs (see [`LpPcExt::chaos`]); its trigger numbers are
/// in its script (bolt-cards/src/scripts/pg_p3_chaos2.rs).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ChaosHook {
    #[default]
    None,
    /// Grip of Chaos: a single-target entry put on the stack (`Game::push_item`).
    GripOfChaos,
    /// Hive Mind: an instant or sorcery spell cast.
    HiveMind,
    /// Karazikar: "Whenever an opponent attacks another one of your opponents" (above two players).
    OpponentAttacksAnother,
    /// Risky Move: "When you gain control of this enchantment from another player" (CR 603.2).
    GainControl,
    /// Possibility Storm: a spell cast from its caster's hand.
    PossibilityStorm,
    /// Rashmi: your first spell each turn.
    FirstSpellEachTurn,
    /// Averna: "As you cascade, you may put a land card from among the exiled cards onto the
    /// battlefield tapped."
    Averna,
    /// Ian Malcolm: a player's second card drawn each turn; its exiled cards castable.
    IanMalcolm,
    /// Share the Spoils: an opponent loses the game; its exiled cards playable.
    ShareTheSpoils,
    /// Struggle for Project Purity's Enclave: "Whenever a player attacks you with one or more
    /// creatures".
    AttackedYou,
    /// Eon Frolicker: protection for a player from a player (only turns the gate on).
    PlayerProtection,
    /// Cruel Entertainment: one player controls another during that player's next turn (CR 722;
    /// only turns the gate on, and "another target player" in the target list).
    TurnControl,
}

/// A card's pool-grow round 3 pieces (lane PD; see [`CardDef::gr_pd`]), read in game/gr_pd.rs. Any
/// card with one in a game turns on the per-game `GrowPdState::on` gate the hooks sit behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GrowPdExt {
    /// "You have protection from each of your opponents." (Absolute Virtue, CR 702.16k)
    pub you_protection_from_opponents: bool,
    /// "Spells your opponents cast cost {N} more to cast." (Grand Arbiter Augustin IV: 1)
    pub opponents_spells_cost_more: u8,
    /// "[Color] spells you cast cost {1} less to cast.", per color WUBRG (Grand Arbiter Augustin IV:
    /// white and blue; a white and blue spell costs {2} less).
    pub color_discounts: [u8; 5],
    /// "Angel spells and Human spells you cast cost {1} less to cast for each +1/+1 counter on this
    /// creature." (Herald of War)
    pub subtypes_discount_per_counter: Option<(&'static str, &'static str)>,
    /// "Whenever this Equipment becomes unattached from a permanent, sacrifice that permanent."
    /// (Grafted Exoskeleton): the trigger's index on the card.
    pub sacrifice_when_unattached: Option<u8>,
    /// "The Tarrasque has haste and ward {N} as long as it was cast." (N = 10)
    pub haste_ward_if_cast: u8,
    /// "Legendary creatures you control get +N/+0." (Rising of the Day: 1)
    pub legendary_creatures_power: i32,
    /// "Enchanted land has '{T}: Add one mana of any color.'" (Urban Utopia)
    pub enchanted_land_any_color: bool,
    /// A Vivid land: its "{T}: Add {color}." (WUBRG index) doesn't remove a charge counter; the
    /// other colors do (`ManaExt::colored_removes_kind_counter`).
    pub charge_free_color: Option<u8>,
    /// "Whenever a creature you control with toxic deals combat damage to a player, that player gets
    /// an additional poison counter." (Necrogen Rotpriest): the trigger's index on the card.
    pub toxic_hit_trigger: Option<u8>,
    /// "If an opponent cast three or more spells this turn, you may pay {0} rather than pay this
    /// spell's mana cost." (Mindbreak Trap): the alternative cost needs it.
    pub alt_cost_if_opponent_cast_three: bool,
    /// "Whenever another player attacks with two or more creatures, they draw a card if none of
    /// those creatures attacked you." (Firemane Commando): the trigger's index on the card.
    pub other_player_attacks_two_trigger: Option<u8>,
    /// "Whenever a player casts a noncreature spell, each of that player's opponents may draw a
    /// card." (Heartwood Storyteller): the trigger's index on the card for an opponent's spell (your
    /// own fire `When::YouCastNoncreature`).
    pub noncreature_cast_by_opponent_trigger: Option<u8>,
    /// "Each legendary spell you cast that's one or more colors has web-slinging {G}{W}{U}."
    /// (Amazing Spider-Man, CR 702.188a)
    pub legendary_web_slinging: bool,
    /// "{1}, {T}: Add one mana of any color in your commander's color identity. If you spend this
    /// mana to cast your commander, it enters with a number of additional +1/+1 counters on it equal
    /// to the number of times it's been cast from the command zone this game." (Opal Palace: its
    /// `paid_mana` outputs are narrowed to the identity, CR 903.4)
    pub commander_identity_mana: bool,
    /// "Once during each of your turns, you may play a land from your graveyard or cast a permanent
    /// spell with mana value 3 or less from your graveyard. If you do, it gains 'When this permanent
    /// is put into a graveyard from the battlefield, exile it and you gain 2 life.'" (Serra
    /// Paragon): the granted trigger's index on the card.
    pub graveyard_play_once: Option<u8>,
    // ---- pool-grow round 8 (lane PD) ----
    /// "You may have this creature enter as a copy of any creature card in a graveyard that was put
    /// there from the battlefield this turn, except it's a Phyrexian in addition to its other
    /// types." (Activated Sleeper)
    pub enter_as_copy_of_died_this_turn: bool,
    /// "If a player would begin an extra turn, that player skips that turn instead." (Gerrard's
    /// Hourglass Pendant)
    pub players_skip_extra_turns: bool,
    /// "Whenever one or more nontoken creatures die, ... This ability triggers only once each turn."
    /// (Ghoulish Procession): the trigger's index.
    pub nontoken_creatures_die_once_trigger: Option<u8>,
    /// "Whenever an artifact enters, ..." (anyone's; Grinding Station): the trigger's index.
    pub artifact_enters_trigger: Option<u8>,
    /// "You may cast spells from the top of your library by sacrificing a nonland permanent in
    /// addition to paying their other costs." (Into the Pit)
    pub top_spells_sacrificing_nonland: bool,
    /// "Whenever a creature you control is dealt damage, you may have this deal that much damage
    /// to any target. Do this only once each turn." (The Sensational She-Hulk): the trigger's index.
    pub your_creature_dealt_damage_trigger: Option<u8>,
    /// "Activated abilities of artifacts your opponents control can't be activated." (Karn, the
    /// Great Creator)
    pub opponents_artifact_abilities_stopped: bool,
    /// "Foods you control have '{T}, Sacrifice this artifact: Add one mana of any color.'" (Ninja
    /// Pizza)
    pub foods_tap_any_color: bool,
    /// "Cast this spell only during your turn." (Seedtime)
    pub cast_only_your_turn: bool,
    /// "Whenever one or more artifact and/or creature cards leave your graveyard during your turn,
    /// ..." (Thran Vigil): the trigger's index.
    pub artifact_or_creature_cards_leave_graveyard_trigger: Option<u8>,
    /// "Whenever an enchantment you control enters, ... that enchantment ..." (Ajani's Chosen): the
    /// entering enchantment rides in its triggers' `extra`.
    pub entering_enchantment_in_extra: bool,
    // ---- round 12 (game/gr_pd12.rs) ----
    /// "Whenever you draw your fifth card each turn" (Alandra): the trigger's index.
    pub draw_fifth_trigger: Option<u8>,
    /// "You may cast this spell as though it had flash if you control a Human." (Bard's Company)
    pub flash_if_control_human: bool,
    /// Barrowgoyf: +N/+N, N the card types among cards in all graveyards (its printed 0/1 is the
    /// "*/1+*").
    pub pt_card_types_in_graveyards: bool,
    /// "If a land is tapped for mana, it produces {B} instead of any other type." (Infernal
    /// Darkness)
    pub lands_produce_black: bool,
    /// "Cumulative upkeep—Pay {B} and 1 life." (Infernal Darkness): `Decision::PayUpkeep` also pays
    /// the life, one per age counter.
    pub cumulative_upkeep_life: bool,
    /// "Prevent all damage that would be dealt to [this creature]." (Black Panther)
    pub prevent_all_damage_to_self: bool,
    /// "Noncreature spells you control can't be countered." (Benevolent Geist)
    pub your_noncreature_spells_uncounterable: bool,
    /// "Whenever another permanent leaves the battlefield" (Super Shredder): the trigger's index.
    pub another_permanent_leaves_trigger: Option<u8>,
    /// "Whenever a player draws their second card during their turn" (The Council of Four): the
    /// trigger's index.
    pub second_draw_on_own_turn_trigger: Option<u8>,
    /// "Whenever a player casts their second spell during their turn" (The Council of Four): the
    /// trigger's index.
    pub second_spell_on_own_turn_trigger: Option<u8>,
    /// "When the chosen player loses the game, you win the game." (Shinryu)
    pub chosen_player_loses_you_win: bool,
}

/// A card's pool-grow round 2 pieces (lane PC; see [`CardDef::gr_pc`]), read in game/gr_pc.rs. Any
/// card with one in a game turns on the per-game `GrowPcState::on` gate the hooks sit behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GrowPcExt {
    /// "Metalcraft — {T}: Add one mana of any color. Activate only if you control three or more
    /// artifacts." (Mox Opal): its mana ability works only with this many artifacts.
    pub mana_only_with_artifacts: u8,
    /// "Damage can't be prevented." (Leyline of Punishment)
    pub damage_cant_be_prevented: bool,
    /// "Combat damage can't be prevented." (Frenzied Baloth)
    pub combat_damage_cant_be_prevented: bool,
    /// "Creature and enchantment spells you control can't be countered." (Destiny Spinner: the
    /// enchantment half; `your_creature_spells_uncounterable` is the creature half)
    pub your_enchantment_spells_uncounterable: bool,
    /// "Other creatures you control have 'Ward—Pay N life.'" (Hexing Squelcher: 2)
    pub others_ward_life: u8,
    /// "Creatures with flying can't attack you or planeswalkers you control." (Sandwurm Convergence)
    pub flyers_cant_attack_you: bool,
    /// "This gets +1/+1 for each poison counter your opponents have." (Vishgraz, the Doomhive)
    pub pt_per_opponents_poison: bool,
    /// "Your opponents can't search libraries." (Stranglehold)
    pub opponents_cant_search: bool,
    /// "This creature enters with a number of stun counters on it equal to three minus X. If X is 2
    /// or less, it enters tapped." (Slumbering Trudge)
    pub enters_stunned_three_minus_x: bool,
    /// "If a source would deal damage to a permanent or player, it deals double that damage to that
    /// permanent or player instead." (Dictate of the Twin Gods)
    pub doubles_all_damage: bool,
    /// "Whenever you tap a land for mana, add {G}." (Groundchuck & Dirtbag)
    pub lands_tap_add_green: bool,
    /// "Any player may cast creature and enchantment spells as though they had flash." (Vernal
    /// Equinox)
    pub creature_enchantment_flash_for_all: bool,
    /// "Creatures you control have base power and toughness 6/6" (March of the World Ooze).
    pub your_creatures_base_six: bool,
    /// Ward—Waterbend: the ward's generic cost may be paid by tapping untapped artifacts and
    /// creatures, each for {1} (The Unagi of Kyoshi Island).
    pub ward_waterbend: bool,
    /// "Whenever an opponent loses life for the first time during each of their turns" (Valgavoth,
    /// Harrower of Souls): its trigger number (a `When::Never` trigger), plus one (0: none).
    pub first_life_loss_on_their_turn_trigger: u8,
    /// Fynn, the Fangbearer: its "whenever a creature you control with deathtouch deals combat
    /// damage to a player" trigger (checked as the damage is dealt).
    pub deathtouch_hits_poison: bool,
    /// Dazzling Theater (a Room's left door, CR 709.5): "Creature spells you cast have convoke."
    pub room_creature_spells_convoke: bool,
    /// Prop Room (the right door): "Untap each creature you control during each other player's
    /// untap step."
    pub room_untap_on_others_untap: bool,
    /// Everything Comes to Dust: the creatures that convoked it are remembered as it's cast.
    pub remembers_convokers: bool,
    // ---- round 6 (game/gr_pc6.rs) ----
    /// "This land enters tapped unless your opponents control N or more lands." (the Turbulent
    /// lands: 8, counted together)
    pub enters_tapped_unless_opponents_lands: u8,
    /// Pit of Offerings: "{T}: Add one mana of any of the exiled cards' colors" (the cards its
    /// enters trigger exiled).
    pub mana_of_exiled_colors: bool,
    /// Archmage of Echoes: its `When::YouCast` trigger only for a Faerie or Wizard permanent spell.
    pub copies_faerie_or_wizard_permanent_spells: bool,
    /// Eladamri, Lord of Leaves: "Other Elf creatures have forestwalk" and "Other Elves have
    /// shroud."
    pub other_elves_forestwalk_shroud: bool,
    /// Norwood Priestess: its activated abilities only before attackers are declared this turn.
    pub activate_before_attackers: bool,
    /// Thundermane Dragon: "You may cast creature spells with power 4 or greater from the top of
    /// your library. If you cast a creature spell this way, it gains haste until end of turn."
    pub top_creatures_power_four_haste: bool,
    /// Codie, Vociferous Codex: "You can't cast permanent spells."
    pub cant_cast_permanent_spells: bool,
    // ---- round 7 (game/gr_pc7.rs) ----
    /// Bloodghast: "This creature has haste as long as an opponent has N or less life."
    pub haste_while_opponent_life_at_most: u8,
    /// Its triggers with a `When::GrPcGraveyard...` event trigger while it's in its owner's
    /// graveyard (Bloodghast, Nether Traitor).
    pub graveyard_triggers: bool,
    /// Gisa, the Hellraiser: "Ward—{2}, Pay N life." (with `CardDef::ward` the mana part): one
    /// ward cost, both parts paid together.
    pub ward_also_life: u8,
    /// Gisa, the Hellraiser: "Skeletons and Zombies you control get +1/+1 and have menace."
    pub skeletons_zombies_lord: bool,
    /// Indoraptor: "Bloodthirst X" (CR 702.54a), X the damage dealt to your opponents this turn.
    pub bloodthirst_x: bool,
    /// Indoraptor's enrage: the damage-or-sacrifice choice (`GrowPcEffect::IndoraptorEnrage`).
    pub enrage_random_opponent: bool,
    /// Locket of Yesterdays: "Spells you cast cost {1} less to cast for each card with the same name
    /// as that spell in your graveyard."
    pub namesake_graveyard_discount: bool,
    /// Semblance Anvil: imprints a nonland card; spells you cast that share a card type with it
    /// cost {N} less.
    pub imprint_type_discount: u8,
    /// Shatterskull Smashing: X damage divided among up to two targets, twice X if X is 6 or more.
    pub divide_x_doubled_at_six: bool,
    /// Silverquill, the Disputant: "Each instant and sorcery spell you cast has casualty N."
    pub instants_sorceries_casualty: u8,
    /// The Masamune: equipped creature has first strike and must be blocked while attacking, and
    /// its dying-caused triggers (and those of your emblems) trigger an additional time.
    pub masamune: bool,
    /// Tinybones, the Pickpocket: its graveyard target is a card of the player it hit (more than
    /// two players).
    pub targets_hit_players_graveyard: bool,
    /// Moseo, Vein's New Dean: its graveyard target's mana value is at most the life its controller
    /// gained this turn.
    pub target_mv_at_most_life_gained: bool,
    /// Meathook Massacre II: its two death triggers (`When::Never`, numbers 1 and 2).
    pub meathook: bool,
    /// The Skullspore Nexus: "Whenever one or more nontoken creatures you control die" collects the
    /// total power of those creatures (`When::GrPcNontokenCreaturesYouControlDie`).
    pub nontoken_deaths_total_power: bool,
    /// Endrek Sahr: "When you control seven or more Thrulls, sacrifice Endrek Sahr." (a state
    /// trigger, CR 603.8; its `When::Never` trigger number 1)
    pub sacrifice_at_seven_thrulls: bool,
    /// Veilstone Amulet's shield and Omenpath Journey's exiled lands use the round 7 state.
    pub round7_state: bool,
    /// Altar of the Wretched: the index of its craft ability ("Craft with one or more creatures").
    pub craft_with_creatures: Option<u8>,
    /// Zodiark, Umbral God: "each player sacrifices half the non-God creatures they control".
    pub zodiark: bool,
    /// Ainok Strike Leader: "Whenever you attack with this creature and/or your commander"
    /// (`When::GrPcYouAttackWithThisOrCommander`).
    pub attack_with_this_or_commander: bool,
    /// Valakut, the Molten Pinnacle: "Whenever a Mountain you control enters, if you control at
    /// least five other Mountains" (`When::GrPcMountainYouControlEnters`).
    pub mountain_enters_five_others: bool,
    // ---- round 11 (game/gr_pc11.rs) ----
    /// Turns on the round 11 hooks for a card whose pieces are all effects.
    pub round11: bool,
    /// Bender's Waterskin: "Untap this artifact during each other player's untap step."
    pub untaps_self_on_others_untap: bool,
    /// Tarnished Citadel: its colored mana deals this much damage to you (a pain land's 1 if 0).
    pub pain_damage: u8,
    /// Defense Grid: "Each spell costs {3} more to cast except during its controller's turn."
    pub defense_grid: bool,
    /// Commandeer: "You may exile N blue cards from your hand rather than pay this spell's mana
    /// cost." (the first named as it's cast, the rest picked right after).
    pub pitch_blue: u8,
    /// Disrupting Shoal: its pitched blue card must have mana value X, and X is that value.
    pub pitch_mv_is_x: bool,
    /// Copy Artifact: copies only an artifact, and it's an enchantment in addition.
    pub copy_artifact_also_enchantment: bool,
    /// Copy Enchantment: copies only an enchantment.
    pub copy_enchantment_only: bool,
    /// Flesh Duplicate: the copy has vanishing N if the copied creature doesn't.
    pub copy_vanishing: u8,
    /// Imposter Mech: copies a creature an opponent controls, as a Vehicle artifact with crew N
    /// that loses its other card types.
    pub copy_as_vehicle_crew: u8,
    /// Firestorm: "As an additional cost to cast this spell, discard X cards." (X chosen as it's
    /// cast; the cards picked right after).
    pub x_is_discard_count: bool,
    /// Paradise Mantle: equipped creature has "{T}: Add one mana of any color."
    pub equipped_taps_any_color: bool,
    /// Glint-Horn Buccaneer: its ability with this index can be activated only while it's attacking.
    pub activate_only_attacking: Option<u8>,
    /// Spider-Punk: riot (CR 702.136).
    pub riot: bool,
    /// Spider-Punk: "Other Spiders you control have riot."
    pub other_spiders_riot: bool,
    /// Spider-Punk: "Spells and abilities can't be countered."
    pub nothing_countered: bool,
    /// Volatile Stormdrake: "hexproof from activated and triggered abilities" (CR 702.11d).
    pub hexproof_from_abilities: bool,
    /// Flash Photography: "You may cast this spell as though it had flash if it targets a permanent
    /// you control."
    pub flash_if_targets_yours: bool,
    /// Rielle, the Everwise: +1/+0 for each instant and sorcery card in your graveyard.
    pub power_per_instant_sorcery: bool,
    /// Rielle: "Whenever you discard one or more cards for the first time each turn" (its
    /// `When::Never` trigger with this index, batched as `When::YouDiscardOneOrMore` is).
    pub first_discard_each_turn: Option<u8>,
    /// Necrodominance: "If a card or token would be put into your graveyard from anywhere, exile
    /// it instead."
    pub own_graveyard_exiled: bool,
    /// Necrodominance: "Your maximum hand size is N."
    pub max_hand_size: u8,
    /// Redirect Lightning: "As an additional cost to cast this spell, pay N life or pay {M}." as
    /// (N, M): `Action::Cast` pays the mana, `Action::CastAlternative` the life.
    pub life_or_generic: Option<(u8, u8)>,
    /// Subtlety: its target is a creature spell or a planeswalker spell.
    pub target_creature_or_planeswalker_spell: bool,
    /// Push 3, core lane C's pieces (copy effects), read in game/w3c_c.rs.
    pub w3c_c: W3cCExt,
    /// Push 4, core lane C2's pieces, read in game/w4c_c2.rs.
    pub w4c_c2: W4cC2Ext,
    /// Push 4, core lane copy2's pieces, read in game/w4c_copy2.rs.
    pub w4c_copy2: W4cCopy2Ext,
}

/// A card's lane PC pieces (see [`CardDef::lp_pc`]), read in game/lp_pc.rs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LpPcExt {
    /// "This creature can't attack or block unless a player has no cards in hand." (Lupine
    /// Prototype)
    pub fights_only_if_a_hand_is_empty: bool,
    /// "This creature can't attack or block unless an opponent has N or more cards in their
    /// graveyard." (Relic Golem: 8)
    pub fights_only_if_opponent_graveyard_at_least: u8,
    /// Disguise (CR 702.168): cast face down for {3} (the card's `morph` cost turns it face up), and
    /// while face down it has ward {2} (Hunted Bonebrute).
    pub disguise: bool,
    /// "As this creature enters, choose an opponent. This creature gets -1/-1 for each card in the
    /// chosen player's hand." (Nyxathid)
    pub minus_per_card_in_chosen_opponents_hand: bool,
    /// "As long as this creature has an ice counter on it, prevent all combat damage it would deal
    /// and it has defender." (Woolly Razorback; ice counters are `Object::kind_counters`)
    pub defender_no_combat_damage_while_kind_counters: bool,
    /// "If it's neither day nor night, it becomes day as this enters." (The Celestus; CR 726.2)
    pub day_as_it_enters: bool,
    /// Fuse (CR 702.102): a split card whose two halves may be cast together from hand, written
    /// as its kicker (the right half's cost) with `kicked_spell` both halves' effects. A fused
    /// split spell has both halves' characteristics (CR 702.102c): its mana cost on the stack is
    /// the whole card's (`Game::stack_mana_cost`). (Wear // Tear)
    pub fuse: bool,
    /// The Chaos deck's hooks (game/lp_pc.rs): any card with one in a game turns on the per-game
    /// `LpPcState::chaos_game` gate that the hooks sit behind.
    pub chaos: ChaosHook,
    /// "Whenever you tap a land for mana while you're the monarch, add an additional one mana of
    /// any color." (Regal Behemoth; a triggered mana ability, CR 605.1b, 605.4a: it resolves at
    /// once, so it's one more mana from the land, as Fertile Ground's)
    pub lands_extra_any_while_monarch: bool,
    /// Push 4 core, lane ASL: graveyard grants and a conditional ward (game/w4c_asl.rs).
    pub w4c_asl: crate::game::w4c_asl::W4cAslExt,
}

/// A card's keyword-trigger pieces (cards push 3, core lane F; see [`ManaExt::w3c_f`]), read in
/// game/w3c_f.rs. Any card with one in a game turns on the per-game `W3cFState::on` gate the hooks
/// sit behind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct W3cFExt {
    /// Squad (CR 702.157): `ManaExt::multikicker` is the squad cost, not a kicker, and the
    /// `When::W3cFSquadEnters` trigger makes the copies.
    pub squad: bool,
    /// "Other legendary creatures you control have exploit." (Colonel Autumn; CR 702.110)
    pub legends_exploit: bool,
    /// "Creature tokens you control have training." (Elder Arthur Maxson; CR 702.149)
    pub tokens_train: bool,
    /// "If a creature you control would connive, instead you draw a card, then that creature
    /// connives." (Leader, Super-Genius)
    pub connive_draws: bool,
    /// An Aura or Equipment whose creature connives as it deals combat damage to a player.
    pub hit_connives: HitConnives,
    /// "As long as enchanted creature is attacking alone, it can't be blocked." (Security Bypass)
    pub attached_unblockable_alone: bool,
    /// "[Quality] offering" (CR 702.48).
    pub offering: Option<Offering>,
    /// "Creatures attacking your opponents have double strike." (Blast-Furnace Hellkite)
    pub attackers_double_strike: bool,
    /// "Creature spells you cast have demonstrate." (Silverquill Lecturer)
    pub creatures_demonstrate: bool,
    /// "The first spell you cast from anywhere other than your hand each turn has demonstrate." (The
    /// Twelfth Doctor)
    pub first_elsewhere_demonstrates: bool,
    /// Gives encore (CR 702.141) to creature cards in its controller's graveyard.
    pub grants_encore: Option<EncoreGrant>,
    /// "The \"legend rule\" doesn't apply to Slivers you control." (Sliver Gravemother)
    pub sliver_legends: bool,
}

/// What an Aura or Equipment does as its creature deals combat damage to a player
/// ([`W3cFExt::hit_connives`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HitConnives {
    #[default]
    None,
    /// "Enchanted creature has 'Whenever this creature deals combat damage to a player, it
    /// connives.'" (Security Bypass): the creature's trigger, its controller's.
    CreatureHas,
    /// "Whenever equipped creature deals combat damage to a player, it connives X, where X is the
    /// amount of damage it dealt to that player." (Mask of the Schemer): the Equipment's trigger.
    ByAmount,
}

/// Which creature cards have encore, and its cost ([`W3cFExt::grants_encore`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EncoreGrant {
    /// "Each outlaw creature card in your graveyard has encore {X}, where X is its mana value."
    Outlaws,
    /// "Each Sliver creature card in your graveyard has encore {X}, where X is its mana value."
    Slivers,
    /// "Each artifact creature card in your graveyard has encore. Its encore cost is equal to its
    /// mana cost."
    Artifacts,
}

/// What an offering card may have sacrificed ([`W3cFExt::offering`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Offering {
    /// "Artifact offering"
    Artifact,
    /// "[Subtype] offering"
    Subtype(&'static str),
}

/// Core lane H: the counters and energy an activated ability's cost asks for (CR 118.3, 122.1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct W3cHCost {
    /// "Remove N [kind] counters from this".
    pub remove: Option<(crate::effect::W3cHKinds, u8)>,
    /// "Remove X [kind] counters from this": X from what's there (`Action::ActivateX`).
    pub remove_x: Option<crate::effect::W3cHKinds>,
    /// "Remove all [kind] counters from this"; X is how many.
    pub remove_all: Option<crate::effect::W3cHKinds>,
    /// "Remove a counter from another creature you control": the creature, then the kind.
    pub from_another_creature: bool,
    /// "Remove a counter from a permanent you control", as above.
    pub from_any_permanent: bool,
    /// "Pay X {E}" (`Action::ActivateX`).
    pub energy_x: bool,
    /// "Costs {1} less to activate for each [kind] counter on this".
    pub less_per: Option<crate::effect::W3cHKinds>,
    /// With `from_any_permanent`: only a +1/+1 counter or a charge counter (lane actcost2,
    /// game/w4c_actcost2.rs).
    pub w4c_plus_or_charge: bool,
    /// With `from_any_permanent`: only from one of these (lane actcost2, game/w4c_actcost2.rs).
    pub w4c_from: Option<crate::game::w4c_actcost::W4cActcost2From>,
}

impl W3cHCost {
    /// Whether the counter comes off a permanent the player names (`Action::ActivateWith`).
    pub fn from_chosen(&self) -> bool {
        self.from_another_creature || self.from_any_permanent
    }

    /// Whether X is chosen from counters or energy.
    pub fn takes_x(&self) -> bool {
        self.remove_x.is_some() || self.remove_all.is_some() || self.energy_x
    }
}

/// Core lane H's static text on a card (game/w3c_h.rs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W3cHExt {
    /// Turns the lane's hooks on; every card using the lane sets it.
    pub on: bool,
    /// "Enters with N [kind] counters on it."
    pub enters_with: Option<(crate::effect::W3cHKinds, u8)>,
    /// "Enters with a [kind] counter on it if you cast it from your hand."
    pub enters_with_if_cast_from_hand: Option<crate::effect::W3cHKinds>,
    /// "Enters with N +1/+1 counters on it if you didn't cast it from your hand."
    pub enters_plus_unless_cast_from_hand: u8,
    /// "As this enters, remove all counters from all permanents. It enters with a +1/+1 counter on
    /// it for each counter removed this way."
    pub enters_taking_all_counters: bool,
    /// "Can't be blocked as long as defending player has a rad counter."
    pub unblockable_if_defender_has_rad: bool,
    /// "If damage would be dealt to this creature, prevent that damage. Remove a +1/+1 counter from
    /// this creature."
    pub phantom: bool,
}

/// Core lane W4 mana: a card's restricted and additional mana ([`ManaExt::w4c_mana`],
/// game/w4c_mana.rs).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct W4cManaExt {
    /// The restriction on all of [`CardDef::mana`] (Freya Crescent).
    pub use_: Option<crate::effect::W4cManaUse>,
    /// A second ability, "{T}: Add one mana of any color. Spend this mana only to ..." beside an
    /// unrestricted [`CardDef::mana`] (Turtle Lair). `ManaExt::colored_life_cost` if it costs 1 life.
    pub any_color_for: Option<crate::effect::W4cManaUse>,
    /// "Whenever enchanted land is tapped for mana, its controller adds an additional ...": the
    /// mana and how many (Overgrowth, Dawn's Reflection).
    pub land_aura: Option<(ManaSource, u8)>,
    /// "If you tap a permanent for mana, it produces twice as much of that mana instead." (Mana
    /// Reflection)
    pub doubles_mana: bool,
    /// The rider on [`CardDef::paid_mana`] when an automatic payment uses it (Study Hall).
    pub paid_rider: Option<crate::effect::W4cManaRider>,
}
