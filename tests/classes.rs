mod common;

#[test]
fn constructor() {
    let source = r#"
    class Test {
        init() {
            this.test = "Test";
        }

        log() {
            print this.test;
        }
    }

    Test().log();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "Test\n");
}

#[test]
fn methods() {
    let source = r#"
    class Test {
        x() {
            return this.a;
        }

        y() {
            return this.b;
        }

        z() {
            return this.c;
        }

        log() {
            print this.x() + this.y() + this.z();
        }
    }

    var test = Test();
    test.a = "a";
    test.b = "b";
    test.c = "c";

    test.log();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "abc\n");
}

#[test]
fn self_binding() {
    let source = r#"
    class Test {
        get() {
            return Test;
        }

        log() {
            print Test;
        }
    }

    var test = Test().get();
    test().log();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "[Class Test]\n");
}

#[test]
fn superclass() {
    let source = r#"
    class A {
        log() {
            print "A";
        }
    }

    class B < A {
        log() {
            super.log();
            print "B";
        }
    }

    B().log();
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "A\nB\n");

    let source = r#"
    class A {
        init() {
            this.a = "a";
        }
    }

    class B < A {}
    
    class C < B {}

    print C().a;
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "a\n");

    let source = r#"
    class A {
        init() {
            this.a = "a";
        }
    }

    class B < A {
        init() {
            this.b = "b";
        }
    }

    class C < A {
        init() {
            super.init();
            this.c = "c";
        }
    }

    var b = B();
    var c = C();

    print c.a;
    print b.b;
    print c.c;
    "#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);
    common::expect(&output, "a\nb\nc\n");
}
