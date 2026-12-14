local storage = game:GetService("ReplicatedStorage")
local catalog = require(storage.Catalog)
local balances = {}

storage.Buy.OnServerInvoke = function(player, item)
	local balance = balances[player] or 10
	local price = catalog[item]
	if not price or price > balance then
		return false, balance
	end
	balances[player] = balance - price
	return true, balances[player]
end

game:GetService("Players").PlayerRemoving:Connect(function(player)
	balances[player] = nil
end)
