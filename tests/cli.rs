use serde_json::Value;
use std::{fs, path::Path, process::Command};

fn invoke(cwd: &Path, args: &[&str], code: i32) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_rbx-headless"))
        .current_dir(cwd)
        .arg("--json")
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    serde_json::from_slice(&out.stdout).unwrap()
}

fn run(args: &[&str], code: i32) -> Value {
    invoke(Path::new("."), args, code)
}

#[test]
fn place_module_paths_and_return_values() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local ok,err = pcall(function() return game.NoSuchMember end)
assert(not ok and type(err) == "string" and err:find("NoSuchMember"))
local token = {}
assert(select(2,pcall(error,token)) == token)
assert(select('#',pcall(function() return nil,1,nil end)) == 4)
local root = game:GetService("ReplicatedStorage")
local function module(parent, name, source)
    local m = Instance.new("ModuleScript")
    m.Name, m.Source, m.Parent = name, source, parent
    return m
end
local v = module(root, "Value", "return { world = game }")
local group = Instance.new("Folder")
group.Name, group.Parent = "Group", root
local entry = module(group, "Entry", [=[
    local v = require("../Value")
    assert(v == require("@game/ReplicatedStorage/Value") and v.world == game)
    assert(v == require("./Sibling") and v == require("@self/Child"))
    assert(v == require(script.Parent.Parent.Value))
    assert(not pcall(require,"./Missing"))
    assert(not pcall(require,"../../../../outside"))
    assert(not pcall(require,"@game/ReplicatedStorage/Group"))
    assert(not pcall(require,"bare"))
    return v
]=])
module(entry,"Child","return require('../../Value')")
module(group,"Sibling","return require('../Value')")
assert(require(v) == require(entry))
local m = module(group,"Types","script:SetAttribute('loaded',true) return nil")
assert(select('#',require(m)) == 1 and m:GetAttribute("loaded"))
m.Source = "error('not cached')"
assert(require(m) == nil)
assert(require(module(group,"False","return false")) == false)
assert(not pcall(require,module(group,"Zero","return")))
assert(not pcall(require,module(group,"Two","return 1,2")))
assert(not pcall(require,module(group,"Cycle","return require('./Cycle')")))
headless.runClients([[
    local v = require(game.ReplicatedStorage.Group.Entry)
    assert(v.world == game and v.seen == nil)
    v.seen = true
]])
assert(require(v).seen == nil)
"#,
        ],
        0,
    );
}

#[test]
fn tool_swap_events_and_handle_rules() {
    run(
        &[
            "--empty",
            "--players",
            "0",
            "-e",
            r#"
local script = Instance.new("Script")
script.Source = "return"
script.Parent = game:GetService("ServerScriptService")
headless.play(1,true)
local p = game.Players.Player1
local h, bag = p.Character.Humanoid, p.Backpack
local a,b = Instance.new("Tool"),Instance.new("Tool")
a.RequiresHandle = false
a.Parent,b.Parent = bag,bag
local events = {}
a.Equipped:Connect(function(mouse)
    assert(mouse == p:GetMouse())
    table.insert(events,"on")
end)
a.Unequipped:Connect(function() table.insert(events,"off") end)
b.Equipped:Connect(function() table.insert(events,"b") end)
h:EquipTool(a)
assert(a.Parent == p.Character and events[1] == "on")
assert(not pcall(function() h:EquipTool(bag) end) and a.Parent == p.Character)
h:EquipTool(b)
assert(a.Parent == bag and b.Parent == p.Character and table.concat(events) == "onoff")
h:UnequipTools()
local handle = Instance.new("Part")
handle.Name, handle.Parent = "Handle", b
h:EquipTool(b)
assert(events[3] == "b")
h:UnequipTools()
h:UnequipTools()
assert(b.Parent == bag)
"#,
        ],
        0,
    );
}

#[test]
fn persistent_loaded_follows_initial_client_scripts() {
    run(
        &[
            "--empty",
            "--players",
            "0",
            "-e",
            r#"
local s = Instance.new("LocalScript")
s.Source = [[
    workspace.PersistentLoaded:Once(function()
        game.Players.LocalPlayer:RequestStreamAroundAsync(Vector3.zero)
        workspace:SetAttribute("Ready", true)
    end)
]]
s.Parent = game:GetService("ReplicatedFirst")
headless.play(1,false)
task.wait()
assert(headless.clientGame(game.Players.Player1).Workspace:GetAttribute("Ready"))
assert(headless.limits.streamingDisabled)
"#,
        ],
        0,
    );
}

#[test]
fn parallel_callbacks_are_marked_serial() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local e = Instance.new("BindableEvent")
local n = 0
local c = e.Event:ConnectParallel(function(x)
    task.synchronize()
    n += x
    task.desynchronize()
end)
assert(typeof(c)=="RBXScriptConnection" and typeof(e.Event)=="RBXScriptSignal")
assert(typeof({})=="table" and typeof(e)=="Instance")
e:Fire(7)
c:Disconnect()
e:Fire(5)
assert(n == 7 and not c.Connected and headless.limits.serialParallelLuau)
assert(not pcall(function() e.Event:ConnectParallel(false) end))
"#,
        ],
        0,
    );
}

#[test]
fn animation_and_removed_part_state() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local track = Instance.new("Animator"):LoadAnimation(Instance.new("Animation"))
track:Play(0, 1, 2)
assert(track.IsPlaying and track.Speed == 2)
track:AdjustSpeed(0)
assert(track.IsPlaying and track.Speed == 0)
track:Stop()
assert(not track.IsPlaying)
local root = Instance.new("Folder")
local child = Instance.new("Folder")
child.Name, child.Parent = "Child", root
local snapshot = root:GetDescendants()
root:Destroy()
assert(snapshot[1].Name == "Child" and snapshot[1].ClassName == "Folder" and snapshot[1].Parent == nil)
assert(not pcall(function() child.Parent = workspace end))
local part = Instance.new("Part")
assert(part.CurrentPhysicalProperties.Density == PhysicalProperties.new(part.Material).Density)
part.CustomPhysicalProperties = PhysicalProperties.new(3, .5, .1)
assert(part.CurrentPhysicalProperties.Density == 3)
"#,
        ],
        0,
    );
}

#[test]
fn utc_clock_and_device_defaults() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local t = DateTime.fromIsoDate("2024-02-29T00:00:00.125Z")
assert(t.UnixTimestampMillis == 1709164800125)
assert(DateTime.fromUniversalTime(2024,2,29).UnixTimestamp == t.UnixTimestamp)
assert(DateTime.fromIsoDate("2023-02-29T00:00:00Z") == nil)
assert(DateTime.fromIsoDate("bad") == nil)
local start = DateTime.now().UnixTimestampMillis
task.wait(.25)
assert(DateTime.now().UnixTimestampMillis == start+250)
assert(DateTime.fromUnixTimestamp(1).UnixTimestampMillis == 1000)
assert(game.PlaceVersion == 0 and game.PrivateServerOwnerId == 0 and game.PrivateServerId == "")
local img = Instance.new("ImageLabel")
img.Image = "rbxassetid://123"
assert(not img.IsLoaded)
headless.preloaded = {[img.Image]=true}
local ready
game:GetService("ContentProvider"):PreloadAsync({img},function(id,status)
    ready = id == img.Image and status == Enum.AssetFetchStatus.Success
end)
assert(ready and img.IsLoaded)
headless.topbarInset = Rect.new(0,0,800,36)
headless.playerInfo = {[1]={LocaleId="fr-fr", AccountAge=30}}
assert(game.Players.Player1.AccountAge == 30 and game.Players.Player2.AccountAge == 0)
headless.runClients([[
    debug.profilebegin("sample")
    local gui = game:GetService("GuiService")
    assert(gui.ReducedMotionEnabled == false and gui.TopbarInset.Height == 36)
    local p = game.Players.LocalPlayer
    assert(gui:GetGuiInset().Y == 36 and gui.PreferredTransparency == 1)
    assert(p.LocaleId == (if p.UserId == 1 then "fr-fr" else "en-us"))
    assert(DateTime.now().UnixTimestamp == os.time())
    debug.profileend()
]])
"#,
        ],
        0,
    );
}

#[test]
fn offline_pass_and_badge_ownership() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local ms = game:GetService("MarketplaceService")
assert(not pcall(ms.UserOwnsGamePassAsync, ms, 1, 10))
headless.passes = {[1] = {[10] = true}, [2] = {}}
assert(ms:UserOwnsGamePassAsync(1,10) and not ms:UserOwnsGamePassAsync(2,10))
local badges = game:GetService("BadgeService")
headless.badges = {[1]={}, [2]={}}
assert(not badges:UserHasBadgeAsync(1,10))
assert(badges:AwardBadgeAsync(1,10) and not badges:AwardBadge(1,10))
assert(badges:UserHasBadgeAsync(1,10) and not badges:UserHasBadgeAsync(2,10))
assert(not pcall(badges.AwardBadgeAsync,badges,3,10))
"#,
        ],
        0,
    );
}

#[test]
fn avatar_group_and_streaming_fixtures() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local fired = false
game.ServerRestartScheduled:Once(function() fired = true end)
game.ServerRestartScheduled:fire()
assert(fired)
local ch = Instance.new("TextChannel")
local p = game.Players.Player1
local players = game.Players
assert(not pcall(players.GetHumanoidDescriptionFromUserId, players, 1))
assert(headless.limits.missingAvatarDescription == 1)
headless.descriptions = {[1]=Instance.new("HumanoidDescription")}
headless.descriptions[1]:SetEmotes({Wave={7}})
headless.descriptions[1]:SetEquippedEmotes({"Wave"})
local d = players:GetHumanoidDescriptionFromUserIdAsync(1)
assert(d:GetEquippedEmotes()[1]=="Wave")
d:GetEmotes().Wave[1] = 99
assert(d:GetEmotes().Wave[1]==7)
assert(p:GetRoleInGroupAsync(9) == "Guest")
headless.ranks = {["1:9"]=12}
headless.roles = {["1:9"]="Tester"}
assert(p:GetRoleInGroup(9) == "Tester" and p:GetRankInGroupAsync(9) == 12)
assert(d ~= headless.descriptions[1] and d:IsA("HumanoidDescription"))
local part = Instance.new("Part")
part.Parent = workspace
p:AddReplicationFocus(part)
assert(headless.hasReplicationFocus(p,part) and not headless.hasReplicationFocus(game.Players.Player2,part))
p:RemoveReplicationFocus(part)
assert(not headless.hasReplicationFocus(p,part) and headless.limits.streamingDisabled)
assert(not pcall(function() p:AddReplicationFocus(ch) end))
"#,
        ],
        0,
    );
}

#[test]
fn channel_membership_and_filter_fixtures() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local p = game.Players.Player1
local ch = Instance.new("TextChannel")
ch.Parent = game:GetService("TextChatService")
local s,added = ch:AddUserAsync(p.UserId)
assert(added and s.UserId == p.UserId and s.CanSend)
local existing,again = ch:AddUserAsync(p.UserId)
assert(s == existing and not again)
headless.chatDisabled = {[2]=true}
assert(not ch:AddUserAsync(2) and not ch:AddUserAsync(100))
local chat = game:GetService("Chat")
assert(not pcall(chat.FilterStringForBroadcast,chat,"hello",p))
assert(headless.limits.missingBroadcastFilter == 1)
headless.broadcastFilters = {hello='#####'}
assert(chat:FilterStringForBroadcast("hello",p)=='#####')
p:Kick("bye")
task.wait()
assert(headless.kicks[1].message == "bye" and p.Parent == nil)
assert(#ch:GetChildren() == 0)
"#,
        ],
        0,
    );
}

#[test]
fn unreliable_events_reach_the_intended_client() {
    run(
        &[
            "--empty",
            "--players",
            "2",
            "-e",
            r#"
local r=Instance.new("UnreliableRemoteEvent")
r.Parent=game:GetService("ReplicatedStorage")
r.OnServerEvent:Connect(function(p,id)
    assert(p.UserId==id)
    r:FireClient(p,id)
end)
headless.runClients([[
    local r=game.ReplicatedStorage.UnreliableRemoteEvent
    local id=game.Players.LocalPlayer.UserId
    local seen
    r.OnClientEvent:Connect(function(x) seen=x end)
    r:FireServer(id)
    assert(seen==id)
]])
assert(headless.limits.losslessUnreliableDelivery==4)
"#,
        ],
        0,
    );
}

#[test]
fn parallel_workers_have_private_state_and_stable_reports() {
    let r = run(
        &[
            "--empty",
            "-j",
            "8",
            "--seed",
            "42",
            "--repeat",
            "20",
            "--players",
            "3",
            "-e",
            r#"
        local store = game:GetService("DataStoreService"):GetDataStore("Profile")
        assert(store:GetAsync("user") == nil)
        local data = {coins={10}}
        store:SetAsync("user", data)
        data.coins[1] = 0
        assert(store:GetAsync("user").coins[1] == 10)
        assert(not workspace:GetAttribute("seen"))
        workspace:SetAttribute("seen",true)
        assert(#game:GetService("Players"):GetPlayers() == 3)
        print(headless.seed)
    "#,
        ],
        0,
    );
    assert_eq!(r["passed"], 20);
    for (i, row) in r["results"].as_array().unwrap().iter().enumerate() {
        assert_eq!(row["seed"], 42 + i);
        assert_eq!(row["log"].as_str().unwrap().trim(), (42 + i).to_string());
    }
}

#[test]
fn events_players_and_virtual_time() {
    run(
        &[
            "--empty",
            "--players",
            "0",
            "-e",
            r#"
        local players = game:GetService("Players")
        local remote = Instance.new("RemoteEvent")
        local count = 0
        players.PlayerAdded:Once(function(p) count += 1 end)
        local p = headless.join(42, "Tester")
        assert(count==1 and players:GetPlayerByUserId(42) == p)
        local event = Instance.new("BindableEvent")
        remote.OnServerEvent:Connect(function(from,x)
            task.delay(30, function()
                remote:FireClient(from, x+1)
                event:Fire(x)
            end)
        end)
        headless.send(p, remote, 41)
        assert(event.Event:Wait()==41 and os.clock()==30)
        assert(headless.messages[1].player == p and headless.messages[1].args[1] == 42)
        local h = game:GetService("RunService").Heartbeat
        assert(h:Wait() > 0)
        headless.leave(p)
        assert(#players:GetPlayers()==0)
        local timer = task.delay(1, function() error("cancelled") end)
        task.cancel(timer)
        task.wait(2)
    "#,
        ],
        0,
    );
}

#[test]
fn rejects_failures_and_stalls() {
    for (source, reason) in [
        (
            "task.spawn(function() task.wait(); error('delayed') end)",
            "delayed",
        ),
        ("task.defer(function() error('deferred') end)", "deferred"),
        ("task.delay(30,function() error('timer') end)", "timer"),
        ("return false", "Test must"),
        ("require('./absent')", "Cannot resolve"),
        ("Instance.new('BindableEvent').Event:Wait()", "stalled"),
        (
            "print('[AUTOTEST] SUMMARY passed=1 failed=1')",
            "AutoTest reported",
        ),
        ("print('[AUTOTEST] PASS money')", "Missing AutoTest"),
        ("workspace:WaitForChild('absent')", "Missing child"),
        ("local x = ", "syntax error"),
    ] {
        let r = run(&["--empty", "-e", source], 1);
        assert!(
            r["results"][0]["log"].as_str().unwrap().contains(reason),
            "{r}"
        );
    }
}

#[test]
fn hung_test_does_not_kill_its_neighbor() {
    let r = run(
        &[
            "--empty",
            "--timeout",
            "1",
            "--repeat",
            "2",
            "-e",
            "if headless.seed == 1 then while true do end end",
        ],
        1,
    );
    assert_eq!(r["passed"], 1);
    assert!(
        r["results"][0]["log"]
            .as_str()
            .unwrap()
            .contains("Timed out")
    );
}

#[test]
fn discovers_tests_and_relative_requires() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    fs::create_dir_all(path.join("tests/headless/sub")).unwrap();
    invoke(path, &[], 2);
    fs::write(path.join("tests/headless/util.luau"), "return {}").unwrap();
    fs::write(
        path.join("tests/headless/sub/check.spec.luau"),
        "assert(require('../util') == require('../util'))",
    )
    .unwrap();
    fs::write(
        path.join("tests/headless/check_test.lua"),
        "return function() assert(true) end",
    )
    .unwrap();
    assert_eq!(invoke(path, &[], 0)["passed"], 2);
}

#[test]
fn loads_place_and_preserves_script_context() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    fs::write(path.join("default.project.json"),r#"{"name":"Test","tree":{"$className":"DataModel","ReplicatedStorage":{"$className":"ReplicatedStorage","A":{"$path":"a.luau"},"B":{"$path":"b.luau"}}}}"#).unwrap();
    fs::write(
        path.join("a.luau"),
        "return {value=require(script.Parent.B)}",
    )
    .unwrap();
    fs::write(path.join("b.luau"), "return script.Name").unwrap();
    invoke(path, &["--check"], 0);
    invoke(
        path,
        &[
            "-e",
            r#"
        local root=game:GetService("ReplicatedStorage")
        local a=require(root:WaitForChild("A"))
        assert(a.value=="B" and a==require(root.A))
    "#,
        ],
        0,
    );
    fs::write(path.join("b.luau"), "local x =").unwrap();
    invoke(path, &["--check"], 1);
    fs::write(path.join("b.luau"), "return require(script.Parent.A)").unwrap();
    let r = invoke(path, &["-e", "require(game.ReplicatedStorage.A)"], 1);
    assert!(
        r["results"][0]["log"]
            .as_str()
            .unwrap()
            .contains("Circular require")
    );
}

#[test]
fn multiplayer_and_disaster_examples() {
    run(
        &[
            "--empty",
            "--clients",
            "12",
            "examples/multiplayer.test.luau",
            "examples/datastore.test.luau",
        ],
        0,
    );
}

#[test]
fn public_tree_and_client_lifetime() {
    run(
        &[
            "--empty",
            "--clients",
            "2",
            "-e",
            r#"
        local players=game:GetService("Players")
        local p=players.Player1
        local priv=Instance.new("Folder")
        priv.Name="Private"
        priv.Parent=game:GetService("ServerStorage")
        local rs=game:GetService("ReplicatedStorage")
        local val=Instance.new("IntValue")
        val.Name="Round"; val.Value=1; val.Parent=rs
        local script=Instance.new("LocalScript")
        script.Source="_G.ready=game.Players.LocalPlayer.UserId"
        script.Parent=game:GetService("StarterPlayer")
        headless.startClient(p,script)
        assert(headless.client(p,[[
            assert(not game:GetService("ServerStorage"):FindFirstChild("Private"))
            assert(not pcall(function() game:GetService("DataStoreService"):GetDataStore("test") end))
            assert(game.ReplicatedStorage.Round.Value==1)
            task.delay(1,function() error("stale client timer") end)
            return _G.ready
        ]])==1)
        val.Value=2
        workspace:SetAttribute("Round",2)
        headless.sync()
        assert(headless.client(p,[[return game.ReplicatedStorage.Round.Value+workspace:GetAttribute("Round")]])==4)
        headless.client(players.Player2, [[
            game.Players.PlayerRemoving:Connect(function(player) _G.left = player.UserId end)
            game.Players.PlayerAdded:Connect(function(player) _G.entered = player.UserId end)
        ]])
        headless.leave(p)
        assert(not pcall(headless.client,p,"return 1"))
        local p2=headless.join(1)
        headless.client(players.Player2,"assert(_G.left==1 and _G.entered==1)")
        headless.client(p2,"assert(_G.ready==nil)")
        task.wait(2)
    "#,
        ],
        0,
    );
}

#[test]
fn configurable_seeded_faults() {
    let options = [
        "--empty",
        "--seed",
        "17",
        "--simulate-outage",
        "1",
        "--datastore-latency",
        "5",
        "--datastore-error-rate",
        "0.25",
        "--datastore-budget",
        "20",
        "-e",
        r#"
        local db=game:GetService("DataStoreService"):GetDataStore("X")
        assert(not pcall(db.GetAsync,db,"a"))
        assert(math.abs(os.clock()-0.005)<1e-6)
        task.wait(1)
        for _=1,21 do print(pcall(db.IncrementAsync,db,"a")) end
        local s=headless.datastore.stats()
        assert(s.injected>0 and s.injected<20 and s.throttled==1 and s.outage==1)
        assert(s.succeeded+s.injected==20)
    "#,
    ];
    assert_eq!(
        run(&options, 0)["results"][0]["log"],
        run(&options, 0)["results"][0]["log"]
    );
    for p in ["NaN", "1.01", "infinity"] {
        assert!(
            !Command::new(env!("CARGO_BIN_EXE_rbx-headless"))
                .args(["--datastore-error-rate", p, "-e", "print(1)"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }
}

#[test]
fn clients_run_concurrently_and_background_errors_fail() {
    run(
        &[
            "--empty",
            "--clients",
            "10",
            "-e",
            r#"
        headless.runClients("task.wait(5); assert(time()==5)")
    "#,
        ],
        0,
    );
    let report = run(
        &[
            "--empty",
            "--duration",
            "10",
            "-e",
            r#"
        headless.startClient(game.Players.Player1,"task.wait(5); error('background client failure')")
    "#,
        ],
        1,
    );
    assert!(
        report["results"][0]["log"]
            .as_str()
            .unwrap()
            .contains("background client failure")
    );
}

#[test]
fn bundled_shop_example() {
    let project = "examples/shop/default.project.json";
    run(&["--project", project, "--check"], 0);
    let result = run(
        &[
            "--project",
            project,
            "--clients",
            "4",
            "examples/shop/checkout.test.luau",
        ],
        0,
    );
    assert!(
        result["results"][0]["log"]
            .as_str()
            .unwrap()
            .contains("Checkout passed")
    );
}

#[test]
fn play_saved_places_and_rojo_with_isolated_clients() {
    let dir = tempfile::tempdir().unwrap();
    let test = Path::new("examples/play/round.test.luau")
        .canonicalize()
        .unwrap();
    for name in ["local.rbxl", "local.rbxlx"] {
        let path = dir.path().join(name);
        let built = Command::new("rojo")
            .args(["build", "examples/play", "-o"])
            .arg(&path)
            .output()
            .unwrap();
        assert!(built.status.success(), "{built:?}");
        let result = run(
            &[
                "--play",
                path.to_str().unwrap(),
                "--players",
                "3",
                test.to_str().unwrap(),
                "--fail-on-warn",
                "--repeat",
                "2",
            ],
            0,
        );
        for r in result["results"].as_array().unwrap() {
            assert_eq!(r["simulation"]["messages"], 3);
            assert_eq!(
                r["simulation"]["clientScripts"].as_array().unwrap().len(),
                13
            );
            assert_eq!(r["simulation"]["players"], 3);
        }
        if name == "local.rbxl" {
            let r = invoke(dir.path(), &["--play", "--duration", "1"], 0);
            assert_eq!(r["results"][0]["simulation"]["time"], 1);
        }
    }
    let result = invoke(dir.path(), &["--play"], 2);
    assert!(
        result["error"]
            .as_str()
            .unwrap()
            .contains("Multiple projects")
    );
    let r = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--server-only",
            "--players",
            "2",
            "-e",
            "assert(game.Players.Player2:GetAttribute('Joined') and game.Players.Player2.Character)",
        ],
        0,
    );
    assert_eq!(r["results"][0]["simulation"]["messages"], 0);
}

#[test]
fn play_preserves_diagnostics_on_failures() {
    let r = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "1",
            "-e",
            "warn('[AUTOTEST] World module failed: missing dependency')",
        ],
        1,
    );
    assert_eq!(r["results"][0]["simulation"]["warnings"], 1);
    let r = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "1",
            "-e",
            "headless.client(game.Players.Player1,[[error('client error')]])",
        ],
        1,
    );
    assert!(
        r["results"][0]["log"]
            .as_str()
            .unwrap()
            .contains("client error")
    );
    assert_eq!(r["results"][0]["simulation"]["players"], 1);
}

#[test]
fn play_accepts_only_local_numeric_model_fixtures_and_reports_missing_ones() {
    let models = tempfile::tempdir().unwrap();
    fs::write(models.path().join("42.rbxmx"),r#"<roblox version="4"><Item class="Part" referent="RBX1"><Properties><string name="Name">Example</string></Properties></Item></roblox>"#).unwrap();
    let fixture = models.path().to_str().unwrap();
    let src = r#"local service=game:GetService("InsertService")
        local a=service:LoadAsset(42)
        assert(a.Example:IsA("Part"))
        a:Destroy()
        assert(service:LoadAsset(42).Example:IsA("Part"))"#;
    run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--strict",
            "--assets",
            fixture,
            "--duration",
            "1",
            "-e",
            src,
        ],
        0,
    );
    let r = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--strict",
            "--assets",
            fixture,
            "-e",
            "assert(not pcall(function() game:GetService('InsertService'):LoadAsset(43) end))",
        ],
        1,
    );
    assert_eq!(r["results"][0]["simulation"]["limits"]["missingAsset"], 1);
    let r = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--strict",
            "--duration",
            "0",
        ],
        1,
    );
    assert_eq!(
        r["results"][0]["simulation"]["waiting"][0],
        "Players.Player1.Score"
    );
}

#[test]
fn play_keyboard_and_character_are_local_to_the_recipient() {
    run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "2",
            "-e",
            r#"
        local p=game.Players.Player1
        local q=game.Players.Player2
        headless.client(p,[[game:GetService("UserInputService").InputBegan:Connect(function(input) _G.key=input.KeyCode end)]])
        headless.key(p,Enum.KeyCode.E,true)
        local check=[[return game:GetService("UserInputService"):IsKeyDown(Enum.KeyCode.E)]]
        assert(headless.client(p,check) and not headless.client(q,check))
        assert(headless.client(p,"return _G.key==Enum.KeyCode.E"))
        headless.key(p,Enum.KeyCode.E,false)
        assert(not headless.client(p,check))
    "#,
        ],
        0,
    );
}

#[test]
fn play_maps_fresh_remote_references_and_keeps_server_storage_private() {
    run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "1",
            "-e",
            r#"
        local p=game.Players.Player1
        local ready=game.ReplicatedStorage.Ready
        local remote=Instance.new("RemoteEvent")
        remote.Name="Check" remote.Parent=game.ReplicatedStorage
        task.wait(.1)
        headless.client(p,[[
            game.ReplicatedStorage.Check.OnClientEvent:Connect(function(data)
                assert(data.part.Parent==workspace.Build and data.part.Name=="Wheel")
                assert(data.secret==nil)
                _G.delivered=true
            end)
        ]])
        local m=Instance.new("Model") m.Name="Build" m.Parent=workspace
        local part=Instance.new("Part") part.Name="Wheel" part.Parent=m
        local private=Instance.new("Part") private.Parent=game:GetService("ServerStorage")
        remote:FireClient(p,{part=part,secret=private})
        assert(headless.client(p,"return _G.delivered"))
    "#,
        ],
        0,
    );
}

#[test]
fn play_handles_late_replication_and_distinguishes_unresolved_startup() {
    run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "1",
            "-e",
            r#"
        task.delay(6,function()
            local v=Instance.new("Folder")
            v.Name="Late"
            v.Parent=workspace
        end)
        assert(headless.client(game.Players.Player1,[[return workspace:WaitForChild("Late").Name]])=="Late")
    "#,
        ],
        0,
    );
    let r = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "1",
            "-e",
            r#"
        headless.startClient(game.Players.Player1,[[workspace:WaitForChild("Never")]])
        task.wait(6)
    "#,
        ],
        1,
    );
    assert!(
        r["results"][0]["log"]
            .as_str()
            .unwrap()
            .contains("Workspace.Never")
    );
}

#[test]
fn play_control_adapter_tracks_pressed_keys() {
    run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--players",
            "1",
            "-e",
            r#"
        local p=game.Players.Player1
        headless.key(p,Enum.KeyCode.W,true)
        assert(headless.client(p,[[
            local ctl=require(game.Players.LocalPlayer.PlayerScripts.PlayerModule):GetControls()
            assert(ctl:GetMoveVector()==-Vector3.zAxis)
            ctl:Disable()
            return ctl:GetMoveVector()==Vector3.zero
        ]]))
        assert(headless.status().limits.keyboardControls==1)
    "#,
        ],
        0,
    );
}

#[test]
fn input_priority_and_local_product_data() {
    run(
        &[
            "--play",
            "-p",
            "examples/play",
            "-e",
            r#"
        local p = game.Players.Player1
        headless.products={[17]={Name="Trial"}}
        headless.client(p,[[
            local m=game:GetService("MarketplaceService")
            assert(m:GetProductInfo(17).Name=="Trial")
            local c=game:GetService("ContextActionService")
            c:BindActionAtPriority("first",function() _G.winner=1 return Enum.ContextActionResult.Sink end,false,3000,Enum.KeyCode.E)
            c:BindAction("second",function() _G.winner=2 end,false,Enum.KeyCode.E)
        ]])
        headless.key(p,Enum.KeyCode.E,true)
        assert(headless.client(p,"return _G.winner")==1)
    "#,
        ],
        0,
    );
}

#[test]
fn play_clock_warmup_is_explicit_and_reported() {
    let report = run(
        &[
            "--play",
            "-p",
            "examples/play",
            "--warmup",
            "3",
            "--duration",
            "1",
            "-e",
            "assert(os.clock()==3)",
        ],
        0,
    );
    assert_eq!(report["results"][0]["simulation"]["warmup"], 3);
    assert_eq!(report["results"][0]["simulation"]["time"], 4);
}
