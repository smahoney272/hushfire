//! The pack authors' pattern library quotes real packs. An example that no longer matches the pack it's from would teach
//! something that doesn't work.

use std::fs;
use std::path::Path;

/// An example without the spaces, line breaks and closing commas that formatting changes.
fn bare(yaml: &str) -> String {
    let bare: String = yaml.split_whitespace().collect();
    bare.replace(",}", "}").replace(",]", "]")
}

#[test]
fn every_example_is_in_the_pack_it_says_its_from() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let page = fs::read_to_string(root.join("docs/pack-authors/patterns.md"))
        .unwrap()
        .replace("\r\n", "\n");
    // Each marked example: the file it says it's from, and its words.
    let examples: Vec<(&str, &str)> = page
        .split("<!-- from: ")
        .skip(1)
        .map(|rest| {
            let (from, rest) = rest.split_once(" -->").unwrap();
            let (_, rest) = rest.split_once("```yaml\n").unwrap();
            (from, rest.split_once("```").unwrap().0)
        })
        .collect();
    assert_eq!(
        examples.len(),
        page.matches("```yaml").count(),
        "each example says where it's from"
    );
    assert!(examples.len() > 10);
    for (from, example) in examples {
        let pack = fs::read_to_string(root.join(from)).unwrap();
        assert!(
            bare(&pack).contains(&bare(example)),
            "this isn't in {from}:\n{example}"
        );
    }
}
