mod common;

#[test]
fn var() {
    let source = r#"
    var test = "a";
    print test;

    print test = "b";
    print test;

    test = 3;
    print test;
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "a\nb\nb\n3\n");
}
