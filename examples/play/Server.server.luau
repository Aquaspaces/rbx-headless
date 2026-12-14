local players = game:GetService("Players")
local remote = Instance.new("RemoteEvent")
remote.Name = "Ready"
remote.Parent = game:GetService("ReplicatedStorage")

players.PlayerAdded:Connect(function(player)
	player:SetAttribute("Joined", true)
	player.CharacterAdded:Connect(function()
		player:SetAttribute("Spawns", (player:GetAttribute("Spawns") or 0) + 1)
	end)
end)
remote.OnServerEvent:Connect(function(player, id)
	assert(id == player.UserId and player:GetAttribute("Joined"))
	player:SetAttribute("Confirmed", true)
	remote:FireClient(player, "ok", player)
	task.delay(0.25, function()
		local score = Instance.new("IntValue")
		score.Name = "Score"
		score.Parent = player
		task.wait(0.1)
		score.Value = 42
	end)
end)
