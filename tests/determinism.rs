//! Output depends only on the document and the options' contents: not on
//! the order options were inserted in, and not on the thread or run.

use std::{path::PathBuf, thread};
use xacro::{Expansion, XacroOptions, process_file, process_str};

const SOURCE: &str = r#"<robot z="$(arg z)" a="$(arg a)" m="$(find m)">
  <link b="$(find b)" y="$(arg y)" c="3" x="1"/>
</robot>"#;

/// Options with the args `a`, `y`, `z`, `unused` and the packages `b`, `m`,
/// inserted in the order `order` lists their indices.
fn options(order: [usize; 6]) -> XacroOptions {
    let mut options = XacroOptions::without_environment();
    for i in order {
        match i {
            0 => options.insert_arg("a", "1"),
            1 => options.insert_arg("y", "2"),
            2 => options.insert_arg("z", "3"),
            3 => options.insert_arg("unused", "4"),
            4 => options.insert_package("b", "/opt/b").unwrap(),
            _ => options.insert_package("m", "/opt/m").unwrap(),
        }
    }
    options
}

fn expand(options: &XacroOptions) -> Expansion {
    process_str(SOURCE, "/", options).unwrap()
}

#[test]
fn insertion_order_of_options_does_not_change_the_result() {
    let forward = expand(&options([0, 1, 2, 3, 4, 5]));
    let backward = expand(&options([5, 4, 3, 2, 1, 0]));
    let mixed = expand(&options([3, 5, 0, 4, 2, 1]));
    assert_eq!(forward.xml(), backward.xml());
    assert_eq!(forward.xml(), mixed.xml());
    assert_eq!(forward, backward);
    assert_eq!(forward, mixed);
}

#[test]
fn the_same_expansion_on_two_threads_is_identical() {
    let run = || thread::spawn(|| expand(&options([0, 1, 2, 3, 4, 5])));
    let (first, second) = (run(), run());
    assert_eq!(first.join().unwrap(), second.join().unwrap());
}

#[test]
fn insertion_order_of_the_environment_does_not_change_the_result() {
    let source = r#"<robot a="$(env A)" b="$(optenv B)" c="$(optenv C none)"/>"#;
    let expand = |vars: &[(&str, &str)]| {
        process_str(
            source,
            "/",
            &XacroOptions::with_environment(vars.iter().copied()),
        )
        .unwrap()
    };
    let forward = expand(&[("C", "3"), ("A", "1"), ("B", "2")]);
    let backward = expand(&[("B", "2"), ("A", "1"), ("C", "3")]);
    assert_eq!(forward, backward);
    assert_eq!(
        forward.xml(),
        "<?xml version=\"1.0\" ?>\n<robot a=\"1\" b=\"2\" c=\"3\"/>\n"
    );
    let later_wins = expand(&[("A", "0"), ("C", "3"), ("A", "1"), ("B", "2")]);
    assert_eq!(later_wins, forward);
    let reordered = expand(&[("A", "1"), ("C", "3"), ("A", "0"), ("B", "2")]);
    assert_eq!(
        reordered.xml(),
        "<?xml version=\"1.0\" ?>\n<robot a=\"0\" b=\"2\" c=\"3\"/>\n"
    );
}

/// The expansion of the vendored PR2 description, which includes files
/// through `$(find xacro)`.
fn pr2() -> Expansion {
    let package = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/ros_xacro");
    let mut options = XacroOptions::without_environment();
    options.insert_package("xacro", &package).unwrap();
    process_file(package.join("test/robots/pr2/pr2.urdf.xacro"), &options).unwrap()
}

#[test]
fn repeated_expansions_of_a_description_with_includes_are_identical() {
    let first = pr2();
    for _ in 0..2 {
        let again = pr2();
        assert_eq!(again.xml(), first.xml());
        assert_eq!(again, first);
    }
    let threads = [thread::spawn(pr2), thread::spawn(pr2)];
    for handle in threads {
        let expansion = handle.join().unwrap();
        assert_eq!(expansion.xml(), first.xml());
        assert_eq!(expansion, first);
    }
}
