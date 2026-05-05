use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct EntityNode {
    pub id: String,
    pub label: String,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Relationship {
    pub source: String,
    pub target: String,
    pub edge_type: String,
    pub weight: f32,
}

pub struct GraphRagEngine {
    pub nodes: HashMap<String, EntityNode>,
    pub edges: Vec<Relationship>,
}

impl GraphRagEngine {
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            edges: Vec::new(),
        }
    }

    pub fn insert_entity(&mut self, entity: EntityNode) {
        self.nodes.insert(entity.id.clone(), entity);
    }
}