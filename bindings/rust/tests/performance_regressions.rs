use stride_align as sa;

#[test]
fn cutoffs_match_exact_scores_at_boundaries() -> sa::Result<()> {
    let long = "ACGT".repeat(40);
    let targets = ["", "a", "abc", "ab", "你好😀", "你好😃", &long];
    for query in targets {
        let lev = sa::levenshtein_scores(query, &targets)?;
        let indel = sa::indel_scores(query, &targets)?;
        for cutoff in [0, 1, 2, 63, 64, 65, 300, i64::MAX] {
            let lev_batch = sa::levenshtein_scores_cutoff(query, &targets, cutoff)?;
            let indel_batch = sa::indel_scores_cutoff(query, &targets, cutoff)?;
            for (index, target) in targets.iter().enumerate() {
                let limit = cutoff.saturating_add(1) as f64;
                assert_eq!(lev_batch[index], lev[index].min(limit));
                assert_eq!(indel_batch[index], indel[index].min(limit));
                assert_eq!(
                    sa::levenshtein_score_cutoff(query, target, cutoff)? as f64,
                    lev_batch[index]
                );
                assert_eq!(
                    sa::indel_score_cutoff(query, target, cutoff)? as f64,
                    indel_batch[index]
                );
            }
        }
        let lev = sa::levenshtein_normalized_scores(query, &targets)?;
        let indel = sa::indel_normalized_scores(query, &targets)?;
        for cutoff in [0.0, 0.3, 0.5, 2.0 / 3.0, 0.99, 1.0] {
            let lev_batch = sa::levenshtein_normalized_scores_cutoff(query, &targets, cutoff)?;
            let indel_batch = sa::indel_normalized_scores_cutoff(query, &targets, cutoff)?;
            for (index, target) in targets.iter().enumerate() {
                assert_eq!(
                    lev_batch[index],
                    if lev[index] < cutoff { 0.0 } else { lev[index] }
                );
                assert_eq!(
                    indel_batch[index],
                    if indel[index] < cutoff {
                        0.0
                    } else {
                        indel[index]
                    }
                );
                assert_eq!(
                    sa::levenshtein_normalized_score_cutoff(query, target, cutoff)?,
                    lev_batch[index]
                );
                assert_eq!(
                    sa::indel_normalized_score_cutoff(query, target, cutoff)?,
                    indel_batch[index]
                );
            }
        }
    }
    assert!(sa::levenshtein_score_cutoff("a", "b", -1).is_err());
    assert!(sa::indel_scores_cutoff("a", &["b"], -1).is_err());
    for cutoff in [f64::NAN, f64::INFINITY, -0.01, 1.01] {
        assert!(sa::levenshtein_normalized_score_cutoff("a", "b", cutoff).is_err());
        assert!(sa::indel_normalized_scores_cutoff("a", &["b"], cutoff).is_err());
    }
    Ok(())
}

#[test]
fn matrix_selection_matches_dense_scores_and_stable_ties() -> sa::Result<()> {
    let matrix = sa::SubstitutionMatrix::new(
        "asymmetric",
        "A😀?",
        &[vec![3, -2, -4], vec![1, 2, -3], vec![-4, -3, -1]],
        Some(&sa::MatrixOptions {
            wildcard: '?',
            gap_score: -2,
            ..sa::MatrixOptions::default()
        }),
    )?;
    let queries = ["", "AA", "😀A", "A😀", "Z", "AA"];
    let targets = ["😀A", "AA", "", "Z", "A😀", "AA"];
    let gaps = sa::MatrixGapOptions {
        gap_open_score: -3,
        gap_extend_score: -1,
    };
    for local in [false, true] {
        let dense = matrix.cdist(&queries, &targets, local, Some(&gaps))?;
        let mut expected = Vec::new();
        for (qi, row) in dense.iter().enumerate() {
            for (ti, &score) in row.iter().enumerate() {
                expected.push((score, qi, ti));
            }
        }
        for threshold in [-10.0, 0.0, 2.0, 100.0] {
            let found =
                matrix.cdist_above_threshold(&queries, &targets, local, threshold, Some(&gaps))?;
            assert_eq!(
                found
                    .iter()
                    .map(|m| (m.score, m.query_index, m.target_index))
                    .collect::<Vec<_>>(),
                expected
                    .iter()
                    .copied()
                    .filter(|m| m.0 >= threshold)
                    .collect::<Vec<_>>()
            );
        }
        expected.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        for k in [0, 1, 3, 50] {
            let found = matrix.cdist_top_k(&queries, &targets, local, k, Some(&gaps))?;
            assert_eq!(
                found
                    .iter()
                    .map(|m| (m.score, m.query_index, m.target_index))
                    .collect::<Vec<_>>(),
                expected.iter().copied().take(k).collect::<Vec<_>>()
            );
            for item in &found {
                assert_eq!(item.query, queries[item.query_index]);
                assert_eq!(item.target, targets[item.target_index]);
            }
            let rows = matrix.cdist_top_k_per_query(&queries, &targets, local, k, Some(&gaps))?;
            assert_eq!(rows.len(), queries.len());
            for (qi, row) in rows.iter().enumerate() {
                assert_eq!(row.index, qi);
                assert_eq!(row.query, queries[qi]);
                assert_eq!(
                    row.matches
                        .iter()
                        .map(|m| (m.score, qi, m.index))
                        .collect::<Vec<_>>(),
                    expected
                        .iter()
                        .copied()
                        .filter(|m| m.1 == qi)
                        .take(k)
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    Ok(())
}

#[test]
fn small_selections_do_not_retain_dense_capacity() -> sa::Result<()> {
    let matrix = sa::identity_matrix("tiny", "ACGT", 2, -1, '?', None)?;
    let queries = vec!["A"; 64];
    let targets = vec!["A"; 128];
    let found = matrix.cdist_top_k(&queries, &targets, true, 1, None)?;
    assert_eq!(found.len(), 1);
    assert_eq!((found[0].query_index, found[0].target_index), (0, 0));
    assert!(
        found.capacity() <= 4,
        "retained capacity: {}",
        found.capacity()
    );
    let rows = matrix.cdist_top_k_per_query(&queries, &targets, true, 1, None)?;
    assert!(rows.iter().all(|row| row.matches.capacity() <= 4));

    let empty: [&str; 0] = [];
    assert_eq!(
        matrix.cdist(&queries, &empty, true, None)?,
        vec![Vec::<f64>::new(); queries.len()]
    );
    assert!(matrix.cdist(&empty, &targets, true, None)?.is_empty());
    assert_eq!(
        sa::cdist(&queries, &empty, sa::Scorer::Levenshtein, None)?,
        vec![Vec::<f64>::new(); queries.len()]
    );
    assert!(matrix
        .cdist_top_k(&empty, &targets, true, 1, None)?
        .is_empty());
    assert!(matrix
        .cdist_above_threshold(&queries, &empty, true, 0.0, None)?
        .is_empty());
    Ok(())
}
