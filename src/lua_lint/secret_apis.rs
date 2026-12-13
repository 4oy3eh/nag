//! The game functions whose return values can be secret on WoW Forever.

/// Game API names whose return values can be secret in combat or under other
/// restrictions. Lua outside a game-API boundary file must not reference them.
///
/// Source: Blizzard's generated API documentation for the Forever client,
/// branch `forever` of `Gethe/wow-ui-source`, folder
/// `Interface/AddOns/Blizzard_APIDocumentationGenerated`.
///
/// Derivation: every entry with `Type = "Function"` in a `Type = "System"`
/// document whose own flags include a return-secrecy flag: `SecretReturns`,
/// any `SecretWhen*` flag (`SecretWhenUnitPowerRestricted`,
/// `SecretWhenCooldownsRestricted`, `SecretWhenUnitAuraRestricted`, ...) or a
/// `SecretIn*` / `SecretOn*` flag (`SecretInChatMessagingLockdown`,
/// `SecretInActivePvPMatch`). A function in a document with a
/// `Namespace = "C_Spell"` header is listed as `C_Spell.Name`. The trailing
/// comment on each entry names the flags found. Three functions carry no
/// function flag but mark a return field `ConditionalSecret` /
/// `ConditionalSecretContents`; they are listed in their own group.
///
/// Deliberately left out:
/// - `SecretArguments*` flags: they restrict what may be passed in, not what
///   comes back.
/// - Widget methods (`Type = "ScriptObject"` documents, flags such as
///   `SecretReturnsForAspect`): they are called with `:` on frames, which
///   this lint does not track.
/// - Functions documented as readable, for example `C_Spell.IsSpellUsable`
///   and `C_Spell.GetSpellPowerCost`: they carry no return-secrecy flag.
///
/// The last group holds legacy names the addon might reach for even though
/// the Forever documentation does not list them.
pub const SECRET_API_NAMES: &[&str] = &[
    // Global functions
    "ClosestGameObjectPosition",             // SecretReturns
    "ClosestUnitPosition",                   // SecretReturns
    "GetArmorPenetration",                   // SecretWhenUnitStatsRestricted
    "GetAttackPowerForStat",                 // SecretWhenUnitStatsRestricted
    "GetAvoidance",                          // SecretWhenUnitStatsRestricted
    "GetBlockChance",                        // SecretWhenUnitStatsRestricted
    "GetCombatRating",                       // SecretWhenUnitStatsRestricted
    "GetCombatRatingBonus",                  // SecretWhenUnitStatsRestricted
    "GetComboPoints",                        // SecretWhenUnitPowerRestricted
    "GetCritChance",                         // SecretWhenUnitStatsRestricted
    "GetCritChanceFromStat",                 // SecretWhenUnitStatsRestricted
    "GetDodgeChance",                        // SecretWhenUnitStatsRestricted
    "GetDodgeChanceFromAttribute",           // SecretWhenUnitStatsRestricted
    "GetExpertise",                          // SecretWhenUnitStatsRestricted
    "GetExpertisePercent",                   // SecretWhenUnitStatsRestricted
    "GetGlancingBlowChance",                 // SecretWhenUnitStatsRestricted
    "GetGlancingBlowPenalty",                // SecretWhenUnitStatsRestricted
    "GetHaste",                              // SecretWhenUnitStatsRestricted
    "GetHitModifier",                        // SecretWhenUnitStatsRestricted
    "GetLifesteal",                          // SecretWhenUnitStatsRestricted
    "GetManaRegen",                          // SecretWhenUnitStatsRestricted
    "GetMastery",                            // SecretWhenUnitStatsRestricted
    "GetMasteryEffect",                      // SecretWhenUnitStatsRestricted
    "GetMeleeHaste",                         // SecretWhenUnitStatsRestricted
    "GetModResilienceDamageReduction",       // SecretWhenUnitStatsRestricted
    "GetNextAvailableRaidTargetMarkerIndex", // SecretInChatMessagingLockdown
    "GetOffhandHitModifier",                 // SecretWhenUnitStatsRestricted
    "GetOverrideAPBySpellPower",             // SecretWhenUnitStatsRestricted
    "GetOverrideSpellPowerByAP",             // SecretWhenUnitStatsRestricted
    "GetParryChance",                        // SecretWhenUnitStatsRestricted
    "GetParryChanceFromAttribute",           // SecretWhenUnitStatsRestricted
    "GetPetCritChance",                      // SecretWhenUnitStatsRestricted
    "GetPetDodgeChance",                     // SecretWhenUnitStatsRestricted
    "GetPetHitChanceModifier",               // SecretWhenUnitStatsRestricted
    "GetPetMeleeHaste",                      // SecretWhenUnitStatsRestricted
    "GetPetSpellBonusDamage",                // SecretWhenUnitStatsRestricted
    "GetPetSpellHitChanceModifier",          // SecretWhenUnitStatsRestricted
    "GetPowerRegen",                         // SecretWhenUnitStatsRestricted
    "GetPowerRegenForPowerType",             // SecretWhenUnitStatsRestricted
    "GetPvpPowerDamage",                     // SecretWhenUnitStatsRestricted
    "GetPvpPowerHealing",                    // SecretWhenUnitStatsRestricted
    "GetRaidTargetIndex",                    // SecretReturns
    "GetRangedAttackPowerForStat",           // SecretWhenUnitStatsRestricted
    "GetRangedCritChance",                   // SecretWhenUnitStatsRestricted
    "GetRangedHaste",                        // SecretWhenUnitStatsRestricted
    "GetRangedHitModifier",                  // SecretWhenUnitStatsRestricted
    "GetShieldBlock",                        // SecretWhenUnitStatsRestricted
    "GetSpeed",                              // SecretWhenUnitStatsRestricted
    "GetSpellBonusDamage",                   // SecretWhenUnitStatsRestricted
    "GetSpellBonusHealing",                  // SecretWhenUnitStatsRestricted
    "GetSpellCritChance",                    // SecretWhenUnitStatsRestricted
    "GetSpellCritChanceFromStat",            // SecretWhenUnitStatsRestricted
    "GetSpellHitModifier",                   // SecretWhenUnitStatsRestricted
    "GetSpellPenetration",                   // SecretWhenUnitStatsRestricted
    "GetSturdiness",                         // SecretWhenUnitStatsRestricted
    "GetTotemInfo",                          // SecretWhenTotemSlotSecret
    "GetTotemTimeLeft",                      // SecretWhenTotemSlotSecret
    "GetUnitChargedPowerPoints",             // SecretWhenUnitPowerRestricted
    "GetUnitEmpowerHoldAtMaxTime",           // SecretWhenUnitSpellCastRestricted
    "GetUnitEmpowerMinHoldTime",             // SecretWhenUnitSpellCastRestricted
    "GetUnitEmpowerStageDuration",           // SecretWhenUnitSpellCastRestricted
    "GetUnitSpeed",                          // SecretWhenUnitStatsRestricted
    "GetVersatilityBonus",                   // SecretWhenUnitStatsRestricted
    "IsRaidMarkerActive",                    // SecretInChatMessagingLockdown
    "PlayerEffectiveAttackPower",            // SecretWhenUnitStatsRestricted
    "PlayerIsSpellTarget",                   // SecretReturns
    "UnitArmor",                             // SecretWhenUnitStatsRestricted
    "UnitAttackPower",                       // SecretWhenUnitStatsRestricted
    "UnitAttackSpeed",                       // SecretWhenUnitStatsRestricted
    "UnitCastingDuration",                   // SecretReturns
    "UnitCastingInfo",                       // SecretWhenUnitSpellCastRestricted
    "UnitChannelInfo",                       // SecretWhenUnitSpellCastRestricted
    "UnitClass",                             // SecretWhenUnitIdentityRestricted
    "UnitClassBase",                         // SecretWhenUnitIdentityRestricted
    "UnitCreatureFamily",                    // SecretWhenUnitIdentityRestricted
    "UnitCreatureID",                        // SecretWhenUnitIdentityRestricted
    "UnitCreatureType",                      // SecretWhenUnitIdentityRestricted
    "UnitDamage",                            // SecretWhenUnitStatsRestricted
    "UnitDefenseSkill",                      // SecretWhenUnitStatsRestricted
    "UnitDetailedThreatSituation",           // SecretWhenUnitThreatValuesRestricted
    "UnitFullName",                          // SecretWhenUnitIdentityRestricted
    "UnitGUID",                              // SecretWhenUnitIdentityRestricted
    "UnitGetAvailableRoles",                 // SecretWhenUnitIdentityRestricted
    "UnitGetIncomingHeals",                  // SecretReturns
    "UnitGetTotalAbsorbs",                   // SecretReturns
    "UnitGetTotalHealAbsorbs",               // SecretReturns
    "UnitGroupRolesAssigned",                // SecretWhenUnitIdentityRestricted
    "UnitGroupRolesAssignedEnum",            // SecretWhenUnitIdentityRestricted
    "UnitHasEffectivelyTankAura",            // SecretWhenUnitIdentityRestricted
    "UnitHealth",                            // SecretReturns
    "UnitHealthMax",                         // SecretWhenUnitHealthMaxRestricted
    "UnitHealthMissing",                     // SecretReturns
    "UnitHealthPercent",                     // SecretWhenCurveSecret, SecretReturns
    "UnitHonorLevel",                        // SecretWhenUnitIdentityRestricted
    "UnitInRaid",                            // SecretWhenUnitIdentityRestricted
    "UnitInRange",                           // SecretReturns
    "UnitIsAFK",                             // SecretInChatMessagingLockdown
    "UnitIsCharmed",                         // SecretWhenUnitPossessionRestricted
    "UnitIsDND",                             // SecretInChatMessagingLockdown
    "UnitIsGroupAssistant",                  // SecretWhenUnitIdentityRestricted
    "UnitIsGroupLeader",                     // SecretWhenUnitIdentityRestricted
    "UnitIsOwnerOrControllerOfUnit",         // SecretWhenUnitIdentityRestricted
    "UnitIsPVP",                             // SecretWhenUnitIdentityRestricted
    "UnitIsPossessed",                       // SecretWhenUnitPossessionRestricted
    "UnitIsRaidOfficer",                     // SecretWhenUnitIdentityRestricted
    "UnitIsUnit",                            // SecretWhenUnitComparisonRestricted
    "UnitLeadsAnyGroup",                     // SecretWhenUnitIdentityRestricted
    "UnitName",                              // SecretWhenUnitNameIdentityRestricted
    "UnitNameFromGUID",                      // SecretWhenUnitIdentityRestricted
    "UnitNameUnmodified",                    // SecretWhenUnitIdentityRestricted
    "UnitOwnerGUID",                         // SecretWhenUnitIdentityRestricted
    "UnitPVPName",                           // SecretWhenUnitIdentityRestricted
    "UnitPartialPower",                      // SecretWhenUnitPowerRestricted
    "UnitPercentHealthFromGUID",             // SecretReturns
    "UnitPhaseReason",                       // SecretWhenUnitIdentityRestricted
    "UnitPower",                             // SecretWhenUnitPowerRestricted
    "UnitPowerBarTimerInfo",                 // SecretReturns
    "UnitPowerMax",                          // SecretWhenUnitPowerMaxRestricted
    "UnitPowerMissing",                      // SecretWhenUnitPowerRestricted
    "UnitPowerPercent",                      // SecretWhenUnitPowerRestricted, SecretWhenCurveSecret
    "UnitRace",                              // SecretWhenUnitIdentityRestricted
    "UnitRangedAttackPower",                 // SecretWhenUnitStatsRestricted
    "UnitRangedDamage",                      // SecretWhenUnitStatsRestricted
    "UnitResistance",                        // SecretWhenUnitIdentityRestricted
    "UnitSex",                               // SecretWhenUnitIdentityRestricted
    "UnitSexBase",                           // SecretWhenUnitIdentityRestricted
    "UnitSpellHaste",                        // SecretWhenUnitStatsRestricted
    "UnitSpellTargetClass",                  // SecretReturns
    "UnitSpellTargetName",                   // SecretReturns
    "UnitStat",                              // SecretWhenUnitStatsRestricted
    "UnitThreatLeadSituation",               // SecretWhenUnitThreatStateRestricted
    "UnitThreatPercentageOfLead",            // SecretWhenUnitThreatValuesRestricted
    "UnitThreatSituation",                   // SecretWhenUnitThreatStateRestricted
    "UnitTokenFromGUID",                     // SecretWhenUnitIdentityRestricted
    "UnitWeaponAttackPower",                 // SecretWhenUnitStatsRestricted
    // Namespaced functions
    "C_ActionBar.GetActionCharges",  // SecretWhenCooldownsRestricted
    "C_ActionBar.GetActionCooldown", // SecretWhenCooldownsRestricted
    "C_ActionBar.GetActionDisplayCount", // SecretWhenCooldownsRestricted
    "C_ActionBar.GetActionLossOfControlCooldownInfo", // SecretWhenCooldownsRestricted
    "C_ActionBar.GetActionUseCount", // SecretWhenCooldownsRestricted
    "C_Calendar.EventGetInvite",     // SecretInChatMessagingLockdown
    "C_Calendar.EventGetInviteResponseTime", // SecretInChatMessagingLockdown
    "C_Calendar.GetClubCalendarEvents", // SecretInChatMessagingLockdown
    "C_Calendar.GetDayEvent",        // SecretInChatMessagingLockdown
    "C_ChatInfo.GetChatLineSenderGUID", // SecretInChatMessagingLockdown
    "C_ChatInfo.GetChatLineSenderName", // SecretInChatMessagingLockdown
    "C_ChatInfo.GetChatLineText",    // SecretInChatMessagingLockdown
    "C_Club.GetClubInfo",            // SecretInChatMessagingLockdown
    "C_Club.GetClubMembers",         // SecretInChatMessagingLockdown
    "C_Club.GetInfoFromLastCommunityChatLine", // SecretInChatMessagingLockdown
    "C_Club.GetMemberInfo",          // SecretInChatMessagingLockdown
    "C_Club.GetMessageInfo",         // SecretInChatMessagingLockdown
    "C_Club.GetMessageRanges",       // SecretInChatMessagingLockdown
    "C_Club.GetMessagesBefore",      // SecretInChatMessagingLockdown
    "C_Club.GetMessagesInRange",     // SecretInChatMessagingLockdown
    "C_Club.GetStreamInfo",          // SecretInChatMessagingLockdown
    "C_Club.GetStreams",             // SecretInChatMessagingLockdown
    "C_Club.GetSubscribedClubs",     // SecretInChatMessagingLockdown
    "C_Club.IsBeginningOfStream",    // SecretInChatMessagingLockdown
    "C_Club.RequestMoreMessagesBefore", // SecretInChatMessagingLockdown
    "C_CombatText.GetCurrentEventInfo", // SecretReturns
    "C_DamageMeter.GetCombatSessionFromID", // SecretWhenInCombat
    "C_DamageMeter.GetCombatSessionFromType", // SecretWhenInCombat
    "C_DamageMeter.GetCombatSessionSourceFromID", // SecretWhenInCombat
    "C_DamageMeter.GetCombatSessionSourceFromType", // SecretWhenInCombat
    "C_EncounterTimeline.GetEventColor", // SecretWhenEncounterEvent
    "C_EncounterTimeline.GetEventInfo", // SecretWhenEncounterEvent
    "C_LFGList.GetActiveEntryInfo",  // SecretInChatMessagingLockdown
    "C_LFGList.GetApplicantInfo",    // SecretInChatMessagingLockdown
    "C_LFGList.GetSearchResultInfo", // SecretInChatMessagingLockdown
    "C_LFGList.GetSearchResultLeaderInfo", // SecretInChatMessagingLockdown
    "C_LFGList.GetSearchResultPlayerInfo", // SecretInChatMessagingLockdown
    "C_LossOfControl.GetActiveLossOfControlData", // SecretWhenLossOfControlRestricted
    "C_LossOfControl.GetActiveLossOfControlDataByUnit", // SecretWhenLossOfControlRestricted
    "C_PvP.GetArenaCrowdControlInfo", // SecretWhenLossOfControlInfoRestricted
    "C_PvP.GetArenaOpponentSpec",    // SecretReturns
    "C_PvP.GetScoreInfo",            // SecretInActivePvPMatch
    "C_PvP.GetScoreInfoByPlayerGuid", // SecretInActivePvPMatch
    "C_ScenarioInfo.GetUnitCriteriaProgressValues", // SecretWhenUnitIdentityRestricted
    "C_SpecializationInfo.GetInspectSpecialization", // SecretWhenUnitIdentityRestricted
    "C_Spell.GetLastCategoryCooldownSource", // SecretWhenCooldownsRestricted
    "C_Spell.GetSpellCastCount",     // SecretWhenCooldownsRestricted
    "C_Spell.GetSpellCharges",       // SecretWhenCooldownsRestricted
    "C_Spell.GetSpellCooldown",      // SecretWhenCooldownsRestricted
    "C_Spell.GetSpellDisplayCount",  // SecretWhenCooldownsRestricted
    "C_Spell.GetSpellLossOfControlCooldownInfo", // SecretWhenCooldownsRestricted
    "C_Spell.GetSpellMaxCumulativeAuraApplications", // SecretWhenUnitAuraRestricted
    "C_Spell.IsActiveSpell", // SecretWhenUnitAuraRestricted, SecretWhenUnitIdentityRestricted
    "C_SpellBook.GetSpellBookItemCastCount", // SecretWhenCooldownsRestricted
    "C_SpellBook.GetSpellBookItemCharges", // SecretWhenCooldownsRestricted
    "C_SpellBook.GetSpellBookItemCooldown", // SecretWhenCooldownsRestricted
    "C_SpellBook.GetSpellBookItemLossOfControlCooldownInfo", // SecretWhenCooldownsRestricted
    "C_SpellDiminish.ShouldTrackSpellDiminishCategory", // SecretReturns
    "C_TooltipInfo.GetUnitAura", // SecretWhenUnitAuraRestricted
    "C_TooltipInfo.GetUnitAuraByAuraInstanceID", // SecretWhenUnitAuraRestricted
    "C_TooltipInfo.GetUnitBuff", // SecretWhenUnitAuraRestricted
    "C_TooltipInfo.GetUnitBuffByAuraInstanceID", // SecretWhenUnitAuraRestricted
    "C_TooltipInfo.GetUnitDebuff", // SecretWhenUnitAuraRestricted
    "C_TooltipInfo.GetUnitDebuffByAuraInstanceID", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.DoesAuraHaveExpirationTime", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraApplicationDisplayCount", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraBaseDuration", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraCasterGUID", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraDataByAuraInstanceID", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraDataByIndex", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraDataBySlot", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraDataBySpellName", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetAuraDispelTypeColor", // SecretWhenUnitAuraRestricted, SecretWhenCurveSecret
    "C_UnitAuras.GetBuffDataByIndex", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetDebuffDataByIndex", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetPlayerAuraBySpellID", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetRefreshCarryOverDuration", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetRefreshExtendedDuration", // SecretWhenUnitAuraRestricted
    "C_UnitAuras.GetUnitAuraBySpellID", // SecretWhenUnitAuraRestricted
    "C_VoiceChat.GetChannel", // SecretInChatMessagingLockdown
    "C_VoiceChat.GetChannelForChannelType", // SecretInChatMessagingLockdown
    "C_VoiceChat.GetChannelForCommunityStream", // SecretInChatMessagingLockdown
    "C_VoiceChat.GetMemberGUID", // SecretInChatMessagingLockdown
    "C_VoiceChat.GetMemberID", // SecretInChatMessagingLockdown
    "C_VoiceChat.GetMemberInfo", // SecretInChatMessagingLockdown
    "C_VoiceChat.GetMemberName", // SecretInChatMessagingLockdown
    "C_VoiceChat.IsMemberMutedForAll", // SecretInChatMessagingLockdown
    "C_VoiceChat.IsMemberSilenced", // SecretInChatMessagingLockdown
    "table.count",           // SecretWhenLuaTableHasSecretKeys
    "table.getcountinfo",    // SecretWhenLuaTableHasSecretKeys
    "table.isempty",         // SecretWhenLuaTableHasSecretKeys
    // Functions with a return field flagged ConditionalSecret(Contents)
    "C_UnitAuras.GetUnitAuras", // auras: ConditionalSecretContents
    "UnitClassFromGUID",        // className: ConditionalSecret
    "UnitStagger",              // result: ConditionalSecret
    // Legacy names, absent from the Forever docs: older clients returned
    // cooldown and aura data through them, which is secret on Forever.
    "GetSpellCooldown",
    "UnitAura",
    "UnitBuff",
    "UnitDebuff",
];

/// Returns true when `name` (a global name or `Namespace.Function`) is in
/// [`SECRET_API_NAMES`].
pub fn is_secret_api(name: &str) -> bool {
    SECRET_API_NAMES.contains(&name)
}

/// Returns true when `name` is the namespace table of a listed function,
/// such as `C_Spell` for `C_Spell.GetSpellCooldown`.
pub fn is_secret_api_namespace(name: &str) -> bool {
    SECRET_API_NAMES
        .iter()
        .filter_map(|api| api.split_once('.'))
        .any(|(namespace, _)| namespace == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique() {
        let mut names: Vec<&str> = SECRET_API_NAMES.to_vec();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), SECRET_API_NAMES.len());
    }

    #[test]
    fn lists_the_core_combat_apis() {
        for name in [
            "UnitPower",
            "GetComboPoints",
            "GetPowerRegen",
            "UnitHealth",
            "C_Spell.GetSpellCooldown",
            "C_UnitAuras.GetAuraDataByIndex",
            "UnitAura",
        ] {
            assert!(is_secret_api(name), "{name} should be listed");
        }
    }

    #[test]
    fn leaves_out_readable_apis() {
        for name in [
            "C_Spell.IsSpellUsable",
            "C_Spell.GetSpellPowerCost",
            "GetTime",
        ] {
            assert!(!is_secret_api(name), "{name} should not be listed");
        }
    }

    #[test]
    fn knows_namespaces() {
        assert!(is_secret_api_namespace("C_Spell"));
        assert!(!is_secret_api_namespace("UnitPower"));
    }
}
