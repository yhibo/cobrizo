//! Protect the source-to-test index from stale or missing links.
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

fn rows<'a>(index: &'a Value, key: &str) -> &'a [Value] {
    index[key].as_array().unwrap()
}
fn ids<'a>(index: &'a Value, key: &str) -> BTreeSet<&'a str> {
    let items = rows(index, key);
    let names = items
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect::<BTreeSet<_>>();
    assert_eq!(names.len(), items.len(), "duplicate {key} IDs");
    names
}
fn source(name: &str) -> String {
    let file = Path::new(name);
    assert!(
        file.components()
            .all(|p| matches!(p, std::path::Component::Normal(_)))
    );
    fs::read_to_string(file).unwrap()
}
fn check_test(item: &Value) {
    let file = item["test_file"]
        .as_str()
        .or_else(|| item["file"].as_str())
        .unwrap();
    let test = item["test"].as_str().unwrap();
    assert!(file.starts_with("tests/") || file.starts_with("src/"));
    assert!(
        source(file).contains(&format!("fn {test}(")),
        "{file} is missing {test}"
    );
}
fn check_method(row: &Value) {
    let path = row["rust"].as_str().unwrap();
    let module = path.split("::").next().unwrap();
    let method = path.rsplit("::").next().unwrap();
    let api = source(&format!("src/{module}.rs"));
    if method == "search_all" {
        assert!(api.contains("crate::pagination::cursor!"));
        assert!(source("src/pagination.rs").contains("pub fn search_all("));
    } else {
        assert!(api.contains(&format!("fn {method}(")), "missing {path}");
    }
    check_test(row);
}
#[test]
fn go_methods_and_case_inventory() {
    let go: Value = serde_json::from_str(include_str!("../docs/go.json")).unwrap();
    assert_eq!(
        go["metadata"]["commit"],
        "a6faa108d825a51cbf18c7bfef6350cbc32d92fb"
    );
    assert_eq!(ids(&go, "operations").len(), 81);
    assert_eq!(ids(&go, "tests").len(), 132 + 22);
    assert_eq!(ids(&go, "types").len(), 430);
    let mut routes = BTreeSet::new();
    let mut packages = BTreeSet::new();
    let table = include_str!("../docs/coverage.md");
    for row in rows(&go, "operations") {
        check_method(row);
        let method = row["method"].as_str().unwrap();
        let path = row["path"].as_str().unwrap();
        if method != "LOCAL" {
            routes.insert((method, path));
        }
        packages.insert(row["id"].as_str().unwrap().split_once('.').unwrap().0);
        assert!(table.contains(&format!("`{method} {path}`")));
        assert!(table.contains(row["test"].as_str().unwrap()));
    }
    assert_eq!((routes.len(), packages.len()), (69, 19));
    let mut external = 0;
    let mut go_only = 0;
    for case in rows(&go, "tests") {
        match case["mapping"].as_str().unwrap() {
            "external" => {
                assert_eq!(case["scope"], "integration");
                external += 1;
            }
            "go-specific" => go_only += 1,
            _ => check_test(case),
        }
    }
    assert_eq!((external, go_only), (22, 3));
}

#[test]
fn supplemental_case_ids_match_the_published_package() {
    let node: Value = serde_json::from_str(include_str!("../docs/node-coverage.json")).unwrap();
    let package: Value = serde_json::from_str(include_str!("../docs/upstream.json")).unwrap();
    for key in ["operations", "tests"] {
        assert_eq!(ids(&node, key), ids(&package, key));
    }
    for key in ["exports", "typeExports"] {
        let exports = rows(&package, key)
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(ids(&node, key), exports);
    }
    for row in rows(&node, "operations") {
        check_method(row);
    }
    for case in rows(&node, "tests")
        .iter()
        .chain(rows(&node, "additionalRegressions"))
    {
        check_test(case);
    }
    assert_eq!(
        rows(&node, "tests")
            .iter()
            .filter(|t| t["status"] == "external-unrun")
            .count(),
        59
    );
}
