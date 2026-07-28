mod common;

#[test]
fn operators() {
    let source = r#"
    print 1 + 1;
    print 1 - 1;
    print 1 * 3;
    print 3 / 1;
    print 3 / 2;
    print 1 == 1;
    print 1 != 1;
    print 3 > 1;
    print 1 >= 1;
    print 1 <= 1;
    print 1 < 3;
    print -1;
    print !false;"#;

    let mut output = Vec::<u8>::new();

    common::run(source, &mut output);

    let expected: String = "2
    0
    3
    3
    1.5
    True
    False
    True
    True
    True
    True
    -1
    True
    "
    .chars()
    .filter(|c| *c != ' ')
    .collect();

    common::expect(&output, &expected);
}
