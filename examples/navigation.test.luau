-- A real detour. Remove the obstacle and the direct ray must become clear.
local function part(name, size, center)
	local p = Instance.new("Part")
	p.Name = name
	p.Size = size
	p.Anchored = true
	p.Position = center
	p.Parent = workspace
	return p
end
local V = Vector3.new
local floor = part("Floor", V(80, 1, 80), V(0, -0.5, 0))
local wall = part("Barrier", V(2, 12, 26), V(0, 6, 0))
local start, goal = V(-20, 3, 0), V(20, 3, 0)
assert(workspace:Raycast(start, goal - start).Instance == wall)
local path = game:GetService("PathfindingService"):CreatePath({ AgentHeight = 6, AgentRadius = 2, WaypointSpacing = 4 })
path:ComputeAsync(start, goal)
assert(path.Status == Enum.PathStatus.Success)
local avatar = game:GetService("Players")
	:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
avatar.Parent = workspace
avatar:PivotTo(CFrame.new(start))
local detour = 0
local human = avatar.Humanoid
for _, waypoint in path:GetWaypoints() do
	detour = math.max(detour, math.abs(waypoint.Position.Z))
	human:MoveTo(waypoint.Position)
	assert(human.MoveToFinished:Wait(), "could not reach " .. tostring(waypoint.Position))
end
assert(detour > 13 and (avatar:GetPivot().Position - goal).Magnitude < 1)
assert(human.FloorMaterial == floor.Material)
wall:Destroy()
local filter = RaycastParams.new()
filter.FilterDescendantsInstances = { avatar }
assert(not workspace:Raycast(start, goal - start, filter))
print("Reached goal via", #path:GetWaypoints(), "waypoints")
