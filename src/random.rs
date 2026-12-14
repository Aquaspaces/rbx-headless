// Separate PCG-XSH-RR streams. The increment and the integer/double draw
// widths follow Luau's VM/src/lmathlib.cpp. No connection to a Roblox RNG.
use mlua::{Lua, Result, Table};
pub fn install(lua: &Lua, host: &Table) -> Result<()> {
    host.set(
        "stream",
        lua.create_function(|lua, seed: f64| {
            if !seed.is_finite() {
                return Err(mlua::Error::runtime("invalid seed"));
            }
            let mut state = 105u64.wrapping_add(seed.floor() as i64 as u64);
            let mut draw = move || {
                let x = state;
                state = x.wrapping_mul(6364136223846793005).wrapping_add(105);
                ((((x >> 18) ^ x) >> 27) as u32).rotate_right((x >> 59) as u32)
            };
            draw();
            lua.create_function_mut(move |_, width: Option<u32>| {
                if let Some(width) = width {
                    return Ok(((draw() as u64 * width as u64) >> 32) as f64);
                }
                let x = draw() as u64 | ((draw() as u64) << 32);
                Ok(x as f64 / 18446744073709551616.0)
            })
        })?,
    )
}
