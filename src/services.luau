-- Local state and events shared by server scripts and simulated clients.
return function(host, env, heartbeat, signal)
	local method, property = host.method, host.property
	local headless = env.headless
	local limits = {}
	headless.missingAssets = {}
	headless.limits = limits
	function host.limit(name)
		limits[name] = (limits[name] or 0) + 1
	end
	for class, names in
		{
			ProximityPromptService = {
				"PromptTriggered",
				"PromptShown",
				"PromptHidden",
				"PromptButtonHoldBegan",
				"PromptButtonHoldEnded",
			},
			Workspace = { "PersistentLoaded" },
			DataModel = { "ServerRestartScheduled" },
			TextChatCommand = { "Triggered" },
			TeleportService = { "TeleportInitFailed", "LocalPlayerArrivedFromTeleport" },
			Instance = {
				"AncestryChanged",
				"ChildRemoved",
				"DescendantRemoving",
				"Destroying",
				"Changed",
				"AttributeChanged",
			},
			Player = { "Chatted", "Idled", "OnTeleport" },
			ProximityPrompt = {
				"Triggered",
				"TriggerEnded",
				"PromptShown",
				"PromptHidden",
				"PromptButtonHoldBegan",
				"PromptButtonHoldEnded",
			},
			ClickDetector = { "MouseClick", "RightMouseClick", "MouseHoverEnter", "MouseHoverLeave" },
			Tool = { "Activated", "Deactivated", "Equipped", "Unequipped" },
			Humanoid = {
				"HealthChanged",
				"Seated",
				"Climbing",
				"Swimming",
				"PlatformStanding",
				"GettingUp",
				"FallingDown",
			},
			GuiButton = { "Activated", "MouseButton1Click", "MouseButton1Down", "MouseButton1Up", "MouseButton2Click" },
			GuiObject = {
				"SelectionLost",
				"SelectionGained",
				"MouseEnter",
				"MouseLeave",
				"InputBegan",
				"InputChanged",
				"InputEnded",
			},
			UserInputService = {
				"InputBegan",
				"InputEnded",
				"InputChanged",
				"JumpRequest",
				"LastInputTypeChanged",
				"TouchTap",
				"WindowFocused",
				"WindowFocusReleased",
			},
			MarketplaceService = { "PromptProductPurchaseFinished", "PromptPurchaseFinished" },
			Players = { "PlayerChatted" },
			Sound = { "Ended", "Loaded", "Played", "Stopped" },
		}
	do
		for _, key in names do
			property(class, key, function(o)
				return host.event(o, key)
			end)
		end
	end
	for _, name in { "RenderStepped", "PreRender", "PreSimulation", "PostSimulation", "Stepped" } do
		local events = {}
		property("RunService", name, function(service)
			if not events[service] then
				local s = signal()
				events[service] = s
				heartbeat:Connect(function(dt)
					if name == "Stepped" then
						s:fire(env.time(), dt)
					else
						s:fire(dt)
					end
				end)
			end
			return events[service]
		end)
	end
	local binds = {}
	method("RunService", "UnbindFromRenderStep", function(service, key)
		local list = binds[service]
		if list and list[key] then
			list[key]:Disconnect()
			list[key] = nil
		end
	end)
	method("RunService", "BindToRenderStep", function(service, key, priority, fn)
		assert(service:IsClient(), "BindToRenderStep requires a client")
		service:UnbindFromRenderStep(key)
		binds[service] = binds[service] or {}
		binds[service][key] = service.RenderStepped:Connect(fn)
	end)
	local groups, blocked = { Default = 0 }, {}
	method("PhysicsService", "RegisterCollisionGroup", function(_, name)
		assert(type(name) == "string" and #name > 0 and not groups[name], "Invalid or duplicate collision group")
		local n = 0
		for _ in groups do
			n += 1
		end
		assert(n < 32, "Collision group limit reached")
		groups[name] = n
	end)
	method("PhysicsService", "IsCollisionGroupRegistered", function(_, name)
		return groups[name] ~= nil
	end)
	method("PhysicsService", "GetRegisteredCollisionGroups", function()
		local rows = {}
		for key in groups do
			table.insert(rows, { name = key })
		end
		table.sort(rows, function(a, b)
			return a.name < b.name
		end)
		return rows
	end)
	method("PhysicsService", "CollisionGroupSetCollidable", function(_, a, b, value)
		assert(groups[a] and groups[b] and type(value) == "boolean", "Invalid collision groups or flag")
		blocked[a] = blocked[a] or {}
		blocked[b] = blocked[b] or {}
		blocked[a][b], blocked[b][a] = not value, not value
	end)
	function host.collidable(a, b)
		return not (blocked[a] and blocked[a][b])
	end
	method("PhysicsService", "CollisionGroupsAreCollidable", function(_, a, b)
		return host.collidable(a, b)
	end)
	method("BasePart", "CanCollideWith", function(a, b)
		return a.CanCollide and b.CanCollide and host.collidable(a.CollisionGroup, b.CollisionGroup)
	end)
	method("BasePart", "CanSetNetworkOwnership", function(p)
		return not p.Anchored
	end)
	method("BasePart", "SetNetworkOwnershipAuto", function(p)
		p:SetNetworkOwner(nil)
	end)
	method("BasePart", "GetPivot", function(p)
		return p.CFrame * p.PivotOffset
	end)
	method("BasePart", "PivotTo", function(p, cf)
		p.CFrame = cf * p.PivotOffset:Inverse()
	end)
	-- Track requests for assertions. All public instances remain replicated.
	local foci = setmetatable({}, { __mode = "k" })
	local function focus(player, part, add)
		assert(player.Parent == game:GetService("Players"), "Expected a connected server player")
		assert(typeof(part) == "Instance" and part:IsA("BasePart"), "Expected a BasePart")
		host.limit("streamingDisabled")
		foci[player] = foci[player] or setmetatable({}, { __mode = "k" })
		foci[player][part] = if add then true else nil
	end
	method("Player", "RequestStreamAroundAsync", function(_, position)
		assert(typeof(position) == "Vector3", "Expected a Vector3")
		host.limit("streamingDisabled")
	end)
	method("Player", "AddReplicationFocus", function(player, part)
		focus(player, part, true)
	end)
	method("Player", "RemoveReplicationFocus", function(player, part)
		focus(player, part, false)
	end)
	function headless.hasReplicationFocus(player, part)
		return foci[player] ~= nil and foci[player][part] == true
	end
	method("Player", "IsFriendsWith", function(p, id)
		return (headless.friends or {})[p.UserId .. ":" .. id] == true
	end)
	method("Player", "GetRankInGroup", function(p, id)
		return (headless.ranks or {})[p.UserId .. ":" .. id] or 0
	end)
	method("Player", "IsInGroup", function(p, id)
		return p:GetRankInGroup(id) > 0
	end)
	method("Player", "GetRankInGroupAsync", function(p, id)
		return p:GetRankInGroup(id)
	end)
	local function role(p, id)
		local name = (headless.roles or {})[p.UserId .. ":" .. id]
		return name or (if p:IsInGroup(id) then "Member" else "Guest")
	end
	method("Player", "GetRoleInGroup", role)
	method("Player", "GetRoleInGroupAsync", role)

	local function copyEmotes(values)
		local copy = {}
		for key, value in values do
			copy[key] = if type(value) == "table" then table.clone(value) else value
		end
		return copy
	end
	local emoteData = {}
	for _, key in { "Emotes", "EquippedEmotes" } do
		local records = setmetatable({}, { __mode = "k" })
		emoteData[key] = records
		method("HumanoidDescription", "Get" .. key, function(object)
			return copyEmotes(records[object] or {})
		end)
		method("HumanoidDescription", "Set" .. key, function(object, values)
			records[object] = copyEmotes(values)
		end)
	end
	local function description(_, id)
		local fixture = headless.descriptions and headless.descriptions[id]
		if not fixture then
			host.limit("missingAvatarDescription")
			error("Offline avatar description unavailable", 2)
		end
		assert(typeof(fixture) == "Instance" and fixture:IsA("HumanoidDescription"), "Expected a HumanoidDescription")
		local clone = fixture:Clone()
		for _, records in emoteData do
			if records[fixture] then
				records[clone] = copyEmotes(records[fixture])
			end
		end
		return clone
	end
	method("Players", "GetHumanoidDescriptionFromUserId", description)
	method("Players", "GetHumanoidDescriptionFromUserIdAsync", description)
	method("Players", "GetNameFromUserIdAsync", function(ps, id)
		return assert(ps:GetPlayerByUserId(id), "Offline user unavailable").Name
	end)
	method("Player", "DistanceFromCharacter", function(p, v)
		return if p.Character then (p.Character:GetPivot().Position - v).Magnitude else 0
	end)
	method("InsertService", "LoadAsset", function(_, id)
		local model = (headless.assets or {})[id]
		if not model and host.localModel then
			local content = host.localModel(id)
			if content then
				local container = Instance.new("Model")
				for _, item in content do
					item.Parent = container
				end
				return container
			end
		end
		if not model then
			headless.missingAssets[tostring(id)] = true
			host.limit("missingAsset")
			error("Missing local asset fixture for " .. id, 2)
		end
		return model:Clone()
	end)
	method("Sound", "Play", function(s)
		s.Playing = true
		s.Played:fire()
	end)
	method("Sound", "Stop", function(s)
		s.Playing = false
		s.TimePosition = 0
		s.Stopped:fire()
	end)
	method("Sound", "Pause", function(s)
		s.Playing = false
	end)
	method("Sound", "Resume", function(s)
		s.Playing = true
	end)
	method("ReplicatedFirst", "RemoveDefaultLoadingScreen", function(self)
		self:SetAttribute("LoadingScreenRemoved", true)
	end)
	method("TextChannel", "AddUserAsync", function(channel, id)
		assert(channel:FindFirstAncestorOfClass("DataModel") == game, "AddUserAsync requires a server channel")
		local players = game:GetService("Players")
		local player = players:GetPlayerByUserId(id)
		if not player or (headless.chatDisabled or {})[id] then
			return nil, false
		end
		for _, child in channel:GetChildren() do
			if child:IsA("TextSource") and child.UserId == id then
				return child, false
			end
		end
		local source = Instance.new("TextSource")
		source.Name = player.Name
		source.UserId = id
		source.CanSend = true
		source.Parent = channel
		local connection = players.PlayerRemoving:Connect(function(leaving)
			if leaving == player then
				source:Destroy()
			end
		end)
		source.Destroying:Once(function()
			connection:Disconnect()
		end)
		return source, true
	end)
	method("Chat", "FilterStringForBroadcast", function(_, text, player)
		assert(type(text) == "string" and typeof(player) == "Instance" and player:IsA("Player"), "Expected text and Player")
		local result = (headless.broadcastFilters or {})[text]
		if type(result) ~= "string" then
			host.limit("missingBroadcastFilter")
			error("Missing offline broadcast filter fixture", 2)
		end
		return result
	end)
	method("GuiService", "GetGuiInset", function()
		local inset = headless.topbarInset
		return if inset then Vector2.new(0, inset.Max.Y) else Vector2.zero, Vector2.zero
	end)
	local core = {}
	method("StarterGui", "SetCoreGuiEnabled", function(s, key, value)
		core[s] = core[s] or {}
		core[s][key] = value
	end)
	method("StarterGui", "GetCoreGuiEnabled", function(s, key)
		return not core[s] or core[s][key] ~= false
	end)
	method("SoundService", "PlayLocalSound", function(_, s)
		s:Play()
	end)
	local device = {
		MouseBehavior = Enum.MouseBehavior.Default,
		MouseDeltaSensitivity = 1,
		MouseEnabled = true,
		KeyboardEnabled = true,
		TouchEnabled = false,
		GamepadEnabled = false,
		VREnabled = false,
		AccelerometerEnabled = false,
		GyroscopeEnabled = false,
		MouseIconEnabled = true,
		PreferredInput = Enum.PreferredInput.KeyboardAndMouse,
	}
	local function layout(obj, size)
		if obj:IsA("LayerCollector") then
			return if size then headless.viewport or Vector2.new(1280, 720) else Vector2.zero
		end
		if not obj:IsA("GuiObject") or not obj.Parent then
			return Vector2.zero
		end
		local parentSize = layout(obj.Parent, true)
		local value = if size then obj.Size else obj.Position
		local delta =
			Vector2.new(parentSize.X * value.X.Scale + value.X.Offset, parentSize.Y * value.Y.Scale + value.Y.Offset)
		if size then
			return delta
		end
		return layout(obj.Parent, false) + delta - obj.AnchorPoint * layout(obj, true)
	end
	method("BasePart", "GetVelocityAtPosition", function(p, point)
		return p.AssemblyLinearVelocity + p.AssemblyAngularVelocity:Cross(point - p.AssemblyCenterOfMass)
	end)
	local overrides = setmetatable({}, { __mode = "k" })
	function host.deviceWrite(o, k, v)
		if k == "AssemblyAngularVelocity" and o:IsA("BasePart") then
			assert(typeof(v) == "Vector3", "Expected angular velocity")
			overrides[o] = overrides[o] or {}
			overrides[o][k] = v
			if host.replicate then
				host.replicate(o, k)
			end
			return true
		end
		if device[k] ~= nil and o.ClassName == "UserInputService" then
			overrides[o] = overrides[o] or {}
			overrides[o][k] = v
			return true
		end
	end
	local function contentId(item)
		if typeof(item) == "Instance" then
			if item:IsA("ImageLabel") or item:IsA("ImageButton") then
				return item.Image
			elseif item:IsA("Sound") then
				return item.SoundId
			end
		end
		return tostring(item)
	end
	local function loaded(item, id)
		if headless.preloaded and headless.preloaded[id] ~= nil then
			return headless.preloaded[id] == true
		end
		return typeof(item) == "Instance" and item:IsA("Sound") and headless.soundLengths ~= nil
			and headless.soundLengths[id] ~= nil
	end
	local playerDefaults = { AccountAge = 0, FollowUserId = 0, MembershipType = Enum.MembershipType.None, LocaleId = "en-us" }
	function host.default(obj, k)
		if overrides[obj] and overrides[obj][k] ~= nil then
			return overrides[obj][k]
		end
		if k == "PlaceVersion" and obj.ClassName == "DataModel" then
			return headless.placeVersion or 0
		end
		if k == "PrivateServerOwnerId" and obj.ClassName == "DataModel" then
			return headless.privateServerOwnerId or 0
		end
		if k == "PrivateServerId" and obj.ClassName == "DataModel" then
			return headless.privateServerId or ""
		end
		if playerDefaults[k] ~= nil and obj.ClassName == "Player" then
			local info = headless.playerInfo and headless.playerInfo[obj.UserId]
			return if info and info[k] ~= nil then info[k] else playerDefaults[k]
		end
		if k == "PreferredTransparency" and obj.ClassName == "GuiService" then
			return headless.preferredTransparency or 1
		end
		if k == "ReducedMotionEnabled" and obj.ClassName == "GuiService" then
			return headless.reducedMotion == true
		end
		if k == "TopbarInset" and obj.ClassName == "GuiService" then
			return headless.topbarInset or Rect.new(0, 0, (headless.viewport or Vector2.new(1280, 720)).X, 0)
		end
		if k == "MenuIsOpen" and obj.ClassName == "GuiService" then
			return false
		end
		if k == "Occupant" and (obj.ClassName == "Seat" or obj.ClassName == "VehicleSeat") then
			return host.seated[obj]
		end
		if k == "MoveDirection" and obj.ClassName == "Humanoid" then
			return Vector3.zero
		end
		if k == "FloorMaterial" and obj.ClassName == "Humanoid" then
			return Enum.Material.Air
		end
		if k == "IsLoaded" and (obj:IsA("ImageLabel") or obj:IsA("ImageButton") or obj:IsA("Sound")) then
			return loaded(obj, contentId(obj))
		end
		if k == "TimeLength" and obj.ClassName == "Sound" then
			local seconds = (headless.soundLengths or {})[obj.SoundId]
			if not seconds then
				host.limit("missingSoundLength")
			end
			return seconds or 0
		end
		if k == "IsPlaying" and obj.ClassName == "Sound" then
			return obj.Playing
		end
		if k == "CurrentPhysicalProperties" and obj:IsA("BasePart") then
			return obj.CustomPhysicalProperties or PhysicalProperties.new(obj.Material)
		end
		if (k == "AssemblyMass" or k == "Mass") and obj:IsA("BasePart") then
			host.limit("estimatedMass")
			return obj.Size.X * obj.Size.Y * obj.Size.Z * obj.CurrentPhysicalProperties.Density
		end
		if k == "AssemblyCenterOfMass" and obj:IsA("BasePart") then
			host.limit("estimatedMass")
			return obj.Position
		end
		if k == "AssemblyAngularVelocity" and obj:IsA("BasePart") then
			return Vector3.zero
		end
		if k == "ViewportSize" and obj.ClassName == "Camera" then
			return headless.viewport or Vector2.new(1280, 720)
		end
		if (k == "AbsoluteSize" or k == "AbsolutePosition") and obj:IsA("GuiBase2d") then
			host.limit("approximateLayout")
			return layout(obj, k == "AbsoluteSize")
		end
		if k == "RequestQueueSize" and obj.ClassName == "ContentProvider" then
			return 0
		end
		if k == "CreatorType" and obj.ClassName == "DataModel" then
			return headless.creatorType or Enum.CreatorType.User
		end
		if k == "CreatorId" and obj.ClassName == "DataModel" then
			return headless.creatorId or 0
		end
		if device[k] ~= nil and obj.ClassName == "UserInputService" then
			return device[k]
		end
	end
	method("PolicyService", "GetPolicyInfoForPlayerAsync", function(_, p)
		local policy = (headless.policies or {})[p.UserId]
		if not policy then
			host.limit("missingPolicy")
			error("No policy fixture for user " .. p.UserId, 2)
		end
		return table.clone(policy)
	end)
	method("UserInputService", "GetLastInputType", function()
		return Enum.UserInputType.Keyboard
	end)
	method("UserInputService", "GetMouseLocation", function()
		return headless.mouseLocation or Vector2.zero
	end)
	method("UserInputService", "GetFocusedTextBox", function(s)
		return s:FindFirstChild("FocusedTextBox")
	end)
	local function product(_, id, kind)
		local products = headless.products or {}
		local value = products[id]
		if not value then
			host.limit("missingProduct")
			error("Missing product fixture " .. tostring(id), 2)
		end
		return table.clone(value)
	end
	local function ownership(records, userId, itemId, limit)
		assert(type(userId) == "number" and type(itemId) == "number", "Expected user and item ids")
		local owned = records and records[userId]
		if not owned then
			host.limit(limit)
			error(limit .. ": no fixture for user " .. userId, 2)
		end
		return owned
	end
	method("MarketplaceService", "UserOwnsGamePassAsync", function(_, userId, id)
		return ownership(headless.passes, userId, id, "missingPassOwnership")[id] == true
	end)
	method("BadgeService", "UserHasBadgeAsync", function(_, userId, id)
		return ownership(headless.badges, userId, id, "missingBadgeOwnership")[id] == true
	end)
	local function awardBadge(service, userId, id)
		assert(service.Parent == game, "Badges can only be granted by the server")
		assert(game:GetService("Players"):GetPlayerByUserId(userId), "Player is not connected")
		local owned = ownership(headless.badges, userId, id, "missingBadgeOwnership")
		if owned[id] then
			return false
		end
		owned[id] = true
		return true
	end
	method("BadgeService", "AwardBadgeAsync", awardBadge)
	method("BadgeService", "AwardBadge", awardBadge)
	method("MarketplaceService", "GetProductInfo", product)
	method("MarketplaceService", "GetProductInfoAsync", product)
	local pressed = {}
	method("UserInputService", "IsKeyDown", function(s, key)
		return (pressed[s] or {})[key] == true
	end)
	method("Player", "GetMouse", function(p)
		local mouse = p:FindFirstChildOfClass("PlayerMouse") or Instance.new("PlayerMouse")
		mouse.Parent = p
		return mouse
	end)
	function headless.prompt(player, prompt)
		assert(
			player.Parent == game.Players
				and prompt:IsA("ProximityPrompt")
				and prompt.Enabled
				and prompt:IsDescendantOf(env.workspace),
			"Invalid interaction"
		)
		local source = prompt.Parent
		local pos = if source:IsA("Attachment") then source.WorldPosition else source:GetPivot().Position
		assert(player.Character and player:DistanceFromCharacter(pos) <= prompt.MaxActivationDistance, "Out of range")
		prompt.Triggered:fire(player)
		game:GetService("ProximityPromptService").PromptTriggered:fire(prompt, player)
	end
	method("ContentProvider", "PreloadAsync", function(_, objects, callback)
		for _, item in objects do
			local id = contentId(item)
			local ready = loaded(item, id)
			if not ready then
				host.limit("unavailableContent")
			end
			if callback then
				callback(id, if ready then Enum.AssetFetchStatus.Success else Enum.AssetFetchStatus.Failure)
			end
		end
	end)
	local function bounds(model)
		local rotation = if model.PrimaryPart then model.PrimaryPart.CFrame.Rotation else CFrame.identity
		local lo, hi
		for _, part in model:GetDescendants() do
			if part:IsA("BasePart") then
				local cf = rotation:ToObjectSpace(part.CFrame)
				local size = part.Size
				local r = (cf.RightVector:Abs() * size.X + cf.UpVector:Abs() * size.Y + cf.LookVector:Abs() * size.Z)
					/ 2
				local a, b = cf.Position - r, cf.Position + r
				lo = if lo then lo:Min(a) else a
				hi = if hi then hi:Max(b) else b
			end
		end
		if not lo then
			return model:GetPivot(), Vector3.zero
		end
		return rotation * CFrame.new((lo + hi) / 2), hi - lo
	end
	method("Model", "GetBoundingBox", bounds)
	method("Model", "GetExtentsSize", function(m)
		local _, size = bounds(m)
		return size
	end)
	method("Model", "SetPrimaryPartCFrame", function(m, cf)
		assert(m.PrimaryPart, "Missing PrimaryPart")
		m:PivotTo(cf)
	end)
	method("Model", "GetPrimaryPartCFrame", function(m)
		return m.PrimaryPart.CFrame
	end)
	method("GuiService", "IsTenFootInterface", function()
		return false
	end)
	method("UserInputService", "GetMouseDelta", function()
		return headless.mouseDelta or Vector2.zero
	end)
	local actions = {}
	local order = 0
	local function bind(s, name, fn, touch, priority, ...)
		actions[s] = actions[s] or {}
		order += 1
		actions[s][name] = { name = name, fn = fn, keys = { ... }, priority = priority, order = order }
	end
	method("ContextActionService", "BindActionAtPriority", bind)
	method("ContextActionService", "BindAction", function(s, name, fn, touch, ...)
		bind(s, name, fn, touch, 2000, ...)
	end)
	method("ContextActionService", "UnbindAction", function(s, name)
		if actions[s] then
			actions[s][name] = nil
		end
	end)
	function headless.key(player, key, down)
		local world = headless.clientGame(player)
		local input = world:GetService("UserInputService")
		pressed[input] = pressed[input] or {}
		pressed[input][key] = down
		local state = if down then Enum.UserInputState.Begin else Enum.UserInputState.End
		local data = {
			KeyCode = key,
			UserInputType = Enum.UserInputType.Keyboard,
			UserInputState = state,
			Position = Vector3.zero,
			Delta = Vector3.zero,
		}
		local cas = world:GetService("ContextActionService")
		host.onClient(player, function()
			local sink = false
			local list = {}
			for _, action in actions[cas] or {} do
				if table.find(action.keys, key) or table.find(action.keys, data.UserInputType) then
					table.insert(list, action)
				end
			end
			table.sort(list, function(a, b)
				if a.priority ~= b.priority then
					return a.priority > b.priority
				end
				return a.order > b.order
			end)
			for _, action in list do
				if action.fn(action.name, state, data) ~= Enum.ContextActionResult.Pass then
					sink = true
					break
				end
			end
			local e = if down then input.InputBegan else input.InputEnded
			e:fire(data, sink)
		end)
	end
	local ui = {}
	method("StarterGui", "SetCore", function(s, key, data)
		ui[s] = ui[s] or {}
		ui[s][key] = data
	end)
	method("StarterGui", "GetCore", function(s, key)
		return (ui[s] or {})[key]
	end)
	method("TextBox", "IsFocused", function(s)
		return s:GetAttribute("Focused") == true
	end)
	method("TextService", "GetTextSize", function(_, str, height, font, limit)
		host.limit("estimatedText")
		local w = (utf8.len(str) or #str) * height * 0.55
		return Vector2.new(math.min(limit.X, w), math.max(1, math.ceil(w / math.max(1, limit.X))) * height)
	end)
	method("TeleportService", "SetTeleportGui", function(s, gui)
		ui[s] = gui
	end)
	method("Workspace", "BulkMoveTo", function(_, parts, frames)
		assert(#parts == #frames, "Different part and transform counts")
		for i, part in parts do
			part.CFrame = frames[i]
		end
	end)
	method("ParticleEmitter", "Emit", function(_, n)
		headless.emitted = (headless.emitted or 0) + (n or 16)
	end)
	local function project(cam, point)
		local view = cam.ViewportSize
		local pos = cam.CFrame:PointToObjectSpace(point)
		local z = -pos.Z
		local scale = view.Y / (2 * math.tan(math.rad(cam.FieldOfView / 2)) * z)
		local x, y = view.X / 2 + pos.X * scale, view.Y / 2 - pos.Y * scale
		return Vector3.new(x, y, z), z > 0 and x >= 0 and y >= 0 and x <= view.X and y <= view.Y
	end
	local function unproject(cam, x, y, depth)
		local v = cam.ViewportSize
		local f = v.Y / (2 * math.tan(math.rad(cam.FieldOfView / 2)))
		local d = cam.CFrame:VectorToWorldSpace(Vector3.new(x - v.X / 2, v.Y / 2 - y, -f)).Unit
		return Ray.new(cam.CFrame.Position + d * (depth or 0), d)
	end
	method("Camera", "WorldToViewportPoint", project)
	method("Camera", "WorldToScreenPoint", project)
	method("Camera", "ScreenPointToRay", unproject)
	method("Camera", "ViewportPointToRay", unproject)
	local seated = {}
	for _, class in { "Seat", "VehicleSeat" } do
		method(class, "Sit", function(seat, h)
			local old = seated[seat]
			if old then
				old.Sit = false
				old.Seated:fire(false, nil)
			end
			seated[seat] = h
			h.Sit = true
			h.Seated:fire(true, seat)
		end)
	end
	host.seated = seated
end
