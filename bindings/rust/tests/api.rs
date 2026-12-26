use stride_align as sa;

fn close(left: f64, right: f64) {
    assert!((left - right).abs() <= 1e-12, "{left} != {right}");
}

#[test]
fn version_backend_and_scalar_catalog() -> sa::Result<()> {
    assert_eq!(sa::version(), "0.6.1");
    assert_eq!(sa::BackendKind::Swar.as_str(), "swar");
    assert_eq!(sa::BackendKind::Avx10_256.as_str(), "avx10_256");
    assert_eq!(sa::BackendKind::Avx10_512.as_str(), "avx10_512");
    let backend = sa::backend()?;
    assert!(sa::stride_available_backends()?.contains(&backend));
    assert_eq!(
        sa::stride_available_backends()?.last(),
        Some(&sa::BackendKind::Generic)
    );
    let extraction_prefix = format!(
        "stride-align-rust-{}-{}-",
        sa::version(),
        std::process::id()
    );
    assert!(std::fs::read_dir(std::env::temp_dir())?
        .filter_map(std::result::Result::ok)
        .all(|entry| !entry
            .file_name()
            .to_string_lossy()
            .starts_with(&extraction_prefix)));

    assert_eq!(sa::levenshtein_score("kitten", "sitting")?, 3);
    close(
        sa::levenshtein_normalized_score("foobar", "foobaz")?,
        5.0 / 6.0,
    );
    assert_eq!(sa::damerau_levenshtein_score("abcd", "acbd")?, 1);
    assert_eq!(sa::true_damerau_levenshtein_score("CA", "ABC")?, 2);
    assert_eq!(sa::indel_score("lewenstein", "levenshtein")?, 3);
    assert_eq!(sa::hamming_score("karolin", "kathrin")?, 3);
    close(sa::jaro_similarity("MARTHA", "MARHTA")?, 0.9444444444444445);
    close(
        sa::jaro_winkler_similarity("MARTHA", "MARHTA", None)?,
        0.9611111111111111,
    );
    assert_eq!(sa::smith_waterman_score("ACCGT", "CCG", None)?, 6);
    assert_eq!(sa::needleman_wunsch_score("ACGT", "ACCT", None)?, 5);
    assert_eq!(sa::levenshtein_score("你好世界", "你好世间")?, 1);
    assert_eq!(sa::levenshtein_score("a\0b", "a\0c")?, 1);
    Ok(())
}

#[test]
fn batch_ranking_and_cdist() -> sa::Result<()> {
    let targets = ["sitting", "kitten", "bitten", "mittens"];
    assert_eq!(
        sa::levenshtein_scores("kitten", &targets)?,
        [3.0, 0.0, 1.0, 2.0]
    );
    let top = sa::levenshtein_top_k("kitten", &targets, 2)?;
    assert_eq!(
        top.iter().map(|value| value.index).collect::<Vec<_>>(),
        [1, 2]
    );
    assert_eq!(
        sa::levenshtein_best("kitten", &targets)?.unwrap().target,
        "kitten"
    );

    let queries = ["cat", "dog"];
    let dictionary = ["cat", "cot", "dog"];
    assert_eq!(
        sa::cdist(&queries, &dictionary, sa::Scorer::Levenshtein, None)?,
        [vec![0.0, 1.0, 3.0], vec![3.0, 2.0, 0.0]]
    );
    let filtered = sa::cdist_above_threshold(
        &queries[..1],
        &dictionary,
        sa::Scorer::LevenshteinNormalized,
        0.6,
        None,
    )?;
    assert_eq!(
        filtered
            .iter()
            .map(|value| value.target_index)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    let per_query = sa::cdist_top_k_per_query(
        &queries,
        &dictionary,
        sa::Scorer::LevenshteinNormalized,
        2,
        None,
    )?;
    assert_eq!(per_query[0].matches[0].index, 0);
    assert_eq!(per_query[1].matches[0].index, 2);
    Ok(())
}

#[test]
fn extended_algorithms_and_alignment() -> sa::Result<()> {
    assert_eq!(sa::lcs_length("ABCBDAB", "BDCABA")?, 4);
    assert_eq!(sa::lcs_substring("xabxac", "abcabxabcd")?, "abxa");
    assert_eq!(sa::jaccard("night", "night", 2)?, 1.0);
    assert_eq!(sa::partial_ratio("this is a test", "this is a test!")?, 1.0);
    assert_eq!(
        sa::token_sort_ratio("fuzzy wuzzy was a bear", "wuzzy fuzzy was a bear")?,
        1.0
    );
    assert_eq!(sa::WRatio("", "")?, 1.0);
    let monge = sa::monge_elkan("jane doe", "jane roe", "jaro", false)?;
    assert!(monge > 0.0 && monge <= 1.0);

    let path = sa::needleman_wunsch_path("ACGT", "ACCT", None)?;
    assert_eq!(path.path.score, 5);
    assert_eq!(path.path.operations, "==X=");
    assert_eq!(path.path.cigar, "2=1X1=");
    assert_eq!(path.aligned_query, "ACGT");
    assert_eq!(path.aligned_target, "ACCT");
    Ok(())
}

#[test]
fn matrices_keyboard_phonetics_and_dtw() -> sa::Result<()> {
    let matrices = sa::available_matrices()?;
    assert!(matrices.iter().any(|name| name == "blosum62"));
    let blosum = sa::blosum62()?;
    assert_eq!(blosum.smith_waterman_score("HE", "HE", None)?, 13);
    assert_eq!(blosum.score("HE", "HH", None)?, 8);
    assert!(blosum.score_step_limit(None)? > 0);

    let keyboard = sa::keyboard_from_confusion_counts(
        &[
            sa::ConfusionCount {
                typed: 'a',
                intended: 'b',
                count: 8.0,
            },
            sa::ConfusionCount {
                typed: 'a',
                intended: 'a',
                count: 2.0,
            },
        ],
        Some(&sa::KeyboardOptions {
            name: "tiny".into(),
            alphabet: "ab?".into(),
            wildcard: '?',
            ..sa::KeyboardOptions::default()
        }),
    )?;
    assert_eq!(keyboard.values.len(), 9);

    assert_eq!(sa::soundex("Ashcraft")?, "A261");
    assert!(sa::soundex_equal("Robert", "Rupert")?);
    assert_eq!(
        sa::metaphone("Thompson", sa::MetaphoneVariant::Philips)?,
        "0MPSN"
    );
    let double = sa::double_metaphone("Smith", 64, sa::DoubleMetaphoneVariant::Commons)?;
    assert_eq!(
        (double.primary.as_str(), double.alternate.as_str()),
        ("SM0", "XMT")
    );
    assert!(!sa::beider_morse("Schneider", sa::BmpmRuleType::Approx, true, 20)?.is_empty());
    assert_eq!(sa::dtw(&[1.0, 2.0, 3.0], &[2.0, 2.0, 4.0], None)?, 2.0);
    Ok(())
}
