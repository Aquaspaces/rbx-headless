-- Loaded only on request. Sample the scene just before the scheduler moves
-- to the next virtual instant, after all work at the current time has run.
return function(host, emit, fps)
	local world = game:GetService("Workspace")
	local start, frames = host.clock(), 0
	local ids, serial = {}, 0
	local function position(p)
		return p.Position
	end
	local function snapshot()
		local parts = {}
		for _, p in world:GetDescendants() do
			if not p:IsA("BasePart") or p:IsA("Terrain") or p.Transparency >= 1 then
				continue
			end
			assert(#parts < 10000, "Capture exceeds 10000 visible parts")
			local cf, size, color = p.CFrame, p.Size, p.Color
			-- Lune stores an explicit Position separately from CFrame.
			local ok, pos = pcall(position, p)
			if ok and pos then cf = CFrame.new(pos) * cf.Rotation end
			local key = p:GetDebugId()
			if not ids[key] then
				serial += 1
				ids[key] = serial
			end
			local shape = "Block"
			if p:IsA("Part") then
				shape = p.Shape.Name
			elseif p:IsA("WedgePart") then
				shape = "Wedge"
			end
			table.insert(parts, {
				id = ids[key], name = p.Name, shape = shape,
				transform = {cf:GetComponents()},
				size = {size.X, size.Y, size.Z},
				color = {color.R, color.G, color.B},
				opacity = 1 - p.Transparency,
			})
		end
		local view, players, messages, datastore = host.view()
		local center = view and view.center
		return {
			parts = parts, time = host.clock(), players = players,
			messages = messages, datastore = datastore,
			center = center and {center.X, center.Y, center.Z},
			height = view and view.height,
			yaw = view and view.yaw,
			pitch = view and view.pitch,
		}
	end
	host.setSampler(function(to)
		local due = math.ceil((to - start) * fps - 1e-7)
		if due > frames then
			emit(snapshot(), due - frames)
			frames = due
		end
	end)
	return function()
		host.setSampler(nil)
		-- Preserve the final pose even for zero-duration checks and assertions.
		emit(snapshot(), 1)
	end
end
