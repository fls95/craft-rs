mod common;

#[test]
fn while_stmt() {
    let source = r#"
    var condition = 3;
    
    while (condition > 0) {
        print condition;
        condition = condition - 1;
    }"#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);

    let expected = "3\n2\n1\n";

    common::expect(&output, expected);
}
