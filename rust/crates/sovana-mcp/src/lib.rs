//! Native Rust MCP server (`sovana-mcp`) built on `rmcp` (stdio + Streamable HTTP)
//! exposing SOVANA's deterministic ephemeris, Vietnam GIS, and Eastern calculation engine.

pub mod dossier;
pub mod engine;
pub mod server;

pub use dossier::ManageDossierParams;
pub use engine::SovanaMcpEngine;
pub use server::{SovanaMcpServer, build_streamable_http_router};
