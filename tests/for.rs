mod common;

#[test]
fn for_stmt() {
    let source = r#"
    for (var i = 0; i < 3; i = i + 1) print i;
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "0\n1\n2\n");

    let source = r#"
    var i = 0;
    for (; i < 3; i = i + 1) print i;
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "0\n1\n2\n");

    let source = r#"
    var i = 0;
    fun test() {
        for (; ; i = i + 1) {
            print i;
            if (i >= 2) return;
        }
    }

    print test();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "0\n1\n2\nNil\n");

    let source = r#"
    for (var i = 0; i < 3; ) {
        print i;
        i = i + 1;
    }
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "0\n1\n2\n");
}
