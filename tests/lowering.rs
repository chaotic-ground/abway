use retrossil::{Target, lower};

#[test]
fn syntax_errors_are_reported() {
    let errors = lower("let = \n", Target::V0_5).unwrap_err();
    assert_eq!(errors[0].message, "syntax error");
}

#[test]
fn files_without_new_syntax_come_back_unchanged() {
    let source = "echo(\"hello\")\n";
    assert_eq!(lower(source, Target::V0_5).unwrap(), source);
}
