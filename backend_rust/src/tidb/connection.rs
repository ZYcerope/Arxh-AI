// =============================================================================
// ARXH AI - TiDB Connection Pool & Load Balancing
// Advanced Connection Management with Failover
// =============================================================================

use super::TiDBConfig;
use sqlx::{MySqlPool, MySqlConnection, mysql::MySqlConnectOptions, ConnectOptions};
use std::time::Duration;
use tokio::sync::{RwLock, mpsc};
use std::collections::HashMap;
use tracing::{info, warn, error, debug};

/// Connection pool with automatic failover support
pub struct ConnectionPool {
    primary_pool: MySqlPool,
    replica_pools: Vec<MySqlPool>,
    current_replica: RwLock<usize>,
    health_status: RwLock<HashMap<String, bool>>,
    config: TiDBConfig,
}

impl ConnectionPool {
    pub async fn new_with_failover(
        primary_config: TiDBConfig,
        replica_configs: Vec<TiDBConfig>,
    ) -> Result<Self, sqlx::Error> {
        let primary_pool = Self::create_pool(&primary_config).await?;
        
        let mut replica_pools = Vec::new();
        for config in &replica_configs {
            match Self::create_pool(config).await {
                Ok(pool) => replica_pools.push(pool),
                Err(e) => {
                    warn!("Failed to connect to replica {}: {}", config.host, e);
                }
            }
        }

        let mut health = HashMap::new();
        health.insert(primary_config.host.clone(), true);
        for config in &replica_configs {
            health.insert(config.host.clone(), true);
        }

        info!(
            "Connection pool initialized: 1 primary + {} replicas",
            replica_pools.len()
        );

        Ok(ConnectionPool {
            primary_pool,
            replica_pools,
            current_replica: RwLock::new(0),
            health_status: RwLock::new(health),
            config: primary_config,
        })
    }

    async fn create_pool(config: &TiDBConfig) -> Result<MySqlPool, sqlx::Error> {
        let opts = MySqlConnectOptions::new()
            .host(&config.host)
            .port(config.port)
            .username(&config.username)
            .password(&config.password)
            .database(&config.database)
            .charset("utf8mb4")
            .connect_timeout(Duration::from_secs(config.connection_timeout_secs));

        MySqlPool::connect_with(opts).await
    }

    pub async fn get_write_pool(&self) -> &MySqlPool {
        &self.primary_pool
    }

    pub async fn get_read_pool(&self) -> &MySqlPool {
        if self.replica_pools.is_empty() {
            return &self.primary_pool;
        }

        let idx = *self.current_replica.read().await;
        let pool = &self.replica_pools[idx % self.replica_pools.len()];
        
        // Round-robin
        let next = (idx + 1) % self.replica_pools.len().max(1);
        *self.current_replica.write().await = next;

        pool
    }

    pub async fn health_check(&self) -> HealthReport {
        let mut report = HealthReport::default();
        let mut health = self.health_status.write().await;

        // Check primary
        match sqlx::query("SELECT 1").fetch_one(&self.primary_pool).await {
            Ok(_) => {
                health.insert(self.config.host.clone(), true);
                report.primary_healthy = true;
            }
            Err(e) => {
                health.insert(self.config.host.clone(), false);
                report.primary_healthy = false;
                report.errors.push(format!("Primary: {}", e));
            }
        }

        // Check replicas
        for (i, pool) in self.replica_pools.iter().enumerate() {
            match sqlx::query("SELECT 1").fetch_one(pool).await {
                Ok(_) => {
                    report.healthy_replicas += 1;
                }
                Err(e) => {
                    report.errors.push(format!("Replica {}: {}", i, e));
                }
            }
        }

        report.total_replicas = self.replica_pools.len();
        report
    }

    pub async fn execute_with_retry<F, T, E>(
        &self,
        operation: F,
        max_retries: u32,
    ) -> Result<T, E>
    where
        F: Fn(&MySqlPool) -> futures::future::BoxFuture<'_, Result<T, E>>,
        E: std::fmt::Display,
    {
        let mut last_error = None;
        
        for attempt in 0..max_retries {
            let pool = if attempt % 2 == 0 {
                self.get_write_pool().await
            } else {
                self.get_read_pool().await
            };

            match operation(pool).await {
                Ok(result) => return Ok(result),
                Err(e) => {
                    warn!("Query attempt {} failed: {}", attempt + 1, e);
                    last_error = Some(e);
                    tokio::time::sleep(Duration::from_millis(100 * (attempt + 1) as u64)).await;
                }
            }
        }

        Err(last_error.unwrap())
    }
}

#[derive(Debug, Default)]
pub struct HealthReport {
    pub primary_healthy: bool,
    pub healthy_replicas: usize,
    pub total_replicas: usize,
    pub errors: Vec<String>,
}

/// Distributed transaction coordinator
pub struct TransactionCoordinator {
    pool: MySqlPool,
    active_transactions: RwLock<HashMap<String, TransactionState>>,
}

#[derive(Debug, Clone)]
pub struct TransactionState {
    pub id: String,
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub operations: Vec<String>,
    pub status: TransactionStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransactionStatus {
    Pending,
    Committed,
    RolledBack,
    Failed(String),
}

impl TransactionCoordinator {
    pub fn new(pool: MySqlPool) -> Self {
        Self {
            pool,
            active_transactions: RwLock::new(HashMap::new()),
        }
    }

    pub async fn begin_transaction(&self, tx_id: &str) -> Result<sqlx::Transaction<'_, sqlx::MySql>, sqlx::Error> {
        let tx = self.pool.begin().await?;
        
        let state = TransactionState {
            id: tx_id.to_string(),
            started_at: chrono::Utc::now(),
            operations: vec!["BEGIN".to_string()],
            status: TransactionStatus::Pending,
        };
        
        self.active_transactions.write().await.insert(tx_id.to_string(), state);
        
        Ok(tx)
    }

    pub async fn record_operation(&self, tx_id: &str, operation: &str) {
        if let Some(mut state) = self.active_transactions.write().await.get_mut(tx_id) {
            state.operations.push(operation.to_string());
        }
    }

    pub async fn commit_transaction(&self, tx_id: &str) -> Result<(), sqlx::Error> {
        if let Some(mut state) = self.active_transactions.write().await.get_mut(tx_id) {
            state.status = TransactionStatus::Committed;
            state.operations.push("COMMIT".to_string());
        }
        Ok(())
    }

    pub async fn rollback_transaction(&self, tx_id: &str, reason: &str) -> Result<(), sqlx::Error> {
        if let Some(mut state) = self.active_transactions.write().await.get_mut(tx_id) {
            state.status = TransactionStatus::RolledBack;
            state.operations.push(format!("ROLLBACK: {}", reason));
        }
        Ok(())
    }
}

/// Connection metrics and monitoring
pub struct ConnectionMetrics {
    pub total_queries: std::sync::atomic::AtomicU64,
    pub failed_queries: std::sync::atomic::AtomicU64,
    pub avg_latency_ms: RwLock<f64>,
    pub query_times: RwLock<Vec<(String, u64)>>, // (query_pattern, time_ms)
}

impl ConnectionMetrics {
    pub fn new() -> Self {
        Self {
            total_queries: std::sync::atomic::AtomicU64::new(0),
            failed_queries: std::sync::atomic::AtomicU64::new(0),
            avg_latency_ms: RwLock::new(0.0),
            query_times: RwLock::new(Vec::new()),
        }
    }

    pub fn record_query(&self, duration_ms: u64, query_pattern: &str) {
        self.total_queries.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        
        let mut times = self.query_times.try_write();
        if let Ok(ref mut lock) = times {
            lock.push((query_pattern.to_string(), duration_ms));
            
            // Keep only last 1000 queries
            if lock.len() > 1000 {
                lock.remove(0);
            }
        }
    }

    pub fn record_failure(&self) {
        self.failed_queries.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    pub async fn get_stats(&self) -> MetricsStats {
        let times = self.query_times.read().await;
        let total: u64 = times.iter().map(|(_, t)| t).sum();
        let count = times.len() as u64;
        
        let avg = if count > 0 { total as f64 / count as f64 } else { 0.0 };
        
        // Calculate percentiles
        let mut sorted: Vec<u64> = times.iter().map(|(_, t)| *t).collect();
        sorted.sort();
        
        MetricsStats {
            total_queries: self.total_queries.load(std::sync::atomic::Ordering::Relaxed),
            failed_queries: self.failed_queries.load(std::sync::atomic::Ordering::Relaxed),
            avg_latency_ms: avg,
            p50_latency_ms: sorted.get(sorted.len() / 2).copied().unwrap_or(0),
            p95_latency_ms: sorted.get(sorted.len() * 95 / 100).copied().unwrap_or(0),
            p99_latency_ms: sorted.get(sorted.len() * 99 / 100).copied().unwrap_or(0),
        }
    }
}

#[derive(Debug, Default)]
pub struct MetricsStats {
    pub total_queries: u64,
    pub failed_queries: u64,
    pub avg_latency_ms: f64,
    pub p50_latency_ms: u64,
    pub p95_latency_ms: u64,
    pub p99_latency_ms: u64,
}

use futures::future::BoxFuture;
