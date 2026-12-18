//! DesignCraft's headless MCP server for agentic AI clients (Antigravity, Claude Code, OpenCode).
//!
//! [Model Context Protocol](https://modelcontextprotocol.io) over stdio: newline-delimited
//! JSON-RPC 2.0, hand-written (no async runtime). [`Headless`] hosts an in-process
//! [`designcraft_engine::Session`] and [`designcraft_render::Renderer`] so agents can create,
//! inspect, style, and export documents directly without any GUI.
//!
//! Entry points: [`Server::serve`] (stdio loop) and [`Server::handle_line`] (one message).
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

mod backend;
mod headless;
mod server;
mod tools;

pub use backend::Backend;
pub use headless::Headless;
pub use server::{PROTOCOL_VERSION, Server};
pub use tools::{ToolResult, call_tool, tool_definitions};

#[cfg(test)]
mod tests;
