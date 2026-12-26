use wasmtime::{Config, Engine, component::Component};

use crate::{
    admission, bare,
    error::Result,
    limits::Limits,
    shape::{ComponentShape, incompatible},
};

pub fn inspect(bytes: &[u8], limits: &Limits) -> Result<ComponentShape> {
    admission::scan(bytes, limits.max_component_bytes)?;
    let engine = Engine::new(&Config::new()).map_err(|error| incompatible(error.to_string()))?;
    let copy = bare::without_code(&engine, bytes)?;
    let component =
        Component::new(&engine, copy).map_err(|error| incompatible(format!("{error:#}")))?;
    admission::inspect(&engine, &component, limits.max_value_depth)
}
