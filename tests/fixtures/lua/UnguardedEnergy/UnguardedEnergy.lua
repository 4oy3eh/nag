-- Bench fixture: compares energy without checking issecretvalue. This is the bug the bench
-- must catch: the comparison throws once energy is secret in combat.

local _, private = ...

private.readings = 0
private.ready = false

-- Reads energy and compares it directly (the bug).
local function read_energy()
    local energy = UnitPower("player", Enum.PowerType.Energy)
    private.readings = private.readings + 1
    if energy >= 40 then -- bench: unguarded comparison
        private.ready = true
    end
end

local frame = CreateFrame("Frame")
frame:RegisterUnitEvent("UNIT_POWER_FREQUENT", "player")
frame:SetScript("OnEvent", read_energy)
