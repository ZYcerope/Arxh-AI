#[derive(Debug)]
pub enum AgentIntent {
    FactualRetrieval,
    Reasoning,
    Summarization,
    Creative,
}

pub struct AgentRouter {
    active_agents: usize,
}

impl AgentRouter {
    pub fn new() -> Self {
        Self {
            active_agents: 5,
        }
    }

    pub async fn route_query(&self, query: &str) -> AgentIntent {
        if query.contains("hitung") || query.contains("analisis") {
            AgentIntent::Reasoning
        } else {
            AgentIntent::FactualRetrieval
        }
    }
}