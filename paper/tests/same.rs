//! The same page is the same PDF.
#[test]
fn twice() {
    let page = "# A page\n\nSome *writing*, a [link](https://example.com) and `code`.\n\n- [x] one\n- [ ] two\n\n```\nlet x = 1;\n```\n";
    let first = infinity_paper::pdf(page, "A page");
    assert!(first.starts_with(b"%PDF-1.7"));
    assert_eq!(first, infinity_paper::pdf(page, "A page"));
}
