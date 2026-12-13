-- Bench fixture: reads energy on every power update and checks issecretvalue before
-- comparing it, so it runs cleanly through a fight. It counts which branch each reading
-- took, so a test can prove the plain branch really compared the value.

local addon_name, private = ...

local READY_ENERGY = 40

private.readings = 0
private.hidden = 0
private.below = 0
private.at_or_above = 0
private.last_plain = nil
private.ready = false

-- Reads energy; secret readings are only counted, plain ones are compared with READY_ENERGY.
local function read_energy()
    local energy = UnitPower("player", Enum.PowerType.Energy)
    private.readings = private.readings + 1
    if issecretvalue(energy) then
        private.hidden = private.hidden + 1
        return
    end
    private.last_plain = energy
    if energy >= READY_ENERGY then
        private.at_or_above = private.at_or_above + 1
        private.ready = true
    else
        private.below = private.below + 1
        private.ready = false
    end
end

local frame = CreateFrame("Frame")
frame:RegisterEvent("PLAYER_LOGIN")
frame:RegisterUnitEvent("UNIT_POWER_FREQUENT", "player")
frame:SetScript("OnEvent", function(_, event)
    if event == "PLAYER_LOGIN" then
        print(addon_name .. " loaded")
    else
        read_energy()
    end
end)
