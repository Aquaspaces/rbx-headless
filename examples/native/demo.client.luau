local camera = workspace.CurrentCamera
camera.CameraType = Enum.CameraType.Scriptable
local block = Instance.new("Part")
block.Anchored = true
block.Size = Vector3.new(4,4,4)
block.Color = Color3.fromRGB(240,90,35)
block.Parent = workspace
game:GetService("RunService").RenderStepped:Connect(function()
 camera.CFrame = CFrame.lookAt(Vector3.new(8,7,12),Vector3.new(0,3,0))
 block.CFrame = CFrame.new(math.cos(time()*2)*5,3,0)*CFrame.Angles(0,time(),0)
end)
print("RBX_TEST_CLIENT_STARTED")
