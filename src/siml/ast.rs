//! The syntax tree of a parsed SIML rotation.
//!
//! The tree is semantic: every value the rotation reads (`aura(x).remaining_time`,
//! `spell(x).is_ready`, ...) is a [`Query`] variant, so later stages never see an
//! unknown construct.

/// A whole SIML file.
#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    /// The `siml <version>` header.
    pub version: u32,
    /// The `spec <class>` header, e.g. `rogue`.
    pub spec: String,
    /// Variables, in file order.
    pub variables: Vec<Variable>,
    /// Entries of the `prepull:` block, in file order.
    pub prepull: Vec<PrepullEntry>,
    /// Entries of the `priority:` block, highest priority first.
    pub priority: Vec<Entry>,
    /// Named `group "...":` blocks, in file order.
    pub groups: Vec<Group>,
}

impl Document {
    /// Finds a variable by its reference key (the `$key` form).
    pub fn variable(&self, key: &str) -> Option<&Variable> {
        self.variables.iter().find(|variable| variable.key == key)
    }

    /// Finds a group by its name.
    pub fn group(&self, name: &str) -> Option<&Group> {
        self.groups.iter().find(|group| group.name == name)
    }
}

/// A `var ${Display Name} = <expr>` definition.
#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    /// The name as written between `${` and `}`.
    pub display_name: String,
    /// The key used in references: `$key`.
    pub key: String,
    /// The value.
    pub value: Expr,
    /// Line of the `var` keyword.
    pub line: usize,
}

impl Variable {
    /// Returns the literal value when the variable is a user toggle (`= true` / `= false`).
    pub fn toggle_default(&self) -> Option<bool> {
        match self.value {
            Expr::Bool(value) => Some(value),
            _ => None,
        }
    }
}

/// One entry of the `prepull:` block.
#[derive(Debug, Clone, PartialEq)]
pub struct PrepullEntry {
    /// Seconds before the pull; negative, e.g. `-3.0`.
    pub offset_seconds: f64,
    /// The entry itself.
    pub entry: Entry,
}

/// One entry of a priority list or group: an action with an optional condition.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// What to do.
    pub action: Action,
    /// The `if` condition; `None` means always.
    pub condition: Option<Expr>,
    /// Line where the entry starts.
    pub line: usize,
}

/// A named `group "...":` block.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    /// The group name.
    pub name: String,
    /// The entries, highest priority first.
    pub entries: Vec<Entry>,
    /// Line of the `group` header.
    pub line: usize,
}

/// What an entry does.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// `cast <spell>`.
    Cast(SpellRef),
    /// `group "Name"`: evaluate the named group in place.
    Group(String),
    /// `strict_sequence(a, b, ...)`: run the steps in order, only when all can start.
    StrictSequence(Vec<Action>),
    /// `wait until <expr>`: hold everything until the expression is true.
    WaitUntil(Expr),
    /// `autocast_other_cooldowns`: use the remaining offensive cooldowns.
    AutocastOtherCooldowns,
}

/// Where a spell reference points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellKind {
    /// A class spell or talent: `slice_and_dice`.
    Spell,
    /// An item: `item.thistle_tea`.
    Item,
    /// A generic slot: `other.offensive_potion`.
    Other,
}

/// A reference to a spell, item or generic slot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpellRef {
    /// What kind of thing is referenced.
    pub kind: SpellKind,
    /// The snake_case name without an ID suffix, e.g. `death_mark`.
    pub name: String,
    /// The spell ID suffix, e.g. `1316709` from `death_mark_1316709`.
    pub spell_id: Option<u32>,
}

impl SpellRef {
    /// Shortest digit run read as a spell ID suffix; shorter runs stay part of the name.
    const MIN_ID_DIGITS: usize = 4;

    /// Builds a reference from a SIML name, splitting off a `_<spell id>` suffix.
    pub fn from_ident(kind: SpellKind, ident: &str) -> Self {
        if let Some((base, digits)) = ident.rsplit_once('_')
            && digits.len() >= Self::MIN_ID_DIGITS
            && digits.chars().all(|character| character.is_ascii_digit())
            && let Ok(spell_id) = digits.parse()
        {
            return Self {
                kind,
                name: base.to_string(),
                spell_id: Some(spell_id),
            };
        }
        Self {
            kind,
            name: ident.to_string(),
            spell_id: None,
        }
    }
}

/// A reference to a talent in `talent_is_known(...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TalentRef {
    /// By name: `talent_is_known(boot_knife)`.
    Named(SpellRef),
    /// By spell ID and rank: ``talent_is_known(`{"spellId":1329286,"rank":5}`)``.
    Rank {
        /// The talent's spell ID.
        spell_id: u32,
        /// The rank.
        rank: u32,
    },
}

/// Comparison operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompareOp {
    /// `==`
    Equal,
    /// `<`
    Less,
    /// `<=`
    LessOrEqual,
    /// `>`
    Greater,
    /// `>=`
    GreaterOrEqual,
}

/// An expression.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// `true` / `false`.
    Bool(bool),
    /// A plain number, e.g. energy `75`.
    Number(f64),
    /// A duration in seconds, written `2s` or `1.9m`.
    Seconds(f64),
    /// `$key`: a reference to a variable.
    Variable(String),
    /// `not x`.
    Not(Box<Expr>),
    /// `x and y`.
    And(Box<Expr>, Box<Expr>),
    /// `x or y`.
    Or(Box<Expr>, Box<Expr>),
    /// `x <op> y`.
    Compare(Box<Expr>, CompareOp, Box<Expr>),
    /// `x + y`.
    Add(Box<Expr>, Box<Expr>),
    /// A value read from the game state.
    Query(Query),
}

/// Whose aura a query reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuraUnit {
    /// `aura(x)`: an aura on the player.
    Player,
    /// `target.aura(x)`: an aura on the target, from anyone.
    Target,
}

/// The fields of `aura(x)`, `target.aura(x)` and `dot(x)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuraField {
    /// `.is_active`, or `.is_active(include_reaction_time=true)`.
    IsActive {
        /// Whether a short reaction delay is added to the check.
        include_reaction_time: bool,
    },
    /// `.remaining_time`.
    RemainingTime,
}

/// The fields of `spell(x)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpellField {
    /// `.is_known`.
    IsKnown,
    /// `.is_ready`.
    IsReady,
    /// `.time_to_ready`.
    TimeToReady,
    /// `.full_cooldown`.
    FullCooldown,
    /// `.current_cost`.
    CurrentCost,
}

/// A value read from the game state.
#[derive(Debug, Clone, PartialEq)]
pub enum Query {
    /// `current_energy`.
    CurrentEnergy,
    /// `current_combo_points`.
    CurrentComboPoints,
    /// `current_time`: seconds since the fight started.
    CurrentTime,
    /// `remaining_time`: seconds until the fight ends.
    RemainingTime,
    /// `front_of_target`.
    FrontOfTarget,
    /// `aura(x).<field>` or `target.aura(x).<field>`.
    Aura {
        /// Whose aura.
        unit: AuraUnit,
        /// Which aura.
        spell: SpellRef,
        /// Which field.
        field: AuraField,
    },
    /// `dot(x).<field>`: the player's damage over time on the target.
    Dot {
        /// Which DoT.
        spell: SpellRef,
        /// Which field.
        field: AuraField,
    },
    /// `spell(x).<field>`.
    Spell {
        /// Which spell.
        spell: SpellRef,
        /// Which field.
        field: SpellField,
    },
    /// `talent_is_known(x)`.
    TalentKnown(TalentRef),
}
