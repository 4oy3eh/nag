-- Bench fixture: reads energy on every power update and checks issecretvalue before
-- comparing it, so it runs cleanly through a fight.

local addon_name, private = ...

private.readings = 0
private.hidden = 0
private.ready = false

-- Reads energy; counts secret readings and remembers when 40 energy was seen.
local function read_energy()
    local energy = UnitPower("player", Enum.PowerType.Energy)
    private.readings = private.readings + 1
    if issecretvalue(energy) then
        private.hidden = private.hidden + 1
    elseif energy >= 40 then
        private.ready = true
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
