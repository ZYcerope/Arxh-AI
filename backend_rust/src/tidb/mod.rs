// =============================================================================
// ARXH AI - TiDB Integration Module
// Distributed SQL Database for AI Knowledge Storage
// =============================================================================

pub mod connection;
pub mod schema;
pub mod queries;
pub mod migrations;
pub mod vector_store;
pub mod realtime_sync;

use serde::{Deserialize, Serialize};
use sqlx::{MySqlPool, Row, mysql::MySqlRow};
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{info, error, debug};

/// TiDB Configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TiDBConfig {
    pub host: String,
    pub port: u16,
    pub database: String,
    pub username: String,
    pub password: String,
    pub max_connections: u32,
    pub min_connections: u32,
    pub connection_timeout_secs: u64,
    pub idle_timeout_secs: u64,
    pub enable_vector_index: bool,
    pub enable_tiflash: bool,
    pub replica_read: String,
}

impl Default for TiDBConfig {
    fn default() -> Self {
        TiDBConfig {
            host: "localhost".to_string(),
            port: 4000,
            database: "arxh_ai".to_string(),
            username: "root".to_string(),
            password: "".to_string(),
            max_connections: 100,
            min_connections: 10,
            connection_timeout_secs: 30,
            idle_timeout_secs: 600,
            enable_vector_index: true,
            enable_tiflash: true,
            replica_read: "leader".to_string(),
        }
    }
}

/// TiDB Connection Manager
pub struct TiDBManager {
    pub pool: MySqlPool,
    pub config: TiDBConfig,
    pub stats: Arc<RwLock<ConnectionStats>>,
}

#[derive(Debug, Default)]
pub struct ConnectionStats {
    pub total_queries: u64,
    pub failed_queries: u64,
    pub active_connections: u32,
    pub last_error: Option<String>,
    pub avg_query_time_ms: f64,
}

impl TiDBManager {
    pub async fn new(config: TiDBConfig) -> Result<Self, sqlx::Error> {
        let database_url = format!(
            "mysql://{}:{}@{}:{}/{}?charset=utf8mb4&parseTime=true",
            config.username, config.password, config.host, config.port, config.database
        );

        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .max_connections(config.max_connections)
            .min_connections(config.min_connections)
            .acquire_timeout(std::time::Duration::from_secs(config.connection_timeout_secs))
            .idle_timeout(std::time::Duration::from_secs(config.idle_timeout_secs))
            .connect(&database_url)
            .await?;

        info!("✅ TiDB Connection Pool Established: {}@{}", config.database, config.host);

        let manager = TiDBManager {
            pool,
            config,
            stats: Arc::new(RwLock::new(ConnectionStats::default())),
        };

        // Initialize schema
        manager.initialize_schema().await?;

        Ok(manager)
    }

    async fn initialize_schema(&self) -> Result<(), sqlx::Error> {
        info!("📊 Initializing TiDB Schema...");
        
        let migrations = vec![
            Self::create_knowledge_table(),
            Self::create_embeddings_table(),
            Self::create_conversations_table(),
            Self::create_agents_table(),
            Self::create_thoughts_table(),
            Self::create_adaptations_table(),
            Self::create_patterns_table(),
            Self::create_realtime_events_table(),
            Self::create_vector_index(),
            Self::create_tiflash_replicas(),
        ];

        for migration in migrations {
            sqlx::query(&migration).execute(&self.pool).await?;
        }

        info!("✅ TiDB Schema Initialized Successfully");
        Ok(())
    }

    fn create_knowledge_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS knowledge_base (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            content TEXT NOT NULL,
            content_hash VARCHAR(64) UNIQUE NOT NULL,
            source VARCHAR(255),
            category VARCHAR(100),
            confidence_score DECIMAL(5,4) DEFAULT 1.0,
            access_count BIGINT DEFAULT 0,
            last_accessed TIMESTAMP NULL,
            embedding_vector JSON,
            metadata JSON,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            INDEX idx_category (category),
            INDEX idx_source (source),
            INDEX idx_confidence (confidence_score),
            INDEX idx_access_count (access_count),
            FULLTEXT INDEX idx_content (content)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_embeddings_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS embeddings (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            knowledge_id BIGINT NOT NULL,
            vector_dimensions INT NOT NULL DEFAULT 768,
            vector_data JSON NOT NULL,
            model_version VARCHAR(50),
            normalized BOOLEAN DEFAULT TRUE,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (knowledge_id) REFERENCES knowledge_base(id) ON DELETE CASCADE,
            INDEX idx_vector_search (vector_dimensions)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_conversations_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS conversations (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            session_id VARCHAR(64) NOT NULL,
            parent_id BIGINT NULL,
            user_message TEXT NOT NULL,
            ai_response TEXT,
            reasoning_chain JSON,
            context_used JSON,
            processing_time_ms INT,
            tokens_used INT,
            model_version VARCHAR(50),
            sentiment_score DECIMAL(4,3),
            intent_classification VARCHAR(100),
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            INDEX idx_session (session_id),
            INDEX idx_parent (parent_id),
            INDEX idx_created (created_at),
            INDEX idx_intent (intent_classification)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_agents_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS agents (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            agent_id VARCHAR(64) UNIQUE NOT NULL,
            agent_type VARCHAR(50) NOT NULL,
            status ENUM('idle', 'active', 'learning', 'paused') DEFAULT 'idle',
            current_goal TEXT,
            goal_progress DECIMAL(5,2) DEFAULT 0.0,
            performance_metrics JSON,
            learning_rate DECIMAL(5,4) DEFAULT 0.001,
            adaptation_score DECIMAL(5,4) DEFAULT 0.0,
            last_action TIMESTAMP NULL,
            total_actions BIGINT DEFAULT 0,
            successful_actions BIGINT DEFAULT 0,
            knowledge_access_count BIGINT DEFAULT 0,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            INDEX idx_status (status),
            INDEX idx_type (agent_type),
            INDEX idx_adaptation (adaptation_score)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_thoughts_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS thoughts (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            agent_id BIGINT NOT NULL,
            thought_type ENUM('observation', 'hypothesis', 'conclusion', 'question', 'insight') NOT NULL,
            content TEXT NOT NULL,
            confidence DECIMAL(5,4) DEFAULT 0.5,
            related_thoughts JSON,
            evidence_links JSON,
            reasoning_depth INT DEFAULT 1,
            processed BOOLEAN DEFAULT FALSE,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE,
            INDEX idx_agent (agent_id),
            INDEX idx_type (thought_type),
            INDEX idx_confidence (confidence),
            INDEX idx_processed (processed)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_adaptations_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS adaptations (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            agent_id BIGINT NOT NULL,
            adaptation_type VARCHAR(50) NOT NULL,
            trigger_event TEXT NOT NULL,
            previous_state JSON,
            new_state JSON,
            improvement_metric DECIMAL(6,4),
            applied_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            reverted BOOLEAN DEFAULT FALSE,
            revert_reason TEXT,
            FOREIGN KEY (agent_id) REFERENCES agents(id) ON DELETE CASCADE,
            INDEX idx_agent (agent_id),
            INDEX idx_type (adaptation_type),
            INDEX idx_applied (applied_at)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_patterns_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS patterns (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            pattern_type VARCHAR(50) NOT NULL,
            pattern_hash VARCHAR(64) UNIQUE NOT NULL,
            pattern_data JSON NOT NULL,
            frequency INT DEFAULT 1,
            first_seen TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            last_seen TIMESTAMP DEFAULT CURRENT_TIMESTAMP ON UPDATE CURRENT_TIMESTAMP,
            confidence DECIMAL(5,4) DEFAULT 0.0,
            source_agents JSON,
            example_instances JSON,
            INDEX idx_type (pattern_type),
            INDEX idx_hash (pattern_hash),
            INDEX idx_confidence (confidence),
            INDEX idx_frequency (frequency)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_realtime_events_table() -> String {
        r#"
        CREATE TABLE IF NOT EXISTS realtime_events (
            id BIGINT PRIMARY KEY AUTO_RANDOM,
            event_type VARCHAR(50) NOT NULL,
            event_data JSON NOT NULL,
            priority INT DEFAULT 5,
            processed BOOLEAN DEFAULT FALSE,
            processing_result JSON,
            created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
            processed_at TIMESTAMP NULL,
            INDEX idx_type (event_type),
            INDEX idx_priority (priority),
            INDEX idx_processed (processed),
            INDEX idx_created (created_at)
        ) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_unicode_ci
        ""#.to_string()
    }

    fn create_vector_index() -> String {
        r#"
        CREATE INDEX IF NOT EXISTS idx_vector_ann ON embeddings((CAST(vector_data AS CHAR(255) ARRAY)))
        ""#.to_string()
    }

    fn create_tiflash_replicas() -> String {
        r#"
        ALTER TABLE knowledge_base SET TIFLASH REPLICA 1;
        ALTER TABLE embeddings SET TIFLASH REPLICA 1;
        ALTER TABLE conversations SET TIFLASH REPLICA 1;
        ALTER TABLE agents SET TIFLASH REPLICA 1;
        ALTER TABLE thoughts SET TIFLASH REPLICA 1;
        ALTER TABLE patterns SET TIFLASH REPLICA 1;
        ""#.to_string()
    }

    // Query Methods
    pub async fn insert_knowledge(
        &self,
        content: &str,
        source: &str,
        category: &str,
        embedding: &[f32],
    ) -> Result<i64, sqlx::Error> {
        let content_hash = format!("{:x}", md5::compute(content));
        let embedding_json = serde_json::to_string(embedding).unwrap_or_default();

        let result = sqlx::query(
            r#"
            INSERT INTO knowledge_base (content, content_hash, source, category, embedding_vector)
            VALUES (?, ?, ?, ?, ?)
            ON DUPLICATE KEY UPDATE
                access_count = access_count + 1,
                last_accessed = CURRENT_TIMESTAMP,
                embedding_vector = VALUES(embedding_vector)
            "#
        )
        .bind(content)
        .bind(&content_hash)
        .bind(source)
        .bind(category)
        .bind(&embedding_json)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_id() as i64)
    }

    pub async fn vector_search(
        &self,
        query_vector: &[f32],
        top_k: i32,
        category: Option<&str>,
    ) -> Result<Vec<KnowledgeResult>, sqlx::Error> {
        let query_vector_json = serde_json::to_string(query_vector).unwrap_or_default();
        
        let rows = sqlx::query_as::<_, KnowledgeResult>(
            r#"
            SELECT 
                kb.id,
                kb.content,
                kb.source,
                kb.category,
                kb.confidence_score,
                kb.access_count,
                kb.metadata,
                COSINE_SIMILARITY(e.vector_data, ?) as similarity
            FROM knowledge_base kb
            JOIN embeddings e ON kb.id = e.knowledge_id
            WHERE (? IS NULL OR kb.category = ?)
            ORDER BY similarity DESC
            LIMIT ?
            "#
        )
        .bind(&query_vector_json)
        .bind(category)
        .bind(category)
        .bind(top_k)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }

    pub async fn record_thought(
        &self,
        agent_id: i64,
        thought_type: &str,
        content: &str,
        confidence: f32,
    ) -> Result<i64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            INSERT INTO thoughts (agent_id, thought_type, content, confidence)
            VALUES (?, ?, ?, ?)
            "#
        )
        .bind(agent_id)
        .bind(thought_type)
        .bind(content)
        .bind(confidence)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_id() as i64)
    }

    pub async fn store_adaptation(
        &self,
        agent_id: i64,
        adaptation_type: &str,
        trigger: &str,
        prev_state: &serde_json::Value,
        new_state: &serde_json::Value,
        improvement: f32,
    ) -> Result<i64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            INSERT INTO adaptations 
            (agent_id, adaptation_type, trigger_event, previous_state, new_state, improvement_metric)
            VALUES (?, ?, ?, ?, ?, ?)
            "#
        )
        .bind(agent_id)
        .bind(adaptation_type)
        .bind(trigger)
        .bind(prev_state.to_string())
        .bind(new_state.to_string())
        .bind(improvement)
        .execute(&self.pool)
        .await?;

        Ok(result.last_insert_id() as i64)
    }

    pub async fn get_system_stats(&self) -> Result<SystemStats, sqlx::Error> {
        let knowledge_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM knowledge_base")
            .fetch_one(&self.pool)
            .await?;

        let agent_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM agents")
            .fetch_one(&self.pool)
            .await?;

        let thought_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM thoughts")
            .fetch_one(&self.pool)
            .await?;

        let pattern_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM patterns")
            .fetch_one(&self.pool)
            .await?;

        let avg_confidence: f64 = sqlx::query_scalar(
            "SELECT AVG(confidence_score) FROM knowledge_base"
        )
        .fetch_one(&self.pool)
        .await?;

        Ok(SystemStats {
            knowledge_entries: knowledge_count,
            active_agents: agent_count,
            total_thoughts: thought_count,
            learned_patterns: pattern_count,
            average_confidence: avg_confidence,
        })
    }

    pub async fn get_realtime_events(
        &self,
        event_type: Option<&str>,
        limit: i32,
    ) -> Result<Vec<RealtimeEvent>, sqlx::Error> {
        let rows = sqlx::query_as::<_, RealtimeEvent>(
            r#"
            SELECT * FROM realtime_events
            WHERE (? IS NULL OR event_type = ?)
            AND processed = FALSE
            ORDER BY priority DESC, created_at ASC
            LIMIT ?
            "#
        )
        .bind(event_type)
        .bind(event_type)
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;

        Ok(rows)
    }

    pub async fn mark_event_processed(
        &self,
        event_id: i64,
        result: &serde_json::Value,
    ) -> Result<(), sqlx::Error> {
        sqlx::query(
            r#"
            UPDATE realtime_events
            SET processed = TRUE,
                processing_result = ?,
                processed_at = CURRENT_TIMESTAMP
            WHERE id = ?
            "#
        )
        .bind(result.to_string())
        .bind(event_id)
        .execute(&self.pool)
        .await?;

        Ok(())
    }
}

#[derive(Debug, sqlx::FromRow)]
pub struct KnowledgeResult {
    pub id: i64,
    pub content: String,
    pub source: String,
    pub category: String,
    pub confidence_score: f64,
    pub access_count: i64,
    pub metadata: Option<String>,
    pub similarity: f64,
}

#[derive(Debug, sqlx::FromRow)]
pub struct RealtimeEvent {
    pub id: i64,
    pub event_type: String,
    pub event_data: String,
    pub priority: i32,
    pub processed: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Default)]
pub struct SystemStats {
    pub knowledge_entries: i64,
    pub active_agents: i64,
    pub total_thoughts: i64,
    pub learned_patterns: i64,
    pub average_confidence: f64,
}

use md5;
