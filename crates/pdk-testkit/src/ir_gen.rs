//! Proptest strategies for random, valid IR documents (spec, "Required properties").
//!
//! Documents are `serde_json::Value`s in canonical form (proposed ADR 016): set-valued
//! arrays sorted and unique, keyed entry arrays (proposed ADR 017) sorted by key with
//! unique keys, and empty optional arrays and objects absent. Each pipeline is a DAG of
//! 1 to 40 jobs, and every reference (output, secret, param, matrix) resolves.

use proptest::strategy::{BoxedStrategy, Strategy};
use serde_json::Value;

/// A strategy for IR documents.
pub fn assembly() -> BoxedStrategy<Value> {
    todo!()
}

/// The document `assembly()` generates from `seed`. The same seed always gives the
/// same document (ADR 010).
pub fn generate(seed: u64) -> Value {
    let _ = seed;
    let _ = assembly().boxed();
    todo!()
}
