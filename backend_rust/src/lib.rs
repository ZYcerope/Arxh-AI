// =============================================================================
// ARXH AI - Rust Infrastructure Core
// FFI Bridge, Web Server, and Data Pipeline
// =============================================================================

use std::ffi::{CStr, CString, c_char, c_double, c_int};
use std::os::raw::c_void;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

// =============================================================================
// FFI Interface to Mojo AI Core
// =============================================================================

#[link(name = "arxh_mojo", kind = "static")]
extern "C" {
    fn initialize_system() -> c_int;
    fn process_query_ffi(query_ptr: *const c_char) -> *const c_char;
    fn run_autonomous_ffi(duration: c_double) -> c_int;
    fn get_stats_ffi() -> *const c_char;
    fn ingest_documents_ffi(docs_ptr: *const *const c_char, count: c_int) -> c_int;
    fn free_string(ptr: *const c_char);
}

/// Safe wrapper for Mojo AI System
pub struct MojoBridge {
    initialized: bool,
}

impl MojoBridge {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let result = initialize_system();
            if result == 0 {
                println!("[MojoBridge] ✅ Mojo AI Core initialized successfully");
                Ok(MojoBridge { initialized: true })
            } else {
                Err("Failed to initialize Mojo system".to_string())
            }
        }
    }

    pub fn process_query(&self, query: &str) -> Result<String, String> {
        if !self.initialized {
            return Err("System not initialized".to_string());
        }

        unsafe {
            let c_query = CString::new(query).map_err(|e| e.to_string())?;
            let result_ptr = process_query_ffi(c_query.as_ptr());
            
            if result_ptr.is_null() {
                return Err("Null response from Mojo".to_string());
            }

            let result = CStr::from_ptr(result_ptr)
                .to_string_lossy()
                .into_owned();
            
            free_string(result_ptr);
            Ok(result)
        }
    }

    pub fn run_autonomous(&self, duration_seconds: f64) -> Result<(), String> {
        if !self.initialized {
            return Err("System not initialized".to_string());
        }

        unsafe {
            let result = run_autonomous_ffi(duration_seconds);
            if result == 0 {
                Ok(())
            } else {
                Err("Autonomous session failed".to_string())
            }
        }
    }

    pub fn get_stats(&self) -> Result<String, String> {
        if !self.initialized {
            return Err("System not initialized".to_string());
        }

        unsafe {
            let stats_ptr = get_stats_ffi();
            
            if stats_ptr.is_null() {
                return Err("Null stats from Mojo".to_string());
            }

            let stats = CStr::from_ptr(stats_ptr)
                .to_string_lossy()
                .into_owned();
            
            free_string(stats_ptr);
            Ok(stats)
        }
    }

    pub fn ingest_documents(&self, documents: &[String]) -> Result<(), String> {
        if !self.initialized {
            return Err("System not initialized".to_string());
        }

        unsafe {
            let c_strings: Vec<CString> = documents
                .iter()
                .map(|s| CString::new(s.as_str()).unwrap())
                .collect();
            
            let ptrs: Vec<*const c_char> = c_strings
                .iter()
                .map(|s| s.as_ptr())
                .collect();

            let result = ingest_documents_ffi(ptrs.as_ptr(), ptrs.len() as c_int);
            
            if result == 0 {
                Ok(())
            } else {
                Err("Document ingestion failed".to_string())
            }
        }
    }
}

impl Drop for MojoBridge {
    fn drop(&mut self) {
        println!("[MojoBridge] 🧹 Cleaning up Mojo bridge");
    }
}

// =============================================================================
// Data Pipeline and Storage
// =============================================================================

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub id: String,
    pub content: String,
    pub source: String,
    pub timestamp: u64,
    pub embedding: Option<Vec<f32>>,
}

pub struct DataStore {
    documents: Arc<Mutex<HashMap<String, Document>>>,
    vector_index: Arc<Mutex<Vec<(String, Vec<f32>)>>>,
}

impl DataStore {
    pub fn new() -> Self {
        DataStore {
            documents: Arc::new(Mutex::new(HashMap::new())),
            vector_index: Arc::new(Mutex::new(Vec::new())),
        }
    }

    pub fn insert(&self, doc: Document) {
        let mut docs = self.documents.lock().unwrap();
        if let Some(ref embedding) = doc.embedding {
            let mut index = self.vector_index.lock().unwrap();
            index.push((doc.id.clone(), embedding.clone()));
        }
        docs.insert(doc.id.clone(), doc);
    }

    pub fn get(&self, id: &str) -> Option<Document> {
        let docs = self.documents.lock().unwrap();
        docs.get(id).cloned()
    }

    pub fn search_similar(&self, query_embedding: &[f32], top_k: usize) -> Vec<(String, f32)> {
        let index = self.vector_index.lock().unwrap();
        let mut similarities: Vec<(String, f32)> = index
            .iter()
            .map(|(id, emb)| {
                let sim = cosine_similarity(query_embedding, emb);
                (id.clone(), sim)
            })
            .collect();

        similarities.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        similarities.into_iter().take(top_k).collect()
    }

    pub fn stats(&self) -> (usize, usize) {
        let docs = self.documents.lock().unwrap();
        let index = self.vector_index.lock().unwrap();
        (docs.len(), index.len())
    }
}

fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
    let norm_a: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let norm_b: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    
    if norm_a == 0.0 || norm_b == 0.0 {
        0.0
    } else {
        dot / (norm_a * norm_b)
    }
}

// =============================================================================
// Async Task Scheduler
// =============================================================================

use tokio::sync::mpsc;
use tokio::time::{interval, Duration};

#[derive(Debug)]
pub enum Task {
    ProcessQuery(String),
    IngestDocument(String),
    RunAutonomous(f64),
    GetStats,
}

#[derive(Debug)]
pub enum TaskResult {
    QueryResult(String),
    IngestResult(bool),
    AutonomousResult(bool),
    StatsResult(String),
}

pub struct TaskScheduler {
    sender: mpsc::Sender<Task>,
}

impl TaskScheduler {
    pub fn new(mojo_bridge: Arc<MojoBridge>) -> (Self, mpsc::Receiver<TaskResult>) {
        let (task_tx, mut task_rx) = mpsc::channel::<Task>(100);
        let (result_tx, result_rx) = mpsc::channel::<TaskResult>(100);

        tokio::spawn(async move {
            while let Some(task) = task_rx.recv().await {
                let result = match task {
                    Task::ProcessQuery(q) => {
                        match mojo_bridge.process_query(&q) {
                            Ok(r) => TaskResult::QueryResult(r),
                            Err(e) => TaskResult::QueryResult(format!("Error: {}", e)),
                        }
                    }
                    Task::IngestDocument(d) => {
                        match mojo_bridge.ingest_documents(&[d]) {
                            Ok(_) => TaskResult::IngestResult(true),
                            Err(_) => TaskResult::IngestResult(false),
                        }
                    }
                    Task::RunAutonomous(d) => {
                        match mojo_bridge.run_autonomous(d) {
                            Ok(_) => TaskResult::AutonomousResult(true),
                            Err(_) => TaskResult::AutonomousResult(false),
                        }
                    }
                    Task::GetStats => {
                        match mojo_bridge.get_stats() {
                            Ok(s) => TaskResult::StatsResult(s),
                            Err(e) => TaskResult::StatsResult(format!("Error: {}", e)),
                        }
                    }
                };

                let _ = result_tx.send(result).await;
            }
        });

        (TaskScheduler { sender: task_tx }, result_rx)
    }

    pub async fn submit(&self, task: Task) -> Result<(), mpsc::error::SendError<Task>> {
        self.sender.send(task).await
    }
}

// =============================================================================
// System Monitor
// =============================================================================

pub struct SystemMonitor {
    start_time: SystemTime,
}

impl SystemMonitor {
    pub fn new() -> Self {
        SystemMonitor {
            start_time: SystemTime::now(),
        }
    }

    pub fn uptime_seconds(&self) -> u64 {
        self.start_time.elapsed().unwrap_or_default().as_secs()
    }

    pub fn health_check(&self) -> HealthStatus {
        HealthStatus {
            status: "healthy".to_string(),
            uptime: self.uptime_seconds(),
            timestamp: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HealthStatus {
    pub status: String,
    pub uptime: u64,
    pub timestamp: u64,
}
