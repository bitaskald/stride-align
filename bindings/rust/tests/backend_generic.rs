use stride_align as sa;

#[test]
fn generic_override_loads_only_generic() -> sa::Result<()> {
    std::env::set_var("STRIDE_ALIGN_RUST_BACKEND", "generic");
    assert_eq!(sa::backend()?, sa::BackendKind::Generic);
    assert_eq!(sa::levenshtein_score("kitten", "sitting")?, 3);
    Ok(())
}
