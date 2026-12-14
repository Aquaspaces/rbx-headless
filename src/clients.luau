-- A separate public instance tree and script environment per active player.
-- The scheduler interleaves them on the same virtual server clock.
return function(host, headless, compile, shared, task, testTask, within, signal, eventProperty, callbackProperty)
	local players = game:GetService("Players")
	local clients, byGame = {}, {}
	local services = {
		"Players",
		"ReplicatedStorage",
		"ReplicatedFirst",
		"Workspace",
		"Lighting",
		"StarterPlayer",
		"StarterGui",
		"SoundService",
	}
	local function clientOf(instance)
		return byGame[instance:FindFirstAncestorOfClass("DataModel")]
	end
	host.method("RunService", "IsClient", function(self)
		return self.Parent ~= game
	end)
	host.method("RunService", "IsServer", function(self)
		return self.Parent == game
	end)

	local function mirror(c, original, replica)
		c.forward[original] = replica
		c.reverse[replica] = original
		local children = original:GetChildren()
		local copies = replica:GetChildren()
		for i, child in children do
			local clone = copies[i]
			if child.ClassName == "Script" then
				clone:Destroy()
			else
				mirror(c, child, clone)
			end
		end
	end
	local function syncNode(c, original, replica, visited)
		visited[original] = true
		local attrs = original:GetAttributes()
		local last = c.attributes[original] or {}
		for key in last do
			if attrs[key] == nil then
				replica:SetAttribute(key, nil)
			end
		end
		for key, value in attrs do
			if value ~= last[key] then
				replica:SetAttribute(key, value)
			end
		end
		c.attributes[original] = attrs
		if original:IsA("ValueBase") and not original:IsA("ObjectValue") then
			if original.Value ~= c.values[original] then
				replica.Value = original.Value
			end
			c.values[original] = original.Value
		end
		for _, child in original:GetChildren() do
			if child.ClassName == "Script" then
				continue
			end
			local clone = c.forward[child]
			if not clone then
				clone = child:Clone()
				clone.Parent = replica
				mirror(c, child, clone)
			end
			if clone.Parent ~= replica then
				clone.Parent = replica
			end
			if clone.Name ~= child.Name then
				clone.Name = child.Name
			end
			syncNode(c, child, clone, visited)
		end
	end
	local function sync(c)
		local visited = {}
		for _, name in services do
			local source = game:GetService(name)
			local dest = c.game:GetService(name)
			c.forward[source], c.reverse[dest] = dest, source
			syncNode(c, source, dest, visited)
		end
		for original, replica in c.forward do
			if not visited[original] then
				replica.Parent = nil
				c.forward[original], c.reverse[replica] = nil, nil
				c.attributes[original], c.values[original] = nil, nil
			end
		end
	end
	function headless.sync(player)
		for p, c in clients do
			if not player or p == player then
				sync(c)
			end
		end
	end
	local function ensureClient(p)
		assert(p and p.Parent == players, "Player must be connected")
		local c = clients[p]
		if c then
			return c
		end
		local world = Instance.new("DataModel")
		world.GameId, world.PlaceId, world.JobId = game.GameId, game.PlaceId, game.JobId
		c = {
			game = world,
			player = p,
			forward = {},
			reverse = {},
			attributes = {},
			values = {},
			cache = {},
			loading = {},
		}
		clients[p], byGame[world] = c, c
		sync(c)
		world:GetService("Players").LocalPlayer = c.forward[p]
		local rng = shared.Random.new(host.seed + p.UserId)
		local clientMath = table.clone(math)
		function clientMath.randomseed(seed)
			rng = shared.Random.new(seed)
		end
		function clientMath.random(a, b)
			if a == nil then
				return rng:NextNumber()
			end
			if b == nil then
				return rng:NextInteger(1, a)
			end
			return rng:NextInteger(a, b)
		end
		local env = {
			game = world,
			workspace = world:GetService("Workspace"),
			_G = {},
			shared = {},
			os = table.clone(shared.os),
			time = shared.time,
			math = clientMath,
			Random = {
				new = function(seed)
					return shared.Random.new(seed or rng:NextInteger(1, 2147483646))
				end,
			},
			task = table.clone(task),
			wait = task.wait,
			delay = task.delay,
			spawn = task.defer,
			print = shared.print,
			warn = shared.warn,
		}
		c.globals = setmetatable(env, { __index = getfenv(0) })
		return c
	end
	function headless.clientGame(player)
		return ensureClient(player).game
	end
	function headless.playerEvent(event, player)
		for _, c in clients do
			local replica = c.forward[player]
			if replica then
				c.game:GetService("Players")[event]:fire(replica)
			end
		end
	end
	function headless.disconnect(player)
		local c = clients[player]
		if c then
			c.gone = true
			clients[player], byGame[c.game] = nil, nil
		end
	end
	-- Serialize tables and translate instance references into the recipient's tree.
	local function transfer(value, map, seen)
		if typeof(value) == "Instance" then
			if map then
				return map[value]
			end
			return value
		end
		local t = type(value)
		assert(t ~= "function" and t ~= "thread", "Cannot transmit " .. t)
		if t ~= "table" then
			return value
		end
		seen = seen or {}
		assert(not seen[value], "Cyclic remote payload")
		seen[value] = true
		local result = {}
		for key, item in value do
			assert(type(key) == "string" or type(key) == "number", "Invalid remote table key")
			result[key] = transfer(item, map, seen)
		end
		seen[value] = nil
		return result
	end
	local function sendArgs(map, ...)
		local args = transfer(table.pack(...), map)
		return table.unpack(args, 1, args.n)
	end
	local function call(owner, fn, ...)
		assert(fn, "No remote callback registered")
		local done, result = signal(), nil
		within(owner, task.spawn, function(...)
			result = table.pack(pcall(fn, ...))
			done:fire()
		end, ...)
		if not result then
			done:Wait()
		end
		if not result[1] then
			error(result[2], 2)
		end
		return table.unpack(result, 2, result.n)
	end
	local function chunk(c, source)
		if typeof(source) == "Instance" then
			local script = c.forward[source] or source
			assert(script:IsA("LocalScript") and script:IsDescendantOf(c.game), "Expected a replicated LocalScript")
			return compile(script.Source, script:GetFullName(), script, nil, false, c)
		end
		return compile(source, "client-" .. c.player.UserId, nil, nil, false, c)
	end
	function headless.client(player, source, ...)
		local c = ensureClient(player)
		return sendArgs(c.reverse, call(c, chunk(c, source), sendArgs(c.forward, ...)))
	end
	function headless.runClients(source, ...)
		for _, player in players:GetPlayers() do
			local c = ensureClient(player)
			within(c, testTask.spawn, chunk(c, source), sendArgs(c.forward, ...))
		end
	end
	function headless.startClient(player, source, ...)
		local c = ensureClient(player)
		return within(c, task.spawn, chunk(c, source), sendArgs(c.forward, ...))
	end

	eventProperty("RemoteEvent", "OnServerEvent")
	eventProperty("RemoteEvent", "OnClientEvent")
	callbackProperty("RemoteFunction", "OnServerInvoke")
	callbackProperty("RemoteFunction", "OnClientInvoke")
	function headless.send(player, remote, ...)
		assert(player.Parent == players and not clientOf(remote), "Invalid sender or remote")
		remote.OnServerEvent:fire(player, sendArgs(nil, ...))
	end
	host.method("RemoteEvent", "FireServer", function(self, ...)
		local c = assert(clientOf(self), "FireServer requires a connected client")
		local remote = assert(c.reverse[self], "Remote is not replicated")
		remote.OnServerEvent:fire(c.player, sendArgs(c.reverse, ...))
	end)
	host.method("RemoteEvent", "FireClient", function(self, player, ...)
		assert(not clientOf(self) and player.Parent == players, "Invalid server or player")
		table.insert(headless.messages, { remote = self, player = player, args = transfer(table.pack(...)) })
		local c = clients[player]
		if c and c.forward[self] then
			c.forward[self].OnClientEvent:fire(sendArgs(c.forward, ...))
		end
	end)
	host.method("RemoteEvent", "FireAllClients", function(self, ...)
		for _, player in players:GetPlayers() do
			self:FireClient(player, ...)
		end
	end)
	host.method("RemoteFunction", "InvokeServer", function(self, ...)
		local c = assert(clientOf(self), "InvokeServer requires a connected client")
		local remote = assert(c.reverse[self], "Remote is not replicated")
		return sendArgs(c.forward, call(nil, remote.OnServerInvoke, c.player, sendArgs(c.reverse, ...)))
	end)
	host.method("RemoteFunction", "InvokeClient", function(self, player, ...)
		assert(not clientOf(self), "InvokeClient requires a server")
		local c = ensureClient(player)
		local remote = assert(c.forward[self], "Remote is not replicated")
		return sendArgs(c.reverse, call(c, remote.OnClientInvoke, sendArgs(c.forward, ...)))
	end)
end
