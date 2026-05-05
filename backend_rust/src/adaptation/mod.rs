// =============================================================================
// ARXH AI - Real-Time Adaptation Engine
// Self-Learning System with Dynamic Behavior Adjustment
// =============================================================================

pub mod learning_engine;
pub mod pattern_recognition;
pub mod behavior_optimization;
pub mod meta_learning;

use crate::tidb::TiDBManager;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc, broadcast};
use tracing::{info, warn, debug, error};
use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

/// Real-time adaptation configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptationConfig {
    pub enable_self_modification: bool,
    pub learning_rate: f64,
    pub adaptation_interval_secs: u64,
    pub pattern_window_size: usize,
    pub confidence_threshold: f64,
    pub exploration_rate: f64,
    pub max_concurrent_adaptations: usize,
    pub rollback_on_failure: bool,
    pub meta_learning_enabled: bool,
}

impl Default for AdaptationConfig {
    fn default() -> Self {
        AdaptationConfig {
            enable_self_modification: true,
            learning_rate: 0.01,
            adaptation_interval_secs: 30,
            pattern_window_size: 1000,
            confidence_threshold: 0.75,
            exploration_rate: 0.1,
            max_concurrent_adaptations: 5,
            rollback_on_failure: true,
            meta_learning_enabled: true,
        }
    }
}

/// Core adaptation engine
pub struct AdaptationEngine {
    config: AdaptationConfig,
    db: Arc<TiDBManager>,
    performance_history: Arc<RwLock<VecDeque<PerformanceSnapshot>>>,
    active_patterns: Arc<RwLock<HashMap<String, BehaviorPattern>>>,
    learning_model: Arc<RwLock<MetaLearningModel>>,
    adaptation_tx: broadcast::Sender<AdaptationEvent>,
    last_adaptation: Arc<RwLock<Instant>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PerformanceSnapshot {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub query_latency_ms: f64,
    pub accuracy_score: f64,
    pub throughput_qps: f64,
    pub error_rate: f64,
    pub resource_utilization: ResourceMetrics,
    pub context: ContextSnapshot,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ResourceMetrics {
    pub cpu_percent: f64,
    pub memory_mb: f64,
    pub disk_io_mbps: f64,
    pub network_io_mbps: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ContextSnapshot {
    pub active_agents: usize,
    pub pending_tasks: usize,
    pub knowledge_entries: usize,
    pub current_load: LoadLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum LoadLevel {
    Low,
    Normal,
    High,
    Critical,
}

impl Default for LoadLevel {
    fn default() -> Self { LoadLevel::Normal }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BehaviorPattern {
    pub pattern_id: String,
    pub pattern_type: PatternType,
    pub frequency: u64,
    pub first_observed: chrono::DateTime<chrono::Utc>,
    pub last_observed: chrono::DateTime<chrono::Utc>,
    pub confidence: f64,
    pub context_features: Vec<String>,
    pub action_distribution: HashMap<String, u64>,
    pub outcomes: Vec<OutcomeRecord>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PatternType {
    UserQuery,
    SystemEvent,
    AgentBehavior,
    KnowledgeAccess,
    ErrorPattern,
    PerformanceSpike,
    ResourceUsage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutcomeRecord {
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub action_taken: String,
    pub success: bool,
    pub reward_signal: f64,
    pub metrics_delta: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptationEvent {
    pub event_id: String,
    pub event_type: AdaptationType,
    pub trigger: String,
    pub previous_state: serde_json::Value,
    pub new_state: serde_json::Value,
    pub confidence: f64,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub rollback_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AdaptationType {
    ParameterTuning,
    StrategySwitch,
    ResourceReallocation,
    CacheOptimization,
    QueryPlanChange,
    IndexAdjustment,
    LoadBalancing,
    CircuitBreaker,
    FeatureToggle,
    ModelUpdate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetaLearningModel {
    pub adaptation_strategies: Vec<AdaptationStrategy>,
    pub strategy_performance: HashMap<String, f64>,
    pub context_encodings: HashMap<String, Vec<f64>>,
    pub last_updated: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdaptationStrategy {
    pub strategy_id: String,
    pub name: String,
    pub description: String,
    pub applicable_contexts: Vec<String>,
    pub success_rate: f64,
    pub avg_improvement: f64,
    pub risk_level: RiskLevel,
    pub parameters: HashMap<String, f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

impl AdaptationEngine {
    pub async fn new(
        config: AdaptationConfig,
        db: Arc<TiDBManager>,
    ) -> Result<(Self, broadcast::Receiver<AdaptationEvent>), sqlx::Error> {
        let (adaptation_tx, adaptation_rx) = broadcast::channel(100);

        let engine = AdaptationEngine {
            config: config.clone(),
            db,
            performance_history: Arc::new(RwLock::new(VecDeque::with_capacity(config.pattern_window_size))),
            active_patterns: Arc::new(RwLock::new(HashMap::new())),
            learning_model: Arc::new(RwLock::new(MetaLearningModel {
                adaptation_strategies: Self::initialize_strategies(),
                strategy_performance: HashMap::new(),
                context_encodings: HashMap::new(),
                last_updated: chrono::Utc::now(),
            })),
            adaptation_tx,
            last_adaptation: Arc::new(RwLock::new(Instant::now() - Duration::from_secs(config.adaptation_interval_secs * 2))),
        };

        // Start adaptation loop
        engine.spawn_adaptation_loop();

        info!("✅ Adaptation Engine initialized with {} strategies", config.max_concurrent_adaptations);

        Ok((engine, adaptation_rx))
    }

    fn initialize_strategies() -> Vec<AdaptationStrategy> {
        vec![
            AdaptationStrategy {
                strategy_id: "cache_aggressive".to_string(),
                name: "Aggressive Caching".to_string(),
                description: "Increase cache size and reduce TTL for frequently accessed data".to_string(),
                applicable_contexts: vec!["high_read_load".to_string(), "repeated_queries".to_string()],
                success_rate: 0.85,
                avg_improvement: 0.25,
                risk_level: RiskLevel::Low,
                parameters: [("cache_multiplier".to_string(), 2.0), ("ttl_factor".to_string(), 0.5)].into(),
            },
            AdaptationStrategy {
                strategy_id: "parallel_processing".to_string(),
                name: "Parallel Task Execution".to_string(),
                description: "Distribute tasks across multiple workers".to_string(),
                applicable_contexts: vec!["cpu_bound".to_string(), "batch_processing".to_string()],
                success_rate: 0.78,
                avg_improvement: 0.40,
                risk_level: RiskLevel::Medium,
                parameters: [("worker_count".to_string(), 4.0), ("chunk_size".to_string(), 100.0)].into(),
            },
            AdaptationStrategy {
                strategy_id: "model_ensemble".to_string(),
                name: "Model Ensemble Selection".to_string(),
                description: "Switch to ensemble model for better accuracy".to_string(),
                applicable_contexts: vec!["low_accuracy".to_string(), "critical_queries".to_string()],
                success_rate: 0.92,
                avg_improvement: 0.15,
                risk_level: RiskLevel::Low,
                parameters: [("ensemble_size".to_string(), 3.0), ("voting_threshold".to_string(), 0.6)].into(),
            },
            AdaptationStrategy {
                strategy_id: "load_shedding".to_string(),
                name: "Load Shedding".to_string(),
                description: "Drop low-priority requests during high load".to_string(),
                applicable_contexts: vec!["critical_load".to_string(), "resource_exhaustion".to_string()],
                success_rate: 0.65,
                avg_improvement: 0.35,
                risk_level: RiskLevel::High,
                parameters: [("shed_rate".to_string(), 0.2), ("priority_threshold".to_string(), 5.0)].into(),
            },
            AdaptationStrategy {
                strategy_id: "knowledge_pruning".to_string(),
                name: "Knowledge Base Pruning".to_string(),
                description: "Remove low-confidence and rarely accessed knowledge".to_string(),
                applicable_contexts: vec!["memory_pressure".to_string(), "stale_knowledge".to_string()],
                success_rate: 0.88,
                avg_improvement: 0.20,
                risk_level: RiskLevel::Medium,
                parameters: [("access_threshold".to_string(), 10.0), ("confidence_threshold".to_string(), 0.3)].into(),
            },
        ]
    }

    fn spawn_adaptation_loop(&self) {
        let interval = self.config.adaptation_interval_secs;
        let performance_history = Arc::clone(&self.performance_history);
        let active_patterns = Arc::clone(&self.active_patterns);
        let learning_model = Arc::clone(&self.learning_model);
        let adaptation_tx = self.adaptation_tx.clone();
        let last_adaptation = Arc::clone(&self.last_adaptation);
        let db = Arc::clone(&self.db);

        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(interval));

            loop {
                ticker.tick().await;

                // Collect current performance
                let snapshot = Self::collect_performance_snapshot().await;
                
                // Store in history
                {
                    let mut history = performance_history.write().await;
                    history.push_back(snapshot.clone());
                    while history.len() > 1000 {
                        history.pop_front();
                    }
                }

                // Detect patterns
                let patterns = Self::detect_patterns(&snapshot, &performance_history).await;
                
                // Update active patterns
                {
                    let mut active = active_patterns.write().await;
                    for pattern in patterns {
                        active.insert(pattern.pattern_id.clone(), pattern);
                    }
                }

                // Check if adaptation needed
                let should_adapt = Self::evaluate_adaptation_need(&snapshot, &active_patterns).await;

                if should_adapt {
                    let since_last = last_adaptation.read().await.elapsed();
                    if since_last >= Duration::from_secs(interval) {
                        // Select and execute adaptation
                        if let Some(strategy) = Self::select_strategy(&snapshot, &learning_model).await {
                            let event = Self::execute_adaptation(strategy, &snapshot, &db).await;
                            
                            *last_adaptation.write().await = Instant::now();
                            
                            // Broadcast event
                            let _ = adaptation_tx.send(event);
                        }
                    }
                }
            }
        });
    }

    async fn collect_performance_snapshot() -> PerformanceSnapshot {
        // Collect system metrics
        let resource_metrics = ResourceMetrics {
            cpu_percent: sysinfo::System::new_all().global_cpu_info().cpu_usage() as f64,
            memory_mb: 0.0, // Would need sysinfo integration
            disk_io_mbps: 0.0,
            network_io_mbps: 0.0,
        };

        PerformanceSnapshot {
            timestamp: chrono::Utc::now(),
            query_latency_ms: 0.0, // Would collect from metrics
            accuracy_score: 0.0,
            throughput_qps: 0.0,
            error_rate: 0.0,
            resource_utilization: resource_metrics,
            context: ContextSnapshot::default(),
        }
    }

    async fn detect_patterns(
        current: &PerformanceSnapshot,
        history: &RwLock<VecDeque<PerformanceSnapshot>>,
    ) -> Vec<BehaviorPattern> {
        let mut patterns = Vec::new();
        let history_guard = history.read().await;

        // Pattern 1: Performance degradation
        if history_guard.len() >= 10 {
            let recent: Vec<_> = history_guard.iter().rev().take(10).collect();
            let avg_latency: f64 = recent.iter().map(|s| s.query_latency_ms).sum::<f64>() / 10.0;
            
            if avg_latency > current.query_latency_ms * 1.5 {
                patterns.push(BehaviorPattern {
                    pattern_id: format!("perf_degrad_{}", chrono::Utc::now().timestamp()),
                    pattern_type: PatternType::PerformanceSpike,
                    frequency: 1,
                    first_observed: chrono::Utc::now(),
                    last_observed: chrono::Utc::now(),
                    confidence: 0.8,
                    context_features: vec!["high_latency".to_string()],
                    action_distribution: HashMap::new(),
                    outcomes: vec![],
                });
            }
        }

        patterns
    }

    async fn evaluate_adaptation_need(
        snapshot: &PerformanceSnapshot,
        patterns: &RwLock<HashMap<String, BehaviorPattern>>,
    ) -> bool {
        let patterns_guard = patterns.read().await;
        
        // Check various conditions
        if snapshot.error_rate > 0.05 {
            return true;
        }
        
        if snapshot.query_latency_ms > 1000.0 {
            return true;
        }
        
        let critical_patterns: Vec<_> = patterns_guard.values()
            .filter(|p| matches!(p.pattern_type, PatternType::PerformanceSpike | PatternType::ErrorPattern))
            .filter(|p| p.confidence > 0.7)
            .collect();
        
        !critical_patterns.is_empty()
    }

    async fn select_strategy(
        snapshot: &PerformanceSnapshot,
        learning_model: &RwLock<MetaLearningModel>,
    ) -> Option<AdaptationStrategy> {
        let model = learning_model.read().await;
        
        // Score each strategy based on context
        let mut scored: Vec<_> = model.adaptation_strategies.iter()
            .map(|s| {
                let score = s.success_rate * s.avg_improvement;
                (s, score)
            })
            .collect();
        
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        
        // Take top strategy if score is good enough
        scored.into_iter()
            .find(|(_, score)| *score > 0.5)
            .map(|(s, _)| s.clone())
    }

    async fn execute_adaptation(
        strategy: AdaptationStrategy,
        snapshot: &PerformanceSnapshot,
        db: &Arc<TiDBManager>,
    ) -> AdaptationEvent {
        let event_id = format!("adapt_{}", chrono::Utc::now().timestamp());
        
        info!("🔄 Executing adaptation: {}", strategy.name);

        // Store adaptation in database
        let prev_state = serde_json::to_value(snapshot).unwrap_or_default();
        let new_state = serde_json::json!({
            "strategy_applied": strategy.strategy_id,
            "parameters": strategy.parameters,
        });

        let _ = db.store_adaptation(
            1, // agent_id placeholder
            &strategy.strategy_id,
            &format!("Performance snapshot at {:?}", snapshot.timestamp),
            &prev_state,
            &new_state,
            strategy.avg_improvement as f32,
        ).await;

        AdaptationEvent {
            event_id,
            event_type: AdaptationType::ParameterTuning,
            trigger: format!("Strategy: {}", strategy.name),
            previous_state: prev_state,
            new_state,
            confidence: strategy.success_rate,
            timestamp: chrono::Utc::now(),
            rollback_available: true,
        }
    }

    pub async fn record_outcome(&self, pattern_id: &str, outcome: OutcomeRecord) {
        let mut patterns = self.active_patterns.write().await;
        if let Some(pattern) = patterns.get_mut(pattern_id) {
            pattern.outcomes.push(outcome);
        }
    }

    pub async fn get_learning_insights(&self) -> LearningInsights {
        let patterns = self.active_patterns.read().await;
        let model = self.learning_model.read().await;
        
        LearningInsights {
            active_patterns: patterns.len(),
            total_adaptations: model.strategy_performance.len(),
            avg_success_rate: model.adaptation_strategies.iter().map(|s| s.success_rate).sum::<f64>() / model.adaptation_strategies.len() as f64,
            top_performing_strategy: model.adaptation_strategies.iter()
                .max_by(|a, b| a.success_rate.partial_cmp(&b.success_rate).unwrap())
                .map(|s| s.name.clone()),
        }
    }
}

#[derive(Debug, Default)]
pub struct LearningInsights {
    pub active_patterns: usize,
    pub total_adaptations: usize,
    pub avg_success_rate: f64,
    pub top_performing_strategy: Option<String>,
}

use sysinfo::{System, SystemExt, CpuExt};
