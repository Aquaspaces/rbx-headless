task.wait(0.5)
local players = game:GetService("Players"):GetPlayers()
assert(#players >= 1)
for _, player in players do
	assert(player:GetAttribute("Confirmed") and player:GetAttribute("Spawns") == 1)
	assert(headless.client(
		player,
		[[
		local me = game.Players.LocalPlayer
		for _, p in game.Players:GetPlayers() do
			assert(p == me or not p:FindFirstChild("PlayerGui"))
		end
		return _G.hud and _G.received == me.UserId and _G.spawns == 1
			and _G.score == 42 and me:GetAttribute("Confirmed")
	]]
	))
end
players[1]:LoadCharacter()
task.wait(0.1)
assert(headless.client(players[1], "return _G.spawns") == 2)
assert(players[1]:GetAttribute("Spawns") == 2)
