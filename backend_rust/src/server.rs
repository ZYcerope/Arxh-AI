// =============================================================================
// ARXH AI - Web Server (Rust)
// REST API and WebSocket for AI System
// =============================================================================

use axum::{
    extract::{Path, Query, State, WebSocketUpgrade},
    response::{Html, IntoResponse, Json},
    routing::{get, post},
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};

use crate::{DataStore, Document, HealthStatus, MojoBridge, SystemMonitor, TaskScheduler};

// =============================================================================
// API Request/Response Types
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct QueryRequest {
    pub query: String,
    pub context_limit: Option<usize>,
}

#[derive(Debug, Serialize)]
pub struct QueryResponse {
    pub response: String,
    pub processing_time_ms: u64,
    pub sources: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct IngestRequest {
    pub documents: Vec<String>,
    pub source: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct IngestResponse {
    pub success: bool,
    pub documents_ingested: usize,
}

#[derive(Debug, Deserialize)]
pub struct AutonomousRequest {
    pub duration_seconds: f64,
    pub task_description: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct AutonomousResponse {
    pub success: bool,
    pub session_id: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
pub struct SystemStats {
    pub uptime_seconds: u64,
    pub documents_stored: usize,
    pub vectors_indexed: usize,
    pub mojo_status: String,
}

// =============================================================================
// Shared Application State
// =============================================================================

pub struct AppState {
    pub mojo_bridge: Arc<MojoBridge>,
    pub data_store: Arc<DataStore>,
    pub monitor: Arc<SystemMonitor>,
    pub broadcast_tx: broadcast::Sender<String>,
}

// =============================================================================
// Route Handlers
// =============================================================================

/// Health check endpoint
async fn health_check(State(state): State<Arc<AppState>>) -> Json<HealthStatus> {
    let status = state.monitor.health_check();
    Json(status)
}

/// Query the AI system
async fn query_ai(
    State(state): State<Arc<AppState>>,
    Json(request): Json<QueryRequest>,
) -> impl IntoResponse {
    let start = std::time::Instant::now();
    
    println!("[API] 🔍 Query received: {}", request.query);
    
    // Process through Mojo bridge
    match state.mojo_bridge.process_query(&request.query) {
        Ok(response) => {
            let processing_time = start.elapsed().as_millis() as u64;
            
            let result = QueryResponse {
                response,
                processing_time_ms: processing_time,
                sources: vec!["Mojo Neural Engine".to_string(), "Knowledge Base".to_string()],
            };
            
            // Broadcast to WebSocket clients
            let _ = state.broadcast_tx.send(format!("Query processed in {}ms", processing_time));
            
            Json(json!(result))
        }
        Err(e) => {
            Json(json!({
                "error": format!("Processing failed: {}", e),
                "status": "error"
            }))
        }
    }
}

/// Ingest documents into the knowledge base
async fn ingest_documents(
    State(state): State<Arc<AppState>>,
    Json(request): Json<IngestRequest>,
) -> impl IntoResponse {
    println!("[API] 📥 Ingesting {} documents", request.documents.len());
    
    // Store in local data store
    let source = request.source.unwrap_or_else(|| "api".to_string());
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    
    for (i, content) in request.documents.iter().enumerate() {
        let doc = Document {
            id: format!("doc_{}_{}", timestamp, i),
            content: content.clone(),
            source: source.clone(),
            timestamp,
            embedding: None,
        };
        state.data_store.insert(doc);
    }
    
    // Also send to Mojo
    match state.mojo_bridge.ingest_documents(&request.documents) {
        Ok(_) => {
            let result = IngestResponse {
                success: true,
                documents_ingested: request.documents.len(),
            };
            Json(json!(result))
        }
        Err(e) => {
            Json(json!({
                "error": format!("Ingestion failed: {}", e),
                "success": false,
                "documents_ingested": 0
            }))
        }
    }
}

/// Start autonomous AI session
async fn run_autonomous(
    State(state): State<Arc<AppState>>,
    Json(request): Json<AutonomousRequest>,
) -> impl IntoResponse {
    println!("[API] 🤖 Starting autonomous session for {}s", request.duration_seconds);
    
    let session_id = format!("session_{}", uuid::Uuid::new_v4());
    
    // Run in background task
    let bridge = Arc::clone(&state.mojo_bridge);
    let duration = request.duration_seconds;
    let tx = state.broadcast_tx.clone();
    let session_id_clone = session_id.clone();
    
    tokio::spawn(async move {
        let _ = tx.send(format!("Autonomous session {} started", session_id_clone));
        
        match bridge.run_autonomous(duration) {
            Ok(_) => {
                let _ = tx.send(format!("Autonomous session {} completed", session_id_clone));
            }
            Err(e) => {
                let _ = tx.send(format!("Autonomous session {} failed: {}", session_id_clone, e));
            }
        }
    });
    
    let result = AutonomousResponse {
        success: true,
        session_id,
        message: "Autonomous session started".to_string(),
    };
    
    Json(json!(result))
}

/// Get system statistics
async fn get_stats(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let (doc_count, vec_count) = state.data_store.stats();
    
    let mojo_stats = state.mojo_bridge.get_stats().unwrap_or_else(|_| "Unknown".to_string());
    
    let stats = SystemStats {
        uptime_seconds: state.monitor.uptime_seconds(),
        documents_stored: doc_count,
        vectors_indexed: vec_count,
        mojo_status: mojo_stats,
    };
    
    Json(json!(stats))
}

/// WebSocket handler for real-time updates
async fn websocket_handler(
    ws: WebSocketUpgrade,
    State(state): State<Arc<AppState>>,
) -> impl IntoResponse {
    ws.on_upgrade(|socket| handle_socket(socket, state))
}

use axum::extract::ws::{Message, WebSocket};

async fn handle_socket(mut socket: WebSocket, state: Arc<AppState>) {
    println!("[WebSocket] 🔌 Client connected");
    
    let mut rx = state.broadcast_tx.subscribe();
    
    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(text) => {
                        if socket.send(Message::Text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        // Echo back or process client message
                        let response = format!("Received: {}", text);
                        if socket.send(Message::Text(response)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => continue,
                }
            }
        }
    }
    
    println!("[WebSocket] 🔌 Client disconnected");
}

/// Serve the web interface
async fn serve_interface() -> Html<&'static str> {
    Html(include_str!("../static/index.html"))
}

// =============================================================================
// Server Initialization
// =============================================================================

pub async fn create_server(
    mojo_bridge: Arc<MojoBridge>,
    data_store: Arc<DataStore>,
    monitor: Arc<SystemMonitor>,
) -> Router {
    let (broadcast_tx, _) = broadcast::channel::<String>(100);
    
    let state = Arc::new(AppState {
        mojo_bridge,
        data_store,
        monitor,
        broadcast_tx,
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/", get(serve_interface))
        .route("/health", get(health_check))
        .route("/api/query", post(query_ai))
        .route("/api/ingest", post(ingest_documents))
        .route("/api/autonomous", post(run_autonomous))
        .route("/api/stats", get(get_stats))
        .route("/ws", get(websocket_handler))
        .layer(cors)
        .with_state(state)
}
