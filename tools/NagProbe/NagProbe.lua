-- NagProbe: collects what the Nag rotation helper needs to know about the
-- WoW Forever client. Results go to the NagProbeDB saved variable, written
-- to disk on /reload or logout.
--
-- nag: game-api-boundary
-- Boundary file: a diagnostic that reads raw game values on purpose, guarded by issecretvalue.
--
-- Commands:
--   /nagprobe        full scan (environment, spellbook, talents, weapon, snapshot)
--   /nagprobe snap   one snapshot of combat values (run it in combat)
--   /nagprobe reset  clear all collected data

local ADDON = ...
local MAX_SNAPSHOTS = 8
local MAX_EVENTS = 40

-- Spell IDs named in the WoWSims SIML export (talents and buffs).
local SIML_SPELL_IDS = {
    death_mark_talent = 1316709,
    boot_knife_rank1 = 1329286,
    ghostly_strike_buff = 1329326,
    dirty_deeds_rank2 = 14082,
    gcd = 29515, -- Forever's global cooldown spell (Classic and retail use 61304)
}

local API_NAMES = {
    "issecretvalue",
    "GetSpellInfo",
    "GetSpellCooldown",
    "GetSpellPowerCost",
    "IsUsableSpell",
    "IsPlayerSpell",
    "IsSpellKnown",
    "UnitAura",
    "UnitBuff",
    "GetComboPoints",
    "GetTalentInfo",
    "GetNumSpellTabs",
    "GetItemInfoInstant",
    "C_Spell",
    "C_SpellBook",
    "C_UnitAuras",
    "C_Item",
    "C_Timer",
    "C_Secrets",
    "C_CurveUtil",
    "C_AssistedCombat",
    "AuraUtil",
    "UnitHealthPercent",
}

--- Turns any value into a printable string without touching secret values.
-- @param value any
-- @return string
local function Describe(value)
    if issecretvalue and issecretvalue(value) then
        return "<secret>"
    end
    if value == nil then
        return "nil"
    end
    return tostring(value)
end

--- Runs a function in protected mode and records an error instead of failing.
-- @param fn function
-- @return any result or a table { error = message }
local function Safe(fn, ...)
    local ok, result = pcall(fn, ...)
    if ok then
        return result
    end
    return { error = tostring(result) }
end

--- Appends an entry to a list and keeps only the newest `limit` entries.
local function PushLimited(list, entry, limit)
    list[#list + 1] = entry
    while #list > limit do
        table.remove(list, 1)
    end
end

local function CollectEnvironment()
    local version, build, date, toc = GetBuildInfo()
    local apis = {}
    for _, name in ipairs(API_NAMES) do
        -- The probe exists to report which API names the client defines, so it
        -- looks them up by name in the global table on purpose.
        -- selene: allow(global_usage)
        apis[name] = _G[name] ~= nil
    end
    return {
        version = version,
        build = build,
        date = date,
        toc = toc,
        locale = GetLocale(),
        class = select(2, UnitClass("player")),
        level = UnitLevel("player"),
        weakAuras = WeakAuras and WeakAuras.versionString or "not loaded",
        apis = apis,
    }
end

local function ScanSpellbookModern(out)
    local bank = Enum.SpellBookSpellBank and Enum.SpellBookSpellBank.Player or 0
    for line = 1, C_SpellBook.GetNumSpellBookSkillLines() do
        local info = C_SpellBook.GetSpellBookSkillLineInfo(line)
        local first = info.itemIndexOffset + 1
        for index = first, info.itemIndexOffset + info.numSpellBookItems do
            local item = C_SpellBook.GetSpellBookItemInfo(index, bank)
            if item and item.spellID then
                out[#out + 1] = {
                    tab = info.name,
                    id = item.spellID,
                    name = item.name,
                    rank = item.subName,
                    passive = item.isPassive,
                }
            end
        end
    end
end

local function ScanSpellbookLegacy(out)
    local book = BOOKTYPE_SPELL or "spell"
    for tab = 1, GetNumSpellTabs() do
        local tabName, _, offset, count = GetSpellTabInfo(tab)
        for index = offset + 1, offset + count do
            local kind, id = GetSpellBookItemInfo(index, book)
            local name, rank = GetSpellBookItemName(index, book)
            out[#out + 1] = { tab = tabName, kind = kind, id = id, name = name, rank = rank }
        end
    end
end

local function ScanSpellbook()
    local spells = {}
    if C_SpellBook and C_SpellBook.GetNumSpellBookSkillLines then
        ScanSpellbookModern(spells)
    else
        ScanSpellbookLegacy(spells)
    end
    return spells
end

local function ScanTalents()
    local talents = {}
    if not GetNumTalentTabs then
        return { error = "GetNumTalentTabs is missing" }
    end
    for tab = 1, GetNumTalentTabs() do
        for index = 1, GetNumTalents(tab) do
            local name, _, tier, column, rank, maxRank = GetTalentInfo(tab, index)
            talents[#talents + 1] = {
                tab = tab,
                index = index,
                name = name,
                tier = tier,
                column = column,
                rank = rank,
                maxRank = maxRank,
            }
        end
    end
    return talents
end

local function CheckKnownIds()
    local known = {}
    for label, id in pairs(SIML_SPELL_IDS) do
        known[label] = {
            id = id,
            isPlayerSpell = IsPlayerSpell and Describe(IsPlayerSpell(id)) or "no api",
            isSpellKnown = IsSpellKnown and Describe(IsSpellKnown(id)) or "no api",
        }
    end
    return known
end

local function ReadWeapon()
    local itemID = GetInventoryItemID("player", INVSLOT_MAINHAND or 16)
    if not itemID then
        return { itemID = "none" }
    end
    local getInfo = (C_Item and C_Item.GetItemInfoInstant) or GetItemInfoInstant
    local _, itemType, subType, _, _, classID, subclassID = getInfo(itemID)
    return {
        itemID = itemID,
        itemType = itemType,
        subType = subType,
        classID = classID,
        subclassID = subclassID,
    }
end

local function ReadCooldown(spellID)
    if C_Spell and C_Spell.GetSpellCooldown then
        local info = C_Spell.GetSpellCooldown(spellID)
        if not info then
            return { start = "nil", duration = "nil" }
        end
        return { start = Describe(info.startTime), duration = Describe(info.duration) }
    end
    local start, duration = GetSpellCooldown(spellID)
    return { start = Describe(start), duration = Describe(duration) }
end

local function ReadUsable(spellID)
    local isUsable = (C_Spell and C_Spell.IsSpellUsable) or IsUsableSpell
    local usable, noMana = isUsable(spellID)
    return { usable = Describe(usable), noPower = Describe(noMana) }
end

local function GetAuraByIndex(unit, index, filter)
    if C_UnitAuras and C_UnitAuras.GetAuraDataByIndex then
        return C_UnitAuras.GetAuraDataByIndex(unit, index, filter)
    end
    local name, _, stacks, _, duration, expires, _, _, _, spellId = UnitAura(unit, index, filter)
    if name then
        return {
            name = name,
            applications = stacks,
            duration = duration,
            expirationTime = expires,
            spellId = spellId,
        }
    end
end

local function ReadAuras(unit, filter)
    local list = {}
    for index = 1, 40 do
        local aura = GetAuraByIndex(unit, index, filter)
        if aura == nil then
            break
        end
        list[#list + 1] = {
            name = Describe(aura.name),
            id = Describe(aura.spellId),
            duration = Describe(aura.duration),
            expires = Describe(aura.expirationTime),
            stacks = Describe(aura.applications),
        }
    end
    return list
end

local function ReadResources()
    local energyType = Enum.PowerType and Enum.PowerType.Energy or 3
    local comboType = Enum.PowerType and Enum.PowerType.ComboPoints or 4
    return {
        energy = Describe(UnitPower("player", energyType)),
        energyMax = Describe(UnitPowerMax("player", energyType)),
        comboPower = Describe(UnitPower("player", comboType)),
        comboLegacy = GetComboPoints and Describe(GetComboPoints("player", "target")) or "no api",
        targetHealth = Describe(UnitHealth("target")),
        targetHealthMax = Describe(UnitHealthMax("target")),
        targetExists = Describe(UnitExists("target")),
        time = GetTime(),
    }
end

local function ReadSpellStates()
    local states = { gcd = Safe(ReadCooldown, SIML_SPELL_IDS.gcd) }
    for _, spell in ipairs(NagProbeDB.spellbook or {}) do
        if spell.id and not spell.passive then
            states[spell.name or tostring(spell.id)] = {
                id = spell.id,
                cooldown = Safe(ReadCooldown, spell.id),
                usable = Safe(ReadUsable, spell.id),
            }
        end
    end
    return states
end

local function TakeSnapshot(label)
    local snapshot = {
        label = label,
        inCombat = InCombatLockdown(),
        resources = Safe(ReadResources),
        playerBuffs = Safe(ReadAuras, "player", "HELPFUL"),
        targetDebuffs = Safe(ReadAuras, "target", "HARMFUL|PLAYER"),
        spells = Safe(ReadSpellStates),
    }
    PushLimited(NagProbeDB.snapshots, snapshot, MAX_SNAPSHOTS)
    print(
        ("|cff33ff99NagProbe|r snapshot '%s' saved (in combat: %s)"):format(
            label,
            tostring(snapshot.inCombat)
        )
    )
end

local function FullScan()
    NagProbeDB.environment = Safe(CollectEnvironment)
    NagProbeDB.spellbook = Safe(ScanSpellbook)
    NagProbeDB.talents = Safe(ScanTalents)
    NagProbeDB.knownIds = Safe(CheckKnownIds)
    NagProbeDB.weapon = Safe(ReadWeapon)
    TakeSnapshot("manual full scan")
    local env = NagProbeDB.environment
    print(
        ("|cff33ff99NagProbe|r build %s (toc %s), locale %s, WeakAuras %s, %d spellbook entries"):format(
            Describe(env.version),
            Describe(env.toc),
            Describe(env.locale),
            Describe(env.weakAuras),
            #(NagProbeDB.spellbook or {})
        )
    )
    print(
        "|cff33ff99NagProbe|r now fight a target dummy and type /reload afterwards to write the file."
    )
end

local function RecordEvent(event, ...)
    local first, second, third = ...
    PushLimited(NagProbeDB.events, {
        event = event,
        time = GetTime(),
        inCombat = InCombatLockdown(),
        arg1 = Describe(first),
        arg2 = Describe(second),
        arg3 = Describe(third),
    }, MAX_EVENTS)
end

local function OnEvent(_, event, ...)
    if event == "ADDON_LOADED" then
        if ... ~= ADDON then
            return
        end
        NagProbeDB = NagProbeDB or {}
        NagProbeDB.snapshots = NagProbeDB.snapshots or {}
        NagProbeDB.events = NagProbeDB.events or {}
        NagProbeDB.combatLog = NagProbeDB.combatLog or { registered = "unknown", received = 0 }
    elseif event == "PLAYER_REGEN_DISABLED" then
        C_Timer.After(4, function()
            TakeSnapshot("auto: 4s into combat")
        end)
    elseif event == "COMBAT_LOG_EVENT_UNFILTERED" then
        NagProbeDB.combatLog.received = NagProbeDB.combatLog.received + 1
    else
        RecordEvent(event, ...)
    end
end

local frame = CreateFrame("Frame")
frame:SetScript("OnEvent", OnEvent)
frame:RegisterEvent("ADDON_LOADED")
frame:RegisterEvent("PLAYER_REGEN_DISABLED")
frame:RegisterEvent("UI_ERROR_MESSAGE")
frame:RegisterUnitEvent("UNIT_SPELLCAST_SUCCEEDED", "player")
frame:RegisterUnitEvent("UNIT_COMBAT", "target")

-- Some clients forbid the combat log for addons; record whether it is allowed.
local combatLogOk, combatLogError = pcall(frame.RegisterEvent, frame, "COMBAT_LOG_EVENT_UNFILTERED")
frame:HookScript("OnEvent", function(_, event)
    if event == "ADDON_LOADED" and NagProbeDB then
        NagProbeDB.combatLog.registered = combatLogOk and "yes" or tostring(combatLogError)
    end
end)

SLASH_NAGPROBE1 = "/nagprobe"
SlashCmdList.NAGPROBE = function(message)
    local command = strtrim(message or ""):lower()
    if command == "snap" then
        TakeSnapshot("manual snap")
    elseif command == "reset" then
        wipe(NagProbeDB)
        OnEvent(nil, "ADDON_LOADED", ADDON)
        print("|cff33ff99NagProbe|r data cleared.")
    else
        FullScan()
    end
end
