//! RFC 8785 (JCS) test vectors pinning the canonical JSON helper.

use pdk_testkit::canonical::{to_canonical_bytes, to_canonical_string};
use serde_json::Value;

fn canon(text: &str) -> String {
    let value: Value = serde_json::from_str(text).expect("valid JSON");
    to_canonical_string(&value)
}

/// RFC 8785 section 3.2.3: keys sort by UTF-16 code units, so U+1F600 (surrogates
/// D83D DE00) sorts before U+FB33 although its code point is larger.
#[test]
fn jcs_sorts_keys_by_utf16_code_units() {
    let input = r#"{
        "\u20ac": "Euro Sign",
        "\r": "Carriage Return",
        "\ufb33": "Hebrew Letter Dalet With Dagesh",
        "1": "One",
        "\ud83d\ude00": "Emoji: Grinning Face",
        "\u0080": "Control",
        "\u00f6": "Latin Small Letter O With Diaeresis"
    }"#;
    let expected = concat!(
        "{\"\\r\":\"Carriage Return\",",
        "\"1\":\"One\",",
        "\"\u{80}\":\"Control\",",
        "\"\u{f6}\":\"Latin Small Letter O With Diaeresis\",",
        "\"\u{20ac}\":\"Euro Sign\",",
        "\"\u{1f600}\":\"Emoji: Grinning Face\",",
        "\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}"
    );
    assert_eq!(canon(input), expected);
}

/// RFC 8785 section 3.2.4, the complete example.
#[test]
fn jcs_rfc8785_example_document() {
    let input = r#"{
        "numbers": [333333333.33333329, 1E30, 4.50, 2e-3, 0.000000000000000000000000001],
        "string": "\u20ac$\u000F\u000aA'\u0042\u0022\u005c\\\"\/",
        "literals": [null, true, false]
    }"#;
    let expected = concat!(
        "{\"literals\":[null,true,false],",
        "\"numbers\":[333333333.3333333,1e+30,4.5,0.002,1e-27],",
        "\"string\":\"\u{20ac}$\\u000f\\nA'B\\\"\\\\\\\\\\\"/\"}"
    );
    assert_eq!(canon(input), expected);
}

/// ES6 number serialisation (RFC 8785 section 3.2.2.3 and appendix B).
#[test]
fn jcs_formats_numbers_per_es6() {
    for (input, expected) in [
        ("0", "0"),
        ("-0.0", "0"),
        ("1", "1"),
        ("-1", "-1"),
        ("1.0", "1"),
        ("9007199254740991", "9007199254740991"),
        ("1e21", "1e+21"),
        ("1e20", "100000000000000000000"),
        ("1e-6", "0.000001"),
        ("1e-7", "1e-7"),
        ("0.1", "0.1"),
        ("-5e-324", "-5e-324"),
        ("1.7976931348623157e308", "1.7976931348623157e+308"),
        ("295147905179352830000", "295147905179352830000"),
    ] {
        assert_eq!(
            canon(&format!("[{input}]")),
            format!("[{expected}]"),
            "{input}"
        );
    }
}

/// RFC 8785 section 3.2.2.2: only `"`, `\` and control characters are escaped, with
/// the short forms where JSON has them and lower-case `\u00xx` otherwise.
#[test]
fn jcs_escapes_strings_minimally() {
    assert_eq!(
        canon(r#"["\u0000\u0008\t\n\u000c\r\u001f \"\\/\u007f\u00e9"]"#),
        "[\"\\u0000\\b\\t\\n\\f\\r\\u001f \\\"\\\\/\u{7f}\u{e9}\"]"
    );
}

#[test]
fn jcs_output_has_no_whitespace_or_trailing_newline() {
    let value: Value = serde_json::from_str("{ \"a\" : [ 1 , { \"b\" : 2 } ] }\n").unwrap();
    let bytes = to_canonical_bytes(&value);
    assert_eq!(bytes, b"{\"a\":[1,{\"b\":2}]}");
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        to_canonical_string(&value)
    );
}
