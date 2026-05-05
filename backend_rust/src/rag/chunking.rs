pub struct SemanticChunker {
    pub max_tokens: usize,
    pub overlap: usize,
}

impl SemanticChunker {
    pub fn new() -> Self {
        Self {
            max_tokens: 512,
            overlap: 64,
        }
    }

    pub fn chunk_text(&self, text: &str) -> Vec<String> {
        // Simulasi Sliding Window & Semantic Boundaries
        vec![text.to_string()]
    }
}