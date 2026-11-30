//! Document-level tests of `xacro:eval-comments`.

use super::{error, expand, written};
use crate::ExpandError;

/// `body` inside a root element that declares the xacro namespace and the
/// property `p` with the value `1`.
fn doc(body: &str) -> String {
    format!(
        r#"<a xmlns:xacro="http://www.ros.org/wiki/xacro"><xacro:property name="p" value="1"/>{body}</a>"#
    )
}

#[test]
fn evaluated_comment_containing_a_double_hyphen_is_an_error() {
    assert_eq!(
        error(&doc("<!--xacro:eval-comments--><!-- ${'a-' + '-b'} -->")),
        ExpandError::InvalidComment {
            text: " a--b ".into()
        }
    );
}

#[test]
fn evaluated_comment_ending_with_a_hyphen_is_an_error() {
    assert_eq!(
        error(&doc("<!--xacro:eval-comments--><!-- ${p}${'-'}-->")),
        ExpandError::InvalidComment { text: " 1-".into() }
    );
}

#[test]
fn enabled_comments_are_evaluated_and_the_enabler_dropped() {
    assert_eq!(
        expand(&doc(
            "<!--xacro:eval-comments--><!-- ${p} -->\n<!-- ${p+1} -->"
        )),
        written("<a>\n  <!-- 1 -->\n  <!-- 2 -->\n</a>\n")
    );
}

#[test]
fn comments_outside_an_enabled_region_are_kept_verbatim() {
    assert_eq!(
        expand(&doc(
            "<!-- ${undefined} --><!--xacro:eval-comments:off--><!-- ${undefined} -->"
        )),
        written("<a>\n  <!-- ${undefined} -->\n  <!-- ${undefined} -->\n</a>\n")
    );
}

#[test]
fn text_that_is_not_blank_disables_evaluation() {
    assert_eq!(
        expand(&doc(
            "<!--xacro:eval-comments-->${''} x <!-- ${undefined} -->"
        )),
        written("<a>\n   x \n  <!-- ${undefined} -->\n</a>\n")
    );
}

#[test]
fn text_evaluating_to_blank_keeps_evaluation_on() {
    assert_eq!(
        expand(&doc("<!--xacro:eval-comments-->${' '}<!-- ${p} -->")),
        written("<a>\n  <!-- 1 -->\n</a>\n")
    );
}

#[test]
fn a_xacro_element_disables_evaluation() {
    assert_eq!(
        expand(&doc(
            r#"<!--xacro:eval-comments--><xacro:property name="q" value="2"/><!-- ${undefined} -->"#
        )),
        written("<a>\n  <!-- ${undefined} -->\n</a>\n")
    );
}

#[test]
fn a_nested_element_starts_with_evaluation_off() {
    assert_eq!(
        expand(&doc(
            "<!--xacro:eval-comments--><b><!-- ${undefined} --></b><!-- ${undefined} -->"
        )),
        written("<a>\n  <b>\n    <!-- ${undefined} -->\n  </b>\n  <!-- ${undefined} -->\n</a>\n")
    );
}

#[test]
fn evaluation_enabled_inside_an_element_ends_with_it() {
    assert_eq!(
        expand(&doc(
            "<b><!--xacro:eval-comments--><!-- ${p} --></b>\n<!-- ${undefined} -->"
        )),
        written("<a>\n  <b>\n    <!-- 1 -->\n  </b>\n  <!-- ${undefined} -->\n</a>\n")
    );
}
