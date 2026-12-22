//! `tests/lowering/<version>/<name>.ab` is written for Amber <version>. Each `<name>.<target>.ab`
//! beside it is its lowered form for that target; CI also runs both and compares their output.

use std::fs;
use std::path::Path;

use abway::{Version, lower};

#[test]
fn fixtures_lower_to_their_snapshots() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/lowering");
    let mut checked = 0;
    for version in fs::read_dir(&root).unwrap() {
        let dir = version.unwrap().path();
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            let Some((stem, target)) = name
                .strip_suffix(".ab")
                .and_then(|snapshot| snapshot.split_once('.'))
            else {
                continue;
            };
            let target: Version = target.parse().unwrap();
            let source = fs::read_to_string(dir.join(format!("{stem}.ab"))).unwrap();
            let expected = fs::read_to_string(&path).unwrap();
            let actual = lower(&source, target).unwrap();
            assert_eq!(
                actual,
                expected,
                "{} differs from its snapshot",
                path.display()
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no fixtures found");
}

#[test]
fn union_types_are_reported_not_passed_through() {
    let errors = lower(
        "fun show(v: Int | Text) {\n    echo(\"{v}\")\n}\n",
        Version::V0_5,
    )
    .unwrap_err();
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].line, 1);
    assert!(errors[0].message.contains("union type"));
}

#[test]
fn public_destructuring_is_reported() {
    let errors = lower("pub const [a, b] = [\"x\", \"y\"]\n", Version::V0_5).unwrap_err();
    assert!(errors[0].message.contains("public variable"));
}

#[test]
fn syntax_errors_are_reported() {
    let errors = lower("let = \n", Version::V0_5).unwrap_err();
    assert_eq!(errors[0].message, "syntax error");
}

#[test]
fn bare_status_is_left_alone() {
    let source = "$ false $ failed {\n    echo(\"{status}\")\n}\n";
    assert_eq!(lower(source, Version::V0_5).unwrap(), source);
}
