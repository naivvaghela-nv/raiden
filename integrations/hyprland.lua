-- Optional startup snippet. Only add this if you want Raiden at login.
-- Put raiden on PATH and run raiden init first.
hl.on("hyprland.start", function()
    hl.exec_cmd("raiden start")
end)
