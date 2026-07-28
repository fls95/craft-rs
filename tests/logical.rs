mod common;

#[test]
fn logical() {
    let source = r#"
    print "hello" or 3;
    print nil or " ";
    print true and "world";
    print false or "!";
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "hello\n \nworld\n!\n");
}
