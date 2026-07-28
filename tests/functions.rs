mod common;

#[test]
fn params_args() {
    let source = r#"
    fun add(a, b) {
        return a + b;
    }

    print add(1, 2);
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "3\n");
}

#[test]
fn envs_and_shadowing() {
    let source = r#"
    var a = 1;
    var n = true;

    fun showA() {
        print a;

        var a = 2;
        print a;

        if (n) {
            n = false;
            showA();
       }
    }

    showA();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "1\n2\n1\n2\n");
}

#[test]
fn early_return() {
    let source = r#"
    fun test() {
        if (true) return;

        return "should not return";
    }

    print test();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "Nil\n");
}
