mod common;

#[test]
fn if_else() {
    let source = r#"
    if (true) print "if";
    else print "else";"#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "if\n");

    let source = r#"
    if (false) {}
    else print "else";"#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "else\n");

    let source = r#"
    if (nil) {}
    else print "else";"#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "else\n");
}
