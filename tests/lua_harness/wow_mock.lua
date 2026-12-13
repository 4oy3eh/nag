-- Mock of the WoW Forever addon API for the Nag test bench (Lua 5.1).
--
-- The Rust bench runs this chunk with the global table as its only argument. The chunk
-- installs the game API into that table and returns `control`, the table the bench uses to
-- drive the simulated world (clock, combat, casts, events). Addon code never sees `control`.
--
-- Secret values are userdata from `newproxy` that throw on comparison, arithmetic, length,
-- indexing and calls, like secret values in game. Lua 5.1 runs `__eq` only when both sides
-- are userdata, so `secret == 5` is silently false here while it throws in game.

local env = ...

-- The plain library functions, captured before the sandbox wraps them for secret values.
local raw_type = type
local raw_format = string.format

local GCD_SPELL_ID = 29515
local POWER_ENERGY = 3
local POWER_COMBO_POINTS = 4
local EPSILON = 1e-9
local START_TIME = 100
local MAX_STEPS_PER_ADVANCE = 10000000

local enums = {
    PowerType = { Mana = 0, Rage = 1, Focus = 2, Energy = 3, ComboPoints = 4 },
    AddOnRestrictionType = {
        Combat = 0,
        Encounter = 1,
        ChallengeMode = 2,
        PvPMatch = 3,
        Map = 4,
        Chat = 5,
    },
    AddOnRestrictionState = { Inactive = 0, Activating = 1, Active = 2 },
    SecrecyLevel = { NeverSecret = 0, AlwaysSecret = 1, ContextuallySecret = 2 },
}

-- Events addons may register. Registering any other name errors, as in game.
local known_events = {}
for _, name in ipairs({
    "ACTIVE_TALENT_GROUP_CHANGED",
    "ADDON_LOADED",
    "ADDON_RESTRICTION_STATE_CHANGED",
    "CHARACTER_POINTS_CHANGED",
    "COMBAT_LOG_EVENT_UNFILTERED",
    "PLAYER_ENTERING_WORLD",
    "PLAYER_EQUIPMENT_CHANGED",
    "PLAYER_LOGIN",
    "PLAYER_LOGOUT",
    "PLAYER_REGEN_DISABLED",
    "PLAYER_REGEN_ENABLED",
    "PLAYER_TALENT_UPDATE",
    "PLAYER_TARGET_CHANGED",
    "SPELLS_CHANGED",
    "SPELL_UPDATE_COOLDOWN",
    "SPELL_UPDATE_USABLE",
    "UI_ERROR_MESSAGE",
    "UNIT_AURA",
    "UNIT_HEALTH",
    "UNIT_MAXPOWER",
    "UNIT_POWER_FREQUENT",
    "UNIT_POWER_UPDATE",
    "UNIT_SPELLCAST_FAILED",
    "UNIT_SPELLCAST_INTERRUPTED",
    "UNIT_SPELLCAST_SENT",
    "UNIT_SPELLCAST_START",
    "UNIT_SPELLCAST_STOP",
    "UNIT_SPELLCAST_SUCCEEDED",
}) do
    known_events[name] = true
end

-- Events whose first payload value is a unit token (RegisterUnitEvent filters on it).
local unit_events = {
    UNIT_AURA = true,
    UNIT_HEALTH = true,
    UNIT_MAXPOWER = true,
    UNIT_POWER_FREQUENT = true,
    UNIT_POWER_UPDATE = true,
    UNIT_SPELLCAST_FAILED = true,
    UNIT_SPELLCAST_INTERRUPTED = true,
    UNIT_SPELLCAST_SENT = true,
    UNIT_SPELLCAST_START = true,
    UNIT_SPELLCAST_STOP = true,
    UNIT_SPELLCAST_SUCCEEDED = true,
}

-- The simulated world. Times are in seconds of the bench clock (GetTime).
local world = {
    now = START_TIME,
    frame_step = 1 / 30,
    last_frame = START_TIME,
    secrecy_enabled = true,
    in_combat = false,
    restriction_pending = false,
    restriction_active = false,
    energy = 100,
    max_energy = 100,
    regen = 10,
    reported_energy = 100,
    combo_points = 0,
    max_combo_points = 5,
    player_health = 10000,
    target = nil,
    spells = {},
    cooldowns = {},
    gcd_start = 0,
    gcd_end = 0,
    gcd_duration = 1,
    auras = { player = {}, target = {} },
    next_aura_instance = 1,
    cast_count = 0,
    usable_key = "",
    usable_latency = 0,
    pending_usable = {},
    power_event_order = "before",
    printed = {},
    timers = {},
    timer_seq = 0,
    frames = {},
    event_frames = {},
    private_tables = {},
}

---------------------------------------------------------------------------------------------
-- Secret values
---------------------------------------------------------------------------------------------

local secret_values = setmetatable({}, { __mode = "k" })
local secret_prototype = newproxy(true)
local secret_meta = getmetatable(secret_prototype)

-- Builds a metamethod that throws the game's error for `action` on a secret value.
local function refuse(action)
    return function()
        error("attempt to " .. action .. " a secret value", 2)
    end
end

-- Display text of a value inside string concatenation.
local function display(value)
    if secret_values[value] ~= nil then
        return "<secret>"
    end
    return tostring(value)
end

secret_meta.__lt = refuse("compare")
secret_meta.__le = refuse("compare")
secret_meta.__eq = refuse("compare")
for _, event in ipairs({ "__add", "__sub", "__mul", "__div", "__mod", "__pow", "__unm" }) do
    secret_meta[event] = refuse("perform arithmetic on")
end
secret_meta.__len = refuse("get the length of")
secret_meta.__index = refuse("index")
secret_meta.__newindex = refuse("index")
secret_meta.__call = refuse("call")
secret_meta.__tostring = function()
    return "<secret>"
end
secret_meta.__concat = function(left, right)
    return display(left) .. display(right)
end
secret_meta.__metatable = false

-- Wraps a plain value into a new secret value.
local function make_secret(value)
    local proxy = newproxy(secret_prototype)
    secret_values[proxy] = value
    return proxy
end

-- True while the combat restriction hides values (and the bench switch allows it).
local function restricted()
    return world.secrecy_enabled and world.restriction_active
end

-- Energy as the game shows it: whole points, tolerant of clock rounding.
local function whole_energy()
    return math.floor(world.energy + 1e-6)
end

-- Returns `value` as the addon sees it now: secret under the restriction, plain otherwise.
local function hide(value)
    if value ~= nil and restricted() then
        return make_secret(value)
    end
    return value
end

---------------------------------------------------------------------------------------------
-- Events and frames
---------------------------------------------------------------------------------------------

local frame_state = setmetatable({}, { __mode = "k" })
local frame_methods = {}
local frame_meta = { __index = frame_methods }
local supported_scripts = { OnEvent = true, OnUpdate = true, OnShow = true, OnHide = true }

-- Private state of a frame; errors when a method was called with `.` instead of `:`.
local function state_of(frame)
    local state = frame_state[frame]
    if not state then
        error("frame method called on a non-frame value (use ':')", 3)
    end
    return state
end

-- Runs a frame script and then its hooks.
local function run_script(frame, script, ...)
    local state = frame_state[frame]
    local handler = state.scripts[script]
    if handler then
        handler(frame, ...)
    end
    for _, hook in ipairs(state.hooks[script] or {}) do
        hook(frame, ...)
    end
end

-- True when a registration filter accepts the event payload.
local function accepts(filter, event, unit)
    if filter == true or not unit_events[event] then
        return true
    end
    return filter[unit] == true
end

-- Delivers an event to registered frames in registration order.
local function dispatch(event, ...)
    local frames = world.event_frames[event]
    if not frames then
        return
    end
    local snapshot = { unpack(frames) }
    for _, frame in ipairs(snapshot) do
        local filter = frame_state[frame].events[event]
        if filter and accepts(filter, event, ...) then
            run_script(frame, "OnEvent", event, ...)
        end
    end
end

-- Fires a game event after checking that the bench knows its name.
local function fire_event(event, ...)
    if not known_events[event] then
        error("unknown event '" .. tostring(event) .. "'", 2)
    end
    dispatch(event, ...)
end

-- Adds or updates a registration, keeping the frame's place in the dispatch order.
local function register(frame, event, filter)
    if event == "COMBAT_LOG_EVENT_UNFILTERED" then
        error("Frame:RegisterEvent(): COMBAT_LOG_EVENT_UNFILTERED is not available to addons", 3)
    end
    if not known_events[event] then
        error(
            "Frame:RegisterEvent(): attempt to register unknown event '" .. tostring(event) .. "'",
            3
        )
    end
    local state = state_of(frame)
    if not state.events[event] then
        world.event_frames[event] = world.event_frames[event] or {}
        table.insert(world.event_frames[event], frame)
    end
    state.events[event] = filter
    return true
end

-- Removes a registration if present.
local function unregister(frame, event)
    local state = state_of(frame)
    if not state.events[event] then
        return
    end
    state.events[event] = nil
    local frames = world.event_frames[event]
    for index, registered in ipairs(frames) do
        if registered == frame then
            table.remove(frames, index)
            return
        end
    end
end

function frame_methods:RegisterEvent(event)
    return register(self, event, true)
end

function frame_methods:RegisterUnitEvent(event, ...)
    local units = {}
    for index = 1, select("#", ...) do
        units[select(index, ...)] = true
    end
    return register(self, event, units)
end

function frame_methods:UnregisterEvent(event)
    unregister(self, event)
end

function frame_methods:UnregisterAllEvents()
    local events = {}
    for event in pairs(state_of(self).events) do
        events[#events + 1] = event
    end
    for _, event in ipairs(events) do
        unregister(self, event)
    end
end

function frame_methods:IsEventRegistered(event)
    return state_of(self).events[event] ~= nil
end

-- Checks a script name against the scripts the bench runs.
local function check_script(script)
    if not supported_scripts[script] then
        error("Frame script '" .. tostring(script) .. "' is not supported by the bench", 3)
    end
end

function frame_methods:SetScript(script, handler)
    check_script(script)
    local state = state_of(self)
    state.scripts[script] = handler
    state.hooks[script] = nil
end

function frame_methods:GetScript(script)
    check_script(script)
    return state_of(self).scripts[script]
end

function frame_methods:HookScript(script, handler)
    check_script(script)
    local state = state_of(self)
    if not state.scripts[script] then
        state.scripts[script] = handler
        return
    end
    state.hooks[script] = state.hooks[script] or {}
    table.insert(state.hooks[script], handler)
end

function frame_methods:Show()
    local state = state_of(self)
    if not state.shown then
        state.shown = true
        run_script(self, "OnShow")
    end
end

function frame_methods:Hide()
    local state = state_of(self)
    if state.shown then
        state.shown = false
        run_script(self, "OnHide")
    end
end

function frame_methods:SetShown(shown)
    if shown then
        self:Show()
    else
        self:Hide()
    end
end

function frame_methods:IsShown()
    return state_of(self).shown
end

function frame_methods:GetName()
    return state_of(self).name
end

-- CreateFrame for plain frames. Other frame types and templates are not mocked yet.
local function create_frame(frame_type, name, _parent, template)
    if frame_type ~= "Frame" then
        error("CreateFrame: frame type '" .. tostring(frame_type) .. "' is not mocked", 2)
    end
    if template ~= nil then
        error("CreateFrame: templates are not mocked", 2)
    end
    local frame = setmetatable({}, frame_meta)
    frame_state[frame] = { name = name, shown = true, events = {}, scripts = {}, hooks = {} }
    table.insert(world.frames, frame)
    if name then
        env[name] = frame
    end
    return frame
end

---------------------------------------------------------------------------------------------
-- Timers (C_Timer), run on frame ticks in due-time order
---------------------------------------------------------------------------------------------

local timer_state = setmetatable({}, { __mode = "k" })
local timer_methods = {}
local timer_meta = { __index = timer_methods }

function timer_methods:Cancel()
    timer_state[self].cancelled = true
end

function timer_methods:IsCancelled()
    return timer_state[self].cancelled
end

-- Schedules a callback; `interval` makes it a ticker with optional `iterations`.
local function schedule(delay, callback, interval, iterations)
    if raw_type(callback) ~= "function" then
        error("C_Timer: callback must be a function", 3)
    end
    world.timer_seq = world.timer_seq + 1
    local handle = setmetatable({}, timer_meta)
    timer_state[handle] = {
        due = world.now + math.max(delay or 0, 0),
        seq = world.timer_seq,
        callback = callback,
        interval = interval,
        remaining = iterations,
        cancelled = false,
    }
    table.insert(world.timers, handle)
    return handle
end

-- Orders timers by due time, then by creation.
local function timer_order(left, right)
    local a, b = timer_state[left], timer_state[right]
    if a.due ~= b.due then
        return a.due < b.due
    end
    return a.seq < b.seq
end

-- Runs one due timer and reschedules tickers.
local function run_timer(handle, passes_handle)
    local state = timer_state[handle]
    if state.cancelled then
        return
    end
    if passes_handle then
        state.callback(handle)
    else
        state.callback()
    end
    if state.interval and not state.cancelled and (state.remaining or 2) > 1 then
        state.due = state.due + state.interval
        state.remaining = state.remaining and state.remaining - 1
    else
        state.cancelled = true
    end
end

-- Runs every timer due at the current frame. Timers created meanwhile wait for a later frame.
local function run_due_timers()
    local due = {}
    for _, handle in ipairs(world.timers) do
        local state = timer_state[handle]
        if not state.cancelled and state.due <= world.now + EPSILON then
            due[#due + 1] = handle
        end
    end
    table.sort(due, timer_order)
    for _, handle in ipairs(due) do
        run_timer(handle, timer_state[handle].passes_handle)
    end
    local alive = {}
    for _, handle in ipairs(world.timers) do
        if not timer_state[handle].cancelled then
            alive[#alive + 1] = handle
        end
    end
    world.timers = alive
end

---------------------------------------------------------------------------------------------
-- Spells, usability and cooldowns
---------------------------------------------------------------------------------------------

-- True when the player has an attackable target.
local function target_attackable()
    return world.target ~= nil and world.target.attackable
end

-- Why a spell cannot be used now (ignoring cooldowns, as IsSpellUsable does), or nil.
local function unusable_reason(spell)
    if not spell.known then
        return "not known"
    end
    if spell.needs_target and not target_attackable() then
        return "no attackable target"
    end
    if spell.consumes_combo_points and world.combo_points < 1 then
        return "no combo points"
    end
    if world.energy + EPSILON < spell.energy_cost then
        return "not enough energy"
    end
    return nil
end

-- IsSpellUsable for a defined spell: isUsable, insufficientPower.
local function spell_usability(spell)
    local reason = unusable_reason(spell)
    return reason == nil, reason == "not enough energy"
end

-- Spell ids in ascending order, for stable iteration.
local function sorted_spell_ids()
    local ids = {}
    for id in pairs(world.spells) do
        ids[#ids + 1] = id
    end
    table.sort(ids)
    return ids
end

-- A string that changes whenever the usability of any defined spell changes.
local function usable_key()
    local parts = {}
    for _, id in ipairs(sorted_spell_ids()) do
        local usable, no_power = spell_usability(world.spells[id])
        parts[#parts + 1] = id .. (usable and "u" or "-") .. (no_power and "p" or "-")
    end
    return table.concat(parts, ",")
end

-- Fires SPELL_UPDATE_USABLE when usability changed (or always, when `force` is set).
local function refresh_usable(force)
    local key = usable_key()
    if force or key ~= world.usable_key then
        world.usable_key = key
        fire_event("SPELL_UPDATE_USABLE")
    end
end

-- Re-checks usability after regeneration. When energy crossed a cost, SPELL_UPDATE_USABLE
-- fires now or, with a latency set, that many seconds later; IsSpellUsable changes at once.
local function refresh_usable_after_regen()
    local key = usable_key()
    if key == world.usable_key then
        return
    end
    world.usable_key = key
    if world.usable_latency > 0 then
        table.insert(world.pending_usable, world.now + world.usable_latency)
    else
        fire_event("SPELL_UPDATE_USABLE")
    end
end

-- Fires the delayed SPELL_UPDATE_USABLE events that are due.
local function fire_delayed_usable()
    local waiting, due = {}, 0
    for _, at in ipairs(world.pending_usable) do
        if at <= world.now + EPSILON then
            due = due + 1
        else
            waiting[#waiting + 1] = at
        end
    end
    world.pending_usable = waiting
    for _ = 1, due do
        fire_event("SPELL_UPDATE_USABLE")
    end
end

-- True while the global cooldown runs.
local function gcd_active()
    return world.gcd_end > world.now + EPSILON
end

-- Start, duration and the GCD flag the game reports for a spell's cooldown.
local function cooldown_times(spell_id)
    local own = world.cooldowns[spell_id]
    local spell = world.spells[spell_id]
    local on_gcd = gcd_active() and (spell_id == GCD_SPELL_ID or (spell and spell.triggers_gcd))
    if own and (not on_gcd or own.ends > world.gcd_end) then
        return own.start, own.duration, false
    end
    if on_gcd then
        return world.gcd_start, world.gcd_duration, true
    end
    return 0, 0, false
end

-- C_Spell.GetSpellCooldown: start, duration and modRate are secret under the restriction.
local function get_spell_cooldown(spell_id)
    if not world.spells[spell_id] and spell_id ~= GCD_SPELL_ID then
        return nil
    end
    local start, duration, on_gcd = cooldown_times(spell_id)
    return {
        startTime = hide(start),
        duration = hide(duration),
        modRate = hide(1),
        isEnabled = true,
        isActive = duration > 0,
        isOnGCD = on_gcd,
    }
end

-- Starts the spell's own cooldown and the global cooldown.
local function start_cooldowns(spell)
    if spell.cooldown > 0 then
        world.cooldowns[spell.id] = {
            start = world.now,
            duration = spell.cooldown,
            ends = world.now + spell.cooldown,
        }
    end
    if spell.triggers_gcd then
        world.gcd_start = world.now
        world.gcd_end = world.now + world.gcd_duration
    end
end

-- Ends cooldowns that ran out; fires SPELL_UPDATE_COOLDOWN and SPELL_UPDATE_USABLE.
local function end_cooldowns()
    local ended = {}
    for id, cooldown in pairs(world.cooldowns) do
        if cooldown.ends <= world.now + EPSILON then
            ended[#ended + 1] = id
        end
    end
    table.sort(ended)
    for _, id in ipairs(ended) do
        world.cooldowns[id] = nil
        fire_event("SPELL_UPDATE_COOLDOWN", id)
    end
    if world.gcd_end > 0 and world.gcd_end <= world.now + EPSILON then
        world.gcd_end = 0
        fire_event("SPELL_UPDATE_COOLDOWN")
    end
    if #ended > 0 then
        refresh_usable(true)
    end
end

---------------------------------------------------------------------------------------------
-- Auras
---------------------------------------------------------------------------------------------

-- Spell name for an aura or cast; falls back to a generated name.
local function spell_name(spell_id)
    local spell = world.spells[spell_id]
    return spell and spell.name or ("Spell " .. spell_id)
end

-- True when the aura's data is hidden now.
local function aura_hidden(aura)
    return restricted() and aura.secret
end

-- AuraData as C_UnitAuras returns it; every field is secret while the aura is hidden.
local function aura_view(aura)
    local wrap = aura_hidden(aura) and make_secret or function(value)
        return value
    end
    return {
        name = wrap(aura.name),
        icon = wrap(136000 + aura.spell_id % 1000),
        applications = wrap(0),
        duration = wrap(aura.duration),
        expirationTime = wrap(aura.expires),
        spellId = wrap(aura.spell_id),
        auraInstanceID = wrap(aura.instance),
        sourceUnit = wrap("player"),
        isHelpful = wrap(aura.helpful),
        isHarmful = wrap(not aura.helpful),
        isFromPlayerOrPlayerPet = wrap(true),
    }
end

-- Finds an aura of `spell_id` on a unit.
local function find_aura(unit, spell_id)
    for index, aura in ipairs(world.auras[unit] or {}) do
        if aura.spell_id == spell_id then
            return aura, index
        end
    end
    return nil
end

-- Default secrecy of a spell's aura: secret unless the spell definition says otherwise.
local function aura_secret_flag(spell_id)
    local spell = world.spells[spell_id]
    return not (spell and spell.aura and spell.aura.secret == false)
end

-- Applies or refreshes an aura cast by the player and fires UNIT_AURA.
local function apply_aura(unit, spell_id, duration)
    local aura = find_aura(unit, spell_id)
    if aura then
        aura.duration = duration
        aura.expires = world.now + duration
        fire_event("UNIT_AURA", unit, { updatedAuraInstanceIDs = { hide(aura.instance) } })
        return
    end
    aura = {
        instance = world.next_aura_instance,
        spell_id = spell_id,
        name = spell_name(spell_id),
        duration = duration,
        expires = world.now + duration,
        helpful = unit == "player",
        secret = aura_secret_flag(spell_id),
    }
    world.next_aura_instance = world.next_aura_instance + 1
    table.insert(world.auras[unit], aura)
    fire_event("UNIT_AURA", unit, { isFullUpdate = false, addedAuras = { aura_view(aura) } })
end

-- Removes auras that ran out and fires UNIT_AURA once per unit.
local function expire_auras()
    for _, unit in ipairs({ "player", "target" }) do
        local kept, removed = {}, {}
        for _, aura in ipairs(world.auras[unit]) do
            if aura.expires <= world.now + EPSILON then
                removed[#removed + 1] = hide(aura.instance)
            else
                kept[#kept + 1] = aura
            end
        end
        world.auras[unit] = kept
        if #removed > 0 then
            fire_event(
                "UNIT_AURA",
                unit,
                { isFullUpdate = false, removedAuraInstanceIDs = removed }
            )
        end
    end
end

-- True when an aura passes a filter such as "HELPFUL", "HARMFUL|PLAYER".
local function filter_accepts(aura, filter)
    filter = filter or "HELPFUL"
    if string.find(filter, "HARMFUL", 1, true) then
        return not aura.helpful
    end
    return aura.helpful
end

-- The n-th aura of a unit that passes the filter.
local function aura_by_index(unit, index, filter)
    local seen = 0
    for _, aura in ipairs(world.auras[unit] or {}) do
        if filter_accepts(aura, filter) then
            seen = seen + 1
            if seen == index then
                return aura
            end
        end
    end
    return nil
end

-- C_UnitAuras.GetAuraDataBySpellName: nil while the aura is hidden.
local function aura_by_name(unit, name, filter)
    for _, aura in ipairs(world.auras[unit] or {}) do
        if aura.name == name and filter_accepts(aura, filter) and not aura_hidden(aura) then
            return aura_view(aura)
        end
    end
    return nil
end

---------------------------------------------------------------------------------------------
-- Clock
---------------------------------------------------------------------------------------------

-- Fires UNIT_POWER_FREQUENT when the whole-number energy changed since the last report.
local function report_energy()
    local whole = whole_energy()
    if whole ~= world.reported_energy then
        world.reported_energy = whole
        fire_event("UNIT_POWER_FREQUENT", "player", "ENERGY")
    end
end

-- Moves the clock to `time`, regenerating energy continuously.
local function move_clock(time)
    local elapsed = time - world.now
    if elapsed <= 0 then
        return
    end
    world.energy = math.min(world.max_energy, world.energy + world.regen * elapsed)
    world.now = time
    for _, spell in pairs(world.spells) do
        if math.abs(world.energy - spell.energy_cost) < 1e-6 then
            world.energy = spell.energy_cost
        end
    end
end

-- Earliest time regeneration lifts energy to some spell's cost, or nil.
local function next_energy_crossing()
    if world.regen <= 0 then
        return nil
    end
    local earliest
    for _, spell in pairs(world.spells) do
        local cost = spell.energy_cost
        if cost > world.energy + EPSILON and cost <= world.max_energy then
            local at = world.now + (cost - world.energy) / world.regen
            earliest = earliest and math.min(earliest, at) or at
        end
    end
    return earliest
end

-- Earliest aura expiry, cooldown end or delayed usability event after now, or nil.
local function next_expiry()
    local earliest = world.gcd_end > world.now and world.gcd_end or nil
    for _, at in ipairs(world.pending_usable) do
        earliest = earliest and math.min(earliest, at) or at
    end
    for _, cooldown in pairs(world.cooldowns) do
        earliest = earliest and math.min(earliest, cooldown.ends) or cooldown.ends
    end
    for _, unit in ipairs({ "player", "target" }) do
        for _, aura in ipairs(world.auras[unit]) do
            earliest = earliest and math.min(earliest, aura.expires) or aura.expires
        end
    end
    return earliest
end

-- The next time anything happens, capped at `limit`.
local function next_world_time(limit)
    local time = math.min(limit, world.last_frame + world.frame_step)
    local crossing = next_energy_crossing()
    if crossing then
        time = math.min(time, crossing)
    end
    local expiry = next_expiry()
    if expiry then
        time = math.min(time, expiry)
    end
    return math.max(time, world.now)
end

-- Runs OnUpdate on every shown frame, in creation order.
local function run_on_update(elapsed)
    local frames = { unpack(world.frames) }
    for _, frame in ipairs(frames) do
        local state = frame_state[frame]
        if state.shown and state.scripts.OnUpdate then
            run_script(frame, "OnUpdate", elapsed)
        end
    end
end

-- One rendered frame: restriction switch, power report, timers, then OnUpdate.
local function frame_tick()
    local elapsed = world.now - world.last_frame
    world.last_frame = world.now
    if world.restriction_pending then
        world.restriction_pending = false
        world.restriction_active = true
    end
    report_energy()
    run_due_timers()
    run_on_update(elapsed)
end

-- Handles everything due at the current time.
local function process_due()
    expire_auras()
    end_cooldowns()
    refresh_usable_after_regen()
    fire_delayed_usable()
    if world.last_frame + world.frame_step <= world.now + EPSILON then
        frame_tick()
    end
end

---------------------------------------------------------------------------------------------
-- Casting
---------------------------------------------------------------------------------------------

-- Why a cast cannot happen now, or nil.
local function cast_failure(spell)
    if not spell then
        return "spell is not defined"
    end
    if spell.triggers_gcd and gcd_active() then
        return "global cooldown is running"
    end
    local cooldown = world.cooldowns[spell.id]
    if cooldown and cooldown.ends > world.now + EPSILON then
        return "spell is on cooldown"
    end
    return unusable_reason(spell)
end

-- Changes combo points and auras for a cast that hit.
local function apply_hit(spell)
    local spent = 0
    if spell.consumes_combo_points then
        spent = world.combo_points
        world.combo_points = 0
    end
    world.combo_points =
        math.min(world.max_combo_points, world.combo_points + spell.combo_points_added)
    return spent
end

-- Casts a spell: spends energy, starts cooldowns, changes combo points, applies the aura and
-- fires the events. A missed cast spends energy but changes no combo points and no aura.
local function cast(spell_id, missed)
    local spell = world.spells[spell_id]
    local failure = cast_failure(spell)
    if failure then
        error("cannot cast " .. tostring(spell_id) .. ": " .. failure, 0)
    end
    world.energy = world.energy - spell.energy_cost
    start_cooldowns(spell)
    local costs_energy = spell.energy_cost > 0
    local energy_first = world.power_event_order == "before"
    if costs_energy and energy_first then
        report_energy()
    end
    world.cast_count = world.cast_count + 1
    local guid = raw_format("Cast-3-0-0-0-%d-%010d", spell_id, world.cast_count)
    fire_event("UNIT_SPELLCAST_SUCCEEDED", "player", guid, spell_id)
    if costs_energy and not energy_first then
        report_energy()
    end
    if not missed then
        local before = world.combo_points
        local spent = apply_hit(spell)
        if world.combo_points ~= before then
            fire_event("UNIT_POWER_FREQUENT", "player", "COMBO_POINTS")
        end
        if spell.aura then
            local aura = spell.aura
            apply_aura(aura.unit, spell.id, aura.duration + aura.duration_per_combo_point * spent)
        end
    end
    fire_event("SPELL_UPDATE_COOLDOWN", spell_id)
    refresh_usable(false)
end

---------------------------------------------------------------------------------------------
-- Game API installed into the global table
---------------------------------------------------------------------------------------------

-- Current and maximum health of a unit (only the player and the target exist).
local function unit_health(unit)
    if unit == "player" then
        return world.player_health, world.player_health
    end
    if unit == "target" and world.target then
        return world.target.health, world.target.max_health
    end
    return 0, 0
end

-- Unit and power functions.
local function install_unit_api()
    env.UnitExists = function(unit)
        return unit == "player" or (unit == "target" and world.target ~= nil)
    end
    env.UnitCanAttack = function(unit, other)
        return unit == "player" and other == "target" and target_attackable() or false
    end
    env.UnitHealth = function(unit)
        return hide((unit_health(unit)))
    end
    env.UnitHealthMax = function(unit)
        local _, max_health = unit_health(unit)
        return hide(max_health)
    end
    env.UnitPower = function(unit, power_type)
        if unit ~= "player" then
            return 0
        end
        if power_type == nil or power_type == POWER_ENERGY then
            return hide(whole_energy())
        end
        return power_type == POWER_COMBO_POINTS and world.combo_points or 0
    end
    env.UnitPowerMax = function(unit, power_type)
        if unit ~= "player" then
            return 0
        end
        if power_type == nil or power_type == POWER_ENERGY then
            return hide(world.max_energy)
        end
        return power_type == POWER_COMBO_POINTS and world.max_combo_points or 0
    end
    env.GetPowerRegen = function()
        return hide(world.regen), hide(world.regen)
    end
    env.GetComboPoints = function(unit)
        return unit == "player" and world.combo_points or 0
    end
end

-- C_Spell.GetSpellPowerCost: one energy entry, an empty list for free spells.
local function spell_power_cost(spell_id)
    local spell = world.spells[spell_id]
    if not spell then
        return nil
    end
    if spell.energy_cost <= 0 then
        return {}
    end
    return {
        {
            type = POWER_ENERGY,
            name = "ENERGY",
            cost = spell.energy_cost,
            minCost = spell.energy_cost,
            costPercent = 0,
            costPerSec = 0,
            requiredAuraID = 0,
            hasRequiredAura = false,
        },
    }
end

-- C_Spell.GetSpellInfo for a defined spell.
local function spell_info(spell_id)
    local spell = world.spells[spell_id]
    if not spell then
        return nil
    end
    local icon = 136000 + spell_id % 1000
    return {
        name = spell.name,
        iconID = icon,
        originalIconID = icon,
        castTime = 0,
        minRange = 0,
        maxRange = 5,
        spellID = spell_id,
    }
end

-- Spell functions (C_Spell, IsPlayerSpell).
local function install_spell_api()
    env.IsPlayerSpell = function(spell_id)
        local spell = world.spells[spell_id]
        return spell ~= nil and spell.known
    end
    env.C_Spell = {
        GetSpellCooldown = get_spell_cooldown,
        IsSpellUsable = function(spell_id)
            local spell = world.spells[spell_id]
            if not spell then
                return false, false
            end
            return spell_usability(spell)
        end,
        GetSpellPowerCost = spell_power_cost,
        GetSpellInfo = spell_info,
    }
end

-- Aura functions (C_UnitAuras).
local function install_aura_api()
    env.C_UnitAuras = {
        GetAuraDataByIndex = function(unit, index, filter)
            local aura = aura_by_index(unit, index, filter)
            return aura and aura_view(aura)
        end,
        GetPlayerAuraBySpellID = function(spell_id)
            local aura = find_aura("player", spell_id)
            if aura and not aura_hidden(aura) then
                return aura_view(aura)
            end
            return nil
        end,
        GetAuraDataBySpellName = aura_by_name,
    }
end

-- Secret predicates (issecretvalue, C_Secrets).
local function install_secret_api()
    local level = enums.SecrecyLevel
    env.issecretvalue = function(value)
        return secret_values[value] ~= nil
    end
    env.C_Secrets = {
        ShouldSpellAuraBeSecret = function(spell_id)
            return restricted() and aura_secret_flag(spell_id)
        end,
        GetSpellAuraSecrecy = function(spell_id)
            return aura_secret_flag(spell_id) and level.ContextuallySecret or level.NeverSecret
        end,
        ShouldCooldownsBeSecret = restricted,
        GetPowerTypeSecrecy = function(power_type)
            return power_type == POWER_ENERGY and level.ContextuallySecret or level.NeverSecret
        end,
    }
end

-- State of an addon restriction type; only the combat restriction is simulated.
local function restriction_state(restriction_type)
    local states = enums.AddOnRestrictionState
    if restriction_type ~= enums.AddOnRestrictionType.Combat then
        return states.Inactive
    end
    if world.restriction_active then
        return states.Active
    end
    return world.restriction_pending and states.Activating or states.Inactive
end

-- InCombatLockdown and C_RestrictedActions.
local function install_restriction_api()
    local function in_lockdown()
        return world.in_combat
    end
    env.InCombatLockdown = in_lockdown
    env.C_RestrictedActions = {
        GetAddOnRestrictionState = restriction_state,
        IsAddOnRestrictionActive = function(restriction_type)
            return restriction_state(restriction_type) == enums.AddOnRestrictionState.Active
        end,
        InCombatLockdown = in_lockdown,
    }
end

-- Escapes every non-alphanumeric character for use inside a Lua pattern set.
local function pattern_set(chars)
    return (string.gsub(chars, "%W", "%%%0"))
end

-- strsplit(delimiters, text, pieces): splits on any delimiter character.
local function strsplit(delimiters, text, pieces)
    local parts, start = {}, 1
    local pattern = "[" .. pattern_set(delimiters) .. "]"
    while not pieces or #parts < pieces - 1 do
        local first, last = string.find(text, pattern, start)
        if not first then
            break
        end
        parts[#parts + 1] = string.sub(text, start, first - 1)
        start = last + 1
    end
    parts[#parts + 1] = string.sub(text, start)
    return unpack(parts)
end

-- type() that reports a secret value's underlying type, as the game does.
local function secret_aware_type(value)
    if secret_values[value] ~= nil then
        return raw_type(secret_values[value])
    end
    return raw_type(value)
end

-- string.format that shows secret arguments as "<secret>". A secret passed to a numeric
-- conversion such as %d still throws, as a string there does.
local function secret_aware_format(pattern, ...)
    local count = select("#", ...)
    local args = { ... }
    for index = 1, count do
        if secret_values[args[index]] ~= nil then
            args[index] = "<secret>"
        end
    end
    return raw_format(pattern, unpack(args, 1, count))
end

-- Lua helpers the game adds, plus a print that the bench captures.
local function install_helpers()
    env.wipe = function(tbl)
        for key in pairs(tbl) do
            tbl[key] = nil
        end
        return tbl
    end
    env.tinsert = table.insert
    env.tremove = table.remove
    env.type = secret_aware_type
    env.string.format = secret_aware_format
    env.format = secret_aware_format
    env.strsplit = strsplit
    env.strtrim = function(text, chars)
        local set = pattern_set(chars or " \t\r\n")
        return (string.match(text, "^[" .. set .. "]*(.-)[" .. set .. "]*$"))
    end
    env.print = function(...)
        local parts = {}
        for index = 1, select("#", ...) do
            parts[index] = tostring((select(index, ...)))
        end
        table.insert(world.printed, table.concat(parts, " "))
    end
    env.Enum = enums
    env.SlashCmdList = {}
end

-- Frame and timer constructors and the clock.
local function install_core_api()
    env.CreateFrame = create_frame
    env.GetTime = function()
        return world.now
    end
    env.C_Timer = {
        After = function(delay, callback)
            schedule(delay, callback)
        end,
        NewTimer = function(delay, callback)
            local handle = schedule(delay, callback)
            timer_state[handle].passes_handle = true
            return handle
        end,
        NewTicker = function(interval, callback, iterations)
            local handle = schedule(interval, callback, interval, iterations)
            timer_state[handle].passes_handle = true
            return handle
        end,
    }
end

install_unit_api()
install_spell_api()
install_aura_api()
install_secret_api()
install_restriction_api()
install_helpers()
install_core_api()

---------------------------------------------------------------------------------------------
-- Control interface for the Rust bench
---------------------------------------------------------------------------------------------

local control = {}

-- Moves the clock by `seconds`, firing every world event and frame tick on the way.
function control.advance(seconds)
    local target = world.now + seconds
    local steps = 0
    repeat
        move_clock(next_world_time(target))
        process_due()
        steps = steps + 1
        if steps > MAX_STEPS_PER_ADVANCE then
            error("advance made no progress at time " .. world.now, 0)
        end
    until world.now >= target
end

-- Advances to the next frame tick.
local function advance_one_frame()
    control.advance(world.last_frame + world.frame_step - world.now)
end

function control.set_frame_step(seconds)
    assert(seconds > 0, "frame step must be positive")
    world.frame_step = seconds
end

-- "before" or "after": whether the energy UNIT_POWER_FREQUENT of a cast comes before or after
-- its UNIT_SPELLCAST_SUCCEEDED. The game's order is not confirmed.
function control.set_power_event_order(order)
    assert(order == "before" or order == "after", "power event order is 'before' or 'after'")
    world.power_event_order = order
end

-- Delay of SPELL_UPDATE_USABLE after regeneration crosses a spell cost (0 = at the crossing).
function control.set_usable_event_latency(seconds)
    assert(seconds >= 0, "usable event latency must not be negative")
    world.usable_latency = seconds
end

function control.set_secrecy(enabled)
    world.secrecy_enabled = enabled
end

-- Enters combat: PLAYER_REGEN_DISABLED, then the restriction is Activating (values still
-- readable), then on the next frame it is Active and values are secret.
function control.enter_combat()
    local combat = enums.AddOnRestrictionType.Combat
    fire_event("PLAYER_REGEN_DISABLED")
    world.in_combat = true
    world.restriction_pending = true
    fire_event("ADDON_RESTRICTION_STATE_CHANGED", combat, enums.AddOnRestrictionState.Activating)
    advance_one_frame()
end

-- Leaves combat: values readable, restriction Inactive, then PLAYER_REGEN_ENABLED.
function control.leave_combat()
    world.restriction_pending = false
    world.restriction_active = false
    local combat = enums.AddOnRestrictionType.Combat
    fire_event("ADDON_RESTRICTION_STATE_CHANGED", combat, enums.AddOnRestrictionState.Inactive)
    world.in_combat = false
    fire_event("PLAYER_REGEN_ENABLED")
end

-- Defines (or replaces) a spell from a table of fields; missing fields get defaults.
function control.define_spell(fields)
    local spell = {
        id = assert(fields.id, "spell id is required"),
        name = fields.name or ("Spell " .. fields.id),
        energy_cost = fields.energy_cost or 0,
        cooldown = fields.cooldown or 0,
        triggers_gcd = fields.triggers_gcd ~= false,
        combo_points_added = fields.combo_points_added or 0,
        consumes_combo_points = fields.consumes_combo_points == true,
        needs_target = fields.needs_target ~= false,
        known = fields.known ~= false,
        aura = fields.aura,
    }
    if spell.aura then
        spell.aura.unit = spell.aura.unit or "player"
        spell.aura.duration = spell.aura.duration or 0
        spell.aura.duration_per_combo_point = spell.aura.duration_per_combo_point or 0
    end
    world.spells[spell.id] = spell
    world.usable_key = usable_key()
end

function control.cast(spell_id, missed)
    cast(spell_id, missed)
end

function control.set_energy(energy)
    world.energy = math.max(0, math.min(world.max_energy, energy))
    report_energy()
    refresh_usable(false)
end

function control.set_max_energy(max_energy)
    world.max_energy = max_energy
    control.set_energy(world.energy)
end

function control.set_energy_regen(rate)
    world.regen = rate
end

function control.set_combo_points(points)
    local before = world.combo_points
    world.combo_points = math.max(0, math.min(world.max_combo_points, points))
    if world.combo_points ~= before then
        fire_event("UNIT_POWER_FREQUENT", "player", "COMBO_POINTS")
    end
    refresh_usable(false)
end

-- Sets the target (a table with attackable, health, max_health) or clears it with nil.
-- Target auras are dropped either way.
function control.set_target(target)
    world.target = target
    world.auras.target = {}
    fire_event("PLAYER_TARGET_CHANGED")
    refresh_usable(false)
end

function control.apply_aura(unit, spell_id, duration)
    assert(world.auras[unit], "auras exist only on 'player' and 'target'")
    if unit == "target" then
        assert(world.target, "no target to put the aura on")
    end
    apply_aura(unit, spell_id, duration)
end

function control.fire(event, ...)
    fire_event(event, ...)
end

-- The private table shared by every file of one addon (the second value of `...`).
function control.private_table(addon_name)
    world.private_tables[addon_name] = world.private_tables[addon_name] or {}
    return world.private_tables[addon_name]
end

-- The events the client fires after an addon's files ran.
function control.login(addon_name)
    fire_event("ADDON_LOADED", addon_name)
    fire_event("PLAYER_LOGIN")
    fire_event("PLAYER_ENTERING_WORLD", true, false)
end

function control.printed()
    return world.printed
end

function control.now()
    return world.now
end

function control.energy()
    return world.energy
end

function control.combo_points()
    return world.combo_points
end

-- Seconds left on an aura, or nil when the unit does not have it.
function control.aura_remaining(unit, spell_id)
    local aura = find_aura(unit, spell_id)
    return aura and aura.expires - world.now
end

return control
