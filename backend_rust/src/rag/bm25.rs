use std::collections::{HashMap, HashSet};
use std::sync::{Arc, RwLock};
use std::thread;

/// Variants of the BM25 algorithm supported by this implementation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BM25Variant {
    /// Standard Okapi BM25
    Okapi,
    /// BM25L (document length correction lower bound)
    BM25L,
    /// BM25Plus (adds a constant penalty to avoid over-penalizing long documents)
    BM25Plus,
}

/// Configuration parameters for BM25 scoring.
#[derive(Debug, Clone)]
pub struct BM25Config {
    pub variant: BM25Variant,
    pub k1: f64,
    pub b: f64,
    /// Delta parameter used for BM25L and BM25Plus
    pub delta: f64, 
}

impl Default for BM25Config {
    fn default() -> Self {
        BM25Config {
            variant: BM25Variant::Okapi,
            k1: 1.5,
            b: 0.75,
            delta: 1.0, 
        }
    }
}

/// A structured document for indexing.
#[derive(Debug, Clone)]
pub struct Document {
    pub id: usize,
    pub raw_text: String,
}

/// A highly concurrent and advanced Inverted Index mapping terms to document frequencies.
pub struct BM25Index {
    config: BM25Config,
    /// Maps document ID to its tokenized length
    doc_lengths: RwLock<HashMap<usize, usize>>,
    /// Maps a term to a map of Document ID -> Term Frequency
    inverted_index: RwLock<HashMap<String, HashMap<usize, usize>>>,
    /// Global statistics
    total_docs: RwLock<usize>,
    total_tokens: RwLock<usize>,
    /// Thread-safe caching for Inverse Document Frequency
    idf_cache: RwLock<HashMap<String, f64>>,
}

impl BM25Index {
    /// Creates a new BM25 Engine with the specified configuration.
    pub fn new(config: BM25Config) -> Arc<Self> {
        Arc::new(Self {
            config,
            doc_lengths: RwLock::new(HashMap::new()),
            inverted_index: RwLock::new(HashMap::new()),
            total_docs: RwLock::new(0),
            total_tokens: RwLock::new(0),
            idf_cache: RwLock::new(HashMap::new()),
        })
    }

    /// Basic text processing: lowercase, remove punctuation, split by whitespace.
    /// In a production scenario, this would rely on a robust NLP tokenizer.
    fn tokenize_and_stem(text: &str) -> Vec<String> {
        let text = text.to_lowercase();
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|s| !s.is_empty())
            .map(|s| {
                // Simulated naive stemming: remove trailing 's' or 'ing'
                if s.ends_with("ing") && s.len() > 4 {
                    s[..s.len() - 3].to_string()
                } else if s.ends_with('s') && s.len() > 3 && !s.ends_with("ss") {
                    s[..s.len() - 1].to_string()
                } else {
                    s.to_string()
                }
            })
            .collect()
    }

    /// Adds a single document to the index and updates internal statistics.
    pub fn add_document(&self, doc: &Document) {
        let tokens = Self::tokenize_and_stem(&doc.raw_text);
        let doc_len = tokens.len();

        if doc_len == 0 {
            return;
        }

        // Update document lengths
        self.doc_lengths.write().unwrap().insert(doc.id, doc_len);
        
        // Update total docs and tokens
        *self.total_docs.write().unwrap() += 1;
        *self.total_tokens.write().unwrap() += doc_len;

        // Populate term frequencies for this document
        let mut term_freqs: HashMap<String, usize> = HashMap::new();
        for token in tokens {
            *term_freqs.entry(token).or_insert(0) += 1;
        }

        // Merge into inverted index
        let mut index = self.inverted_index.write().unwrap();
        for (term, freq) in term_freqs {
            index.entry(term)
                .or_insert_with(HashMap::new)
                .insert(doc.id, freq);
        }

        // Invalidate IDF cache since corpus changed
        self.idf_cache.write().unwrap().clear();
    }

    /// Adds multiple documents concurrently.
    pub fn add_documents_concurrent(self: &Arc<Self>, docs: Vec<Document>) {
        let mut handles = vec![];
        let chunk_size = (docs.len() / num_cpus::get()).max(1);

        for chunk in docs.chunks(chunk_size) {
            let chunk = chunk.to_vec();
            let index_ref = Arc::clone(self);
            
            let handle = thread::spawn(move || {
                for doc in chunk {
                    index_ref.add_document(&doc);
                }
            });
            handles.push(handle);
        }

        for handle in handles {
            handle.join().unwrap();
        }
    }

    /// Computes the Inverse Document Frequency for a given term using the standard formulation.
    fn compute_idf(&self, term: &str) -> f64 {
        let cache = self.idf_cache.read().unwrap();
        if let Some(&idf) = cache.get(term) {
            return idf;
        }
        drop(cache); // Release read lock

        let total_docs = *self.total_docs.read().unwrap() as f64;
        let index = self.inverted_index.read().unwrap();
        let doc_freq = index.get(term).map(|freq_map| freq_map.len() as f64).unwrap_or(0.0);

        // Standard IDF formulation with floor
        let idf = ((total_docs - doc_freq + 0.5) / (doc_freq + 0.5) + 1.0).ln();
        let idf = if idf < 0.0 { 1e-6 } else { idf }; // Avoid negative IDF

        self.idf_cache.write().unwrap().insert(term.to_string(), idf);
        idf
    }

    /// Returns the average document length across the corpus.
    pub fn average_doc_length(&self) -> f64 {
        let n = *self.total_docs.read().unwrap();
        if n == 0 {
            return 1.0;
        }
        *self.total_tokens.read().unwrap() as f64 / n as f64
    }

    /// Primary search method computing BM25 scores for a query across all matching documents.
    pub fn search(&self, query: &str) -> Vec<(usize, f64)> {
        let query_tokens = Self::tokenize_and_stem(query);
        let mut scores: HashMap<usize, f64> = HashMap::new();

        let avgdl = self.average_doc_length();
        let doc_lengths = self.doc_lengths.read().unwrap();
        let index = self.inverted_index.read().unwrap();

        for token in query_tokens.iter().collect::<HashSet<_>>() {
            if let Some(postings) = index.get(*token) {
                let idf = self.compute_idf(token);

                for (&doc_id, &tf) in postings {
                    let dl = *doc_lengths.get(&doc_id).unwrap_or(&0) as f64;
                    let tf = tf as f64;

                    let score = match self.config.variant {
                        BM25Variant::Okapi => self.score_okapi(tf, dl, avgdl, idf),
                        BM25Variant::BM25L => self.score_bm25l(tf, dl, avgdl, idf),
                        BM25Variant::BM25Plus => self.score_bm25plus(tf, dl, avgdl, idf),
                    };

                    *scores.entry(doc_id).or_insert(0.0) += score;
                }
            }
        }

        let mut results: Vec<(usize, f64)> = scores.into_iter().collect();
        // Sort descending by score
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        results
    }

    // --- Scoring Variants ---

    #[inline(always)]
    fn score_okapi(&self, tf: f64, dl: f64, avgdl: f64, idf: f64) -> f64 {
        let k1 = self.config.k1;
        let b = self.config.b;
        let numerator = tf * (k1 + 1.0);
        let denominator = tf + k1 * (1.0 - b + b * (dl / avgdl));
        idf * (numerator / denominator)
    }

    #[inline(always)]
    fn score_bm25l(&self, tf: f64, dl: f64, avgdl: f64, idf: f64) -> f64 {
        let k1 = self.config.k1;
        let b = self.config.b;
        let delta = self.config.delta;
        let c = tf / (1.0 - b + b * (dl / avgdl));
        let tf_prime = if c > 0.0 { c + delta } else { 0.0 };
        idf * (tf_prime * (k1 + 1.0)) / (tf_prime + k1)
    }

    #[inline(always)]
    fn score_bm25plus(&self, tf: f64, dl: f64, avgdl: f64, idf: f64) -> f64 {
        let k1 = self.config.k1;
        let b = self.config.b;
        let delta = self.config.delta;
        let tf_prime = tf / (1.0 - b + b * (dl / avgdl));
        idf * (((tf_prime * (k1 + 1.0)) / (tf_prime + k1)) + delta)
    }
}
