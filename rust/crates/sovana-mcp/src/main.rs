//! CLI binary entrypoint for `sovana-mcp` supporting stdio (default) and Streamable HTTP (`--http [addr]`).

use rmcp::ServiceExt;
use sovana_mcp::{SovanaMcpEngine, SovanaMcpServer, build_streamable_http_router};
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

enum TransportMode {
    Stdio,
    Http(String),
}

fn print_help() {
    eprintln!(
        "sovana-mcp {}\n\
         Native Rust MCP server for SOVANA (stdio & Streamable HTTP).\n\n\
         USAGE:\n\
           sovana-mcp [--stdio | --http [ADDR]] [--spec-dir PATH] [--version | --help]\n\n\
         OPTIONS:\n\
           --stdio            Serve JSON-RPC 2.0 over stdin/stdout (default)\n\
           --http [ADDR]      Serve MCP Streamable HTTP on /mcp (default 127.0.0.1:8787)\n\
           --spec-dir PATH    Path to SOVANA specs directory (or set SOVANA_SPEC_DIR)\n\
           -v, --version      Print version and exit\n\
           -h, --help         Print help and exit",
        env!("CARGO_PKG_VERSION")
    );
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();

    let mut args = std::env::args().skip(1);
    let mut mode = TransportMode::Stdio;
    let mut spec_dir: Option<PathBuf> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            "-v" | "--version" => {
                println!("sovana-mcp {}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            "--stdio" => {
                mode = TransportMode::Stdio;
            }
            "--http" => {
                let addr = match args.next() {
                    Some(next) if !next.starts_with('-') => next,
                    Some(next) => {
                        return Err(format!("Unexpected flag '{next}' after --http").into());
                    }
                    None => "127.0.0.1:8787".to_string(),
                };
                mode = TransportMode::Http(addr);
            }
            "--spec-dir" => {
                let p = args
                    .next()
                    .ok_or_else(|| "Missing path after --spec-dir".to_string())?;
                spec_dir = Some(PathBuf::from(p));
            }
            other => {
                return Err(format!("Unknown argument: {other}").into());
            }
        }
    }

    let resolved_specs = SovanaMcpEngine::discover_spec_dir(spec_dir.as_deref())?;
    let engine = Arc::new(SovanaMcpEngine::from_spec_dir(&resolved_specs)?);

    match mode {
        TransportMode::Stdio => {
            tracing::info!(spec_dir = %resolved_specs.display(), "starting sovana-mcp stdio server");
            let server = SovanaMcpServer::new(engine);
            let running = server.serve(rmcp::transport::stdio()).await?;
            running.waiting().await?;
        }
        TransportMode::Http(addr) => {
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            tracing::info!(
                addr = %listener.local_addr()?,
                spec_dir = %resolved_specs.display(),
                "starting sovana-mcp Streamable HTTP server on /mcp"
            );
            let app = build_streamable_http_router(engine);
            axum::serve(listener, app)
                .with_graceful_shutdown(async {
                    let _ = tokio::signal::ctrl_c().await;
                })
                .await?;
        }
    }

    Ok(())
}
