//! Backend abstraction for the DesignCraft MCP server.

use serde_json::Value;

/// Something that answers headless engine/renderer method calls (`engine.execute`,
/// `document.inspect`, `ui.render`, `app.export`, etc.).
pub trait Backend {
    /// Call one method. `Ok` carries the `result`, `Err` the error message.
    fn call(&mut self, method: &str, params: Value) -> Result<Value, String>;
    /// Write `bytes` to `path` (confining to automation roots when configured).
    fn write_file(&mut self, path: &str, bytes: &[u8]) -> Result<(), String> {
        designcraft_engine::io::write_file(path, bytes)
    }
    /// Short human description ("headless (in-process engine)").
    fn describe(&self) -> String;
}
