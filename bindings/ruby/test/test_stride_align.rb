# frozen_string_literal: true

require "minitest/autorun"
require "open3"
require "rbconfig"
require "stride_align"

class StrideAlignTest < Minitest::Test
  SA = StrideAlign

  def assert_close(expected, actual, tolerance = 1e-12)
    assert_in_delta expected, actual, tolerance
  end

  def test_backend_import_dispatch
    assert_includes SA.stride_available_backends, SA.stride_backend
    assert_equal "generic", SA.stride_available_backends.last
    assert SA.backend_is_available(SA.detect_best_backend)
    assert_equal "generic", SA::BackendKind::GENERIC
    assert_equal "avx10_512", SA::BackendKind::X86_AVX10_512
    assert SA.available_backends.all?(&:available)

    output, status = Open3.capture2e(
      { "STRIDE_ALIGN_RUBY_BACKEND" => "generic" },
      RbConfig.ruby, "-rstride_align", "-e", "print StrideAlign.stride_backend"
    )
    assert status.success?, output
    assert_equal "generic", output

    output, status = Open3.capture2e(
      { "STRIDE_ALIGN_RUBY_BACKEND" => "does-not-exist" },
      RbConfig.ruby, "-rstride_align", "-e", "print StrideAlign.stride_backend"
    )
    refute status.success?
    assert_includes output, "unavailable or CPU-incompatible"
  end

  def test_scalar_vector_unicode_and_missing_values
    assert_equal 3, SA.stride_levenshtein("kitten", "sitting")
    assert_close 4.0 / 7, SA.stride_levenshtein_similarity("kitten", "sitting")
    assert_equal 1, SA.stride_osa("CA", "AC")
    assert_equal 2, SA.stride_true_damerau_levenshtein("CA", "ABC")
    assert_equal 2, SA.stride_indel("abc", "axc")
    assert_equal 3, SA.stride_hamming("karolin", "kathrin")
    assert_close 0.9444444444444444, SA.stride_jaro("MARTHA", "MARHTA")
    assert_close 0.9611111111111111,
                 SA.stride_jaro_winkler("MARTHA", "MARHTA")

    assert_equal [3, 2, nil, 0], SA.stride_levenshtein(
      ["kitten", "flaw", nil, "same"],
      ["sitting", "lawn", "anything", "same"]
    )
    assert_equal [2, 1, 0], SA.stride_levenshtein(["a", "ab", "abc"], "abc")
    assert_equal [], SA.stride_levenshtein([], "abc")
    assert_equal 1, SA.stride_levenshtein("你好世界", "你好世间")
    assert_equal 1, SA.stride_levenshtein("a😀", "a😃")
    assert_raises(ArgumentError) { SA.stride_hamming("ab", "abc") }
    assert_raises(ArgumentError) { SA.stride_levenshtein(%w[a b], %w[a b c]) }
  end

  def test_alignment_scores_paths_and_normalization
    assert_equal 14, SA.stride_smith_waterman("GATTACA", "GATTACA")
    assert_equal 14, SA.stride_needleman_wunsch("GATTACA", "GATTACA")
    assert_equal 6, SA.smith_waterman_score("ACCGT", "CCG")
    assert_equal 5, SA.needleman_wunsch_score("ACGT", "ACCT")
    assert_close 1.0, SA.smith_waterman_normalized_score("hello", "say hello world")
    assert_close 4.0 / 6, SA.smith_waterman_normalized_score("abc", "abXXX")
    assert_close 3.0 / 12, SA.needleman_wunsch_normalized_score("abc", "abcxyz")
    assert_equal 1.0, SA.smith_waterman_normalized_score("", "")

    path = SA.smith_waterman_path("ACCGT", "CCG")
    assert_instance_of SA::AlignmentResult, path
    assert_equal 6, path.score
    assert_equal "3=", path.cigar
    assert_equal({ query: "CCG", target: "CCG" }, path.aligned)
    assert_instance_of SA::AlignmentPath,
                       SA.smith_waterman_path_info("ACCGT", "CCG")
    assert_equal "2=1X1=", SA.needleman_wunsch_cigar("ACGT", "ACCT")

    affine = SA.smith_waterman_path(
      "AAABBB", "AAACCCBBB", gap_open_score: -3, gap_extend_score: -1
    )
    assert_equal 7, affine.score
    assert_equal "3=3I3=", affine.cigar
    assert_equal "AAA---BBB", affine.aligned_query
    assert_equal "AAACCCBBB", affine.aligned_target

    scores = SA::Scores.new("ACCGT")
    assert_equal [6, 10], scores.compare(["CCG", "ACCGT"])
    scorer = SA::LevenshteinScorer.new("god")
    assert_equal 1, scorer.distance("good")
    assert_equal [1, 0, 1], scorer.distances(["good", "god", "god!"])
  end

  def test_lcs_ngram_fuzz_and_monge_elkan
    assert_equal 4, SA.lcs_length("ABCBDAB", "BDCAB")
    assert_equal 6, SA.lcs_substring_length("alpha beta", "theta beta")
    assert_equal "a beta", SA.lcs_substring("alpha beta", "theta beta")
    assert_close 0.25, SA.jaccard("hello", "help", n: 3)
    assert_close 0.8, SA.dice("aaaa", "aaa")
    assert_close 1.0, SA.cosine("aaaa", "aaa")
    assert_close 1.0, SA.overlap("aaaa", "aaa")
    assert_equal 1.0, SA.partial_ratio("apple", "an apple a day")
    assert_equal 1.0, SA.token_sort_ratio("hello world", "world hello")
    assert_equal 1.0, SA.token_set_ratio("foo bar", "foo bar baz")
    assert_equal 1.0, SA.WRatio("kitten", "kitten")
    assert_close 0.9025, SA.WRatio("new york mets", "new york yankees")
    assert_equal 1.0, SA.token_sort_ratio("NEW YORK", "new york", processor: :downcase.to_proc)
    assert_equal 1.0, SA.monge_elkan("paul", "paul johnson")
    assert_equal 0.5, SA.monge_elkan("paul johnson", "paul")
  end

  def test_batch_selection_and_cdist
    choices = ["sitting", "kitten", "bitten", "mittens"]
    assert_equal [0, 3, 3, 6], SA.levenshtein_scores(
      "kitten", ["kitten", "sitting", "kit", ""]
    )
    top = SA.levenshtein_top_k("kitten", choices, k: 2)
    assert_equal ["kitten", "bitten"], top.map { |item| item[:target] }
    assert_equal [1, 2], top.map { |item| item[:index] }
    assert_equal 1, SA.levenshtein_best("kitten", choices)[:index]

    matrix = SA.cdist(
      ["MARTHA", "ARTHUR"], ["MARTHA", "MARHTA", "ARTHUR"],
      scorer: SA::Scorer::JARO_WINKLER
    )
    assert_equal [2, 3], [matrix.length, matrix.first.length]
    assert_equal 1.0, matrix[0][0]

    filtered = SA.cdist_above_threshold(
      ["cat"], ["cat", "cut", "dog"],
      scorer: SA::Scorer::LEVENSHTEIN_NORMALIZED, threshold: 0.6
    )
    assert_equal ["cat", "cut"], filtered.map { |item| item[:target] }
    assert_equal [0, 1], filtered.map { |item| item[:target_index] }

    global = SA.cdist_top_k(
      ["cat", "dog"], ["cat", "cot", "dog"],
      scorer: SA::Scorer::JARO, k: 2, reject_duplicates: true
    )
    assert_equal 2, global.length
    assert global.all? { |item| item[:query] != item[:target] }

    per_query = SA.cdist_top_k_per_query(
      ["cat", "dog"], ["cat", "cot", "dog"],
      scorer: SA::Scorer::LEVENSHTEIN_NORMALIZED, k: 2
    )
    assert_equal [0, 1], per_query["cat"].map { |item| item[:index] }
    assert_equal 2, per_query["dog"].first[:index]
  end

  def test_substitution_matrices_and_keyboard
    custom = SA.identity_matrix("AB", match: 3, mismatch: -2, wildcard: "?")
    assert_instance_of SA::SubstitutionMatrix, custom
    assert_equal [0, 1, 2], custom.encode("ABZ")
    assert_equal 6, SA.smith_waterman_score("AB", "AB", matrix: custom)
    assert_equal [6, 1], SA.needleman_wunsch_score(
      ["AB", "AA"], "AB", matrix: custom
    )
    assert_equal 13, SA.smith_waterman_score("HE", "HE", matrix: SA.blosum62)
    assert_equal 20, SA.needleman_wunsch_score("ACGT", "ACGT", matrix: SA.dna_match)
    assert_equal 5, SA.smith_waterman_score("Hello", "Hello", matrix: SA.ascii_text)
    assert_equal "BLOSUM45", SA.blosum45.name
    assert_equal "PAM250", SA.pam250.name

    assert_includes SA.keyboard_available, "qwerty"
    assert_instance_of SA::SubstitutionMatrix, SA::Keyboard.qwerty
    keyboard = SA.keyboard_from_confusion_counts(
      [
        { typed: "a", intended: "a", count: 10 },
        { typed: "a", intended: "s", count: 2 },
        { typed: "s", intended: "s", count: 8 }
      ],
      alphabet: "as?", wildcard: "?"
    )
    assert_instance_of SA::SubstitutionMatrix, keyboard
  end

  def test_phonetics_and_dtw
    assert_equal ["R163", "R163", nil], SA.soundex(["Robert", "Rupert", nil])
    assert SA.soundex_equal("Robert", "Rupert")
    assert_equal "RBRT", SA.metaphone("Robert")
    assert SA.metaphone_equal("Catherine", "Kathryn")
    assert_equal "RABAD", SA.nysiis("Robert")
    assert_equal "ATHR", SA.match_rating_codex("Aether")
    assert SA.match_rating_compare("Robert", "Rupert")
    assert_equal "STFNSN1111", SA.caverphone("Stevenson")
    assert_equal "657", SA.cologne_phonetic("Müller")
    assert_operator SA.daitch_mokotoff("Washington").length, :>=, 6
    assert_equal({ primary: "SM0", alternate: "XMT" }, SA.double_metaphone("Smith"))
    assert_equal "", SA.beider_morse("")
    refute_empty SA.beider_morse("Schneider")

    assert_equal 2.0, SA.dtw([0, 2], [0, 0])
    assert_equal 4.0, SA.dtw([0.0, 2.0], [0.0, 0.0])
    assert_equal [4.0, 1.0, 0.0, 1.0], SA.dtw_distances(
      [0.0, 2.0], [[0.0, 0.0], [0.0, 1.0], [0.0, 2.0], [0.0, 3.0]],
      window: 1
    )
  end

  def test_r_export_surface_has_ruby_counterparts
    namespace = File.expand_path("../../r/stridealign/NAMESPACE", __dir__)
    exports = File.readlines(namespace).each_with_object([]) do |line, output|
      match = line.match(/^export\(([^)]+)\)$/)
      output << match[1] if match
    end
    constants = %w[
      AlignmentPath AlignmentResult BackendKind BackendRecord BmpmRuleType
      DoubleMetaphoneVariant LevenshteinScorer MetaphoneVariant Scorer Scores
      SubstitutionMatrix
    ]
    missing = exports.reject do |name|
      constants.include?(name) ? SA.const_defined?(name, false) : SA.respond_to?(name)
    end
    assert_empty missing
  end
end
