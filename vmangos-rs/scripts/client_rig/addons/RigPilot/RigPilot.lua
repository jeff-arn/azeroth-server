-- RigPilot: frame-rate sensor for the nautilus client rig.
--
-- Supported path is sensor mode: this addon observes target,
-- range, spellcast events, and target health on OnUpdate and
-- reports them as a solid-colour strip plus RESULT lines, while
-- the host performs protected actions (Tab, movement keys,
-- action-button clicks) through real input. Results land in
-- RigPilotDB (SavedVariables, flushed on logout/reload) and as
-- RIGRESULT say lines in WoWChatLog when chat logging is on.
--
-- Commands:
--   /rig probe                 report which candidate APIs exist
--   /rig chatlog               enable chat logging, say RIGREADY
--   /rig sensor <spell> [band] range/health watcher for host casts
--   /rig loswatch <spell>  same arming, but PASS only on the
--     line-of-sight UI error (blocked-half proof, JEF-291 D13)
--   /rig zonewatch          one-shot zone/subzone/minimap/rest
--     dump (area-flag read proof, JEF-291 D15)
--   /rig actstate <slot>    one-shot action-button state dump
--     (usable/mana/range/cooldown/current — the dead-click
--     oracle, JEF-291 D40 pyroblast)
--   /rig resetwatch <spell>   readiness gate between cases (JEF-262)
--   /rig release              SpellStopCasting + ClearTarget (JEF-262)
--   /rig buffwatch [texture]   self-buff gain watcher (aura family);
--                              PASS only when the gained buffs contain
--                              the expected texture basename
--   /rig manawatch             regen-baselined mana-gain watcher;
--                              PASS needs channel + cost + gain
--   /rig xpwatch <spell> [band] sensor strip, PASS only on XP rise
--                              tied to kill credit
--   /rig deathwatch            dead/ghost watcher (death family);
--                              timeouts distinguish miss vs
--                              non-retaliation via target HP
--   /rig questlog              one-shot quest-log dump (no verdict)
--   /rig gearwatch <slot> [id] equipment-change watcher (JEF-275
--                              player-systems family); PASS only
--                              when the slot link changes to a
--                              non-nil value (no target, no range)
--   /rig target                one TargetNearestEnemy probe
--   /rig move                  one MoveForwardStart probe (2 s)
--   /rig castself <spell>      addon-cast probe (inert on 5875)
--   /rig approach <spell>      addon-driven probe (inert on 5875)
--   /rig stop                  stop movement and the active job
--   /rig dump                  re-print recorded result lines

RigPilotDB = RigPilotDB or {}

local frame = CreateFrame("Frame", "RigPilotFrame")
local job = nil
local tickAcc = 0

-- Host-readable status strip. The host crops a few pixels at a
-- fixed location instead of asking a model to read screenshots:
-- black = no target, red = out of band, yellow = in band,
-- green = finished PASS, magenta = finished FAIL.
local statusFrame = CreateFrame("Frame", "RigPilotStatus", UIParent)
statusFrame:SetWidth(120)
statusFrame:SetHeight(24)
statusFrame:SetPoint("TOPLEFT", UIParent, "TOPLEFT", 0, -180)
statusFrame:SetFrameStrata("DIALOG")
local statusTex = statusFrame:CreateTexture(nil, "ARTWORK")
statusTex:SetTexture("Interface\\Buttons\\WHITE8X8")
statusTex:SetAllPoints(statusFrame)
statusTex:SetVertexColor(0, 0, 0)
statusFrame:Hide()

local function setStatus(r, g, b)
    statusTex:SetVertexColor(r, g, b)
    statusFrame:Show()
end

local function now()
    return math.floor(GetTime() * 1000) / 1000
end

local function emit(text)
    local line = "RIG|" .. tostring(now()) .. "|" .. text
    if not RigPilotDB.lines then
        RigPilotDB.lines = {}
    end
    table.insert(RigPilotDB.lines, line)
    if table.getn(RigPilotDB.lines) > 300 then
        table.remove(RigPilotDB.lines, 1)
    end
    DEFAULT_CHAT_FRAME:AddMessage(line)
end

local function callGlobal(name)
    local fn = getglobal(name)
    if type(fn) == "function" then
        return fn
    end
    return nil
end

local function stopMotion()
    local f = callGlobal("MoveForwardStop")
    if f then f() end
    f = callGlobal("MoveBackwardStop")
    if f then f() end
    f = callGlobal("TurnLeftStop")
    if f then f() end
    f = callGlobal("TurnRightStop")
    if f then f() end
    f = callGlobal("StrafeLeftStop")
    if f then f() end
    f = callGlobal("StrafeRightStop")
    if f then f() end
end

local function finish(ok, detail)
    -- Sensor mode never started motion; calling the stop verbs
    -- there only trips the blocked-action popup after success.
    if job and job.mode ~= "sensor" then
        stopMotion()
    end
    if ok then
        setStatus(0, 1, 0)
    else
        setStatus(1, 0, 1)
    end
    emit("RESULT|" .. (ok and "PASS" or "FAIL") .. "|" .. detail)
    RigPilotDB.lastResult = (ok and "PASS" or "FAIL") .. "|" .. detail
    -- A real SAY is a loggable chat event (AddMessage is not), so the
    -- host can observe results live in WoWChatLog.txt.
    local say = callGlobal("SendChatMessage")
    if say then
        local flat = string.gsub(detail, "|", ":")
        say("RIGRESULT " .. (ok and "PASS" or "FAIL") .. " " .. flat, "SAY")
    end
    job = nil
end

local PROBE_APIS = {
    "MoveForwardStart", "MoveForwardStop", "MoveBackwardStart",
    "TurnLeftStart", "TurnRightStart", "StrafeLeftStart", "Jump",
    "FollowUnit", "CastSpellByName", "CastSpell", "TargetNearestEnemy",
    "TargetByName", "CheckInteractDistance", "IsActionInRange",
    "IsSpellInRange", "GetSpellName", "GetSpellCooldown",
    "GetSpellTexture", "GetActionTexture", "HasAction",
    "IsCurrentAction", "IsUsableAction", "GetActionCooldown",
    "UnitCastingInfo", "ClearTarget",
    "SpellStopCasting", "SpellIsTargeting", "TargetLastEnemy",
    "UnitExists", "UnitHealth", "UnitHealthMax", "UnitMana",
    "UnitManaMax", "UnitRage", "UnitEnergy",
    "UnitName", "UnitLevel", "UnitBuff", "UnitDebuff",
    "UnitIsDead", "UnitIsGhost", "UnitIsCorpse", "UnitCanAttack", "UnitReaction",
    "UnitXP", "UnitXPMax",
    "GetQuestLogTitle", "GetNumQuestLogEntries", "GetQuestLogLeaderBoard",
    "GetNumLootItems", "GetLootSlotInfo",
    "GetCorpseMapPosition", "RepopMe", "RetrieveCorpse", "AcceptQuest",
    "GetPlayerFacing", "GetPlayerMapPosition", "SetMapToCurrentZone",
    "GetZoneText", "GetSubZoneText", "GetMinimapZoneText",
    "GetRestState", "IsResting",
    "LoggingChat", "SendChatMessage",
}

local function probe()
    emit("PROBE|BEGIN")
    for i = 1, table.getn(PROBE_APIS) do
        local name = PROBE_APIS[i]
        emit("API|" .. name .. "|" .. type(getglobal(name)))
    end
    local facing = callGlobal("GetPlayerFacing")
    if facing then
        emit("FACING|" .. tostring(facing()))
    end
    local setMap = callGlobal("SetMapToCurrentZone")
    if setMap then setMap() end
    local pos = callGlobal("GetPlayerMapPosition")
    if pos then
        local x, y = pos("player")
        emit("MAPPOS|" .. tostring(x) .. "|" .. tostring(y))
    end
    emit("PROBE|END")
    RigPilotDB.lastResult = "PROBE-DONE"
end

local function findSpell(name)
    local getName = callGlobal("GetSpellName")
    if not getName then
        return nil
    end
    for i = 1, 300 do
        local spellName, rank = getName(i, "spell")
        if not spellName then
            return nil
        end
        if spellName == name then
            emit("SPELL|" .. name .. "|index=" .. i .. "|rank=" .. string.format("%q", tostring(rank)))
            if rank and string.find(rank, "%w") then
                return name .. "(" .. rank .. ")", i
            end
            return name, i
        end
    end
    return nil
end

local function castByName(spell)
    local fullName, index = findSpell(spell)
    if not fullName then
        return false, "spell-not-known"
    end
    local castSpell = callGlobal("CastSpell")
    if castSpell and index then
        castSpell(index, "spell")
        emit("CAST|ATTEMPT|index=" .. index .. "|" .. fullName)
        return true, fullName
    end
    local cast = callGlobal("CastSpellByName")
    if not cast then
        return false, "no-CastSpellByName"
    end
    cast(fullName)
    emit("CAST|ATTEMPT|" .. fullName)
    return true, fullName
end

local function mapPosText()
    local setMap = callGlobal("SetMapToCurrentZone")
    if setMap then setMap() end
    local pos = callGlobal("GetPlayerMapPosition")
    if not pos then
        return "?"
    end
    local x, y = pos("player")
    return string.format("%.5f,%.5f", x or 0, y or 0)
end

local function targetName()
    local nameFn = callGlobal("UnitName")
    return tostring(nameFn and nameFn("target") or "")
end

local function testTarget()
    stopMotion()
    emit("TARGETTEST|BEFORE|" .. targetName())
    local nearest = callGlobal("TargetNearestEnemy")
    if nearest then
        nearest()
    end
    emit("TARGETTEST|AFTER|" .. targetName())
end

local function testMove()
    stopMotion()
    emit("MOVETEST|BEFORE|" .. mapPosText())
    local fwd = callGlobal("MoveForwardStart")
    if not fwd then
        finish(false, "move|no-MoveForwardStart")
        return
    end
    fwd()
    job = {
        mode = "move",
        spell = "",
        deadline = GetTime() + 6,
        finishAt = GetTime() + 2,
        castAt = 0,
    }
    emit("MOVE|FORWARD-START")
end

local function forceChatLog()
    local logFn = callGlobal("LoggingChat")
    if logFn then
        local state = logFn(1)
        emit("CHATLOG|STATE|" .. tostring(state))
    end
    local say = callGlobal("SendChatMessage")
    if say then
        say("RIGREADY", "SAY")
    end
end

local function startCastSelf(spell)
    stopMotion()
    job = {
        mode = "castself",
        spell = spell,
        deadline = GetTime() + 15,
        castAt = 0,
    }
    local ok, detail = castByName(spell)
    if ok then
        job.castAt = GetTime()
    else
        finish(false, "castself|" .. spell .. "|" .. detail)
    end
end

local function startApproach(spell)
    stopMotion()
    job = {
        mode = "approach",
        spell = spell,
        phase = "acquire",
        deadline = GetTime() + 30,
        castAt = 0,
        nextCastTry = 0,
        nextAcquire = 0,
        nextState = 0,
        moving = false,
    }
    emit("JOB|APPROACH|" .. spell)
end

local function acquireTarget()
    local exists = callGlobal("UnitExists")
    if exists and exists("target") then
        return true
    end
    local nearest = callGlobal("TargetNearestEnemy")
    if nearest then
        nearest()
    end
    if exists and exists("target") then
        local nameFn = callGlobal("UnitName")
        local targetName = nameFn and nameFn("target") or "?"
        emit("TARGET|" .. tostring(targetName))
        return true
    end
    return false
end

local function interactBand(index)
    -- CheckInteractDistance bands: 1 inspect, 2 trade, 3 duel,
    -- 4 follow (exact radii are client-defined; STATE lines log
    -- all four so a run calibrates them empirically).
    local check = callGlobal("CheckInteractDistance")
    if not check then
        return nil
    end
    return check("target", index or 1)
end

local function bandsText()
    local out = ""
    for i = 1, 4 do
        out = out .. (interactBand(i) and "1" or "0")
    end
    return out
end

local function hasDebuffTexture(needle)
    local debuff = callGlobal("UnitDebuff")
    if not debuff then
        return false
    end
    for i = 1, 16 do
        local texture = debuff("target", i)
        if not texture then
            return false
        end
        if string.find(texture, needle, 1, true) then
            return true
        end
    end
    return false
end

-- Sensor mode is the supported adaptive path on build 5875:
-- movement/cast/target calls from addon code are blocked or
-- silently ignored, so the host performs those via real key/chat
-- input while this addon only observes and reports state.
local function findActionSlot(spell)
    local _, spellIndex = findSpell(spell)
    local getSpellTex = callGlobal("GetSpellTexture")
    local getActionTex = callGlobal("GetActionTexture")
    if not (spellIndex and getSpellTex and getActionTex) then
        return nil
    end
    local want = getSpellTex(spellIndex, "spell")
    if not want then
        return nil
    end
    for slot = 1, 120 do
        if getActionTex(slot) == want then
            return slot
        end
    end
    return nil
end

local function firstDebuffTexture()
    local debuff = callGlobal("UnitDebuff")
    if not debuff then
        return ""
    end
    local texture = debuff("target", 1)
    if not texture then
        return ""
    end
    local _, _, base = string.find(texture, "([^\\]*)$")
    return base or texture
end

-- Guarded target-identity read for STATE lines. Every call goes
-- through getglobal + pcall, so a missing API on build 5875 (or a
-- no-target call) degrades to "?" instead of erroring the OnUpdate
-- tick. 1/true reads "1", nil/0/false reads "0", anything else
-- (e.g. a UnitReaction standing) reads literally.
local function unitTri(fnName, a, b)
    local fn = callGlobal(fnName)
    if not fn then
        return "?"
    end
    local ok, val = pcall(fn, a, b)
    if not ok then
        return "?"
    end
    if val == 1 or val == true then
        return "1"
    elseif val == nil or val == 0 or val == false then
        return "0"
    end
    return tostring(val)
end

-- Two return values (hp, hpmax) so the STATE line keeps one
-- "=" field per value and the host's "|" split keeps working.
local function targetHp()
    local hpFn, hpMaxFn = callGlobal("UnitHealth"), callGlobal("UnitHealthMax")
    local hp, hpmax = "-1", "-1"
    if hpFn then
        local ok, v = pcall(hpFn, "target")
        if ok and type(v) == "number" then hp = tostring(math.floor(v)) end
    end
    if hpMaxFn then
        local ok, v = pcall(hpMaxFn, "target")
        if ok and type(v) == "number" then hpmax = tostring(math.floor(v)) end
    end
    return hp, hpmax
end

-- Player absolute power values (JEF-261 heal/mana amounts): the
-- STATE line already carries php/pmana percents; absolutes let
-- the host assert amounts without a DB max lookup mid-run.
local function playerAbs()
    local hpFn, hpMaxFn = callGlobal("UnitHealth"), callGlobal("UnitHealthMax")
    local mpFn, mpMaxFn = callGlobal("UnitMana"), callGlobal("UnitManaMax")
    local hp, hpmax, mana, manamax = "-1", "-1", "-1", "-1"
    if hpFn then
        local ok, v = pcall(hpFn, "player")
        if ok and type(v) == "number" then hp = tostring(math.floor(v)) end
    end
    if hpMaxFn then
        local ok, v = pcall(hpMaxFn, "player")
        if ok and type(v) == "number" then hpmax = tostring(math.floor(v)) end
    end
    if mpFn then
        local ok, v = pcall(mpFn, "player")
        if ok and type(v) == "number" then mana = tostring(math.floor(v)) end
    end
    if mpMaxFn then
        local ok, v = pcall(mpMaxFn, "player")
        if ok and type(v) == "number" then manamax = tostring(math.floor(v)) end
    end
    return hp, hpmax, mana, manamax
end

-- Player XP (JEF-261 quest/XP family): guarded, "?" when the 5875
-- client lacks the API or the unit has no XP (max level).
local function playerXp()
    local xpFn, xpMaxFn = callGlobal("UnitXP"), callGlobal("UnitXPMax")
    local xp, xpmax = "?", "?"
    if xpFn then
        local ok, v = pcall(xpFn, "player")
        if ok and type(v) == "number" then xp = tostring(math.floor(v)) end
    end
    if xpMaxFn then
        local ok, v = pcall(xpMaxFn, "player")
        if ok and type(v) == "number" then xpmax = tostring(math.floor(v)) end
    end
    return xp, xpmax
end

-- Player buff texture basenames, comma-joined, max 8 (JEF-261 aura
-- family, self side): buffwatch baselines this and PASSes on any
-- addition, so no texture guess is baked into the sensor.
local function buffsText()
    local buff = callGlobal("UnitBuff")
    if not buff then
        return "?"
    end
    local parts = {}
    for i = 1, 8 do
        local ok, texture = pcall(buff, "player", i)
        if not ok or not texture then
            break
        end
        local _, _, base = string.find(texture, "([^\\]*)$")
        parts[table.getn(parts) + 1] = base or texture
        if table.getn(parts) >= 8 then
            break
        end
    end
    return table.concat(parts, ",")
end

-- Loot window item count (JEF-261 loot family): "?" when the API
-- is missing; 0 with no loot window. Actuation (opening loot)
-- stays manual — no deterministic host path to click a corpse.
local function lootCount()
    local fn = callGlobal("GetNumLootItems")
    if not fn then
        return "?"
    end
    local ok, v = pcall(fn)
    if ok and type(v) == "number" then
        return tostring(math.floor(v))
    end
    return "?"
end

-- Corpse map position (JEF-261 death family): "x,y" or "?" when
-- unknown (no corpse) or the API is missing.
local function corpsePos()
    local fn = callGlobal("GetCorpseMapPosition")
    if not fn then
        return "?"
    end
    local ok, x, y = pcall(fn)
    if ok and type(x) == "number" and type(y) == "number" then
        return string.format("%.3f,%.3f", x, y)
    end
    return "?"
end

local function startSensor(spell, band)
    job = {
        mode = "sensor",
        spell = spell,
        band = band or 1,
        slot = findActionSlot(spell),
        deadline = GetTime() + 90,
        castAt = 0,
        nextState = 0,
    }
    setStatus(0, 0, 0)
    emit(
        "JOB|SENSOR|" .. spell .. "|band=" .. tostring(job.band) ..
        "|slot=" .. tostring(job.slot)
    )
end

-- Loswatch (JEF-291 D13 blocked-LOS family): same arming as the
-- sensor (target held, exact range oracle on the spell's slot)
-- but the terminal is a SILENT window, never damage. The 5875
-- client never surfaces SMSG_CAST_RESULT (the out-of-range
-- Fire Blast runs show zero UI errors), so a wall block has no
-- positive client event: the blocked proof is range proven
-- (sawRange) plus no START plus no damage across the window.
-- A dead click path or buried spawn cannot mint it either —
-- those never arm sawRange — and any START or damage fails
-- fast (unblocked arms below). The timeout mints the blocked
-- PASS only on silence.
local function startLoswatch(spell)
    job = {
        mode = "loswatch",
        spell = spell,
        slot = findActionSlot(spell),
        deadline = GetTime() + 60,
        castAt = 0,
        nextState = 0,
    }
    setStatus(0, 0, 0)
    emit("JOB|LOSWATCH|" .. spell .. "|slot=" .. tostring(job.slot))
end

-- Zonewatch (JEF-291 D15 area-flag family): one-shot dump of the
-- client's resolved zone texts at the arranged spot. No job, no
-- verdict — the host pins the expected zone text post-logout.
-- All calls go through callGlobal + pcall, so a missing API on
-- build 5875 degrades to "?" instead of erroring the handler.
local function dumpZone()
    local zone, sub, mini, rest = "?", "?", "?", "?"
    local zf = callGlobal("GetZoneText")
    if zf then
        local ok, v = pcall(zf)
        if ok and v then zone = tostring(v) end
    end
    local sf = callGlobal("GetSubZoneText")
    if sf then
        local ok, v = pcall(sf)
        if ok and v then sub = tostring(v) end
    end
    local mf = callGlobal("GetMinimapZoneText")
    if mf then
        local ok, v = pcall(mf)
        if ok and v then mini = tostring(v) end
    end
    local rf = callGlobal("GetRestState")
    if rf then
        local ok, v = pcall(rf)
        if ok and v then rest = tostring(v) end
    else
        local ir = callGlobal("IsResting")
        if ir then
            local ok, v = pcall(ir)
            if ok then rest = tostring(v) end
        end
    end
    emit("ZONE|zone=" .. zone .. "|sub=" .. sub .. "|mini=" .. mini .. "|rest=" .. rest)
end

-- Actstate (JEF-291 D40 dead-click oracle): one-shot dump of the
-- action button state for a 1-based action slot — the same
-- facts the stock button art summarizes. No job, no verdict.
-- All calls go through callGlobal + pcall, so a missing API on
-- build 5875 degrades to "?" instead of erroring the handler.
local function dumpActstate(slot)
    slot = tonumber(slot)
    local usable, nomana, rng, cd, cur = "?", "?", "?", "?", "?"
    local hasAction = callGlobal("HasAction")
    if hasAction and slot then
        local ok, v = pcall(hasAction, slot)
        if ok then usable = tostring(v) end
    end
    local isUsable = callGlobal("IsUsableAction")
    if isUsable and slot then
        local ok, u, m = pcall(isUsable, slot)
        if ok then
            usable = tostring(u)
            nomana = tostring(m)
        end
    end
    local inRange = callGlobal("IsActionInRange")
    if inRange and slot then
        local ok, v = pcall(inRange, slot)
        if ok then rng = tostring(v) end
    end
    local getCd = callGlobal("GetActionCooldown")
    if getCd and slot then
        local ok, s, d, e = pcall(getCd, slot)
        if ok then cd = tostring(s) .. "/" .. tostring(d) .. "/" .. tostring(e) end
    end
    local current = callGlobal("IsCurrentAction")
    if current and slot then
        local ok, v = pcall(current, slot)
        if ok then cur = tostring(v) end
    end
    emit("ACTSTATE|slot=" .. tostring(slot) .. "|usable=" .. usable ..
        "|nomana=" .. nomana .. "|range=" .. rng .. "|cd=" .. cd .. "|current=" .. cur)
end

-- Buffwatch (JEF-261 aura family, self side; JEF-272 gates the
-- texture): baselines the player buff list. With an expected
-- texture basename the watcher PASSes only when the gained buffs
-- contain it — a wrong-buff gain is watched past, never passed.
-- Without one it keeps the old any-gain behavior. No target, no
-- range.
local function startBuffwatch(expect)
    local want = expect or ""
    want = string.gsub(want, "^%s*(.-)%s*$", "%1")
    job = {
        mode = "buffwatch",
        spell = "buffwatch",
        deadline = GetTime() + 90,
        castAt = 0,
        nextState = 0,
        baseBuffs = buffsText(),
        expect = want,
    }
    setStatus(0, 0, 0)
    emit("JOB|BUFFWATCH|base=" .. job.baseBuffs .. "|baselen=" .. string.len(job.baseBuffs) .. "|expect=" .. want)
end

-- Manawatch (JEF-261 heal/mana family; JEF-272 asserts
-- cost/channel/gain): regen-baselined mana gain for a channel
-- (Evocation). Phase 1 (8 s, strip black) measures the regen
-- slope with no casts; the strip then goes yellow (host clicks);
-- PASS when mana beats the extrapolated baseline by MANA_RISE
-- (channel gain is hundreds; regen over ~15 s is tens) AND the
-- channel was observed (SPELLCAST_CHANNEL_START, the 5875
-- completion signal for channels per JEF-259 — timed
-- SPELLCAST_START/STOP is never required) AND the channel start
-- shows no cast drain vs READY (Evocation costs nothing; a
-- misclick on a damage spell would read low). Host records the
-- absolute rise post-hoc.
local MANA_RISE = 150
-- Regen-timing slop for the cost anchor (integers per tick).
local MANA_COST_TOL = 5

local function startManawatch()
    local _, _, mana, _ = playerAbs()
    job = {
        mode = "manawatch",
        spell = "manawatch",
        deadline = GetTime() + 120,
        castAt = 0,
        nextState = 0,
        phase = "baseline",
        phaseEnd = GetTime() + 8,
        baseMana = tonumber(mana) or 0,
        baseTime = GetTime(),
        mana0 = tonumber(mana) or 0,
        slope = 0,
        channeled = false,
    }
    setStatus(0, 0, 0)
    emit("JOB|MANAWATCH|base=" .. tostring(job.baseMana))
end

-- Resetwatch (JEF-262 no-relog reset): player-side readiness
-- for the NEXT case without camping out. Reports three facts the
-- host cannot read live any other way: whether the client still
-- thinks an action is in progress (IsCurrentAction on the next
-- spell's slot — the 5875 stuck-cast wedge behind "Another
-- action is in progress" in 225928/004142), the spell's
-- cooldown remainder, and mana percent. Strip red = stuck
-- action, yellow = cooling down or regening, green = ready
-- (action clear, no cooldown, mana at/above RESET_MANA_PCT).
-- One-shot: finish() clears the job so the next case's sensor
-- starts clean. A missing IsCurrentAction degrades to nil —
-- recorded in the READY detail, never gated (the post-logout
-- START/zero-blocked segment check stays the proof then).
local RESET_MANA_PCT = 95

local function cooldownRemain(spellIndex)
    local cdFn = callGlobal("GetSpellCooldown")
    if not (spellIndex and cdFn) then
        return nil
    end
    local ok, start, duration = pcall(cdFn, spellIndex, "spell")
    if not ok or type(start) ~= "number" or type(duration) ~= "number" then
        return nil
    end
    if start == 0 or duration == 0 then
        return 0
    end
    local remain = start + duration - GetTime()
    if remain < 0 then remain = 0 end
    return remain
end

local function actionCurrent(slot)
    local curFn = callGlobal("IsCurrentAction")
    if not (slot and curFn) then
        return nil
    end
    local ok, v = pcall(curFn, slot)
    if not ok then
        return nil
    end
    return (v == 1)
end

local function manaPct()
    local mpFn, mpMaxFn = callGlobal("UnitMana"), callGlobal("UnitManaMax")
    if not (mpFn and mpMaxFn) then
        return nil
    end
    local ok1, mp = pcall(mpFn, "player")
    local ok2, mx = pcall(mpMaxFn, "player")
    if not (ok1 and ok2 and type(mp) == "number" and type(mx) == "number" and mx > 0) then
        return nil
    end
    return math.floor(100 * mp / mx), math.floor(mp), math.floor(mx)
end

-- Release (JEF-262 no-relog reset): addon-context
-- SpellStopCasting + ClearTarget. Run B proved the host Escape
-- does NOT move the stuck 5875 cast bar (bar still shows the
-- previous spell 1 s later, target still held) and
-- IsCurrentAction stays false through the wedge — the stuck
-- flag lives outside everything resetwatch gates on. This is
-- the remaining in-session clearer candidate: if the stuck bar
-- hides after this (compare the escape vs release screenshots)
-- and the next cast STARTs, the reset is reliable. If the
-- slash context blocks these calls (as it does CastSpellByName),
-- the screenshots plus the next cast's zero-START prove it.
local function startRelease()
    local stopFn = callGlobal("SpellStopCasting")
    if stopFn then
        pcall(stopFn)
    end
    local clearFn = callGlobal("ClearTarget")
    if clearFn then
        pcall(clearFn)
    end
    -- Mid-case release (JEF-274 xp-kill): the clear drops the
    -- target, which sensorTick would otherwise read as a
    -- target-gone kill (sensor PASS / xpwatch grace + credit).
    -- Forget the targeting session so only a post-release kill
    -- counts; the host re-targets by name right after. Nil-safe:
    -- between-case resets release with no active job.
    if job then
        job.hadTarget = false
        job.sawBand = false
        job.sawRange = false
    end
    emit("RELEASE|stopcasting=" .. tostring(stopFn ~= nil) ..
        "|cleartarget=" .. tostring(clearFn ~= nil))
end

-- Live-target gate for resetwatch (JEF-262 kill transition):
-- the previous case may have KILLED the dummy (gone-after-band),
-- and the next kill-blow case cannot Tab onto the respawn
-- (no_tab) while a single pre-loop /target can miss a
-- mid-respawn window. A corpse shares the name but is never
-- ready (dead targets fail casts server-side).
local function resetTargetLive()
    local exists = callGlobal("UnitExists")
    if not exists then
        return nil
    end
    local okT, has = pcall(exists, "target")
    if not okT or not has then
        return nil
    end
    local deadFn = callGlobal("UnitIsDead")
    if deadFn then
        local okD, isDead = pcall(deadFn, "target")
        if okD and isDead then
            return nil
        end
    end
    local inRange = callGlobal("IsActionInRange")
    if job.slot and inRange then
        local okR, r = pcall(inRange, job.slot)
        if okR and r == 1 then
            return true
        end
    end
    if interactBand(job.band or 1) then
        return true
    end
    return nil
end

local function startResetwatch(spell, waitTarget)
    -- Resolve the slot once up front: findSpell emits a SPELL|
    -- line per call, so per-tick resolution would flood the
    -- 300-line SavedVariables cap and evict earlier segments.
    local slot = findActionSlot(spell)
    local _, spellIndex = findSpell(spell)
    job = {
        mode = "resetwatch",
        spell = spell,
        slot = slot,
        spellIndex = spellIndex,
        band = 1,
        waitTarget = waitTarget,
        deadline = GetTime() + 180,
        castAt = 0,
        nextState = 0,
    }
    setStatus(0, 0, 0)
    emit("JOB|RESETWATCH|" .. spell .. "|slot=" .. tostring(slot) ..
        "|waittarget=" .. tostring(waitTarget))
end

local function resetwatchTick()
    local current = actionCurrent(job.slot)
    local cd = cooldownRemain(job.spellIndex)
    local pct, mana, manamax = manaPct()
    local stuck = (current == true)
    local cooling = (cd ~= nil) and cd > 0
    local lowmana = (pct ~= nil) and pct < RESET_MANA_PCT
    local tname = targetName()
    local liveTarget = true
    if job.waitTarget then
        liveTarget = resetTargetLive()
    end
    if not stuck and not cooling and not lowmana and liveTarget then
        finish(true, "resetwatch|ready|spell=" .. job.spell ..
            "|slot=" .. tostring(job.slot) ..
            "|current=" .. tostring(current) ..
            "|cd=" .. tostring(cd) ..
            "|mana=" .. tostring(mana) .. "/" .. tostring(manamax) ..
            "|target=" .. tostring(tname))
        return
    end
    if stuck then
        setStatus(1, 0, 0)
    else
        setStatus(1, 1, 0)
    end
    if GetTime() >= job.nextState then
        job.nextState = GetTime() + 5
        emit("RESETSTATE|spell=" .. job.spell ..
            "|slot=" .. tostring(job.slot) ..
            "|current=" .. tostring(current) ..
            "|cd=" .. tostring(cd) ..
            "|pmana=" .. tostring(pct) ..
            "|target=" .. tostring(tname))
    end
end

-- Xpwatch (JEF-261 quest/XP family): sensor strip/range
-- behavior with the damage terminals removed — PASS only on a
-- UnitXP rise (kill XP). A kill that clears the target starts a
-- 15 s grace window instead of the target-gone verdict, so a
-- slightly late XP update still lands.
local function startXpwatch(spell, band)
    local xp, _ = playerXp()
    job = {
        mode = "xpwatch",
        spell = spell,
        band = band or 1,
        slot = findActionSlot(spell),
        deadline = GetTime() + 120,
        castAt = 0,
        nextState = 0,
        baseXp = tonumber(xp) or 0,
        graceUntil = 0,
    }
    setStatus(0, 0, 0)
    emit(
        "JOB|XPWATCH|" .. spell .. "|band=" .. tostring(job.band) ..
        "|slot=" .. tostring(job.slot) ..
        "|basexp=" .. tostring(job.baseXp)
    )
end

-- Deathwatch (JEF-261 corpse/ghost family): no target. Strip
-- black while alive, red while dead, green PASS on ghost
-- (released). CORPSE| carries the client corpse position for
-- the host's SQL cross-check. Immediate PASS when started
-- already a ghost (relog-as-ghost proof).
local function startDeathwatch()
    job = {
        mode = "deathwatch",
        spell = "deathwatch",
        deadline = GetTime() + 180,
        castAt = 0,
        nextState = 0,
    }
    setStatus(0, 0, 0)
    emit("JOB|DEATHWATCH|cpos=" .. corpsePos())
    if unitTri("UnitIsGhost", "player") == "1" then
        finish(true, "deathwatch|already-ghost|cpos=" .. corpsePos())
    end
end

-- Gearwatch (JEF-275 player-systems family): equipment-change
-- watcher. Baselines GetInventoryItemLink("player", slot) plus
-- UnitHealthMax/UnitManaMax and PASSes only when the watched
-- slot's link changes to a non-nil value (the arrange leaves
-- the slot empty, so a change is an equip). With an expected
-- item id the PASS needs now == expect; any other gain is
-- watched past, never passed (buffwatch JEF-272 rule). The
-- hpmax/manamanax before>after ride the PASS detail as the
-- stat-effect evidence; the host asserts the rise. Slot ids are
-- the 1.12 Lua equipment ids (finger1 = 11 = server slot 10).
-- No target, no range, no actuation — the host equips through
-- real input (/script UseContainerItem typed at the chat box).
local function gearLink(slot)
    local fn = callGlobal("GetInventoryItemLink")
    if not fn then
        return "?"
    end
    local ok, link = pcall(fn, "player", slot)
    if not ok or not link then
        return ""
    end
    local _, _, id = string.find(tostring(link), "Hitem:(%d+)")
    return id or tostring(link)
end

local function startGearwatch(slot, expectId)
    slot = tonumber(slot) or 0
    local _, hpmax, _, manamax = playerAbs()
    job = {
        mode = "gearwatch",
        spell = "gearwatch",
        deadline = GetTime() + 90,
        castAt = 0,
        nextState = 0,
        slot = slot,
        expect = tostring(expectId or ""),
        baseLink = gearLink(slot),
        baseHpmax = tonumber(hpmax) or 0,
        baseManamax = tonumber(manamax) or 0,
    }
    setStatus(0, 0, 0)
    emit("JOB|GEARWATCH|slot=" .. tostring(slot) ..
        "|base=" .. job.baseLink ..
        "|hpmax=" .. tostring(job.baseHpmax) ..
        "|expect=" .. job.expect)
    if job.baseLink == "?" then
        finish(false, "gearwatch|no-link-api|slot=" .. tostring(slot))
    end
end

local function gearwatchTick()
    local now = gearLink(job.slot)
    -- A change to (or from) empty is meaningless: baseline ""
    -- vs tick "" must keep watching, never pass (buffwatch
    -- 022710 vacuity rule).
    if now ~= "" and now ~= job.baseLink then
        if job.expect == "" or now == job.expect then
            local _, hpmax, _, manamax = playerAbs()
            finish(true, "gearwatch|equip|slot=" .. tostring(job.slot) ..
                "|base=" .. job.baseLink .. "|now=" .. now ..
                "|expect=" .. job.expect .. "|matched=1" ..
                "|hpmax=" .. tostring(job.baseHpmax) .. ">" .. tostring(hpmax) ..
                "|manamax=" .. tostring(job.baseManamax) .. ">" .. tostring(manamax))
            return
        end
    end
    setStatus(0, 0, 0)
    if GetTime() >= job.nextState then
        job.nextState = GetTime() + 2
        local _, hpmax, _, manamax = playerAbs()
        emit("GEAR|slot=" .. tostring(job.slot) .. "|link=" .. now ..
            "|hpmax=" .. tostring(hpmax) .. "|manamax=" .. tostring(manamax))
    end
end

-- Bagscan/gearprobe (JEF-275 attempt-2 diagnostics): one-shot,
-- read-only. bagscan dumps every container slot link id so the
-- host can ground-truth the Lua<->server slot mapping
-- post-logout; gearprobe reports whether the equip sensor APIs
-- are callable from addon context (a blocked
-- GetInventoryItemLink reads "" and pops the blocked-action
-- dialog — attempt 1 ended link-empty with exactly that popup).
local function bagLink(bag, slot)
    local fn = callGlobal("GetContainerItemLink")
    if not fn then
        return "?"
    end
    local ok, link = pcall(fn, bag, slot)
    if not ok or not link then
        return ""
    end
    local _, _, id = string.find(tostring(link), "Hitem:(%d+)")
    return id or tostring(link)
end

local function dumpBagscan()
    local nFn = callGlobal("GetContainerNumSlots")
    for bag = 0, 4 do
        local n = 0
        if nFn then
            local ok, v = pcall(nFn, bag)
            if ok and type(v) == "number" then
                n = math.floor(v)
            end
        end
        if n > 20 then
            n = 20
        end
        for slot = 1, n do
            emit("BAGSCAN|bag=" .. bag .. "|slot=" .. slot .. "|id=" .. bagLink(bag, slot))
        end
    end
    emit("BAGSCAN|DONE")
end

local function dumpGearprobe(slot)
    slot = tonumber(slot) or 0
    local linkFn = callGlobal("GetInventoryItemLink")
    local got = "?"
    if linkFn then
        local ok, link = pcall(linkFn, "player", slot)
        if ok then
            got = link and tostring(link) or "nil-ok"
        else
            got = "ERR:" .. tostring(link)
        end
    end
    emit("GEARPROBE|slot=" .. tostring(slot) ..
        "|linkfn=" .. type(linkFn) ..
        "|link=" .. tostring(got) ..
        "|usefn=" .. type(callGlobal("UseContainerItem")))
end

-- Questlog dump (JEF-261 quest family, unrun: no questgiver in
-- safe arrange range): one-shot QUEST| lines for the host to
-- record post-logout. No job, no verdict.
local function dumpQuestlog()
    local countFn = callGlobal("GetNumQuestLogEntries")
    local titleFn = callGlobal("GetQuestLogTitle")
    if not countFn or not titleFn then
        emit("QUEST|unavailable")
        return
    end
    local ok, n = pcall(countFn)
    if not ok or type(n) ~= "number" then
        emit("QUEST|unavailable")
        return
    end
    emit("QUEST|count=" .. tostring(math.floor(n)))
    for i = 1, math.floor(n) do
        local okT, title, level = pcall(titleFn, i)
        if okT and title then
            emit("QUEST|" .. i .. "|" .. tostring(title) .. "|lvl=" .. tostring(level))
            local lbFn = callGlobal("GetQuestLogLeaderBoard")
            if lbFn then
                for j = 1, 8 do
                    local okL, text = pcall(lbFn, j, i)
                    if not okL or not text then
                        break
                    end
                    emit("QUEST|" .. i .. "." .. j .. "|" .. tostring(text))
                end
            end
        end
    end
end

-- Xpwatch shares the sensor strip/range behavior but PASSes
-- only on a UnitXP rise tied to kill credit (JEF-272): the rise
-- needs a target that cleared after interact evidence (the
-- grace-window branch below records the credit). A rise with no
-- credit (rest tick, quest grant) is recorded, never passed.
local function xpRise()
    local xp, _ = playerXp()
    local cur = tonumber(xp)
    if not cur then
        return false
    end
    return cur > (job.baseXp or 0)
end

local function sensorTick()
    -- Missing XP API fails fast (NOT-sensable verdict path).
    if job.mode == "xpwatch" and not callGlobal("UnitXP") then
        finish(false, "xpwatch|no-xp-api")
        return
    end
    if job.mode == "xpwatch" and xpRise() then
        if job.killCredit then
            finish(true, "xpwatch|xp-rise|base=" .. tostring(job.baseXp) .. "|kill=true")
            return
        end
        -- Rise with no kill credit: log once, keep watching.
        if not job.noCreditLogged then
            job.noCreditLogged = true
            emit("XPWATCH|RISE-NOCREDIT|base=" .. tostring(job.baseXp))
        end
    end
    local exists = callGlobal("UnitExists")
    local hasTarget = exists and exists("target")
    if hasTarget then
        job.hadTarget = true
        if interactBand() then
            job.sawBand = true
        end
    end
    local actionRange = nil
    if hasTarget and job.slot then
        local inRange = callGlobal("IsActionInRange")
        if inRange then
            actionRange = inRange(job.slot)
        end
    end
    job.actionRange = actionRange
    -- A one-shot kill can clear the target between ticks
    -- before a health drop is observable (JEF-260: pyroblast
    -- one-shots the 100-HP dummy while UnitHealth reads 100
    -- and UnitIsDead stays false on the destroyed unit, and
    -- Tab re-acquires a wanderer within ~50 ms). Either
    -- interact evidence counts: a band seen (sawBand) or the
    -- exact range oracle (sawRange) — band 1 never holds at
    -- mage arrange geometry, so range is the only witness
    -- there. Only evaluates on target loss; cases whose
    -- target never clears are unaffected.
    if hasTarget then
        if actionRange == 1 then
            job.sawRange = true
        end
    elseif job.hadTarget and (job.sawBand or job.sawRange) then
        if job.mode == "sensor" then
            finish(true, "sensor|" .. job.spell .. "|target-gone-after-band")
            return
        end
        -- Loswatch: Fire Blast cannot one-shot the 100-HP
        -- dummy, so a clearing target means the fixture moved
        -- under us — fail, never pass.
        if job.mode == "loswatch" then
            finish(false, "loswatch|target-cleared|spell=" .. tostring(job.spell))
            return
        end
        -- Xpwatch: a clearing kill starts the XP grace window
        -- instead of passing — the verdict needs the XP rise —
        -- and records the kill credit the rise must tie to.
        if job.mode == "xpwatch" and job.graceUntil == 0 then
            job.graceUntil = GetTime() + 15
            job.killCredit = true
            emit("XPWATCH|GRACE")
        end
    end
    if not hasTarget then
        setStatus(0, 0, 0)
    elseif actionRange ~= nil then
        -- Exact spell-range oracle from the action bar slot.
        if actionRange == 1 then
            setStatus(1, 1, 0)
        else
            setStatus(1, 0, 0)
        end
    elseif interactBand(job.band) then
        setStatus(1, 1, 0)
    else
        setStatus(1, 0, 0)
    end
    -- Loswatch unblocked arms (JEF-291 D13): any START or any
    -- damage means the wall did NOT block — fail fast with
    -- the evidence. The silent-window PASS can only mint on
    -- the timeout below.
    if job.mode == "loswatch" and job.sawStart then
        finish(false, "loswatch|unblocked-start|spell=" .. tostring(job.spell) ..
            "|target=" .. targetName())
        return
    end
    -- Damage terminals belong to sensor mode only: xpwatch
    -- must not pass on a health drop or a clearing kill without
    -- the XP rise (checked above).
    if job.mode == "sensor" and hasTarget and hasDebuffTexture("Ability_Warrior_Charge") then
        finish(true, "sensor|" .. job.spell .. "|charge-debuff")
        return
    end
    -- Instant abilities may not fire SPELLCAST_* in 1.12, so a
    -- target health drop is an independent success signal.
    if (job.mode == "sensor" or job.mode == "loswatch") and hasTarget then
        local healthFn = callGlobal("UnitHealth")
        local deadFn = callGlobal("UnitIsDead")
        local health = healthFn and healthFn("target") or nil
        if health and not job.baseHealth then
            job.baseHealth = health
        end
        if (deadFn and deadFn("target"))
            or (health and job.baseHealth and health < job.baseHealth) then
            if job.mode == "loswatch" then
                job.sawDamage = true
                finish(false, "loswatch|unblocked-damage|spell=" .. tostring(job.spell) ..
                    "|target=" .. targetName())
                return
            end
            finish(true, "sensor|" .. job.spell .. "|target-health-drop")
            return
        end
    end
    if GetTime() >= job.nextState then
        job.nextState = GetTime() + 1
        local hpFn, hpMaxFn = callGlobal("UnitHealth"), callGlobal("UnitHealthMax")
        local mpFn, mpMaxFn = callGlobal("UnitMana"), callGlobal("UnitManaMax")
        local hp = hpFn and hpMaxFn and hpMaxFn("player") and
            math.floor(100 * hpFn("player") / hpMaxFn("player")) or -1
        local mp = mpFn and mpMaxFn and mpMaxFn("player") and
            math.floor(100 * mpFn("player") / mpMaxFn("player")) or -1
        -- Target identity (JEF-257): level, dead/corpse, attackable,
        -- reaction standing, and absolute health — every call
        -- guarded, so the 5875 client itself is the oracle for
        -- which of these exist and what they return.
        local thp, thpmax = targetHp()
        -- JEF-261 family fields (all additive; the host parses
        -- "=" fields by name, so old rows still parse): player
        -- absolutes (heal/mana amounts), XP (quest/XP family),
        -- player buffs (aura self side), loot count, corpse
        -- position + player dead/ghost (death family).
        local pahp, pahpmax, pamana, pamanamax = playerAbs()
        local pxp, pxpmax = playerXp()
        emit(
            "STATE|sensor|target=" .. targetName() ..
            "|bands=" .. bandsText() ..
            "|arange=" .. tostring(job.actionRange) ..
            "|php=" .. hp .. "|pmana=" .. mp ..
            "|hp=" .. pahp .. "|hpmax=" .. pahpmax ..
            "|mana=" .. pamana .. "|manamax=" .. pamanamax ..
            "|xp=" .. pxp .. "|xpmax=" .. pxpmax ..
            "|tlvl=" .. unitTri("UnitLevel", "target") ..
            "|dead=" .. unitTri("UnitIsDead", "target") ..
            "|corpse=" .. unitTri("UnitIsCorpse", "target") ..
            "|pdead=" .. unitTri("UnitIsDead", "player") ..
            "|pghost=" .. unitTri("UnitIsGhost", "player") ..
            "|attack=" .. unitTri("UnitCanAttack", "player", "target") ..
            "|react=" .. unitTri("UnitReaction", "target", "player") ..
            "|thp=" .. thp .. "|thpmax=" .. thpmax ..
            "|debuff=" .. firstDebuffTexture() ..
            "|buffs=" .. buffsText() ..
            "|loot=" .. lootCount() ..
            "|cpos=" .. corpsePos() ..
            "|map=" .. mapPosText()
        )
    end
end

local function buffwatchTick()
    local now = buffsText()
    -- A gain to (or from) empty is meaningless: baseline "" vs
    -- tick "" must keep watching, never pass (run 022710 passed
    -- 0.09 s after start with base= and now= both empty).
    if now ~= "" and now ~= job.baseBuffs then
        if not job.expect or job.expect == "" then
            finish(true, "buffwatch|gain|base=" .. job.baseBuffs .. "|now=" .. now)
            return
        end
        -- Expected texture set (JEF-272): the gained buffs must
        -- contain it. Any other gain is watched past, never
        -- passed — the PASS detail names the match.
        if string.find(now, job.expect, 1, true) then
            finish(true, "buffwatch|gain|base=" .. job.baseBuffs .. "|now=" .. now .. "|expect=" .. job.expect .. "|matched=1")
            return
        end
    end
    setStatus(0, 0, 0)
    if GetTime() >= job.nextState then
        job.nextState = GetTime() + 2
        emit("BUFFS|now=" .. now .. "|len=" .. string.len(now))
    end
end

local function manawatchTick()
    local _, _, mana, _ = playerAbs()
    local cur = tonumber(mana) or 0
    if job.phase == "baseline" then
        setStatus(0, 0, 0)
        if GetTime() >= job.phaseEnd then
            local dt = GetTime() - job.baseTime
            if dt > 0 then
                job.slope = (cur - job.baseMana) / dt
            end
            job.mana0 = cur
            job.readyAt = GetTime()
            job.phase = "ready"
            emit("MANAWATCH|READY|slope=" .. tostring(job.slope))
        end
        return
    end
    setStatus(1, 1, 0)
    local expected = job.mana0 + job.slope * (GetTime() - job.readyAt)
    -- Cost anchor: regen only rises, so channel-start mana at
    -- MANA_COST_TOL under READY means the click spent mana
    -- (wrong spell) — never a pass.
    local costOk = (job.chanMana or 0) + MANA_COST_TOL >= (job.mana0 or 0)
    if cur >= expected + MANA_RISE and job.channeled and costOk then
        finish(true, "manawatch|rise=" .. tostring(cur - job.mana0) ..
            "|channeled=true|costok=true")
        return
    end
    -- Bounded evidence for a timeout: gain/channel/cost facts
    -- every 5 s (SavedVariables caps at 300 lines; a 120 s run
    -- emits at most 24).
    if GetTime() >= (job.manaNext or 0) then
        job.manaNext = GetTime() + 5
        emit("MANA|cur=" .. tostring(cur) .. "|channeled=" .. tostring(job.channeled == true) ..
            "|costok=" .. tostring(costOk) .. "|rise=" .. tostring(cur - (job.mana0 or 0)))
    end
end

local function deathwatchTick()
    -- Missing ghost API fails fast (NOT-sensable verdict path).
    if not callGlobal("UnitIsGhost") then
        finish(false, "deathwatch|no-ghost-api")
        return
    end
    local dead = unitTri("UnitIsDead", "player")
    local ghost = unitTri("UnitIsGhost", "player")
    if ghost == "1" then
        emit("CORPSE|cpos=" .. corpsePos())
        finish(true, "deathwatch|ghost|cpos=" .. corpsePos())
        return
    end
    -- Pull discrimination (JEF-272): track the arranged
    -- victim's HP while targeted. A timeout with no HP drop is
    -- a miss (aim/coordinate); a drop with no retaliation death
    -- is mob AI, not aim. Re-baselines on target switch.
    local exists = callGlobal("UnitExists")
    if exists and exists("target") then
        local thp = targetHp()
        local tname = targetName()
        if thp ~= "-1" and (not job.baseThp or tname ~= (job.victim or "")) then
            job.victim = tname
            job.baseThp = tonumber(thp)
        elseif thp ~= "-1" and job.baseThp and tonumber(thp) < job.baseThp then
            job.pullHit = true
        end
    end
    if dead == "1" then
        setStatus(1, 0, 0)
    else
        setStatus(0, 0, 0)
    end
    if GetTime() >= job.nextState then
        job.nextState = GetTime() + 1
        local thp = targetHp()
        emit(
            "STATE|death|pdead=" .. dead .. "|pghost=" .. ghost ..
            "|cpos=" .. corpsePos() .. "|map=" .. mapPosText() ..
            "|target=" .. targetName() .. "|thp=" .. thp ..
            "|pullhit=" .. tostring(job.pullHit == true)
        )
    end
    -- Beat the generic timeout by one tick so the
    -- discriminating facts land in the RESULT detail instead of
    -- a bare mode|spell|timeout.
    if job.deadline - GetTime() < 0.15 then
        finish(false, "deathwatch|timeout|pullhit=" .. tostring(job.pullHit == true) ..
            "|pdead=" .. dead .. "|victim=" .. tostring(job.victim or ""))
        return
    end
end

local function approachTick()
    if job.phase == "acquire" then
        if GetTime() < job.nextAcquire then
            return
        end
        job.nextAcquire = GetTime() + 1
        if acquireTarget() then
            job.phase = "close"
        end
        return
    end
    if job.phase == "close" then
        local exists = callGlobal("UnitExists")
        if not (exists and exists("target")) then
            job.phase = "acquire"
            return
        end
        if GetTime() >= job.nextState then
            job.nextState = GetTime() + 1
            emit(
                "STATE|target=" .. targetName() ..
                "|band=" .. tostring(interactBand()) ..
                "|map=" .. mapPosText()
            )
        end
        if interactBand() then
            if GetTime() >= job.nextCastTry then
                job.nextCastTry = GetTime() + 0.7
                local ok, detail = castByName(job.spell)
                if not ok then
                    finish(false, "approach|" .. job.spell .. "|" .. detail)
                    return
                end
                job.castAt = GetTime()
            end
            return
        end
        if not job.moving then
            local fwd = callGlobal("MoveForwardStart")
            if not fwd then
                finish(false, "approach|no-MoveForwardStart")
                return
            end
            fwd()
            job.moving = true
            emit("MOVE|FORWARD-START")
        end
    end
end

frame:RegisterEvent("SPELLCAST_START")
frame:RegisterEvent("SPELLCAST_STOP")
frame:RegisterEvent("SPELLCAST_FAILED")
frame:RegisterEvent("SPELLCAST_INTERRUPTED")
frame:RegisterEvent("SPELLCAST_CHANNEL_START")
frame:RegisterEvent("SPELLCAST_CHANNEL_STOP")
frame:RegisterEvent("SPELLCAST_CHANNEL_UPDATE")
frame:RegisterEvent("UI_ERROR_MESSAGE")
frame:RegisterEvent("PLAYER_TARGET_CHANGED")
frame:RegisterEvent("PLAYER_DEAD")
frame:RegisterEvent("PLAYER_ALIVE")
frame:RegisterEvent("PLAYER_UNGHOST")
frame:RegisterEvent("QUEST_LOG_UPDATE")
frame:RegisterEvent("LOOT_OPENED")
frame:RegisterEvent("LOOT_CLOSED")
frame:RegisterEvent("UNIT_AURA")

frame:SetScript("OnEvent", function()
    local ev = event
    if ev == "SPELLCAST_START" or ev == "SPELLCAST_STOP"
        or ev == "SPELLCAST_FAILED" or ev == "SPELLCAST_INTERRUPTED"
        or ev == "SPELLCAST_CHANNEL_START" or ev == "SPELLCAST_CHANNEL_STOP"
        or ev == "SPELLCAST_CHANNEL_UPDATE" then
        emit("EVENT|" .. ev .. "|" .. tostring(arg1 or ""))
        if job and ev == "SPELLCAST_START" then
            job.castAt = GetTime()
            -- Loswatch unblocked arm (JEF-291 D13): any START
            -- fails the blocked proof — the sensorTick arm
            -- below re-checks every tick as backstop.
            if job.mode == "loswatch" then
                job.sawStart = true
            end
        end
        -- Channel flag + cost anchor for manawatch (Evocation):
        -- the PASS needs both, so both are captured here.
        if job and ev == "SPELLCAST_CHANNEL_START" then
            job.channeled = true
            local _, _, chanMana = playerAbs()
            job.chanMana = tonumber(chanMana)
        end
        if job and job.castAt and job.castAt > 0 then
            -- JEF-274: the generic STOP completion belongs to
            -- sensor (damage) mode only — the watcher families
            -- (xpwatch, buffwatch, manawatch, deathwatch,
            -- gearwatch) carry
            -- their own verdicts, and a stray STOP must not pass
            -- them. Run 115029 passed xpwatch vacuously on a
            -- mid-kill STOP with no XP rise (Frostbolt fires STOP
            -- on 5875; the release summons one too).
            if ev == "SPELLCAST_STOP" and job.mode == "sensor" then
                finish(true, "sensor|" .. job.spell)
            elseif ev == "SPELLCAST_FAILED" and job.mode == "castself" then
                finish(false, "castself|" .. job.spell .. "|spellcast-failed")
            end
        end
    elseif ev == "UI_ERROR_MESSAGE" then
        emit("EVENT|UI_ERROR|" .. tostring(arg1 or ""))
        if job and job.mode == "castself" and job.castAt and job.castAt > 0 then
            finish(false, "castself|" .. job.spell .. "|" .. tostring(arg1 or "ui-error"))
        end
        -- JEF-291 D13, opportunistic only: some clients render
        -- SMSG_CAST_RESULT as a UI error, but build 5875 does
        -- NOT (out-of-range runs show zero UI errors) — the
        -- timeout verdict below is the real blocked proof on
        -- this build. Kept so a surfacing client fast-passes
        -- instead of waiting out the window.
        if job and job.mode == "loswatch" and job.sawRange then
            local msg = string.lower(tostring(arg1 or ""))
            if string.find(msg, "line of sight", 1, true) then
                finish(true, "loswatch|los-blocked|spell=" .. tostring(job.spell) ..
                    "|target=" .. targetName() .. "|error=" .. tostring(arg1 or ""))
            end
        end
    elseif ev == "PLAYER_TARGET_CHANGED" then
        local nameFn = callGlobal("UnitName")
        emit("EVENT|TARGET|" .. tostring(nameFn and nameFn("target") or ""))
    elseif ev == "PLAYER_DEAD" or ev == "PLAYER_ALIVE"
        or ev == "PLAYER_UNGHOST" or ev == "QUEST_LOG_UPDATE"
        or ev == "LOOT_OPENED" or ev == "LOOT_CLOSED" then
        emit("EVENT|" .. ev)
    elseif ev == "UNIT_AURA" then
        -- UNIT_AURA fires constantly; only the buff watcher
        -- records it (SavedVariables caps at 300 lines).
        if job and job.mode == "buffwatch" then
            emit("EVENT|UNIT_AURA|" .. tostring(arg1 or ""))
        end
    end
end)

frame:SetScript("OnUpdate", function()
    if not job then
        return
    end
    tickAcc = tickAcc + arg1
    if tickAcc < 0.1 then
        return
    end
    tickAcc = 0
    if job.mode == "move" and GetTime() >= job.finishAt then
        emit("MOVETEST|AFTER|" .. mapPosText())
        finish(true, "move|2s")
        return
    end
    if GetTime() > job.deadline then
        -- Loswatch silent-window verdict (JEF-291 D13): range
        -- proven plus no START plus no damage across the whole
        -- window is the blocked proof — the 5875 client offers
        -- no positive block event. Anything else fails loud.
        if job.mode == "loswatch" then
            if job.sawRange and not job.sawStart and not job.sawDamage then
                finish(true, "loswatch|blocked|spell=" .. tostring(job.spell) ..
                    "|target=" .. targetName())
            else
                finish(false, "loswatch|silent-window-broken|spell=" .. tostring(job.spell) ..
                    "|sawRange=" .. tostring(job.sawRange) ..
                    "|sawStart=" .. tostring(job.sawStart) ..
                    "|sawDamage=" .. tostring(job.sawDamage))
            end
            return
        end
        finish(false, (job.mode or "?") .. "|" .. (job.spell or "") .. "|timeout")
        return
    end
    if job.mode == "approach" then
        approachTick()
    elseif job.mode == "resetwatch" then
        resetwatchTick()
    elseif job.mode == "sensor" or job.mode == "xpwatch" or job.mode == "loswatch" then
        sensorTick()
    elseif job.mode == "buffwatch" then
        buffwatchTick()
    elseif job.mode == "gearwatch" then
        gearwatchTick()
    elseif job.mode == "manawatch" then
        manawatchTick()
    elseif job.mode == "deathwatch" then
        deathwatchTick()
    end
end)

SLASH_RIGPILOT1 = "/rig"
SlashCmdList["RIGPILOT"] = function(msg)
    local text = msg or ""
    local _, _, cmd, rest = string.find(text, "^%s*(%S+)%s*(.-)%s*$")
    cmd = cmd and string.lower(cmd) or ""
    rest = rest or ""
    emit("CMD|" .. cmd .. "|" .. rest)
    if cmd == "probe" then
        probe()
    elseif cmd == "chatlog" then
        forceChatLog()
    elseif cmd == "target" then
        testTarget()
    elseif cmd == "move" then
        testMove()
    elseif cmd == "sensor" and rest ~= "" then
        local _, _, spell, band = string.find(rest, "^(.-)%s+(%d)$")
        if spell then
            startSensor(spell, tonumber(band))
        else
            startSensor(rest)
        end
    elseif cmd == "loswatch" and rest ~= "" then
        startLoswatch(rest)
    elseif cmd == "zonewatch" then
        dumpZone()
    elseif cmd == "actstate" and rest ~= "" then
        local _, _, slot = string.find(rest, "^(%d+)")
        if slot then
            dumpActstate(slot)
        end
    elseif cmd == "resetwatch" and rest ~= "" then
        local spell = string.gsub(rest, "%s+target$", "")
        if spell ~= rest then
            startResetwatch(spell, true)
        else
            startResetwatch(rest, false)
        end
    elseif cmd == "release" then
        startRelease()
    elseif cmd == "buffwatch" then
        startBuffwatch(rest)
    elseif cmd == "manawatch" then
        startManawatch()
    elseif cmd == "xpwatch" and rest ~= "" then
        local _, _, spell, band = string.find(rest, "^(.-)%s+(%d)$")
        if spell then
            startXpwatch(spell, tonumber(band))
        else
            startXpwatch(rest)
        end
    elseif cmd == "deathwatch" then
        startDeathwatch()
    elseif cmd == "gearwatch" and rest ~= "" then
        local _, _, slot, expectId = string.find(rest, "^(%d+)%s*(%d*)$")
        if slot then
            startGearwatch(slot, expectId)
        end
    elseif cmd == "bagscan" then
        dumpBagscan()
    elseif cmd == "gearprobe" and rest ~= "" then
        local _, _, slot = string.find(rest, "^(%d+)")
        if slot then
            dumpGearprobe(slot)
        end
    elseif cmd == "questlog" then
        dumpQuestlog()
    elseif cmd == "castself" and rest ~= "" then
        startCastSelf(rest)
    elseif cmd == "approach" and rest ~= "" then
        startApproach(rest)
    elseif cmd == "stop" then
        -- Optional reason (spawn-ground gate): bare /rig stop
        -- keeps the historical stop|manual detail.
        local reason = string.gsub(rest, "[%s|]", "-")
        if reason ~= "" then
            finish(false, "stop|" .. reason)
        else
            finish(false, "stop|manual")
        end
    elseif cmd == "dump" then
        if RigPilotDB.lines then
            for i = 1, table.getn(RigPilotDB.lines) do
                DEFAULT_CHAT_FRAME:AddMessage(RigPilotDB.lines[i])
            end
        end
        DEFAULT_CHAT_FRAME:AddMessage("RIG|LAST|" .. tostring(RigPilotDB.lastResult or ""))
    else
        DEFAULT_CHAT_FRAME:AddMessage("RigPilot: /rig probe|castself <spell>|approach <spell>|stop|dump")
    end
end
