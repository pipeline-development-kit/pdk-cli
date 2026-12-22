//! Proptest strategies for random, valid IR documents (spec, "Required properties").
//!
//! Documents are `serde_json::Value`s in canonical form (proposed ADR 016): set-valued
//! arrays sorted and unique, keyed entry arrays (proposed ADR 017) sorted by key with
//! unique keys, and empty optional arrays and objects absent. Each pipeline is a DAG of
//! 1 to 40 jobs, and every reference (output, secret, param, matrix) resolves.
//!
//! # How documents are drawn
//!
//! The strategy generates a "choice tape" of `u64`s and builds the document by reading
//! choices from it, in the style of Hypothesis. Every choice maps 0 to its simplest
//! option (an optional field absent, the smallest count, a literal value), and an
//! exhausted tape reads as zeros. Proptest shrinks the tape by removing entries and
//! moving them towards 0, so failing documents shrink towards small, simple ones, and
//! references stay valid however the tape shrinks.

use std::collections::{BTreeMap, BTreeSet};

use proptest::collection::vec;
use proptest::prelude::any;
use proptest::strategy::{BoxedStrategy, Strategy, ValueTree};
use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
use serde_json::{json, Map, Value};

/// The longest choice tape. A complete document reads about 2,500 choices (median)
/// and at most about 9,000 (two stacks of two 40-job pipelines), so most tapes build
/// a complete document and the rest end in minimal jobs.
const MAX_TAPE: usize = 16384;

/// A strategy for IR documents.
pub fn assembly() -> BoxedStrategy<Value> {
    vec(any::<u64>(), 0..MAX_TAPE)
        .prop_map(|tape| Builder::new(tape).assembly())
        .boxed()
}

/// The document `assembly()` generates from `seed`. The same seed always gives the
/// same document (ADR 010).
pub fn generate(seed: u64) -> Value {
    let mut key = [0u8; 32];
    key[..8].copy_from_slice(&seed.to_le_bytes());
    let rng = TestRng::from_seed(RngAlgorithm::ChaCha, &key);
    let mut runner = TestRunner::new_with_rng(Config::default(), rng);
    assembly()
        .new_tree(&mut runner)
        .expect("the IR strategy never rejects")
        .current()
}

const WORDS: &[&str] = &[
    "build", "test", "lint", "deploy", "package", "release", "docs", "audit", "bench", "publish",
    "scan", "e2e",
];
const STEP_WORDS: &[&str] = &[
    "checkout", "setup", "compile", "unit", "upload", "sign", "ship", "notify",
];
const STACK_WORDS: &[&str] = &["repo", "infra", "web", "api"];
const PIPELINE_WORDS: &[&str] = &["ci", "release", "nightly", "docs", "deploy"];
const PIPELINE_NAMES: &[&str] = &["CI", "Release", "Nightly build", "Docs \u{e9}dition"];
const RUNNERS: &[&str] = &[
    "linux",
    "macos",
    "windows",
    "linux-arm",
    "ubuntu-24.04",
    "self_hosted",
];
const SECRETS: &[&str] = &["NPM_TOKEN", "DEPLOY_KEY", "SIGNING_KEY", "API_TOKEN"];
const PARAMS: &[&str] = &["environment", "version", "dry-run", "region"];
const ENV_NAMES: &[&str] = &["CI", "RUST_LOG", "NODE_ENV", "TARGET", "PROFILE"];
const OUTPUT_NAMES: &[&str] = &["version", "digest", "artifact", "sha", "url"];
const INPUT_NAMES: &[&str] = &["node-version", "path", "token", "args", "key"];
const ATTR_NAMES: &[&str] = &[
    "name",
    "with",
    "shell",
    "working-directory",
    "timeout",
    "fail-fast",
];
const LABELS: &[&str] = &["pii", "confidential", "credential", "internal"];
/// Dialect names and the version each document declares for them in `dialects`.
const DIALECTS: &[(&str, &str)] = &[("github", "v1"), ("jenkins", "v1"), ("gitlab", "v2")];
const OPS: &[&str] = &[
    "workflowDispatch",
    "permissions",
    "cache",
    "services",
    "container",
    "options",
];
const USE_REFS: &[&str] = &[
    "actions/checkout@v4",
    "actions/setup-node@v4",
    "./.github/actions/build",
    "docker://alpine:3.20",
];
const LITERALS: &[&str] = &[
    "make build",
    "cargo test --workspace",
    "echo \"quoted\" \\ backslash",
    "caf\u{e9} \u{20ac}5",
    "line one\nline two",
    "tab\there",
    "emoji \u{1f600}",
    "",
];
const BRANCHES: &[&str] = &["main", "develop", "release/*", "feature/**"];
const PATHS: &[&str] = &["src/**", "docs/**", "Cargo.toml", "*.md"];
const TAG_PATTERNS: &[&str] = &["v*", "v[0-9]+.*", "release-*"];
const CRONS: &[&str] = &["0 3 * * *", "*/15 * * * *", "0 0 * * 1", "30 6 1 * *"];
const GROUPS: &[&str] = &["release", "security", "ops"];
const ENVIRONMENTS: &[&str] = &["production", "staging", "preview"];
const CONCURRENCY: &[&str] = &["ci", "deploy-prod", "release"];
const PDK_VERSIONS: &[&str] = &["0.1.0", "1.0.0", "1.2.3"];
const SOURCE_FILES: &[&str] = &[
    "pipelines.ts",
    "src/app.py",
    "ci/Main.java",
    "main.go",
    "infra/ci/pipelines.ts",
];
const POINTER_SEGMENTS: &[&str] = &[
    "runs-on",
    "steps",
    "0",
    "with",
    "permissions",
    "contents",
    "a~1b",
    "x~0y",
];
const REGISTRIES: &[&str] = &["npm", "crates", "pypi", "ghcr"];
const MATRIX: &[(&str, &[&str])] = &[
    ("os", &["linux", "macos", "windows"]),
    ("node", &["18", "20", "22"]),
    ("rust", &["stable", "beta", "1.98.1"]),
    ("target", &["x86_64", "aarch64"]),
];

/// The largest magnitude of a generated integer: JSON numbers stay exact in every
/// consumer (RFC 8785 serialises numbers as IEEE 754 doubles).
const MAX_SAFE_INTEGER: u64 = (1 << 53) - 1;

/// What a Value may refer to where it appears.
///
/// These limits are the generator's choices, not IR rules: the IR does not say where a
/// Value may refer to what. They keep every reference resolvable without a second pass:
/// output and matrix references appear only inside jobs, which have upstream jobs,
/// earlier steps and a matrix; and the meta on a secret or param declaration refers to
/// no secrets or params, because the declarations are written after the references are
/// collected.
#[derive(Clone, Default)]
struct Scope {
    /// Secret and param references are allowed (not inside a secret or param's meta).
    refs: bool,
    /// `(job, output)` pairs from jobs upstream of the current job.
    upstream_outputs: Vec<(String, String)>,
    /// The current job id and `(step, output)` pairs from earlier steps in it.
    job: Option<String>,
    earlier_step_outputs: Vec<(String, String)>,
    /// The current job's matrix keys.
    matrix_keys: Vec<String>,
}

impl Scope {
    fn global() -> Self {
        Self {
            refs: true,
            ..Self::default()
        }
    }
}

struct Builder {
    tape: std::vec::IntoIter<u64>,
    dialects: BTreeSet<String>,
    secrets: BTreeSet<String>,
    params: BTreeSet<String>,
}

impl Builder {
    fn new(tape: Vec<u64>) -> Self {
        Self {
            tape: tape.into_iter(),
            dialects: BTreeSet::new(),
            secrets: BTreeSet::new(),
            params: BTreeSet::new(),
        }
    }

    /// A choice in `0..k`; 0 once the tape is exhausted.
    fn below(&mut self, k: u64) -> u64 {
        self.tape.next().unwrap_or(0) % k
    }

    /// True with probability `num / den`; false for a 0 choice.
    fn chance(&mut self, num: u64, den: u64) -> bool {
        self.below(den) >= den - num
    }

    fn range(&mut self, lo: u64, hi: u64) -> u64 {
        lo + self.below(hi - lo + 1)
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len() as u64) as usize]
    }

    fn word(&mut self, items: &[&str]) -> String {
        self.pick(items).to_string()
    }

    /// 1 to `max` distinct items from `pool`, sorted.
    fn set(&mut self, pool: &[&str], max: u64) -> BTreeSet<String> {
        let n = self.range(1, max);
        (0..n).map(|_| self.word(pool)).collect()
    }

    fn set_value(set: BTreeSet<String>) -> Value {
        Value::Array(set.into_iter().map(Value::String).collect())
    }

    /// A keyed entry array: `[{<key>: k, <value_key>: v}, ...]` sorted by `k`.
    fn entries(map: BTreeMap<String, Value>, key: &str, value_key: &str) -> Value {
        Value::Array(
            map.into_iter()
                .map(|(k, v)| json!({ key: k, value_key: v }))
                .collect(),
        )
    }

    fn assembly(&mut self) -> Value {
        let mut doc = Map::new();
        doc.insert("schemaVersion".into(), json!("1.0.0"));
        let stacks: Vec<Value> = (0..self.range(1, 2)).map(|i| self.stack(i)).collect();
        doc.insert("stacks".into(), Value::Array(stacks));
        if self.chance(1, 2) {
            doc.insert("pdkVersion".into(), json!(self.word(PDK_VERSIONS)));
        }
        if !self.dialects.is_empty() {
            let used = std::mem::take(&mut self.dialects);
            doc.insert("dialects".into(), Self::set_value(used));
        }
        Value::Object(doc)
    }

    fn stack(&mut self, index: u64) -> Value {
        let id = format!("{}-{index}", self.word(STACK_WORDS));
        let pipelines: Vec<Value> = (0..self.range(1, 2))
            .map(|i| self.pipeline(&id, i))
            .collect();
        let mut stack = Map::new();
        stack.insert("id".into(), json!(id));
        stack.insert("pipelines".into(), Value::Array(pipelines));
        if let Some(meta) = self.meta(id.clone(), &Scope::global()) {
            stack.insert("meta".into(), meta);
        }
        // Declare every secret and param the stack references, and sometimes an
        // unreferenced one.
        let mut secrets = std::mem::take(&mut self.secrets);
        let mut params = std::mem::take(&mut self.params);
        if self.chance(1, 4) {
            secrets.insert(self.word(SECRETS));
        }
        if self.chance(1, 4) {
            params.insert(self.word(PARAMS));
        }
        for (field, names) in [("secrets", secrets), ("params", params)] {
            if names.is_empty() {
                continue;
            }
            let decls = names
                .into_iter()
                .map(|name| {
                    let mut decl = Map::new();
                    let path = format!("{id}/{field}/{name}");
                    if let Some(meta) = self.meta(path, &Scope::default()) {
                        decl.insert("meta".into(), meta);
                    }
                    decl.insert("name".into(), json!(name));
                    Value::Object(decl)
                })
                .collect();
            stack.insert(field.into(), Value::Array(decls));
        }
        Value::Object(stack)
    }

    fn pipeline(&mut self, stack: &str, index: u64) -> Value {
        let id = format!("{}-{index}", self.word(PIPELINE_WORDS));
        let path = format!("{stack}/{id}");
        let triggers: Vec<Value> = (0..self.range(1, 3))
            .map(|i| self.trigger(&format!("{path}/trigger-{i}")))
            .collect();
        let jobs = self.jobs(&path);
        let mut p = Map::new();
        p.insert("id".into(), json!(id));
        p.insert("triggers".into(), Value::Array(triggers));
        p.insert("jobs".into(), Value::Array(jobs));
        if self.chance(1, 3) {
            p.insert("name".into(), json!(self.word(PIPELINE_NAMES)));
        }
        if self.chance(1, 4) {
            let mut c = Map::new();
            let group = self.text_value(CONCURRENCY, &Scope::global());
            c.insert("group".into(), group);
            if self.chance(1, 2) {
                c.insert("cancelInProgress".into(), json!(self.chance(1, 2)));
            }
            p.insert("concurrency".into(), Value::Object(c));
        }
        if let Some(meta) = self.meta(path, &Scope::global()) {
            p.insert("meta".into(), meta);
        }
        Value::Object(p)
    }

    /// A Value for a display string: usually a literal from `pool`, sometimes any
    /// Value in `scope` (a token).
    fn text_value(&mut self, pool: &[&str], scope: &Scope) -> Value {
        if self.chance(1, 3) {
            self.value(scope, true)
        } else {
            json!({"kind": "literal", "value": self.word(pool)})
        }
    }

    fn trigger(&mut self, path: &str) -> Value {
        let mut t = Map::new();
        let kind = *self.pick(&[
            "push",
            "pullRequest",
            "tag",
            "schedule",
            "manual",
            "call",
            "dialect",
        ]);
        t.insert("kind".into(), json!(kind));
        match kind {
            "push" | "pullRequest" => {
                if self.chance(1, 2) {
                    t.insert("branches".into(), Self::set_value(self.set(BRANCHES, 3)));
                }
                if self.chance(1, 3) {
                    t.insert("paths".into(), Self::set_value(self.set(PATHS, 3)));
                }
            }
            "tag" => {
                t.insert(
                    "patterns".into(),
                    Self::set_value(self.set(TAG_PATTERNS, 2)),
                );
            }
            "schedule" => {
                t.insert("cron".into(), json!(self.word(CRONS)));
            }
            "manual" | "call" => {
                if self.chance(1, 2) {
                    let params = self.set(PARAMS, 2);
                    self.params.extend(params.iter().cloned());
                    t.insert("params".into(), Self::set_value(params));
                }
                if kind == "call" && self.chance(1, 2) {
                    let secrets = self.set(SECRETS, 2);
                    self.secrets.extend(secrets.iter().cloned());
                    t.insert("secrets".into(), Self::set_value(secrets));
                }
            }
            _ => self.dialect_op(&mut t, &Scope::global()),
        }
        if let Some(meta) = self.meta(path.to_string(), &Scope::global()) {
            t.insert("meta".into(), meta);
        }
        Value::Object(t)
    }

    /// Fills `dialect`, `op` and `attrs?` of a dialect trigger or step.
    fn dialect_op(&mut self, node: &mut Map<String, Value>, scope: &Scope) {
        let (name, version) = *self.pick(DIALECTS);
        self.dialects.insert(format!("{name}/{version}"));
        node.insert("dialect".into(), json!(name));
        node.insert("op".into(), json!(self.word(OPS)));
        if self.chance(1, 2) {
            let attrs = self.attr_map(scope, 0);
            node.insert("attrs".into(), Self::entries(attrs, "name", "value"));
        }
    }

    /// 1 to 3 named AttrValues, keyed by unique name.
    fn attr_map(&mut self, scope: &Scope, depth: u32) -> BTreeMap<String, Value> {
        (0..self.range(1, 3))
            .map(|_| (self.word(ATTR_NAMES), self.attr_value(scope, depth + 1)))
            .collect()
    }

    fn attr_value(&mut self, scope: &Scope, depth: u32) -> Value {
        let kinds: &[&str] = if depth >= 3 {
            &["string", "integer", "boolean", "value"]
        } else {
            &["string", "integer", "boolean", "value", "list", "map"]
        };
        match *self.pick(kinds) {
            "string" => json!({"kind": "string", "value": self.word(LITERALS)}),
            "integer" => {
                let magnitude = self.below(MAX_SAFE_INTEGER + 1) as i64;
                let value = if self.chance(1, 2) {
                    -magnitude
                } else {
                    magnitude
                };
                json!({"kind": "integer", "value": value})
            }
            "boolean" => json!({"kind": "boolean", "value": self.chance(1, 2)}),
            "value" => json!({"kind": "value", "value": self.value(scope, true)}),
            "list" => {
                // `items` is required, so it may be empty.
                let items: Vec<Value> = (0..self.range(0, 3))
                    .map(|_| self.attr_value(scope, depth + 1))
                    .collect();
                json!({"kind": "list", "items": items})
            }
            _ => {
                // `entries` is required, so it may be empty.
                let entries = if self.chance(1, 5) {
                    BTreeMap::new()
                } else {
                    self.attr_map(scope, depth)
                };
                json!({"kind": "map", "entries": Self::entries(entries, "name", "value")})
            }
        }
    }

    /// A Value whose references resolve in `scope`. Kinds whose referents are not in
    /// scope fall back to a literal.
    fn value(&mut self, scope: &Scope, allow_concat: bool) -> Value {
        let kind = *self.pick(&[
            "literal", "output", "secret", "param", "env", "matrix", "concat",
        ]);
        match kind {
            "output" => {
                let job = scope.job.clone().unwrap_or_default();
                let mut candidates: Vec<(String, Option<String>, String)> = scope
                    .upstream_outputs
                    .iter()
                    .map(|(j, n)| (j.clone(), None, n.clone()))
                    .collect();
                candidates.extend(
                    scope
                        .earlier_step_outputs
                        .iter()
                        .map(|(s, n)| (job.clone(), Some(s.clone()), n.clone())),
                );
                if !candidates.is_empty() {
                    let (job, step, name) = self.pick(&candidates).clone();
                    let mut v = Map::new();
                    v.insert("kind".into(), json!("output"));
                    v.insert("job".into(), json!(job));
                    v.insert("name".into(), json!(name));
                    if let Some(step) = step {
                        v.insert("step".into(), json!(step));
                    }
                    return Value::Object(v);
                }
            }
            "secret" if scope.refs => {
                let name = self.word(SECRETS);
                self.secrets.insert(name.clone());
                return json!({"kind": "secret", "name": name});
            }
            "param" if scope.refs => {
                let name = self.word(PARAMS);
                self.params.insert(name.clone());
                return json!({"kind": "param", "name": name});
            }
            "env" => return json!({"kind": "env", "name": self.word(ENV_NAMES)}),
            "matrix" if !scope.matrix_keys.is_empty() => {
                let key = self.pick(&scope.matrix_keys).clone();
                return json!({"kind": "matrix", "key": key});
            }
            "concat" if allow_concat => {
                let parts: Vec<Value> = (0..self.range(2, 4))
                    .map(|_| self.value(scope, false))
                    .collect();
                return json!({"kind": "concat", "parts": parts});
            }
            _ => {}
        }
        json!({"kind": "literal", "value": self.word(LITERALS)})
    }

    fn meta(&mut self, path: String, scope: &Scope) -> Option<Value> {
        if !self.chance(1, 4) {
            return None;
        }
        let mut m = Map::new();
        m.insert("path".into(), json!(path));
        if self.chance(1, 2) {
            m.insert(
                "source".into(),
                json!({
                    "file": self.word(SOURCE_FILES),
                    "line": self.range(1, 500),
                    "column": self.range(1, 120),
                }),
            );
        }
        if self.chance(1, 2) {
            let mut labels = self.set(LABELS, 2);
            if self.chance(1, 3) {
                labels.insert(self.label());
            }
            m.insert("labels".into(), Self::set_value(labels));
        }
        if self.chance(1, 3) {
            let sinks: Vec<Value> = (0..self.range(1, 3))
                .map(|_| match self.below(3) {
                    0 => json!({"kind": "log"}),
                    1 => json!({"kind": "externalNetwork"}),
                    _ => json!({"kind": "artifactRegistry", "name": self.word(REGISTRIES)}),
                })
                .collect();
            m.insert("sinks".into(), Value::Array(sinks));
        }
        if self.chance(1, 4) {
            let overrides: Vec<Value> = (0..self.range(1, 2))
                .map(|_| {
                    // At least one segment: the empty pointer is not allowed.
                    let segments: Vec<String> = (0..self.range(1, 3))
                        .map(|_| self.word(POINTER_SEGMENTS))
                        .collect();
                    json!({
                        "path": segments.iter().map(|s| format!("/{s}")).collect::<String>(),
                        "value": self.attr_value(scope, 1),
                    })
                })
                .collect();
            m.insert("overrides".into(), Value::Array(overrides));
        }
        Some(Value::Object(m))
    }

    /// A label matching `^[a-z][a-z0-9-]*$`, beyond the fixed pool.
    fn label(&mut self) -> String {
        const FIRST: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
        const REST: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789-";
        let mut s = String::from(*self.pick(FIRST) as char);
        for _ in 0..self.below(9) {
            s.push(*self.pick(REST) as char);
        }
        s
    }

    /// The jobs of one pipeline: a DAG of 1 to 40 jobs in a shuffled authored order.
    fn jobs(&mut self, path: &str) -> Vec<Value> {
        let n = self.range(1, 40) as usize;
        let mut ids: Vec<String> = Vec::with_capacity(n);
        let mut ancestors: Vec<BTreeSet<usize>> = Vec::with_capacity(n);
        let mut outputs: Vec<Vec<String>> = Vec::with_capacity(n);
        let mut jobs = Vec::with_capacity(n);
        for i in 0..n {
            let id = format!("{}-{i}", self.word(WORDS));
            let mut needs = BTreeSet::new();
            if i > 0 && self.chance(3, 4) {
                for _ in 0..self.range(1, i.min(3) as u64) {
                    needs.insert(self.below(i as u64) as usize);
                }
            }
            let mut upstream = needs.clone();
            for &d in &needs {
                upstream.extend(&ancestors[d]);
            }
            let upstream_outputs = upstream
                .iter()
                .flat_map(|&u| outputs[u].iter().map(move |o| (u, o)))
                .map(|(u, o)| (ids[u].clone(), o.clone()))
                .collect();
            let needs_ids: BTreeSet<String> = needs.iter().map(|&d| ids[d].clone()).collect();
            let (job, job_outputs) = self.job(path, &id, needs_ids, upstream_outputs);
            jobs.push(job);
            ids.push(id);
            ancestors.push(upstream);
            outputs.push(job_outputs);
        }
        // Fisher-Yates on the tape: all-zero choices keep the generated order.
        for i in (1..n).rev() {
            let j = i - self.below(i as u64 + 1) as usize;
            jobs.swap(i, j);
        }
        jobs
    }

    /// One job and the names of its outputs.
    fn job(
        &mut self,
        pipeline_path: &str,
        id: &str,
        needs: BTreeSet<String>,
        upstream_outputs: Vec<(String, String)>,
    ) -> (Value, Vec<String>) {
        let path = format!("{pipeline_path}/{id}");
        let mut j = Map::new();
        j.insert("id".into(), json!(id));
        j.insert("runner".into(), json!(self.word(RUNNERS)));
        if !needs.is_empty() {
            j.insert("needs".into(), Self::set_value(needs));
        }
        let mut matrix = BTreeMap::new();
        if self.chance(1, 5) {
            for _ in 0..self.range(1, 2) {
                let (key, pool) = *self.pick(MATRIX);
                let values: BTreeSet<String> = self.set(pool, 3);
                let mut values: Vec<String> = values.into_iter().collect();
                // Matrix values keep authored order: rotate so they are not always sorted.
                let shift = self.below(values.len() as u64) as usize;
                values.rotate_left(shift);
                matrix.insert(key.to_string(), json!(values));
            }
        }
        let scope = Scope {
            refs: true,
            upstream_outputs,
            job: Some(id.to_string()),
            earlier_step_outputs: Vec::new(),
            matrix_keys: matrix.keys().cloned().collect(),
        };
        if !matrix.is_empty() {
            j.insert("matrix".into(), Self::entries(matrix, "key", "values"));
        }
        if self.chance(1, 3) {
            let env = self.env_map(ENV_NAMES, &scope);
            j.insert("env".into(), Self::entries(env, "name", "value"));
        }
        let mut step_scope = scope.clone();
        let steps: Vec<Value> = (0..self.range(1, 4))
            .map(|k| {
                let step_id = format!("{}-{k}", self.word(STEP_WORDS));
                let (step, step_outputs) = self.step(&path, &step_id, &step_scope);
                step_scope
                    .earlier_step_outputs
                    .extend(step_outputs.into_iter().map(|o| (step_id.clone(), o)));
                step
            })
            .collect();
        j.insert("steps".into(), Value::Array(steps));
        let mut output_names = Vec::new();
        let sources = step_scope.earlier_step_outputs;
        if !sources.is_empty() && self.chance(1, 2) {
            let outputs: BTreeMap<String, Value> = (0..self.range(1, 2))
                .map(|_| {
                    let (step, output) = self.pick(&sources).clone();
                    let from = json!({"step": step, "output": output});
                    (self.word(OUTPUT_NAMES), from)
                })
                .collect();
            output_names = outputs.keys().cloned().collect();
            j.insert("outputs".into(), Self::entries(outputs, "name", "from"));
        }
        if self.chance(1, 4) {
            j.insert("timeoutMinutes".into(), json!(self.range(1, 360)));
        }
        if self.chance(1, 6) {
            j.insert("retry".into(), json!({"maxAttempts": self.range(1, 5)}));
        }
        if self.chance(1, 6) {
            j.insert("approval".into(), json!({"group": self.word(GROUPS)}));
        }
        if self.chance(1, 6) {
            let name = self.text_value(ENVIRONMENTS, &scope);
            j.insert("environment".into(), json!({ "name": name }));
        }
        if self.chance(1, 6) {
            j.insert("condition".into(), self.value(&scope, true));
        }
        if let Some(meta) = self.meta(path, &scope) {
            j.insert("meta".into(), meta);
        }
        (Value::Object(j), output_names)
    }

    /// 1 to 3 named Values with unique names from `pool`.
    fn env_map(&mut self, pool: &[&str], scope: &Scope) -> BTreeMap<String, Value> {
        (0..self.range(1, 3))
            .map(|_| (self.word(pool), self.value(scope, true)))
            .collect()
    }

    /// One step and the names of its outputs.
    fn step(&mut self, job_path: &str, id: &str, scope: &Scope) -> (Value, Vec<String>) {
        let mut s = Map::new();
        s.insert("id".into(), json!(id));
        let kind = *self.pick(&["run", "use", "dialect"]);
        s.insert("kind".into(), json!(kind));
        match kind {
            "run" => {
                s.insert("command".into(), self.value(scope, true));
                if self.chance(1, 4) {
                    s.insert("network".into(), json!(self.chance(1, 2)));
                }
            }
            "use" => {
                s.insert("ref".into(), json!(self.word(USE_REFS)));
                if self.chance(1, 2) {
                    let inputs = self.env_map(INPUT_NAMES, scope);
                    s.insert("inputs".into(), Self::entries(inputs, "name", "value"));
                }
            }
            _ => self.dialect_op(&mut s, scope),
        }
        if self.chance(1, 3) {
            let env = self.env_map(ENV_NAMES, scope);
            s.insert("env".into(), Self::entries(env, "name", "value"));
        }
        let mut outputs = Vec::new();
        if self.chance(1, 2) {
            let names = self.set(OUTPUT_NAMES, 2);
            outputs = names.iter().cloned().collect();
            s.insert("outputs".into(), Self::set_value(names));
        }
        if self.chance(1, 5) {
            s.insert("condition".into(), self.value(scope, true));
        }
        if let Some(meta) = self.meta(format!("{job_path}/{id}"), scope) {
            s.insert("meta".into(), meta);
        }
        (Value::Object(s), outputs)
    }
}
