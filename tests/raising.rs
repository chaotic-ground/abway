//! `tests/raising/<version>/<name>.ab` is written for Amber <version>. Each `<name>.<to>.ab` beside
//! it is its raised form for that version; CI also runs both and compares their output.

use std::fs;
use std::path::Path;

use abway::{Version, raise};

#[test]
fn fixtures_raise_to_their_snapshots() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/raising");
    let mut checked = 0;
    for version in fs::read_dir(&root).unwrap() {
        let dir = version.unwrap().path();
        let from: Version = dir.file_name().unwrap().to_str().unwrap().parse().unwrap();
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_str().unwrap();
            let Some((stem, to)) = name
                .strip_suffix(".ab")
                .and_then(|snapshot| snapshot.split_once('.'))
            else {
                continue;
            };
            let source = fs::read_to_string(dir.join(format!("{stem}.ab"))).unwrap();
            let expected = fs::read_to_string(&path).unwrap();
            let actual = raise(&source, from, to.parse().unwrap()).unwrap();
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

fn raise_0_5(source: &str) -> String {
    raise(source, Version::V0_5, Version::V0_6).unwrap()
}

#[test]
fn same_version_is_unchanged() {
    let source = "echo \"hi\"\n";
    assert_eq!(raise(source, Version::V0_6, Version::V0_6).unwrap(), source);
}

#[test]
fn raising_down_is_an_error() {
    let errors = raise("", Version::V0_6, Version::V0_5).unwrap_err();
    assert_eq!(errors[0].line, 0);
}

#[test]
fn std_main_is_reported() {
    let errors = raise(
        "import { input } from \"std/main\"\n",
        Version::V0_3,
        Version::V0_6,
    )
    .unwrap_err();
    assert!(errors[0].message.contains("std/main"));
}

#[test]
fn renamed_imports_keep_aliases() {
    let raised = raise(
        "import { upper as up, lower } from \"std/text\"\necho up(lower(\"A\"))\n",
        Version::V0_3,
        Version::V0_4,
    )
    .unwrap();
    assert_eq!(
        raised,
        "import { uppercase as up, lowercase } from \"std/text\"\necho up(lowercase(\"A\"))\n"
    );
}

#[test]
fn loop_in_is_found_outside_text_only() {
    let raised = raise(
        "echo \"loop x in {\"loop y in\"}\"\nloop x in [1] {\n    echo x\n}\n",
        Version::V0_3,
        Version::V0_4,
    )
    .unwrap();
    assert_eq!(
        raised,
        "echo \"loop x in {\"loop y in\"}\"\nfor x in [1] {\n    echo x\n}\n"
    );
}

#[test]
fn other_imports_and_aliases_are_kept() {
    let raised = raise_0_5(
        "import { env_var_get, bash_version as bv, bold } from \"std/env\"\n\
         import { join } from \"std/text\"\n\
         echo(bv()[0])\n",
    );
    assert!(raised.starts_with(
        "import { env_var_get, bold } from \"std/env\"\nimport { join } from \"std/text\"\n"
    ));
    assert!(raised.ends_with("echo(abway_bash_version()[0])\n"));
}

#[test]
fn unused_removed_imports_add_no_copy() {
    let raised = raise_0_5("import { bash_version } from \"std/env\"\n\necho(1)\n");
    assert_eq!(raised, "echo(1)\n");
}

#[test]
fn local_functions_are_not_replaced() {
    let source = "import * from \"std/env\"\n\
                  fun bash_version(): [Int] {\n    return [5]\n}\n\
                  echo(bash_version()[0])\n";
    assert_eq!(raise_0_5(source), source);
}

#[test]
fn re_exporting_a_removed_function_is_reported() {
    let errors = raise(
        "pub import { bash_version } from \"std/env\"\n",
        Version::V0_5,
        Version::V0_6,
    )
    .unwrap_err();
    assert_eq!(errors[0].line, 1);
    assert!(errors[0].message.contains("re-exporting bash_version"));
}

#[test]
fn handled_builtins_are_left_handled() {
    let source = "trust $ true $\nmv(\"a\", \"b\") failed {\n    echo(\"no\")\n}\n";
    assert_eq!(raise_0_5(source), source);
}
