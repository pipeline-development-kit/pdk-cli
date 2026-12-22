//! Canonical JSON (RFC 8785, the JSON Canonicalization Scheme) as test support.
//!
//! This is what tests compare and snapshot. The production serialiser for IR lives in
//! `pdk-ir`; this module only turns a `serde_json::Value` into JCS bytes.

use serde_json::Value;

/// The JCS bytes of `value`: keys sorted by UTF-16 code units, ES6 number formatting,
/// minimal string escaping, no insignificant whitespace and no trailing newline.
pub fn to_canonical_bytes(value: &Value) -> Vec<u8> {
    // Serialising an in-memory `Value` cannot fail: its keys are strings and its
    // numbers are finite.
    serde_json_canonicalizer::to_vec(value).expect("a serde_json::Value serialises")
}

/// [`to_canonical_bytes`] as a `String`.
pub fn to_canonical_string(value: &Value) -> String {
    String::from_utf8(to_canonical_bytes(value)).expect("JCS output is UTF-8")
}
