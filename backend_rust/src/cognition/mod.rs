// =============================================================================
// ARXH AI - Advanced Cognitive Engine
// Thinking, Reasoning, and Consciousness Simulation
// =============================================================================

pub mod reasoning;
pub mod memory_system;
pub mod attention;
pub mod consciousness;
pub mod creativity;

use serde::{Deserialize, Serialize};
use std::sync::Arc;
use tokio::sync::{RwLock, mpsc};
use tracing::{info, debug, trace};
use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Cognitive process types
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum CognitiveProcess {
    Perception,
    Attention,
    MemoryRecall,
    Reasoning,
    DecisionMaking,
    Learning,
    Metacognition,
    Creativity,
    EmotionProcessing,
    LanguageUnderstanding,
}

/// Thought representation
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Thought {
    pub thought_id: String,
    pub content: String,
    pub process_type: CognitiveProcess,
    pub parent_thoughts: Vec<String>,
    pub child_thoughts: Vec<String>,
    pub confidence: f64,
    pub importance: f64,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub decay_rate: f64,
    pub activation_count: u64,
    pub associations: HashMap<String, f64>,
    pub emotional_valence: f64,
    pub source: ThoughtSource,
    pub processed: bool,
    pub depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ThoughtSource {
    ExternalInput,
    InternalGeneration,
    MemoryRetrieval,
    Inference,
    Abstraction,
    Association,
}

/// Working memory - holds active thoughts
pub struct WorkingMemory {
    capacity: usize,
    active_thoughts: RwLock<VecDeque<Thought>>,
    focus_stack: RwLock<Vec<String>>,
    attention_weights: RwLock<HashMap<String, f64>>,
}

impl WorkingMemory {
    pub fn new(capacity: usize) -> Self {
        WorkingMemory {
            capacity,
            active_thoughts: RwLock::new(VecDeque::with_capacity(capacity)),
            focus_stack: RwLock::new(Vec::new()),
            attention_weights: RwLock::new(HashMap::new()),
        }
    }

    pub async fn add_thought(&self, thought: Thought) -> Result<(), String> {
        let mut thoughts = self.active_thoughts.write().await;
        
        // If at capacity, remove least important thought
        if thoughts.len() >= self.capacity {
            if let Some(least_important) = thoughts.iter()
                .enumerate()
                .min_by(|a, b| a.1.importance.partial_cmp(&b.1.importance).unwrap())
                .map(|(i, _)| i) {
                thoughts.remove(least_important);
            }
        }
        
        // Calculate initial attention weight
        let weight = thought.importance * thought.confidence;
        {
            let mut weights = self.attention_weights.write().await;
            weights.insert(thought.thought_id.clone(), weight);
        }
        
        thoughts.push_back(thought);
        Ok(())
    }

    pub async fn get_active_thoughts(&self, limit: usize) -> Vec<Thought> {
        let thoughts = self.active_thoughts.read().await;
        thoughts.iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }

    pub async fn focus_on(&self, thought_id: &str) {
        let mut focus = self.focus_stack.write().await;
        focus.push(thought_id.to_string());
        
        // Increase attention weight
        let mut weights = self.attention_weights.write().await;
        weights.entry(thought_id.to_string())
            .and_modify(|w| *w *= 1.5)
            .or_insert(1.0);
    }

    pub async fn get_focused_thought(&self) -> Option<Thought> {
        let focus = self.focus_stack.read().await;
        let thought_id = focus.last()?;
        
        let thoughts = self.active_thoughts.read().await;
        thoughts.iter()
            .find(|t| &t.thought_id == thought_id)
            .cloned()
    }

    pub async fn decay_thoughts(&self) {
        let mut thoughts = self.active_thoughts.write().await;
        let mut weights = self.attention_weights.write().await;
        
        let now = chrono::Utc::now();
        
        thoughts.retain(|thought| {
            let age = now.signed_duration_since(thought.created_at).num_seconds() as f64;
            let decayed_importance = thought.importance * (-thought.decay_rate * age).exp();
            
            if let Some(weight) = weights.get(&thought.thought_id) {
                weight * decayed_importance > 0.1
            } else {
                decayed_importance > 0.1
            }
        });
    }
}

/// Long-term memory system
pub struct LongTermMemory {
    episodic: RwLock<HashMap<String, MemoryEpisode>>,    // Event-based memories
    semantic: RwLock<HashMap<String, SemanticConcept>>, // Concept-based memories
    procedural: RwLock<HashMap<String, Procedure>>,     // How-to memories
    emotional: RwLock<HashMap<String, EmotionalMemory>>, // Emotional associations
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryEpisode {
    pub episode_id: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub context: String,
    pub details: String,
    pub emotional_tag: f64,
    pub importance: f64,
    pub related_episodes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SemanticConcept {
    pub concept_id: String,
    pub name: String,
    pub definition: String,
    pub properties: HashMap<String, String>,
    pub relations: HashMap<String, Vec<String>>, // relation_type -> concept_ids
    pub category: String,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Procedure {
    pub procedure_id: String,
    pub name: String,
    pub steps: Vec<ProcedureStep>,
    pub preconditions: Vec<String>,
    pub postconditions: Vec<String>,
    pub success_rate: f64,
    pub contexts: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcedureStep {
    pub order: usize,
    pub action: String,
    pub expected_outcome: String,
    pub alternatives: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmotionalMemory {
    pub memory_id: String,
    pub stimulus_pattern: String,
    pub emotional_response: String,
    pub intensity: f64,
    valence: f64, // positive/negative
    arousal: f64, // intensity
}

impl LongTermMemory {
    pub fn new() -> Self {
        LongTermMemory {
            episodic: RwLock::new(HashMap::new()),
            semantic: RwLock::new(HashMap::new()),
            procedural: RwLock::new(HashMap::new()),
            emotional: RwLock::new(HashMap::new()),
        }
    }

    pub async fn store_episode(&self, episode: MemoryEpisode) {
        let mut episodic = self.episodic.write().await;
        episodic.insert(episode.episode_id.clone(), episode);
    }

    pub async fn recall_episodes(&self, context_query: &str, limit: usize) -> Vec<MemoryEpisode> {
        let episodic = self.episodic.read().await;
        
        // Simple keyword matching (in production: use vector similarity)
        let query_words: HashSet<_> = context_query.to_lowercase()
            .split_whitespace()
            .collect();
        
        let mut scored: Vec<_> = episodic.values()
            .map(|ep| {
                let ep_words: HashSet<_> = ep.context.to_lowercase()
                    .split_whitespace()
                    .collect();
                let overlap = query_words.intersection(&ep_words).count();
                let score = overlap as f64 * ep.importance;
                (ep.clone(), score)
            })
            .collect();
        
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        scored.into_iter().take(limit).map(|(ep, _)| ep).collect()
    }

    pub async fn store_concept(&self, concept: SemanticConcept) {
        let mut semantic = self.semantic.write().await;
        semantic.insert(concept.concept_id.clone(), concept);
    }

    pub async fn get_concept(&self, concept_id: &str) -> Option<SemanticConcept> {
        let semantic = self.semantic.read().await;
        semantic.get(concept_id).cloned()
    }

    pub async fn find_related_concepts(&self, concept_id: &str) -> Vec<SemanticConcept> {
        let semantic = self.semantic.read().await;
        
        let concept = match semantic.get(concept_id) {
            Some(c) => c,
            None => return vec![],
        };
        
        let related_ids: HashSet<_> = concept.relations.values()
            .flatten()
            .cloned()
            .collect();
        
        related_ids.iter()
            .filter_map(|id| semantic.get(id).cloned())
            .collect()
    }
}

/// Reasoning engine
pub struct ReasoningEngine {
    inference_rules: RwLock<Vec<InferenceRule>>,
    belief_network: RwLock<HashMap<String, BeliefNode>>,
    contradiction_resolver: ContradictionResolver,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InferenceRule {
    pub rule_id: String,
    pub premises: Vec<String>,
    pub conclusion: String,
    pub confidence: f64,
    pub rule_type: RuleType,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RuleType {
    Deductive,
    Inductive,
    Abductive,
    Analogical,
    Statistical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeliefNode {
    pub proposition: String,
    pub confidence: f64,
    pub evidence: Vec<String>,
    pub contradictions: Vec<String>,
    pub inferred_from: Vec<String>,
}

pub struct ContradictionResolver;

impl ContradictionResolver {
    pub fn resolve(&self, beliefs: &[BeliefNode]) -> Vec<BeliefNode> {
        // Simple resolution: keep higher confidence beliefs
        let mut resolved: HashMap<String, BeliefNode> = HashMap::new();
        
        for belief in beliefs {
            if let Some(existing) = resolved.get(&belief.proposition) {
                if belief.confidence > existing.confidence {
                    resolved.insert(belief.proposition.clone(), belief.clone());
                }
            } else {
                resolved.insert(belief.proposition.clone(), belief.clone());
            }
        }
        
        resolved.values().cloned().collect()
    }
}

impl ReasoningEngine {
    pub fn new() -> Self {
        ReasoningEngine {
            inference_rules: RwLock::new(Vec::new()),
            belief_network: RwLock::new(HashMap::new()),
            contradiction_resolver: ContradictionResolver,
        }
    }

    pub async fn add_rule(&self, rule: InferenceRule) {
        let mut rules = self.inference_rules.write().await;
        rules.push(rule);
    }

    pub async fn infer(&self, premises: &[String]) -> Vec<InferenceResult> {
        let rules = self.inference_rules.read().await;
        let mut results = Vec::new();
        
        for rule in rules.iter() {
            let premise_set: HashSet<_> = premises.iter().cloned().collect();
            let rule_premises: HashSet<_> = rule.premises.iter().cloned().collect();
            
            if rule_premises.is_subset(&premise_set) {
                results.push(InferenceResult {
                    conclusion: rule.conclusion.clone(),
                    confidence: rule.confidence,
                    rule_id: rule.rule_id.clone(),
                    used_premises: rule.premises.clone(),
                });
            }
        }
        
        results.sort_by(|a, b| b.confidence.partial_cmp(&a.confidence).unwrap());
        results
    }

    pub async fn chain_reasoning(&self, initial_premises: &[String], depth: usize) -> ReasoningChain {
        let mut chain = ReasoningChain {
            steps: vec![],
            final_conclusions: vec![],
        };
        
        let mut current_premises: Vec<String> = initial_premises.to_vec();
        let mut seen: HashSet<String> = initial_premises.iter().cloned().collect();
        
        for step in 0..depth {
            let inferences = self.infer(&current_premises).await;
            
            if inferences.is_empty() {
                break;
            }
            
            let mut new_premises = Vec::new();
            for inf in inferences {
                if !seen.contains(&inf.conclusion) {
                    seen.insert(inf.conclusion.clone());
                    new_premises.push(inf.conclusion.clone());
                    
                    chain.steps.push(ReasoningStep {
                        step_number: step,
                        conclusion: inf.conclusion,
                        confidence: inf.confidence,
                        based_on: inf.used_premises,
                    });
                }
            }
            
            current_premises = new_premises;
        }
        
        chain.final_conclusions = current_premises;
        chain
    }
}

#[derive(Debug, Clone)]
pub struct InferenceResult {
    pub conclusion: String,
    pub confidence: f64,
    pub rule_id: String,
    pub used_premises: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningStep {
    pub step_number: usize,
    pub conclusion: String,
    pub confidence: f64,
    pub based_on: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReasoningChain {
    pub steps: Vec<ReasoningStep>,
    pub final_conclusions: Vec<String>,
}

/// Main cognitive engine
pub struct CognitiveEngine {
    working_memory: Arc<WorkingMemory>,
    long_term_memory: Arc<LongTermMemory>,
    reasoning: Arc<ReasoningEngine>,
    thought_generator: mpsc::Sender<Thought>,
    thought_receiver: Arc<RwLock<mpsc::Receiver<Thought>>>,
}

impl CognitiveEngine {
    pub fn new(working_memory_capacity: usize) -> (Self, mpsc::Receiver<Thought>) {
        let (tx, rx) = mpsc::channel(1000);
        let rx_arc = Arc::new(RwLock::new(rx));
        
        let engine = CognitiveEngine {
            working_memory: Arc::new(WorkingMemory::new(working_memory_capacity)),
            long_term_memory: Arc::new(LongTermMemory::new()),
            reasoning: Arc::new(ReasoningEngine::new()),
            thought_generator: tx,
            thought_receiver: rx_arc,
        };
        
        // Spawn thought processing loop
        engine.spawn_thought_processor();
        
        let (tx_out, rx_out) = mpsc::channel(1000);
        (engine, rx_out)
    }

    fn spawn_thought_processor(&self) {
        let wm = Arc::clone(&self.working_memory);
        let ltm = Arc::clone(&self.long_term_memory);
        let reasoning = Arc::clone(&self.reasoning);
        let rx = Arc::clone(&self.thought_receiver);
        
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(100));
            
            loop {
                interval.tick().await;
                
                // Decay thoughts
                wm.decay_thoughts().await;
                
                // Process active thoughts
                let active = wm.get_active_thoughts(10).await;
                
                for thought in active {
                    if !thought.processed {
                        // Generate associated thoughts
                        Self::generate_associations(&thought, &wm, &ltm).await;
                        
                        // Attempt reasoning
                        if thought.depth < 5 {
                            let premises = vec![thought.content.clone()];
                            let chain = reasoning.chain_reasoning(&premises, 3).await;
                            
                            for step in chain.steps {
                                let new_thought = Thought {
                                    thought_id: Uuid::new_v4().to_string(),
                                    content: step.conclusion,
                                    process_type: CognitiveProcess::Reasoning,
                                    parent_thoughts: vec![thought.thought_id.clone()],
                                    child_thoughts: vec![],
                                    confidence: step.confidence,
                                    importance: thought.importance * 0.9,
                                    created_at: chrono::Utc::now(),
                                    decay_rate: 0.1,
                                    activation_count: 0,
                                    associations: HashMap::new(),
                                    emotional_valence: thought.emotional_valence,
                                    source: ThoughtSource::Inference,
                                    processed: false,
                                    depth: thought.depth + 1,
                                };
                                
                                let _ = wm.add_thought(new_thought).await;
                            }
                        }
                    }
                }
            }
        });
    }

    async fn generate_associations(
        thought: &Thought,
        wm: &WorkingMemory,
        ltm: &LongTermMemory,
    ) {
        // Recall related memories
        let episodes = ltm.recall_episodes(&thought.content, 3).await;
        for episode in episodes {
            let association_thought = Thought {
                thought_id: Uuid::new_v4().to_string(),
                content: format!("Related memory: {}", episode.details),
                process_type: CognitiveProcess::MemoryRecall,
                parent_thoughts: vec![thought.thought_id.clone()],
                child_thoughts: vec![],
                confidence: 0.7,
                importance: episode.importance * 0.8,
                created_at: chrono::Utc::now(),
                decay_rate: 0.15,
                activation_count: 0,
                associations: [(episode.episode_id.clone(), 0.7)].into(),
                emotional_valence: episode.emotional_tag,
                source: ThoughtSource::MemoryRetrieval,
                processed: false,
                depth: thought.depth + 1,
            };
            
            let _ = wm.add_thought(association_thought).await;
        }
    }

    pub async fn think(&self, input: &str) -> ThinkingResult {
        // Create initial thought from input
        let initial_thought = Thought {
            thought_id: Uuid::new_v4().to_string(),
            content: input.to_string(),
            process_type: CognitiveProcess::Perception,
            parent_thoughts: vec![],
            child_thoughts: vec![],
            confidence: 1.0,
            importance: 0.8,
            created_at: chrono::Utc::now(),
            decay_rate: 0.05,
            activation_count: 1,
            associations: HashMap::new(),
            emotional_valence: 0.0,
            source: ThoughtSource::ExternalInput,
            processed: false,
            depth: 0,
        };
        
        // Add to working memory
        self.working_memory.add_thought(initial_thought.clone()).await?;
        self.working_memory.focus_on(&initial_thought.thought_id).await;
        
        // Wait for processing
        tokio::time::sleep(Duration::from_millis(500)).await;
        
        // Collect results
        let active_thoughts = self.working_memory.get_active_thoughts(20).await;
        let focused = self.working_memory.get_focused_thought().await;
        
        // Reasoning chain from input
        let premises = vec![input.to_string()];
        let reasoning = self.reasoning.chain_reasoning(&premises, 4).await;
        
        // Recall memories
        let memories = self.long_term_memory.recall_episodes(input, 5).await;
        
        ThinkingResult {
            initial_thought: initial_thought.content,
            active_thoughts_count: active_thoughts.len(),
            focused_thought: focused.map(|t| t.content),
            reasoning_chain: reasoning,
            recalled_memories: memories,
            confidence: reasoning.final_conclusions.len() as f64 * 0.1 + 0.5,
        }
    }

    pub async fn reflect(&self) -> ReflectionResult {
        let active = self.working_memory.get_active_thoughts(100).await;
        
        let processed_count = active.iter().filter(|t| t.processed).count();
        let unprocessed_count = active.len() - processed_count;
        let avg_confidence = if !active.is_empty() {
            active.iter().map(|t| t.confidence).sum::<f64>() / active.len() as f64
        } else {
            0.0
        };
        
        ReflectionResult {
            active_thoughts: active.len(),
            processed_thoughts: processed_count,
            unprocessed_thoughts: unprocessed_count,
            average_confidence: avg_confidence,
            cognitive_load: if active.len() > 50 { "High".to_string() } else { "Normal".to_string() },
            dominant_process: self.identify_dominant_process(&active).await,
        }
    }

    async fn identify_dominant_process(&self, thoughts: &[Thought]) -> String {
        let mut counts: HashMap<CognitiveProcess, usize> = HashMap::new();
        
        for thought in thoughts {
            *counts.entry(thought.process_type.clone()).or_insert(0) += 1;
        }
        
        counts.iter()
            .max_by(|a, b| a.1.cmp(b.1))
            .map(|(k, _)| format!("{:?}", k))
            .unwrap_or_else(|| "Unknown".to_string())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThinkingResult {
    pub initial_thought: String,
    pub active_thoughts_count: usize,
    pub focused_thought: Option<String>,
    pub reasoning_chain: ReasoningChain,
    pub recalled_memories: Vec<MemoryEpisode>,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReflectionResult {
    pub active_thoughts: usize,
    pub processed_thoughts: usize,
    pub unprocessed_thoughts: usize,
    pub average_confidence: f64,
    pub cognitive_load: String,
    pub dominant_process: String,
}
