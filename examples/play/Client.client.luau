local player = game:GetService("Players").LocalPlayer
local remote = game:GetService("ReplicatedStorage"):WaitForChild("Ready")
assert(game:GetService("RunService"):IsClient() and player:GetAttribute("Joined"))
assert(_G.early and script.Parent == player.PlayerScripts)
remote.OnClientEvent:Connect(function(message, owner)
	assert(message == "ok" and owner == player)
	_G.received = owner.UserId
end)
remote:FireServer(player.UserId)
local score = player:WaitForChild("Score")
score.Changed:Connect(function(value)
	_G.score = value
end)
