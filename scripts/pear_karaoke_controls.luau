-- Pear Karaoke controller shortcut. The HUD and radio remain separate plugins.
local UI = require("ui_kit")
local Draw = require("ui_kit_draw")
local Look = require("ui_kit_look")

local stored = vise.storage.get("enabled")
local enabled = stored ~= false
local wheel = false
local radio_wheel_visible = false
local wheel_seen_seconds = 1
local publish_seconds = 0
local alpha = 0
local update_version = 0

local function publish_enabled()
    vise.events.emit("pear_karaoke:enabled", enabled)
end

publish_enabled()

vise.events.on("pear_karaoke:wheel", function(p)
    if type(p) == "table" then
        wheel = p.open == true
        update_version = tonumber(p.update) or 0
    elseif type(p) == "string" then
        wheel = string.find(p, '"open":true', 1, true) ~= nil
        update_version = tonumber(string.match(p, '"update":(%d+)')) or 0
    end
    wheel_seen_seconds = 0
end)

-- Match RadioVolume's heavy game font, dark outline and small button icon.
local LABEL_CAP = 17
local LABEL_TOP = 398
local ROW_MID = 438
local ICON_H = 22

UI.hud(function(dt: number)
    if radio_wheel_visible then
        alpha = math.min(1, alpha + dt / 0.15)
    else
        alpha = if wheel then 0 else math.max(0, alpha - dt / 0.20)
    end
    if alpha <= 0 then return end

    local cx = Draw.width() / 2
    local label = if enabled then "KARAOKE ON" else "KARAOKE OFF"
    local size = Draw.cap_size(LABEL_CAP, "heavy")
    local o = Look.hints.outline * LABEL_CAP / Look.hints.cap
    local tr = Look.hints.tracking
    local oc = Look.colors.outline
    local edge = { oc[1], oc[2], oc[3], (oc[4] or 1) * alpha }
    for _, d in ipairs({ { -o, -o }, { o, -o }, { -o, o }, { o, o },
        { 0, -o }, { 0, o }, { -o, 0 }, { o, 0 } }) do
        Draw.text(label, cx + d[1], LABEL_TOP + d[2], { size = size, face = "heavy",
            color = edge, align = "center", capline = true, tracking = tr })
    end
    Draw.text(label, cx, LABEL_TOP, { size = size, face = "heavy",
        color = { 255, 255, 255, alpha }, align = "center", capline = true, tracking = tr })

    local icon_x = cx - 54
    Draw.icon("btn_menu", icon_x, ROW_MID - ICON_H / 2, ICON_H, ICON_H,
        { 255, 255, 255, alpha })
    Draw.text("TOGGLE", icon_x + ICON_H + 10, ROW_MID - 8, {
        size = Draw.cap_size(15, "heavy"), face = "heavy", color = { 255, 255, 255, alpha },
        align = "left", capline = true, tracking = tr })

    if update_version > 0 then
        local major = math.floor(update_version / 10000)
        local minor = math.floor(update_version / 100) % 100
        local patch = update_version % 100
        local notice = "PEAR KARAOKE v" .. tostring(major) .. "." .. tostring(minor) .. "." .. tostring(patch) .. " AVAILABLE"
        local instruction = "CLOSE GAME, RUN PEAR KARAOKE UPDATE.CMD"
        local right = Draw.width() - 32
        local width = math.max(Draw.measure(notice, Draw.cap_size(14, "heavy"), "heavy"),
            Draw.measure(instruction, Draw.cap_size(11, "heavy"), "heavy")) + 28
        -- Pear Music's notice occupies y=160..209 at the same right edge.
        Draw.round_rect(right - width, 218, width, 49, 7, { 18, 18, 23, alpha * 0.55 })
        Draw.text(notice, right - 14, 229,
            { size = Draw.cap_size(14, "heavy"), face = "heavy", color = {255,255,255,alpha},
              align = "right", capline = true })
        Draw.text(instruction, right - 14, 248,
            { size = Draw.cap_size(11, "heavy"), face = "heavy", color = {218,218,224,alpha},
              align = "right", capline = true })
    end
end)

vise.on_tick(function(dt)
    wheel_seen_seconds += math.max(0, dt)
    if wheel_seen_seconds > 0.85 then wheel = false end
    radio_wheel_visible = wheel and vise.input.pad_is_down("DPAD_LEFT")
    UI.tick(dt)

    if radio_wheel_visible and vise.input.pad_just_pressed("START") then
        enabled = not enabled
        vise.storage.set("enabled", enabled)
        publish_enabled()
    end

    -- Resend the setting after hot reload or if the HUD plugin loaded later.
    publish_seconds = publish_seconds + math.max(0, dt)
    if publish_seconds >= 1 then
        publish_seconds = 0
        publish_enabled()
    end
end)
