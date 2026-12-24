//! Similarity search over embeddings stored as JSON text.

/// Cosine similarity in [-1, 1].
///
/// Zero when either is all zeros or the lengths differ: two embeddings of
/// different sizes came from different models, and comparing them ranks noise.
pub fn cosine(a: &[f64], b: &[f64]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f64]| v.iter().map(|x| x * x).sum::<f64>();
    let (norm_a, norm_b) = (norm(a), norm(b));
    if norm_a == 0.0 || norm_b == 0.0 { 0.0 } else { dot / (norm_a.sqrt() * norm_b.sqrt()) }
}

/// Reads a stored embedding, or an empty vector when the text is not one.
pub fn parse_vector(text: &str) -> Vec<f64> {
    serde_json::from_str(text).unwrap_or_default()
}

/// Keeps the `limit` highest-scoring items, best first. Equal scores keep their order.
pub fn top_k<T>(items: impl IntoIterator<Item = T>, score: impl Fn(&T) -> f64, limit: usize) -> Vec<(T, f64)> {
    let mut scored: Vec<(T, f64)> = items
        .into_iter()
        .map(|item| {
            let score = score(&item);
            (item, score)
        })
        .collect();
    scored.sort_by(|x, y| y.1.total_cmp(&x.1));
    scored.truncate(limit);
    scored
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranks_by_similarity() {
        assert!((cosine(&[1.0, 0.0], &[2.0, 0.0]) - 1.0).abs() < 1e-12);
        assert_eq!(cosine(&[1.0], &[1.0, 2.0]), 0.0);
        assert_eq!(cosine(&[0.0], &[1.0]), 0.0);
        assert_eq!(top_k([1.0, 3.0, 2.0], |x| *x, 2), vec![(3.0, 3.0), (2.0, 2.0)]);
    }

    #[test]
    fn reads_only_an_array_of_numbers() {
        assert_eq!(parse_vector("[1,0.5]"), vec![1.0, 0.5]);
        assert!(parse_vector("[1,\"x\"]").is_empty());
        assert!(parse_vector("nope").is_empty());
    }
}
