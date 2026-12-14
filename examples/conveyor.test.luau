-- A photoelectric gate counts each parcel once, even while it spans the beam.
local V, C, rgb = Vector3.new, CFrame.new, Color3.fromRGB
local function part(name, size, cf, color, shape)
	local p = Instance.new("Part")
	p.Name, p.Anchored, p.Size, p.CFrame, p.Color = name, true, size, cf, color
	if shape then p.Shape = shape end
	p.Parent = workspace
	return p
end
local ink, steel, blue = rgb(31, 47, 65), rgb(162, 182, 194), rgb(28, 102, 182)
local amber, mint, white = rgb(255, 155, 44), rgb(42, 232, 153), rgb(246, 244, 229)
headless.camera = { center = V(0, 2.1, 0), height = 12, pitch = 25, yaw = 26 }
part("Base", V(18, 0.5, 7), C(0, -0.25, 0), blue)
part("Deck", V(17.8, 0.12, 6.8), C(0, 0.06, 0), steel)
part("Belt", V(16, 0.4, 3), C(0, 1.32, 0), ink)
for _, z in {-1.65, 1.65} do
	for _, x in {-7, -3, 3, 7} do
		part("Foot", V(0.68, 0.25, 0.7), C(x, 0.245, z), ink)
		part("Leg", V(0.42, 0.9, 0.44), C(x, 0.8, z), blue)
	end
	part("Rail", V(16.6, 0.68, 0.32), C(0, 1.43, z), white)
	part("Stripe", V(16.6, 0.12, 0.34), C(0, 1.36, z), amber)
	part("Gate", V(0.8, 3.2, 0.5), C(0, 3.35, z), blue)
end
for x = -8, 8, 0.5 do
	part("Roller", V(3, 0.46, 0.46), C(x, 1.6, 0) * CFrame.Angles(0, math.pi / 2, 0), steel, Enum.PartType.Cylinder)
end
part("Scanner", V(1.1, 0.72, 4.3), C(0, 5.1, 0), ink)
local lamp = part("Light", V(0.76, 0.33, 0.76), C(0, 5.6, 0), amber, Enum.PartType.Ball)
local beam = part("Beam", V(0.06, 2.92, 3), C(0, 3.29, 0), mint)
beam.Transparency = 0.6
local parcel = part("Parcel", V(2, 1.8, 2), C(), rgb(221, 142, 69))
local tape = part("Tape", V(0.38, 1.82, 2.02), C(), white)
local label = part("Label", V(0.5, 0.38, 0.02), C(), white)
local count, blocked = 0, false
for i = 0, 120 do
	local x = -7 + 14 * i / 120
	parcel.CFrame = C(x, 2.73, 0)
	tape.CFrame = parcel.CFrame
	label.CFrame = C(x + 0.57, 3.15, 1.01)
	local inside = math.abs(parcel.CFrame.X - beam.CFrame.X) <= parcel.Size.X / 2
	if inside and not blocked then count += 1 end
	blocked = inside
	lamp.Color = if blocked then mint else amber
	if i < 120 then task.wait(1/30) end
end
assert(count == 1 and not blocked)
