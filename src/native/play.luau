-- Runs in an isolated, unsaved copy of the local place via Studio RunScript.
local scripts = game:GetService("StarterPlayer"):WaitForChild("StarterPlayerScripts")
local probe = Instance.new("LocalScript")
probe.Name = "RbxHeadlessReady"
probe.Source = [==[
if not game:IsLoaded() then game.Loaded:Wait() end
local run = game:GetService("RunService")
local gui = Instance.new("ScreenGui")
gui.Name = "RbxHeadlessViewport"
gui.DisplayOrder = 2000000000
gui.ResetOnSpawn = false
gui.ScreenInsets = Enum.ScreenInsets.None
gui.ClipToDeviceSafeArea = false
local marker = Instance.new("Frame")
marker.BorderSizePixel = 0
marker.Size = UDim2.fromScale(1, 1)
marker.BackgroundColor3 = Color3.fromRGB(251, 7, 231)
marker.Parent = gui
gui.Parent = game:GetService("Players").LocalPlayer:WaitForChild("PlayerGui")
for _ = 1, 4 do run.RenderStepped:Wait() end
task.wait(3)
gui:Destroy()
]==]
probe.Parent = scripts
local ok = pcall(function()
    game:GetService("StudioTestService"):ExecutePlayModeAsync({})
end)
if not ok then warn("Could not start Studio Play mode") end
