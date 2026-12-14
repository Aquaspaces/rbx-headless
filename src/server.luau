local host, scheduler, setupStores, setupClients, agent = ...
local method, property = host.method, host.property
local task, signal, heartbeat, run, clock, testTask, sleep, within, setSampler = scheduler()
local workspace = game:GetService("Workspace")
local players = game:GetService("Players")
local headless = { seed = host.seed, messages = {} }
host.clock, host.setSampler = clock, setSampler
host.view = function()
	return headless.camera, #players:GetPlayers(), #headless.messages, headless.datastore.stats()
end
game.GameId = 0
game.PlaceId = 0
game.JobId = "headless-" .. host.seed
math.randomseed(host.seed)

method("DataModel", "IsLoaded", function()
	return true
end)
local closing = signal()
method("DataModel", "BindToClose", function(_, fn)
	closing:Connect(fn)
end)
function headless.close()
	closing:fire()
end
method("RunService", "IsStudio", function()
	return true
end)
method("RunService", "IsRunning", function()
	return true
end)
property("RunService", "Heartbeat", function()
	return heartbeat
end)
local epoch = host.epoch or os.time()
method("Workspace", "GetServerTimeNow", function()
	return epoch + clock()
end)
method("Instance", "WaitForChild", function(self, name, timeout)
	local start = clock()
	while true do
		local child = self:FindFirstChild(name)
		if child then
			return child
		end
		if clock() - start >= (timeout or 5) then
			if timeout then
				return nil
			end
			error("Missing child " .. self:GetFullName() .. "." .. name, 2)
		end
		task.wait()
	end
end)
method("HttpService", "JSONEncode", function(_, value)
	return host.encode(value)
end)
method("HttpService", "JSONDecode", function(_, value)
	return host.decode(value)
end)

local function eventProperty(class, name)
	local byInstance = {}
	property(class, name, function(self)
		if not byInstance[self] then
			byInstance[self] = signal()
		end
		return byInstance[self]
	end)
end
eventProperty("BindableEvent", "Event")
method("BindableEvent", "Fire", function(self, ...)
	self.Event:fire(...)
end)
eventProperty("Players", "PlayerAdded")
eventProperty("Players", "PlayerRemoving")
method("Players", "GetPlayers", function(self)
	local list = {}
	for _, p in self:GetChildren() do
		if p:IsA("Player") then
			table.insert(list, p)
		end
	end
	return list
end)
method("Players", "GetPlayerByUserId", function(self, id)
	for _, p in self:GetPlayers() do
		if p.UserId == id then
			return p
		end
	end
	return nil
end)
function headless.join(id, name)
	assert(not players:GetPlayerByUserId(id), "Duplicate user id")
	local player = Instance.new("Player")
	player.UserId = id
	player.Name = name or ("Player" .. id)
	player.DisplayName = player.Name
	player.Parent = players
	if headless.sync then
		headless.sync()
		headless.playerEvent("PlayerAdded", player)
	end
	players.PlayerAdded:fire(player)
	return player
end
function headless.leave(player)
	assert(player.Parent == players, "Player already left")
	players.PlayerRemoving:fire(player)
	headless.playerEvent("PlayerRemoving", player)
	headless.disconnect(player)
	player.Parent = nil
	headless.sync()
end
for i = 1, host.players do
	headless.join(i)
end

-- Allow server modules to register callbacks without connecting to Roblox.
local function callbackProperty(class, name)
	local callbacks = {}
	property(class, name, function(self)
		return callbacks[self]
	end)
	host.setter(class, name, function(self, fn)
		callbacks[self] = fn
	end)
end
callbackProperty("MarketplaceService", "ProcessReceipt")
eventProperty("MarketplaceService", "PromptGamePassPurchaseFinished")
callbackProperty("BindableFunction", "OnInvoke")
method("BindableFunction", "Invoke", function(self, ...)
	return self.OnInvoke(...)
end)
setupStores(host, headless, clock, sleep, task.cancel)

-- Independent, repeatable streams. This does not reproduce Roblox's RNG sequence.
local Random = {}
function Random.new(seed)
	local state = math.floor(seed or math.random(1, 2147483646)) % 2147483646 + 1
	for _ = 1, 4 do
		state = (state * 48271) % 2147483647
	end
	local rng = {}
	function rng:NextNumber(low, high)
		state = (state * 48271) % 2147483647
		low, high = low or 0, high or 1
		return low + (high - low) * ((state - 1) / 2147483646)
	end
	function rng:NextInteger(low, high)
		return math.floor(self:NextNumber(low, high + 1))
	end
	return rng
end

local base = getfenv()
local osLib = table.clone(os)
osLib.clock = clock
osLib.time = function(date)
	if date then
		return os.time(date)
	end
	return epoch + math.floor(clock())
end
local shared = {
	task = task,
	wait = task.wait,
	spawn = task.defer,
	delay = task.delay,
	workspace = workspace,
	headless = headless,
	Random = Random,
	os = osLib,
	time = clock,
	shared = {},
	_G = {},
}
-- A legacy AutoTest driver can report a failure without raising an error.
local sawCheck, sawSummary, failed = false, false, false
function shared.print(...)
	local text = ...
	if type(text) == "string" and text:match("^%[AUTOTEST%] ") then
		if text:match("^%[AUTOTEST%] FAIL") then
			failed = true
		end
		if text:match("^%[AUTOTEST%] PASS") then
			sawCheck = true
		end
		if text:match("^%[AUTOTEST%] SUMMARY") then
			sawSummary = true
			local count = text:match("failed=(%d+)")
			if tonumber(count) ~= 0 then
				failed = true
			end
		end
	end
	print(...)
end
function shared.warn(...)
	local args = table.pack(...)
	for i = 1, args.n do
		args[i] = tostring(args[i])
	end
	warn(table.concat(args, " ", 1, args.n))
end
local server = { cache = {}, loading = {}, globals = shared }
local function compile(src, name, script, path, isTest, context)
	context = context or server
	local cache, loading = context.cache, context.loading
	local env = setmetatable({ script = script }, { __index = context.globals })
	if isTest then
		env.task, env.spawn, env.delay = testTask, testTask.defer, testTask.delay
	end
	function env.require(target)
		local key, source, label, module, file
		if type(target) == "string" then
			assert(path, "Use an Instance for require inside a place")
			file, source = host.resolve(path, target)
			key, label = file, file
		else
			assert(typeof(target) == "Instance" and target:IsA("ModuleScript"), "require expects a ModuleScript")
			key, module, label = target, target, target:GetFullName()
		end
		if cache[key] ~= nil then
			return cache[key]
		end
		assert(not loading[key], "Circular require: " .. label)
		loading[key] = true
		local result = table.pack(pcall(function()
			return compile(source or module.Source, label, module, file, false, context)()
		end))
		loading[key] = nil
		if not result[1] then
			error(label .. ": " .. tostring(result[2]), 2)
		end
		assert(result.n == 2 and result[2] ~= nil, label .. " must return one non-nil value")
		cache[key] = result[2]
		return result[2]
	end
	return host.compile(src, name, env)
end
setmetatable(shared, { __index = base })
setupClients(host, headless, compile, shared, task, testTask, within, signal, eventProperty, callbackProperty)
function headless.start(script)
	assert(script:IsA("Script"), "Expected a server Script")
	return task.spawn(compile(script.Source, script:GetFullName(), script))
end

if host.session then
	return agent(host, headless, compile, run, sleep, clock)
end

return function(src, name)
	local test = compile(src, name, nil, name, true)
	run(function()
		local result = test()
		if type(result) == "function" then
			result = result()
		end
		if host.duration > 0 then
			task.wait(host.duration)
		end
		assert(result == nil or result == true, "Test must assert, return true or return a test function")
	end)
	assert(not failed, "AutoTest reported failures")
	assert(not sawCheck or sawSummary, "Missing AutoTest summary")
end
