//! Test support for pdk (spec, "Testing strategy").
//!
//! - [`canonical`]: canonical JSON bytes (RFC 8785, JCS) for comparisons and snapshots.
//! - [`tree`] and [`assert_canonical_json_snapshot!`]: golden helpers.
//! - [`conformance`]: discovers conformance case directories and runs a target on each.
//! - [`ir_gen`]: proptest strategies for random, valid IR documents.

pub mod canonical;
pub mod conformance;
pub mod ir_gen;
pub mod tree;

#[doc(hidden)]
pub use insta;

pub use tree::FileTree;

/// Snapshots a `serde_json::Value` as its canonical (JCS) text with insta.
///
/// Takes the same optional leading snapshot name as `insta::assert_snapshot!`.
#[macro_export]
macro_rules! assert_canonical_json_snapshot {
    ($value:expr $(,)?) => {
        $crate::insta::assert_snapshot!(
            ::core::option::Option::<::std::string::String>::None,
            $crate::canonical::to_canonical_string(&$value),
            ::core::stringify!($value)
        )
    };
    ($name:expr, $value:expr $(,)?) => {
        $crate::insta::assert_snapshot!(
            $name,
            $crate::canonical::to_canonical_string(&$value),
            ::core::stringify!($value)
        )
    };
}
