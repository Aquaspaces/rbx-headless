-- Every client has a separate inventory module, receives a private confirmation
-- and sees one broadcast. The server checks the sender on each request.
local rs = game:GetService("ReplicatedStorage")
local players = game:GetService("Players"):GetPlayers()
assert(#players >= 2, "run with --clients 2 or more")
local function make(class, name)
	local obj = Instance.new(class)
	obj.Name = name
	obj.Parent = rs
	return obj
end
local inventory = make("ModuleScript", "Inventory")
inventory.Source = "return {coins=0}"
local award = make("RemoteEvent", "Award")
local balance = make("RemoteFunction", "Balance")
local wallets = {}
award.OnServerEvent:Connect(function(player, payload)
	assert(payload.id == player.UserId and not wallets[player])
	wallets[player] = player.UserId * 10
	payload.coins = wallets[player]
	award:FireClient(player, payload)
end)
balance.OnServerInvoke = function(player)
	task.wait(0.1)
	return wallets[player], player
end
headless.runClients([[
    local player = game.Players.LocalPlayer
    assert(game:GetService("RunService"):IsClient())
    local rs = game.ReplicatedStorage
    local inventory = require(rs.Inventory)
    assert(inventory.coins == 0 and not _G.id)
    _G.id = player.UserId
    workspace:SetAttribute("Private", player.UserId)
    rs.Award.OnClientEvent:Connect(function(message)
        if message == "all" then _G.broadcast = true; return end
        assert(message.id == player.UserId)
        inventory.coins = message.coins
    end)
    local payload = {id=player.UserId}
    rs.Award:FireServer(payload)
    assert(payload.coins == nil, "remote payload shared by reference")
    rs.Balance.OnClientInvoke = function()
        return inventory.coins, _G.id, _G.broadcast, workspace:GetAttribute("Private")
    end
    local saved, owner = rs.Balance:InvokeServer()
    assert(saved == inventory.coins and owner == player)
]])
task.wait(0.2)
award:FireAllClients("all")
for _, p in players do
	local coins, id, received, attr = balance:InvokeClient(p)
	assert(coins == p.UserId * 10 and received and id == p.UserId and attr == id)
end
assert(require(inventory).coins == 0 and not workspace:GetAttribute("Private"))
assert(#headless.messages == 2 * #players)
print(#players, "independent clients passed")
