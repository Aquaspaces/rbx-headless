local V = Vector3.new
local function part(center, size)
	local p = Instance.new("Part")
	p.Position = center
	p.Size = size
	p.Anchored = true
	p.Parent = workspace
	return p
end
local start, goal = V(-14, 3, 0), V(14, 7, 0)
part(V(-10, -1, 0), V(20, 2, 12))
local platform = part(V(10, 2, 0), V(20, 4, 12))
local path = game:GetService("PathfindingService"):CreatePath({ AgentHeight = 6, AgentRadius = 2, AgentCanJump = true })
path:ComputeAsync(start, goal)
assert(path.Status == Enum.PathStatus.Success)
local model =
	game.Players:CreateHumanoidModelFromDescription(Instance.new("HumanoidDescription"), Enum.HumanoidRigType.R15)
model.Parent = workspace
model:PivotTo(CFrame.new(start))
local h = model.Humanoid
local jumped = false
task.wait(0.2)
for _, point in path:GetWaypoints() do
	if point.Action == Enum.PathWaypointAction.Jump then
		jumped = true
		h.Jump = true
	end
	h:MoveTo(point.Position)
	assert(h.MoveToFinished:Wait(), tostring(point.Position))
end
task.wait(0.3)
assert(jumped and h.FloorMaterial == platform.Material)
assert((model:GetPivot().Position - goal).Magnitude < 1, tostring(model:GetPivot().Position))
