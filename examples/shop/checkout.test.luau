-- Run this file against examples/shop/default.project.json.
headless.start(game:GetService("ServerScriptService").Shop)
local players = game:GetService("Players"):GetPlayers()
assert(#players > 0, "this example needs at least one player")

headless.runClients([[
    local storage = game:GetService("ReplicatedStorage")
    local prices = require(storage.Catalog)
    local bought, balance = storage.Buy:InvokeServer("apple")
    assert(bought and balance == 10 - prices.apple, "wrong opening balance")

    local tooExpensive, after = storage.Buy:InvokeServer("melon")
    assert(not tooExpensive and after == balance, "overdraft")
    local unknown, final = storage.Buy:InvokeServer("unknown")
    assert(not unknown and final == balance, "unknown item charged")
]])
print("Checkout passed for", #players, "players")
