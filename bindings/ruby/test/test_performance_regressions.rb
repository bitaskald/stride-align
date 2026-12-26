# frozen_string_literal: true

require "minitest/autorun"
require "stride_align"

class PerformanceRegressionsTest < Minitest::Test
  SA = StrideAlign

  def test_batches_match_scalar_results_for_every_scorer
    names = %i[
      levenshtein_score levenshtein_normalized_score
      damerau_levenshtein_score damerau_levenshtein_normalized_score
      hamming_score hamming_normalized_score jaro_similarity jaro_winkler_similarity
      indel_score indel_normalized_score
      true_damerau_levenshtein_score true_damerau_levenshtein_normalized_score
      smith_waterman_score smith_waterman_normalized_score
      needleman_wunsch_score needleman_wunsch_normalized_score
    ]
    queries = ["", "abc", "你好😀", nil]
    choices = ["", "abc", "acb", "axc", "你好😃", "你好😀", nil]
    names.each_with_index do |name, id|
      queries.each do |query|
        targets = [4, 5].include?(id) && query ?
          choices.select { |t| t.nil? || t.length == query.length } : choices
        expected = targets.map { |target| SA.public_send(name, query, target) }
        actual = SA.cdist([query], targets, scorer: id, cpu_count: 1).first
        assert_equal expected, actual, name.to_s
        higher = ![0, 2, 4, 8, 10].include?(id)
        ordered = expected.each_index.reject { |i| expected[i].nil? }
                          .sort_by { |i| [higher ? -expected[i] : expected[i], i] }
        [0, 1, 3, 20].each do |k|
          result = SA.extract(query, targets, id, k: k)
          assert_equal ordered.first(k), result.map { |m| m[:index] }, name.to_s
        end
      end
    end
    # Transcoding happens once per input, before the native call.
    assert_equal [0, 1], SA.levenshtein_scores("café", ["café".encode("ISO-8859-1"), "cafe"])
    assert_equal [0, nil], SA.levenshtein_scores("a\0b", ["a\0b", nil])
  end

  def test_cutoffs_preserve_empty_unicode_and_boundary_results
    targets = ["", "a", "abc", "ab", "你好😀", "你好😃", "ACGT" * 40, nil]
    targets.each do |query|
      [0, 1, 2, 63, 64, 65, 300, 2**63, 2**100].each do |cutoff|
        %i[levenshtein indel].each do |name|
          expected = targets.map do |target|
            full = SA.public_send("#{name}_score", query, target)
            full.nil? ? nil : [full, cutoff + 1].min
          end
          assert_equal expected, SA.public_send("#{name}_scores", query, targets, score_cutoff: cutoff)
          targets.each_with_index do |target, i|
            assert_equal [expected[i]], [SA.public_send("#{name}_score", query, target, score_cutoff: cutoff)]
          end
        end
        normalized = targets.map do |target|
          next nil if query.nil? || target.nil?
          length = [query.length, target.length].max
          distance = [SA.levenshtein_score(query, target), cutoff + 1].min
          length.zero? ? 1.0 : 1.0 - distance.to_f / length
        end
        assert_equal normalized, SA.levenshtein_normalized_scores(query, targets, score_cutoff: cutoff)
      end
      [0.0, 0.5, 2.0 / 3.0, 1.0].each do |cutoff|
        expected = SA.indel_normalized_scores(query, targets).map do |score|
          score.nil? ? nil : (score < cutoff ? 0.0 : score)
        end
        assert_equal expected, SA.indel_normalized_scores(query, targets, score_cutoff: cutoff)
      end
    end
    assert_raises(ArgumentError) { SA.levenshtein_scores("a", [], score_cutoff: -1) }
    assert_raises(ArgumentError) { SA.indel_normalized_scores("a", [], score_cutoff: Float::NAN) }
  end

  def test_matrix_scores_match_tracebacks_with_affine_gaps_and_wildcards
    matrix = SA::SubstitutionMatrix.new(
      name: "asymmetric", alphabet: "A😀?", wildcard: "?",
      matrix: [[3, -2, -4], [1, 2, -3], [-4, -3, -1]]
    )
    sequences = ["", "AA", "A😀", "😀A", "ZA", "A😀😀😀A"]
    %i[smith_waterman needleman_wunsch].each do |name|
      [-1, -3].each do |open|
        options = { matrix: matrix, gap_open_score: open, gap_extend_score: -1 }
        sequences.each do |query|
          scores = sequences.map { |target| SA.public_send("#{name}_path", query, target, **options).score }
          assert_equal scores, SA.public_send("#{name}_scores", query, sequences, **options)
          assert_equal scores, SA.public_send("#{name}_score", query, sequences, **options)
        end
      end
    end
    assert_equal 1, SA.needleman_wunsch_score("😀", "A", matrix: matrix)
    assert_equal(-2, SA.needleman_wunsch_score("A", "😀", matrix: matrix))
    assert_equal "2D", SA.needleman_wunsch_path("AA", "", matrix: matrix).cigar
    assert_equal [nil, nil], SA.smith_waterman_scores(nil, ["A", nil], matrix: matrix)
    assert_raises(ArgumentError) { SA.smith_waterman_scores("A", ["A"], matrix: matrix, match_score: 3) }
  end

  def test_large_integer_alignment_scores_remain_exact_in_batches_and_rankings
    maximum = 2**53 - 1
    targets = ["AAB", "AAA", "ABA", "AAA"]
    options = { match_score: maximum, mismatch_score: maximum - 1 }
    { smith_waterman: 12, needleman_wunsch: 14 }.each do |name, scorer|
      expected = targets.map { |target| SA.public_send("#{name}_score", "AAA", target, **options) }
      assert_equal maximum * 3, expected[1]
      assert_equal expected, SA.public_send("#{name}_scores", "AAA", targets, **options)
      best = SA.extract("AAA", targets, scorer, k: 2, **options)
      assert_equal [1, 3], best.map { |m| m[:index] }
      assert_equal [maximum * 3] * 2, best.map { |m| m[:score] }
    end
  end

  def test_parallel_rows_and_pruning_preserve_order_ties_and_failures
    queries = ["cat", "dog", nil, "你好😀", "cat", ""]
    targets = ["cat", "cot", "dog", "你好😃", nil, "cat", ""]
    [1, 3, 5, 6, 7, 9, 11, 13, 15].each do |scorer|
      exact = SA.cdist_top_k_per_query(queries, targets, scorer: scorer, k: 3,
                                     pruning: false, cpu_count: 1)
      assert_equal exact, SA.cdist_top_k_per_query(queries, targets, scorer: scorer, k: 3,
                                                  pruning: true, cpu_count: 2)
    end
    expected = SA.cdist(queries, targets, scorer: 1, cpu_count: 1)
    assert_equal expected, SA.cdist(queries, targets, scorer: 1, cpu_count: 2)
    assert_equal expected, SA.cdist(queries, targets, scorer: 1, cpu_count: 0)
    assert_equal [], SA.cdist([], targets, scorer: 1, cpu_count: 2)
    assert_equal Array.new(queries.length) { [] }, SA.cdist(queries, [], scorer: 1, cpu_count: 2)
    assert_raises(ArgumentError) { SA.cdist(queries, targets, scorer: 5, cpu_count: 2) }
    assert_raises(ArgumentError) { SA.cdist(queries, targets, scorer: 1, cpu_count: -1) }
    assert_raises(ArgumentError) { SA.cdist_top_k_per_query(queries, targets, scorer: 1, pruning: :yes) }

    progress = Struct.new(:count, :closed) do
      def update(value); self.count += value; end
      def close; self.closed = true; end
    end.new(0, false)
    assert_equal expected, SA.cdist(queries, targets, scorer: 1, cpu_count: 2,
                                    tqdm: ->(size) { assert_equal queries.length, size; progress })
    assert_equal queries.length, progress.count
    assert progress.closed
    progress.closed = false
    assert_raises(ArgumentError) do
      SA.cdist(queries, targets, scorer: 5, cpu_count: 2, tqdm: ->(_size) { progress })
    end
    assert progress.closed
  end

  def test_precomputed_ranking_skips_missing_scores_and_keeps_ties_stable
    targets = %w[a b c d e]
    scores = [nil, 2, 1, 1, 3]
    assert_equal [2], SA.send(:ranked, targets, scores, 1, false).map { |m| m[:index] }
    assert_equal [2, 3, 1], SA.send(:ranked, targets, scores, 3, false).map { |m| m[:index] }
    assert_equal [4, 1, 2], SA.send(:ranked, targets, scores, 3, true).map { |m| m[:index] }
    assert_equal [], SA.send(:ranked, targets, [nil] * 5, 1, true)
    assert_equal 5, SA.levenshtein_top_k("a", targets, k: 2**100).length
  end

  def test_global_selection_matches_dense_results_with_parallel_rows
    queries = ["AA", "AB", nil, "", "AA"]
    targets = ["AB", "AA", "", nil, "AA"]
    matrix = SA.identity_matrix("AB", match: 3, mismatch: -2)
    [{ scorer: 1 }, { scorer: 14, matrix: matrix }].each do |options|
      dense = SA.cdist(queries, targets, **options, cpu_count: 1)
      candidates = dense.each_with_index.flat_map do |row, qi|
        row.each_index.reject { |ti| row[ti].nil? }.map do |ti|
          { score: row[ti], query: queries[qi], target: targets[ti],
            query_index: qi, target_index: ti }
        end
      end
      ordered = candidates.sort_by { |m| [-m[:score], m[:query_index], m[:target_index]] }
      [0, 1, 3, 50, 2**100].each do |k|
        assert_equal ordered.first([k, ordered.length].min),
                     SA.cdist_top_k(queries, targets, **options, k: k, cpu_count: 2)
      end
      assert_equal candidates.select { |m| m[:score] >= 0.5 },
                   SA.cdist_above_threshold(queries, targets, **options, threshold: 0.5, cpu_count: 2)
      next if options[:matrix]
      assert_equal ordered.reject { |m| m[:query] == m[:target] }.first(3),
                   SA.cdist_top_k(queries, targets, **options, k: 3, reject_duplicates: true, cpu_count: 2)
    end
  end
end
