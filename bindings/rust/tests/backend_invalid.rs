use stride_align as sa;

#[test]
fn invalid_override_is_rejected_before_scoring() {
    std::env::set_var("STRIDE_ALIGN_RUST_BACKEND", "does-not-exist");
    let error = sa::backend().unwrap_err().to_string();
    assert!(error.contains("not packaged and CPU-compatible"), "{error}");
}
