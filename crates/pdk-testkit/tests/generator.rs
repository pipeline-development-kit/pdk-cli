//! Properties of the IR generator (spec, "Required properties": schema closure).
//!
//! The checks here are an independent oracle for the shapes approved for WP-03
//! (proposed ADRs 016 and 017). Validation against the released JSON Schema is added
//! once pdk-spec v0.1.0 is vendored.

use std::collections::{BTreeMap, BTreeSet};

use pdk_testkit::canonical::to_canonical_bytes;
use pdk_testkit::ir_gen;
use proptest::prelude::*;
use proptest::test_runner::{Config, RngSeed};
use serde_json::{Map, Value};

/// Fixed case count and seed, and no failure-persistence files: the suite is
/// reproducible run to run.
fn config(cases: u32) -> Config {
    Config {
        cases,
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(0x5eed_0002),
        ..Config::default()
    }
}

const VALUE_KINDS: [&str; 7] = [
    "literal", "output", "secret", "param", "env", "matrix", "concat",
];
const TRIGGER_KINDS: [&str; 7] = [
    "push",
    "pullRequest",
    "tag",
    "schedule",
    "manual",
    "call",
    "dialect",
];
const STEP_KINDS: [&str; 3] = ["run", "use", "dialect"];
const ATTR_KINDS: [&str; 6] = ["string", "integer", "boolean", "list", "map", "value"];
const SINK_KINDS: [&str; 3] = ["externalNetwork", "artifactRegistry", "log"];

/// Arrays of strings that are sets: sorted and unique in canonical form.
const SET_KEYS: [&str; 9] = [
    "needs", "labels", "dialects", "outputs", "branches", "paths", "patterns", "params", "secrets",
];

/// Keyed entry arrays (proposed ADR 017) and the field each is keyed by.
fn entry_key(field: &str) -> Option<&'static str> {
    match field {
        "env" | "inputs" | "attrs" | "entries" | "outputs" | "secrets" | "params" => Some("name"),
        "matrix" => Some("key"),
        _ => None,
    }
}

fn arr<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn s<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key]
        .as_str()
        .unwrap_or_else(|| panic!("{key} is not a string in {v}"))
}

fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn is_label(label: &str) -> bool {
    let mut bytes = label.bytes();
    bytes.next().is_some_and(|b| b.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// A non-empty JSON Pointer with valid `~0` / `~1` escapes.
fn is_json_pointer(p: &str) -> bool {
    p.starts_with('/') && {
        let mut chars = p.chars().peekable();
        let mut ok = true;
        while let Some(c) = chars.next() {
            if c == '~' && !matches!(chars.next(), Some('0' | '1')) {
                ok = false;
            }
        }
        ok
    }
}

fn is_value(v: &Value) -> bool {
    v.get("kind")
        .and_then(Value::as_str)
        .is_some_and(|k| VALUE_KINDS.contains(&k))
}

fn pipelines(doc: &Value) -> impl Iterator<Item = (&Value, &Value)> {
    arr(doc, "stacks")
        .iter()
        .flat_map(|st| arr(st, "pipelines").iter().map(move |p| (st, p)))
}

/// Every object anywhere under `v`, with the key of the field that holds it (or holds
/// the array that holds it).
fn objects<'a>(v: &'a Value, field: &'a str, out: &mut Vec<(&'a str, &'a Map<String, Value>)>) {
    match v {
        Value::Object(m) => {
            out.push((field, m));
            for (k, child) in m {
                objects(child, k, out);
            }
        }
        Value::Array(items) => items.iter().for_each(|i| objects(i, field, out)),
        _ => {}
    }
}

/// Value nodes (kind-tagged with a Value kind) anywhere under `v`.
fn values(v: &Value) -> Vec<&Map<String, Value>> {
    let mut all = Vec::new();
    objects(v, "", &mut all);
    all.into_iter()
        .map(|(_, m)| m)
        .filter(|m| {
            m.get("kind")
                .and_then(Value::as_str)
                .is_some_and(|k| VALUE_KINDS.contains(&k))
        })
        .collect()
}

/// The transitive `needs` of every job in a pipeline, by job id.
fn ancestors(pipeline: &Value) -> BTreeMap<&str, BTreeSet<&str>> {
    let needs: BTreeMap<&str, Vec<&str>> = arr(pipeline, "jobs")
        .iter()
        .map(|j| {
            let n = arr(j, "needs")
                .iter()
                .map(|n| n.as_str().unwrap())
                .collect();
            (s(j, "id"), n)
        })
        .collect();
    let mut out = BTreeMap::new();
    for &id in needs.keys() {
        let mut seen = BTreeSet::new();
        let mut stack = needs[id].clone();
        while let Some(n) = stack.pop() {
            if seen.insert(n) {
                stack.extend(needs.get(n).into_iter().flatten().copied());
            }
        }
        out.insert(id, seen);
    }
    out
}

fn check_dag(doc: &Value) -> Result<(), TestCaseError> {
    for (_, p) in pipelines(doc) {
        let jobs = arr(p, "jobs");
        prop_assert!((1..=40).contains(&jobs.len()), "{} jobs", jobs.len());
        let ids: BTreeSet<&str> = jobs.iter().map(|j| s(j, "id")).collect();
        let mut indegree: BTreeMap<&str, usize> = ids.iter().map(|&id| (id, 0)).collect();
        for j in jobs {
            for n in arr(j, "needs") {
                let n = n.as_str().unwrap();
                prop_assert!(ids.contains(n), "needs unknown job {n}");
                prop_assert_ne!(n, s(j, "id"), "self edge");
                *indegree.get_mut(s(j, "id")).unwrap() += 1;
            }
        }
        // Kahn's algorithm: every job is removed exactly when the graph is acyclic.
        let mut ready: Vec<&str> = indegree
            .iter()
            .filter(|(_, &d)| d == 0)
            .map(|(&id, _)| id)
            .collect();
        let mut removed = 0;
        while let Some(id) = ready.pop() {
            removed += 1;
            for j in jobs
                .iter()
                .filter(|j| arr(j, "needs").iter().any(|n| n == id))
            {
                let d = indegree.get_mut(s(j, "id")).unwrap();
                *d -= 1;
                if *d == 0 {
                    ready.push(s(j, "id"));
                }
            }
        }
        prop_assert_eq!(removed, jobs.len(), "cycle in pipeline {}", s(p, "id"));
    }
    Ok(())
}

fn check_unique_ids(nodes: &[Value], parent: &str) -> Result<(), TestCaseError> {
    let mut seen = BTreeSet::new();
    for n in nodes {
        let id = s(n, "id");
        prop_assert!(is_id(id), "bad id {id:?} under {parent}");
        prop_assert!(seen.insert(id), "duplicate id {id} under {parent}");
    }
    Ok(())
}

fn check_ids(doc: &Value) -> Result<(), TestCaseError> {
    check_unique_ids(arr(doc, "stacks"), "assembly")?;
    for st in arr(doc, "stacks") {
        check_unique_ids(arr(st, "pipelines"), s(st, "id"))?;
        for p in arr(st, "pipelines") {
            check_unique_ids(arr(p, "jobs"), s(p, "id"))?;
            for j in arr(p, "jobs") {
                check_unique_ids(arr(j, "steps"), s(j, "id"))?;
            }
        }
    }
    Ok(())
}

fn check_canonical_form(v: &Value, field: &str) -> Result<(), TestCaseError> {
    match v {
        Value::Object(m) => {
            prop_assert!(!m.is_empty(), "empty object under {field}");
            for (k, child) in m {
                check_canonical_form(child, k)?;
            }
        }
        Value::Array(items) => {
            // `items` (list attrs) and `entries` (map attrs) are required, so they may be
            // empty; every optional array is absent or non-empty.
            prop_assert!(
                !items.is_empty() || matches!(field, "items" | "entries"),
                "empty array {field} (absent means empty)"
            );
            if items.iter().all(Value::is_string) && SET_KEYS.contains(&field) {
                let strs: Vec<&str> = items.iter().map(|i| i.as_str().unwrap()).collect();
                prop_assert!(
                    strs.windows(2).all(|w| w[0] < w[1]),
                    "set {field} not sorted and unique: {strs:?}"
                );
            }
            if let Some(key) = entry_key(field).filter(|_| items.iter().all(Value::is_object)) {
                let keys: Vec<&str> = items.iter().map(|i| s(i, key)).collect();
                prop_assert!(
                    keys.windows(2).all(|w| w[0] < w[1]),
                    "entries {field} not sorted by unique {key}: {keys:?}"
                );
            }
            for i in items {
                check_canonical_form(i, field)?;
            }
        }
        Value::Number(n) => {
            let i = n.as_i64();
            prop_assert!(
                i.is_some_and(|i| i.unsigned_abs() < (1 << 53)),
                "number {n} is not a JSON-safe integer"
            );
        }
        _ => {}
    }
    Ok(())
}

/// Every output, secret, param and matrix reference resolves in its scope, job outputs
/// come from a step in the job that declares them, and `dialects` lists one
/// `name/vN` for each dialect name the dialect ops use, and no others.
fn check_references(doc: &Value) -> Result<(), TestCaseError> {
    let mut used_dialects = BTreeSet::new();
    let mut all = Vec::new();
    objects(doc, "", &mut all);
    for (_, m) in &all {
        if m.get("kind").and_then(Value::as_str) == Some("dialect") {
            used_dialects.insert(m["dialect"].as_str().unwrap());
        }
    }
    let declared: Vec<&str> = arr(doc, "dialects")
        .iter()
        .map(|d| d.as_str().unwrap().split('/').next().unwrap())
        .collect();
    let declared_names: BTreeSet<&str> = declared.iter().copied().collect();
    prop_assert_eq!(
        declared.len(),
        declared_names.len(),
        "one version per dialect"
    );
    prop_assert_eq!(&declared_names, &used_dialects);

    for st in arr(doc, "stacks") {
        let secrets: BTreeSet<&str> = arr(st, "secrets").iter().map(|x| s(x, "name")).collect();
        let params: BTreeSet<&str> = arr(st, "params").iter().map(|x| s(x, "name")).collect();
        for v in values(st) {
            let name = v.get("name").and_then(Value::as_str);
            match v["kind"].as_str().unwrap() {
                "secret" => prop_assert!(secrets.contains(name.unwrap()), "secret {name:?}"),
                "param" => prop_assert!(params.contains(name.unwrap()), "param {name:?}"),
                _ => {}
            }
        }
        for p in arr(st, "pipelines") {
            for t in arr(p, "triggers") {
                for n in arr(t, "params") {
                    prop_assert!(params.contains(n.as_str().unwrap()), "trigger param {n}");
                }
                for n in arr(t, "secrets") {
                    prop_assert!(secrets.contains(n.as_str().unwrap()), "trigger secret {n}");
                }
            }
            let outside_jobs: Vec<_> = [&p["triggers"], &p["concurrency"], &p["meta"]]
                .into_iter()
                .flat_map(values)
                .collect();
            for v in outside_jobs {
                prop_assert!(
                    !matches!(v["kind"].as_str(), Some("output" | "matrix")),
                    "job-scoped value outside a job: {v:?}"
                );
            }
            check_job_references(p)?;
        }
    }
    Ok(())
}

fn check_job_references(p: &Value) -> Result<(), TestCaseError> {
    let ancestors = ancestors(p);
    let job_outputs: BTreeMap<&str, BTreeSet<&str>> = arr(p, "jobs")
        .iter()
        .map(|j| {
            let names = arr(j, "outputs").iter().map(|o| s(o, "name")).collect();
            (s(j, "id"), names)
        })
        .collect();
    for j in arr(p, "jobs") {
        let id = s(j, "id");
        let matrix: BTreeSet<&str> = arr(j, "matrix").iter().map(|m| s(m, "key")).collect();
        let steps = arr(j, "steps");
        let step_outputs: BTreeMap<&str, BTreeSet<&str>> = steps
            .iter()
            .map(|st| {
                let names = arr(st, "outputs")
                    .iter()
                    .map(|o| o.as_str().unwrap())
                    .collect();
                (s(st, "id"), names)
            })
            .collect();
        for o in arr(j, "outputs") {
            let from = &o["from"];
            prop_assert!(
                step_outputs
                    .get(s(from, "step"))
                    .is_some_and(|names| names.contains(s(from, "output"))),
                "job output {o} does not come from a step output"
            );
        }
        // Job-level fields: only upstream job outputs. Step k: also steps before k.
        let mut scopes: Vec<(Vec<&Value>, BTreeSet<&str>)> = vec![(
            ["env", "environment", "condition", "meta"]
                .iter()
                .map(|k| &j[*k])
                .collect(),
            BTreeSet::new(),
        )];
        let mut earlier = BTreeSet::new();
        for st in steps {
            scopes.push((vec![st], earlier.clone()));
            earlier.insert(s(st, "id"));
        }
        for (roots, earlier_steps) in scopes {
            for v in roots.into_iter().flat_map(values) {
                let kind = v["kind"].as_str().unwrap();
                if kind == "matrix" {
                    prop_assert!(matrix.contains(v["key"].as_str().unwrap()), "matrix {v:?}");
                }
                if kind != "output" {
                    continue;
                }
                let (job, name) = (v["job"].as_str().unwrap(), v["name"].as_str().unwrap());
                match v.get("step").and_then(Value::as_str) {
                    Some(step) => {
                        prop_assert_eq!(job, id, "step output of another job: {:?}", v);
                        prop_assert!(earlier_steps.contains(step), "step {step} is not earlier");
                        prop_assert!(step_outputs[step].contains(name), "undeclared {v:?}");
                    }
                    None => {
                        prop_assert!(ancestors[id].contains(job), "{job} is not upstream of {id}");
                        prop_assert!(job_outputs[job].contains(name), "undeclared {v:?}");
                    }
                }
            }
        }
    }
    Ok(())
}

fn check_field_constraints(doc: &Value) -> Result<(), TestCaseError> {
    prop_assert_eq!(&doc["schemaVersion"], "1.0.0");
    for d in arr(doc, "dialects") {
        let (name, version) = d.as_str().unwrap().split_once("/v").expect("name/vN");
        prop_assert!(is_label(name), "dialect {d}");
        prop_assert!(
            version.starts_with(|c: char| ('1'..='9').contains(&c))
                && version.chars().all(|c| c.is_ascii_digit()),
            "dialect {d}"
        );
    }
    let mut all = Vec::new();
    objects(doc, "", &mut all);
    for (field, m) in all {
        let v = Value::Object(m.clone());
        if field == "meta" {
            prop_assert!(
                m.get("path").is_some_and(Value::is_string),
                "meta without path"
            );
            for l in arr(&v, "labels") {
                prop_assert!(is_label(l.as_str().unwrap()), "label {l}");
            }
            for o in arr(&v, "overrides") {
                prop_assert!(is_json_pointer(s(o, "path")), "pointer {o}");
            }
        }
        if field == "source" {
            let file = s(&v, "file");
            prop_assert!(!file.starts_with('/') && !file.split('/').any(|seg| seg == ".."));
            prop_assert!(!file.contains('\\'), "backslash in {file}");
            prop_assert!(v["line"].as_u64().unwrap() >= 1 && v["column"].as_u64().unwrap() >= 1);
        }
        if let Some(t) = m.get("timeoutMinutes") {
            prop_assert!(t.as_u64().unwrap() >= 1);
        }
        // Display strings that may carry tokens are Values (WP-03 review).
        if field == "concurrency" {
            prop_assert!(
                is_value(&v["group"]),
                "concurrency.group is not a Value: {v}"
            );
        }
        if field == "environment" {
            prop_assert!(is_value(&v["name"]), "environment.name is not a Value: {v}");
        }
        if let Some(runner) = m.get("runner").and_then(Value::as_str) {
            let mut chars = runner.chars();
            prop_assert!(
                chars
                    .next()
                    .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
                    && chars.all(|c| c.is_ascii_lowercase()
                        || c.is_ascii_digit()
                        || matches!(c, '.' | '_' | '-')),
                "runner {runner}"
            );
        }
        if field == "retry" {
            prop_assert!(v["maxAttempts"].as_u64().unwrap() >= 1);
        }
        if m.get("kind").and_then(Value::as_str) == Some("concat") {
            let parts = arr(&v, "parts");
            prop_assert!(parts.len() >= 2, "concat with {} parts", parts.len());
            prop_assert!(parts.iter().all(|p| p["kind"] != "concat"), "nested concat");
        }
        if m.get("kind").and_then(Value::as_str) == Some("dialect") {
            prop_assert!(is_label(s(&v, "dialect")), "dialect name {v}");
            let op = s(&v, "op");
            prop_assert!(
                op.starts_with(|c: char| c.is_ascii_lowercase())
                    && op.chars().all(|c| c.is_ascii_alphanumeric()),
                "op name {op}"
            );
        }
        if field == "matrix" && m.contains_key("key") {
            prop_assert!(!arr(&v, "values").is_empty());
        }
    }
    Ok(())
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn generator_is_deterministic_for_a_seed(seed in any::<u64>()) {
        prop_assert_eq!(
            to_canonical_bytes(&ir_gen::generate(seed)),
            to_canonical_bytes(&ir_gen::generate(seed))
        );
    }

    #[test]
    fn generated_jobs_form_a_dag_of_1_to_40_jobs(doc in ir_gen::assembly()) {
        check_dag(&doc)?;
    }

    #[test]
    fn generated_ids_match_id_pattern_and_are_unique_within_parent(doc in ir_gen::assembly()) {
        check_ids(&doc)?;
    }

    #[test]
    fn generated_ir_is_in_canonical_form(doc in ir_gen::assembly()) {
        check_canonical_form(&doc, "")?;
    }

    /// Schema closure, second half: `serialise(parse(x)) == x`.
    #[test]
    fn canonical_serialisation_is_idempotent(doc in ir_gen::assembly()) {
        let bytes = to_canonical_bytes(&doc);
        let parsed: Value = serde_json::from_slice(&bytes).expect("canonical bytes parse");
        prop_assert_eq!(&parsed, &doc);
        prop_assert_eq!(to_canonical_bytes(&parsed), bytes.clone());
        prop_assert!(!bytes.ends_with(b"\n"));
    }

    #[test]
    fn value_references_resolve_within_their_scope(doc in ir_gen::assembly()) {
        check_references(&doc)?;
    }

    #[test]
    fn generated_ir_respects_field_constraints(doc in ir_gen::assembly()) {
        check_field_constraints(&doc)?;
    }
}

#[test]
fn different_seeds_give_different_documents() {
    let docs: BTreeSet<Vec<u8>> = (0..16)
        .map(|seed| to_canonical_bytes(&ir_gen::generate(seed)))
        .collect();
    assert_eq!(docs.len(), 16);
}

/// What the sampled documents contain, by location: kinds per union (trigger, step,
/// Value, AttrValue, sink) and fields per parent node.
#[derive(Default)]
struct Seen {
    kinds: BTreeSet<(&'static str, String)>,
    fields: BTreeSet<(String, String)>,
    job_counts: BTreeSet<usize>,
    runners: BTreeSet<String>,
    empty: BTreeSet<&'static str>,
}

impl Seen {
    fn node(&mut self, parent: &str, v: &Value) {
        for key in v.as_object().expect("a node is an object").keys() {
            self.fields.insert((parent.to_string(), key.clone()));
        }
    }

    fn kinded(&mut self, union: &'static str, v: &Value) -> String {
        let kind = s(v, "kind").to_string();
        self.kinds.insert((union, kind.clone()));
        self.node(&format!("{union}:{kind}"), v);
        kind
    }

    fn assembly(&mut self, doc: &Value) {
        self.node("assembly", doc);
        for st in arr(doc, "stacks") {
            self.node("stack", st);
            for (field, parent) in [("secrets", "secret"), ("params", "param")] {
                for decl in arr(st, field) {
                    self.node(parent, decl);
                    self.meta(&decl["meta"]);
                }
            }
            self.meta(&st["meta"]);
            for p in arr(st, "pipelines") {
                self.pipeline(p);
            }
        }
    }

    fn pipeline(&mut self, p: &Value) {
        self.node("pipeline", p);
        if let Some(c) = p.get("concurrency") {
            self.node("concurrency", c);
            self.value(&c["group"]);
        }
        self.meta(&p["meta"]);
        for t in arr(p, "triggers") {
            self.node("trigger", t);
            self.kinded("trigger", t);
            self.attrs(t);
            self.meta(&t["meta"]);
        }
        let jobs = arr(p, "jobs");
        self.job_counts.insert(jobs.len());
        for j in jobs {
            self.job(j);
        }
    }

    fn job(&mut self, j: &Value) {
        self.node("job", j);
        self.runners.insert(s(j, "runner").to_string());
        for e in arr(j, "env") {
            self.value(&e["value"]);
        }
        if let Some(env) = j.get("environment") {
            self.value(&env["name"]);
        }
        if let Some(c) = j.get("condition") {
            self.value(c);
        }
        self.meta(&j["meta"]);
        for st in arr(j, "steps") {
            self.node("step", st);
            self.kinded("step", st);
            if let Some(c) = st.get("command") {
                self.value(c);
            }
            for e in arr(st, "env").iter().chain(arr(st, "inputs")) {
                self.value(&e["value"]);
            }
            if let Some(c) = st.get("condition") {
                self.value(c);
            }
            self.attrs(st);
            self.meta(&st["meta"]);
        }
    }

    fn attrs(&mut self, node: &Value) {
        for a in arr(node, "attrs") {
            self.attr(&a["value"]);
        }
    }

    fn attr(&mut self, a: &Value) {
        match self.kinded("attr", a).as_str() {
            "list" => {
                if arr(a, "items").is_empty() {
                    self.empty.insert("list items");
                }
                arr(a, "items").iter().for_each(|i| self.attr(i));
            }
            "map" => {
                if arr(a, "entries").is_empty() {
                    self.empty.insert("map entries");
                }
                arr(a, "entries")
                    .iter()
                    .for_each(|e| self.attr(&e["value"]));
            }
            "value" => self.value(&a["value"]),
            _ => {}
        }
    }

    fn value(&mut self, v: &Value) {
        if self.kinded("value", v) == "concat" {
            arr(v, "parts").iter().for_each(|p| self.value(p));
        }
    }

    fn meta(&mut self, m: &Value) {
        if m.is_null() {
            return;
        }
        self.node("meta", m);
        for sink in arr(m, "sinks") {
            self.kinded("sink", sink);
        }
        for o in arr(m, "overrides") {
            self.attr(&o["value"]);
        }
    }
}

#[test]
fn generator_covers_every_kind_by_location_and_optional_field_by_parent() {
    let mut seen = Seen::default();
    for seed in 0..64 {
        seen.assembly(&ir_gen::generate(seed));
    }
    for (union, kinds) in [
        ("trigger", &TRIGGER_KINDS[..]),
        ("step", &STEP_KINDS[..]),
        ("value", &VALUE_KINDS[..]),
        ("attr", &ATTR_KINDS[..]),
        ("sink", &SINK_KINDS[..]),
    ] {
        for kind in kinds {
            assert!(
                seen.kinds.contains(&(union, kind.to_string())),
                "{union} kind {kind} never generated"
            );
        }
    }
    let optional = [
        ("assembly", "pdkVersion"),
        ("assembly", "dialects"),
        ("stack", "secrets"),
        ("stack", "params"),
        ("stack", "meta"),
        ("secret", "meta"),
        ("param", "meta"),
        ("pipeline", "name"),
        ("pipeline", "concurrency"),
        ("pipeline", "meta"),
        ("concurrency", "cancelInProgress"),
        ("trigger", "meta"),
        ("trigger:push", "branches"),
        ("trigger:push", "paths"),
        ("trigger:pullRequest", "branches"),
        ("trigger:pullRequest", "paths"),
        ("trigger:manual", "params"),
        ("trigger:call", "params"),
        ("trigger:call", "secrets"),
        ("trigger:dialect", "attrs"),
        ("job", "needs"),
        ("job", "env"),
        ("job", "outputs"),
        ("job", "timeoutMinutes"),
        ("job", "retry"),
        ("job", "matrix"),
        ("job", "approval"),
        ("job", "environment"),
        ("job", "condition"),
        ("job", "meta"),
        ("step", "env"),
        ("step", "outputs"),
        ("step", "condition"),
        ("step", "meta"),
        ("step:run", "network"),
        ("step:use", "inputs"),
        ("step:dialect", "attrs"),
        ("meta", "source"),
        ("meta", "labels"),
        ("meta", "sinks"),
        ("meta", "overrides"),
        // An output Value naming an earlier step in its own job (the WP-03 rule), so
        // that rule is not checked vacuously.
        ("value:output", "step"),
    ];
    for (parent, field) in optional {
        assert!(
            seen.fields
                .contains(&(parent.to_string(), field.to_string())),
            "{parent}.{field} never generated"
        );
    }
    assert_eq!(
        seen.empty,
        BTreeSet::from(["list items", "map entries"]),
        "required arrays that may be empty"
    );
    assert!(
        seen.runners.iter().any(|r| r.contains(['.', '_'])),
        "no runner with . or _: {:?}",
        seen.runners
    );
    assert!(
        seen.job_counts.contains(&1),
        "no single-job pipeline: {:?}",
        seen.job_counts
    );
    assert!(
        seen.job_counts.iter().any(|&n| n > 30),
        "no large pipeline: {:?}",
        seen.job_counts
    );
}

#[test]
fn generated_ir_for_fixed_seed_snapshot() {
    let doc = ir_gen::generate(0);
    insta::assert_snapshot!(serde_json::to_string_pretty(&doc).unwrap());
}
