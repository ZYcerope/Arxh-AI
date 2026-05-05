pub mod bm25;
pub mod graph;
pub mod rerank;
pub mod chunking;
pub mod agents;

use std::sync::Arc;
use tokio::sync::RwLock;

/// Orkestrator Utama Sistem RAG Tercanggih
pub struct AdvancedRagOrchestrator {
    pub bm25_engine: Arc<RwLock<bm25::Bm25Engine>>,
    pub graph_engine: Arc<RwLock<graph::GraphRagEngine>>,
    pub reranker: Arc<RwLock<rerank::CrossEncoderReranker>>,
    pub chunker: Arc<RwLock<chunking::SemanticChunker>>,
    pub agent_router: Arc<RwLock<agents::AgentRouter>>,
}

impl AdvancedRagOrchestrator {
    pub fn new() -> Self {
        Self {
            bm25_engine: Arc::new(RwLock::new(bm25::Bm25Engine::new())),
            graph_engine: Arc::new(RwLock::new(graph::GraphRagEngine::new())),
            reranker: Arc::new(RwLock::new(rerank::CrossEncoderReranker::new())),
            chunker: Arc::new(RwLock::new(chunking::SemanticChunker::new())),
            agent_router: Arc::new(RwLock::new(agents::AgentRouter::new())),
        }
    }

    pub async fn process_query(&self, query: &str) -> String {
        let route = self.agent_router.read().await.route_query(query).await;
        // Logic orkestrasi kompleks
        format!("Jalur RAG dieksekusi via agen: {:?}", route)
    }
}
