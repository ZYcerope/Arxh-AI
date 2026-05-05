// =============================================================================
// ARXH AI - Main Entry Point (Rust Infrastructure)
// Connects to Mojo AI Core via FFI
// =============================================================================

mod lib;
mod server;
mod crawler;
mod rag;
mod compute;

use lib::{DataStore, MojoBridge, SystemMonitor, TaskScheduler};
use server::create_server;
use std::sync::Arc;
use tracing::{info, error};

#[tokio::main]
async fn main() {
    // Initialize logging
    tracing_subscriber::fmt()
        .with_env_filter("arxh_ai=info")
        .init();

    print_banner();

    info!("🔥 ARXH AI Infrastructure Starting...");

    // Initialize Mojo Bridge (FFI to Mojo AI Core)
    info!("[1/5] Initializing Mojo AI Core via FFI...");
    let mojo_bridge = match MojoBridge::new() {
        Ok(bridge) => {
            info!("✅ Mojo Bridge initialized successfully");
            Arc::new(bridge)
        }
        Err(e) => {
            error!("❌ Failed to initialize Mojo Bridge: {}", e);
            error!("⚠️  Running in standalone mode without Mojo integration");
            // For now, we continue without Mojo - in production, this would exit
            std::process::exit(1);
        }
    };

    // Initialize Data Store
    info!("[2/5] Initializing Data Store...");
    let data_store = Arc::new(DataStore::new());
    info!("✅ Data Store ready");

    // Initialize System Monitor
    info!("[3/5] Initializing System Monitor...");
    let monitor = Arc::new(SystemMonitor::new());
    info!("✅ System Monitor active");

    // Initialize Task Scheduler
    info!("[4/5] Initializing Task Scheduler...");
    let (_scheduler, _result_rx) = TaskScheduler::new(Arc::clone(&mojo_bridge));
    info!("✅ Task Scheduler ready");

    // Create Web Server
    info!("[5/5] Starting Web Server...");
    let app = create_server(mojo_bridge, data_store, monitor).await;
    
    let addr = "0.0.0.0:8080";
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    
    info!("");
    info!("╔══════════════════════════════════════════════════════════╗");
    info!("║  🚀 ARXH AI SYSTEM READY                                  ║");
    info!("║                                                          ║");
    info!("║  🌐 Web Interface:  http://localhost:8080/               ║");
    info!("║  📊 API Endpoint:   http://localhost:8080/api/           ║");
    info!("║  💓 Health Check:   http://localhost:8080/health         ║");
    info!("║  🔌 WebSocket:      ws://localhost:8080/ws               ║");
    info!("║                                                          ║");
    info!("║  📖 API Documentation:                                   ║");
    info!("║    POST /api/query     - Query the AI                    ║");
    info!("║    POST /api/ingest   - Add documents to knowledge      ║");
    info!("║    POST /api/autonomous - Run autonomous AI session      ║");
    info!("║    GET  /api/stats    - System statistics               ║");
    info!("╚══════════════════════════════════════════════════════════╝");
    info!("");

    axum::serve(listener, app).await.unwrap();
}

fn print_banner() {
    println!(r#"
    ╔══════════════════════════════════════════════════════════════╗
    ║                                                              ║
    ║     ▄▄▄       ██▀███   ▒██   ██▒ ██░ ██  ▄▄▄       ██▓      ║
    ║    ▒████▄    ▓██ ▒ ██▒▒▒ █ █ ▒░▓██░ ██▒▒████▄    ▓██▒      ║
    ║    ▒██  ▀█▄  ▓██ ░▄█ ▒░░  █   ░▒██▀▀██░▒██  ▀█▄  ▒██░      ║
    ║    ░██▄▄▄▄██ ▒██▀▀█▄    ░ █ █ ▒ ░▓█ ░██ ░██▄▄▄▄██ ▒██░      ║
    ║     ▓█   ▓██▒░██▓ ▒██▒▒██▒ ▒██▒░▓█▒░██▓ ▓█   ▓██▒░██████▒   ║
    ║     ▒▒   ▓▒█░░ ▒▓ ░▒▓░▒▒ ░ ░▓ ░ ▒ ░░▒░▒ ▒▒   ▓▒█░░ ▒░▓  ░   ║
    ║      ▒   ▒▒ ░  ░▒ ░ ▒░░░   ░▒ ░ ▒ ░▒░ ░  ▒   ▒▒ ░░ ░ ▒  ░   ║
    ║      ░   ▒      ░   ░  ░    ░   ░  ░░ ░  ░   ▒     ░ ░      ║
    ║          ░  ░   ░      ░    ░   ░  ░  ░      ░  ░    ░  ░   ║
    ║                                                              ║
    ║           A U T O N O M O U S   I N T E L L I G E N C E     ║
    ║                                                              ║
    ║         🦀 Rust Infrastructure + 🔥 Mojo AI Core            ║
    ║                                                              ║
    ╚══════════════════════════════════════════════════════════════╝
    "#);
}
