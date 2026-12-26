# frozen_string_literal: true

require "etc"

module StrideAlign
  module Scorer
    LEVENSHTEIN = 0
    LEVENSHTEIN_NORMALIZED = 1
    DAMERAU_LEVENSHTEIN = 2
    DAMERAU_LEVENSHTEIN_NORMALIZED = 3
    HAMMING = 4
    HAMMING_NORMALIZED = 5
    JARO = 6
    JARO_WINKLER = 7
    INDEL = 8
    INDEL_NORMALIZED = 9
    TRUE_DAMERAU_LEVENSHTEIN = 10
    TRUE_DAMERAU_LEVENSHTEIN_NORMALIZED = 11
    SMITH_WATERMAN = 12
    SMITH_WATERMAN_NORMALIZED = 13
    NEEDLEMAN_WUNSCH = 14
    NEEDLEMAN_WUNSCH_NORMALIZED = 15
  end

  ScorerEntry = Struct.new(
    :names, :id, :batch_method, :higher, :normalized, keyword_init: true
  )

  class LevenshteinScorer
    attr_reader :query

    def initialize(query)
      @query = StrideAlign.__send__(:scalar_query, query)
    end

    def distance(target, score_cutoff: nil)
      StrideAlign.levenshtein_score(@query, target, score_cutoff: score_cutoff)
    end

    def normalized_distance(target, score_cutoff: nil)
      StrideAlign.levenshtein_normalized_score(
        @query, target, score_cutoff: score_cutoff
      )
    end

    def distances(targets, score_cutoff: nil)
      StrideAlign.levenshtein_scores(@query, targets, score_cutoff: score_cutoff)
    end

    def normalized_distances(targets, score_cutoff: nil)
      StrideAlign.levenshtein_normalized_scores(
        @query, targets, score_cutoff: score_cutoff
      )
    end
  end

  class << self
    def levenshtein_score(query, target, score_cutoff: nil)
      return stride_levenshtein(query, target) if score_cutoff.nil?

      cutoff_pairwise(query, target, Scorer::LEVENSHTEIN, score_cutoff)
    end

    def levenshtein_normalized_score(query, target, score_cutoff: nil)
      return stride_levenshtein_similarity(query, target) if score_cutoff.nil?

      cutoff_pairwise(query, target, Scorer::LEVENSHTEIN_NORMALIZED, score_cutoff)
    end

    def damerau_levenshtein_score(query, target)
      stride_osa(query, target)
    end

    def damerau_levenshtein_normalized_score(query, target)
      stride_osa_similarity(query, target)
    end

    def true_damerau_levenshtein_score(query, target)
      stride_true_damerau_levenshtein(query, target)
    end

    def true_damerau_levenshtein_normalized_score(query, target)
      stride_true_damerau_levenshtein_similarity(query, target)
    end

    def indel_score(query, target, score_cutoff: nil)
      return stride_indel(query, target) if score_cutoff.nil?

      cutoff_pairwise(query, target, Scorer::INDEL, score_cutoff)
    end

    def indel_normalized_score(query, target, score_cutoff: nil)
      return stride_indel_similarity(query, target) if score_cutoff.nil?

      cutoff_pairwise(query, target, Scorer::INDEL_NORMALIZED, score_cutoff)
    end

    def hamming_score(query, target)
      stride_hamming(query, target)
    end

    def hamming_normalized_score(query, target)
      stride_hamming_similarity(query, target)
    end

    def jaro_similarity(query, target)
      stride_jaro(query, target)
    end

    def jaro_winkler_similarity(query, target, prefix_weight: 0.1,
                                prefix_threshold: 0.7, prefix_cap: 4)
      stride_jaro_winkler(
        query, target, prefix_weight: prefix_weight,
        prefix_threshold: prefix_threshold, prefix_cap: prefix_cap
      )
    end

    def smith_waterman_score(query, target, match_score: 2,
                             mismatch_score: -1, gap_score: -1,
                             gap_open_score: nil, gap_extend_score: nil,
                             width: nil, matrix: nil)
      if matrix
        matrix_kwargs_clean(match_score, mismatch_score, width)
        return matrix_pairwise(
          query, target, matrix, true, gap_score: gap_score,
          gap_open_score: gap_open_score, gap_extend_score: gap_extend_score
        )
      end
      validate_width(width)
      alignment_score(
        query, target, true, match_score, mismatch_score, gap_score,
        gap_open_score, gap_extend_score
      )
    end

    def needleman_wunsch_score(query, target, match_score: 2,
                               mismatch_score: -1, gap_score: -1,
                               gap_open_score: nil, gap_extend_score: nil,
                               width: nil, matrix: nil)
      if matrix
        matrix_kwargs_clean(match_score, mismatch_score, width)
        return matrix_pairwise(
          query, target, matrix, false, gap_score: gap_score,
          gap_open_score: gap_open_score, gap_extend_score: gap_extend_score
        )
      end
      validate_width(width)
      alignment_score(
        query, target, false, match_score, mismatch_score, gap_score,
        gap_open_score, gap_extend_score
      )
    end

    def smith_waterman_normalized_score(query, target, **kwargs)
      match_score = kwargs.fetch(:match_score, 2)
      raw = smith_waterman_score(query, target, **kwargs)
      normalize_alignment_result(raw, query, target, true, match_score)
    end

    def needleman_wunsch_normalized_score(query, target, **kwargs)
      match_score = kwargs.fetch(:match_score, 2)
      raw = needleman_wunsch_score(query, target, **kwargs)
      normalize_alignment_result(raw, query, target, false, match_score)
    end

    alias smith_waterman_farrar_score smith_waterman_score
    alias smith_waterman_farrar_normalized_score smith_waterman_normalized_score

    def levenshtein_scores(query, targets, score_cutoff: nil)
      native_scores(query, targets, Scorer::LEVENSHTEIN, score_cutoff: score_cutoff)
    end

    def levenshtein_normalized_scores(query, targets, score_cutoff: nil)
      native_scores(query, targets, Scorer::LEVENSHTEIN_NORMALIZED, score_cutoff: score_cutoff)
    end

    def damerau_levenshtein_scores(query, targets)
      native_scores(query, targets, Scorer::DAMERAU_LEVENSHTEIN)
    end

    def damerau_levenshtein_normalized_scores(query, targets)
      native_scores(query, targets, Scorer::DAMERAU_LEVENSHTEIN_NORMALIZED)
    end

    def true_damerau_levenshtein_scores(query, targets)
      native_scores(query, targets, Scorer::TRUE_DAMERAU_LEVENSHTEIN)
    end

    def true_damerau_levenshtein_normalized_scores(query, targets)
      native_scores(query, targets, Scorer::TRUE_DAMERAU_LEVENSHTEIN_NORMALIZED)
    end

    def indel_scores(query, targets, score_cutoff: nil)
      native_scores(query, targets, Scorer::INDEL, score_cutoff: score_cutoff)
    end

    def indel_normalized_scores(query, targets, score_cutoff: nil)
      native_scores(query, targets, Scorer::INDEL_NORMALIZED, score_cutoff: score_cutoff)
    end

    def hamming_scores(query, targets)
      native_scores(query, targets, Scorer::HAMMING)
    end

    def hamming_normalized_scores(query, targets)
      native_scores(query, targets, Scorer::HAMMING_NORMALIZED)
    end

    def jaro_similarities(query, targets)
      native_scores(query, targets, Scorer::JARO)
    end

    def jaro_winkler_similarities(query, targets, **kwargs)
      native_scores(query, targets, Scorer::JARO_WINKLER, **kwargs)
    end

    def smith_waterman_scores(query, targets, **kwargs)
      native_scores(query, targets, Scorer::SMITH_WATERMAN, **kwargs)
    end

    def smith_waterman_normalized_scores(query, targets, **kwargs)
      native_scores(query, targets, Scorer::SMITH_WATERMAN_NORMALIZED, **kwargs)
    end

    def needleman_wunsch_scores(query, targets, **kwargs)
      native_scores(query, targets, Scorer::NEEDLEMAN_WUNSCH, **kwargs)
    end

    def needleman_wunsch_normalized_scores(query, targets, **kwargs)
      native_scores(query, targets, Scorer::NEEDLEMAN_WUNSCH_NORMALIZED, **kwargs)
    end

    alias smith_waterman_farrar_scores smith_waterman_scores
    alias smith_waterman_farrar_normalized_scores smith_waterman_normalized_scores

    def levenshtein_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::LEVENSHTEIN, k: k)
    end

    def levenshtein_normalized_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::LEVENSHTEIN_NORMALIZED, k: k)
    end

    def damerau_levenshtein_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::DAMERAU_LEVENSHTEIN, k: k)
    end

    def damerau_levenshtein_normalized_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::DAMERAU_LEVENSHTEIN_NORMALIZED, k: k)
    end

    def true_damerau_levenshtein_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::TRUE_DAMERAU_LEVENSHTEIN, k: k)
    end

    def true_damerau_levenshtein_normalized_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::TRUE_DAMERAU_LEVENSHTEIN_NORMALIZED, k: k)
    end

    def indel_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::INDEL, k: k)
    end

    def indel_normalized_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::INDEL_NORMALIZED, k: k)
    end

    def hamming_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::HAMMING, k: k)
    end

    def hamming_normalized_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::HAMMING_NORMALIZED, k: k)
    end

    def jaro_top_k(query, targets, k: 5)
      top_k(query, targets, Scorer::JARO, k: k)
    end

    def jaro_winkler_top_k(query, targets, k: 5, **kwargs)
      top_k(query, targets, Scorer::JARO_WINKLER, k: k, **kwargs)
    end

    def smith_waterman_top_k(query, targets, k: 5, **kwargs)
      top_k(query, targets, Scorer::SMITH_WATERMAN, k: k, **kwargs)
    end

    def levenshtein_best(query, targets)
      best(query, targets, Scorer::LEVENSHTEIN)
    end

    def levenshtein_normalized_best(query, targets)
      best(query, targets, Scorer::LEVENSHTEIN_NORMALIZED)
    end

    def damerau_levenshtein_best(query, targets)
      best(query, targets, Scorer::DAMERAU_LEVENSHTEIN)
    end

    def damerau_levenshtein_normalized_best(query, targets)
      best(query, targets, Scorer::DAMERAU_LEVENSHTEIN_NORMALIZED)
    end

    def true_damerau_levenshtein_best(query, targets)
      best(query, targets, Scorer::TRUE_DAMERAU_LEVENSHTEIN)
    end

    def true_damerau_levenshtein_normalized_best(query, targets)
      best(query, targets, Scorer::TRUE_DAMERAU_LEVENSHTEIN_NORMALIZED)
    end

    def indel_best(query, targets)
      best(query, targets, Scorer::INDEL)
    end

    def indel_normalized_best(query, targets)
      best(query, targets, Scorer::INDEL_NORMALIZED)
    end

    def hamming_best(query, targets)
      best(query, targets, Scorer::HAMMING)
    end

    def hamming_normalized_best(query, targets)
      best(query, targets, Scorer::HAMMING_NORMALIZED)
    end

    def jaro_best(query, targets)
      best(query, targets, Scorer::JARO)
    end

    def jaro_winkler_best(query, targets, **kwargs)
      best(query, targets, Scorer::JARO_WINKLER, **kwargs)
    end

    def smith_waterman_best(query, targets, **kwargs)
      best(query, targets, Scorer::SMITH_WATERMAN, **kwargs)
    end

    def extract(query, targets, scorer, k: 5, **kwargs)
      top_k(query, targets, scorer, k: k, **kwargs)
    end

    def extract_best(query, targets, scorer, **kwargs)
      best(query, targets, scorer, **kwargs)
    end

    def cdist(queries, targets, scorer: nil, matrix: nil,
              match_score: 2, mismatch_score: -1, gap_score: -1,
              gap_open_score: nil, gap_extend_score: nil, width: nil,
              tqdm: nil, cpu_count: 0, prefix_weight: 0.1,
              prefix_threshold: 0.7, prefix_cap: 4)
      cdist_rows(
        queries, targets, scorer: scorer, matrix: matrix,
        match_score: match_score, mismatch_score: mismatch_score, gap_score: gap_score,
        gap_open_score: gap_open_score, gap_extend_score: gap_extend_score, width: width,
        tqdm: tqdm, cpu_count: cpu_count, prefix_weight: prefix_weight,
        prefix_threshold: prefix_threshold, prefix_cap: prefix_cap
      ) { |row, _query_index| row }
    end

    def cdist_above_threshold(queries, targets, scorer: nil, threshold:,
                              matrix: nil, **kwargs)
      if scorer.nil? && matrix.nil?
        raise ArgumentError, "cdist_above_threshold requires either scorer or matrix"
      end
      resolved = scorer.nil? ? Scorer::SMITH_WATERMAN : scorer
      entry = resolve_scorer(resolved)
      if matrix.nil? && !entry.normalized
        raise ArgumentError,
              "cdist_above_threshold requires a normalized or similarity scorer"
      end
      finite_number(threshold, "threshold")
      if matrix.nil? && !threshold.between?(0, 1)
        raise ArgumentError, "threshold must be between 0 and 1"
      end
      clean_queries = target_array(queries)
      clean_targets = target_array(targets)
      cdist_rows(
        clean_queries, clean_targets, scorer: resolved, matrix: matrix, **kwargs
      ) do |row, query_index|
        row.each_index.each_with_object([]) do |target_index, output|
          score = row[target_index]
          next if score.nil? || score < threshold
          output << {
            score: score, query: clean_queries[query_index],
            target: clean_targets[target_index], query_index: query_index,
            target_index: target_index
          }
        end
      end.flatten(1)
    end

    def cdist_top_k(queries, targets, scorer: nil, k:, matrix: nil,
                    reject_duplicates: false, **kwargs)
      if scorer.nil? && matrix.nil?
        raise ArgumentError, "cdist_top_k requires either scorer or matrix"
      end
      resolved = scorer.nil? ? Scorer::SMITH_WATERMAN : scorer
      entry = resolve_scorer(resolved)
      if matrix.nil? && !entry.normalized
        raise ArgumentError, "cdist_top_k requires a normalized or similarity scorer"
      end
      if matrix && reject_duplicates
        raise ArgumentError, "reject_duplicates is not supported with matrix"
      end
      k = non_negative_integer(k, "k")
      clean_queries = target_array(queries)
      clean_targets = target_array(targets)
      return [] if k.zero?

      values = []
      selection_lock = Mutex.new
      cdist_rows(
        clean_queries, clean_targets, scorer: resolved, matrix: matrix, **kwargs
      ) do |row, query_index|
        if reject_duplicates
          row.each_index do |index|
            row[index] = nil if clean_queries[query_index] == clean_targets[index]
          end
        end
        # Only a row's best k candidates can enter the global best k.
        selected = ranked(clean_targets, row, k, true).map do |item|
          { score: item[:score], query: clean_queries[query_index],
            target: item[:target], query_index: query_index, target_index: item[:index] }
        end
        selection_lock.synchronize do
          limit = [k, values.length + selected.length].min
          values = (values + selected).min_by(limit) do |item|
            [-item[:score], item[:query_index], item[:target_index]]
          end
        end
        nil
      end
      values
    end

    def cdist_top_k_per_query(queries, targets, scorer:, k: 5,
                              pruning: false, cpu_count: 0,
                              prefix_weight: 0.1,
                              prefix_threshold: 0.7, prefix_cap: 4)
      cpu_count = non_negative_integer(cpu_count, "cpu_count")
      k = non_negative_integer(k, "k")
      unless pruning == true || pruning == false
        raise ArgumentError, "pruning must be true or false"
      end
      clean_queries = target_array(queries)
      clean_targets = target_array(targets)
      entry = resolve_scorer(scorer)
      k = [k, clean_targets.length].min
      unless entry.normalized
        raise ArgumentError,
              "cdist_top_k_per_query requires a normalized or similarity scorer"
      end
      options = native_score_options(
        entry.id, prefix_weight: prefix_weight,
        prefix_threshold: prefix_threshold, prefix_cap: prefix_cap
      )
      rows = parallel_rows(clean_queries, cpu_count) do |query|
        native_top_k(query, clean_targets, entry, k, options,
                     pruning: pruning, skip_invalid_hamming: true)
      end
      clean_queries.zip(rows).to_h
    end

    private

    def cdist_rows(queries, targets, scorer: nil, matrix: nil,
                   match_score: 2, mismatch_score: -1, gap_score: -1,
                   gap_open_score: nil, gap_extend_score: nil, width: nil,
                   tqdm: nil, cpu_count: 0, prefix_weight: 0.1,
                   prefix_threshold: 0.7, prefix_cap: 4)
      cpu_count = non_negative_integer(cpu_count, "cpu_count")
      queries = target_array(queries)
      targets = target_array(targets)
      if scorer.nil?
        raise ArgumentError, "cdist requires either scorer or matrix" if matrix.nil?
        scorer = Scorer::SMITH_WATERMAN
      end
      entry = resolve_scorer(scorer)
      if matrix && ![Scorer::SMITH_WATERMAN, Scorer::NEEDLEMAN_WUNSCH].include?(entry.id)
        raise ArgumentError,
              "matrix cdist requires a Smith-Waterman or Needleman-Wunsch scorer"
      end

      progress = nil
      if tqdm
        raise ArgumentError, "tqdm must respond to call" unless tqdm.respond_to?(:call)
        progress = tqdm.call(queries.length)
        unless progress.respond_to?(:update) && progress.respond_to?(:close)
          raise ArgumentError, "tqdm progress object must provide update and close"
        end
      end

      options = {}
      if (12..15).cover?(entry.id)
        options.merge!(
          match_score: match_score, mismatch_score: mismatch_score,
          gap_score: gap_score, gap_open_score: gap_open_score,
          gap_extend_score: gap_extend_score, width: width
        )
        options[:matrix] = matrix if matrix
      elsif entry.id == Scorer::JARO_WINKLER
        options.merge!(
          prefix_weight: prefix_weight,
          prefix_threshold: prefix_threshold,
          prefix_cap: prefix_cap
        )
      end

      progress_lock = Mutex.new
      begin
        parallel_rows(queries, cpu_count) do |query, query_index|
          row = if options.empty?
                  public_send(entry.batch_method, query, targets)
                else
                  public_send(entry.batch_method, query, targets, **options)
                end
          value = yield(row, query_index)
          progress_lock.synchronize { progress.update(1) } if progress
          value
        end
      ensure
        progress.close if progress
      end
    end

    # Native batches release the GVL, so these workers can score concurrently.
    # Keep row order and propagate failures only after all workers have stopped.
    def parallel_rows(rows, cpu_count)
      count = cpu_count.zero? ? Etc.nprocessors : cpu_count
      count = [count, rows.length].min
      return rows.each_with_index.map { |row, index| yield(row, index) } if count <= 1

      output = Array.new(rows.length)
      lock = Mutex.new
      next_index = 0
      failure = nil
      workers = []
      begin
        count.times do
          workers << Thread.new do
            begin
              loop do
                index = lock.synchronize do
                  if failure.nil? && next_index < rows.length
                    current = next_index
                    next_index += 1
                    current
                  end
                end
                break if index.nil?
                output[index] = yield(rows[index], index)
              end
            rescue Exception => error # Re-raised in the calling thread below.
              lock.synchronize { failure ||= error }
            end
          end
        end
        workers.each(&:join)
      ensure
        workers.each { |worker| worker.kill if worker.alive? }
        workers.each(&:join)
      end
      raise failure if failure
      output
    end

    def matrix_kwargs_clean(match_score, mismatch_score, width)
      return if match_score == 2 && mismatch_score == -1 && width.nil?

      raise ArgumentError,
            "match_score, mismatch_score, and width cannot be used with matrix"
    end

    def alignment_score(query, target, local, match_score, mismatch_score,
                        gap_score, gap_open_score, gap_extend_score)
      open_score, extend_score = resolve_gaps(
        gap_score, gap_open_score, gap_extend_score
      )
      if open_score == extend_score
        return local ?
          stride_smith_waterman(
            query, target, match_score: match_score,
            mismatch_score: mismatch_score, gap_score: open_score
          ) :
          stride_needleman_wunsch(
            query, target, match_score: match_score,
            mismatch_score: mismatch_score, gap_score: open_score
          )
      end
      local ?
        stride_smith_waterman_affine(
          query, target, match_score: match_score,
          mismatch_score: mismatch_score, gap_open_score: open_score,
          gap_extend_score: extend_score
        ) :
        stride_needleman_wunsch_affine(
          query, target, match_score: match_score,
          mismatch_score: mismatch_score, gap_open_score: open_score,
          gap_extend_score: extend_score
        )
    end

    def normalize_alignment_result(raw, query, target, local, match_score)
      unless match_score.is_a?(Numeric) && match_score.finite? && match_score.positive?
        raise ArgumentError, "match_score must be positive for normalized scores"
      end
      unless raw.is_a?(Array)
        return normalize_one_alignment(raw, query, target, local, match_score)
      end

      left_values = query.is_a?(Array) ? query : [query]
      right_values = target.is_a?(Array) ? target : [target]
      raw.each_with_index.map do |score, index|
        left = left_values[left_values.length == 1 ? 0 : index]
        right = right_values[right_values.length == 1 ? 0 : index]
        normalize_one_alignment(score, left, right, local, match_score)
      end
    end

    def normalize_one_alignment(raw, query, target, local, match_score)
      return nil if raw.nil? || query.nil? || target.nil?
      query_length = query.length
      target_length = target.length
      denominator = (local ? [query_length, target_length].min :
                             [query_length, target_length].max) * match_score
      return 1.0 if query_length.zero? && target_length.zero?
      return 0.0 if denominator <= 0
      [[raw.to_f / denominator, 0.0].max, 1.0].min
    end

    def native_score_options(scorer, score_cutoff: nil,
                             match_score: 2, mismatch_score: -1, gap_score: -1,
                             gap_open_score: nil, gap_extend_score: nil, width: nil,
                             prefix_weight: 0.1, prefix_threshold: 0.7, prefix_cap: 4)
      validate_width(width)
      if [Scorer::SMITH_WATERMAN_NORMALIZED, Scorer::NEEDLEMAN_WUNSCH_NORMALIZED].include?(scorer)
        unless match_score.is_a?(Numeric) && match_score.finite? && match_score.positive?
          raise ArgumentError, "match_score must be positive for normalized scores"
        end
      end
      distance_cutoff = similarity_cutoff = nil
      unless score_cutoff.nil?
        if scorer == Scorer::INDEL_NORMALIZED
          similarity_cutoff = finite_number(score_cutoff, "score_cutoff")
          unless similarity_cutoff.between?(0, 1)
            raise ArgumentError, "score_cutoff must be between 0 and 1"
          end
        elsif [Scorer::LEVENSHTEIN, Scorer::LEVENSHTEIN_NORMALIZED, Scorer::INDEL].include?(scorer)
          distance_cutoff = non_negative_integer(score_cutoff, "score_cutoff")
        else
          raise ArgumentError, "score_cutoff is not supported for this scorer"
        end
      end
      open_score, extend_score = resolve_gaps(gap_score, gap_open_score, gap_extend_score)
      [match_score, mismatch_score, open_score, extend_score,
       prefix_weight, prefix_threshold, prefix_cap, distance_cutoff, similarity_cutoff]
    end

    def cutoff_pairwise(query, target, scorer, cutoff)
      options = native_score_options(scorer, score_cutoff: cutoff)
      pairwise(query, target) do |left, right|
        __native_backend.score_cutoff(scorer, left, right, options)
      end
    end

    def native_scores(query, targets, scorer, matrix: nil, **kwargs)
      query = scalar_query(query)
      targets = target_array(targets)
      if matrix
        matrix_kwargs_clean(kwargs.fetch(:match_score, 2), kwargs.fetch(:mismatch_score, -1), kwargs[:width])
        local = [Scorer::SMITH_WATERMAN, Scorer::SMITH_WATERMAN_NORMALIZED].include?(scorer)
        config = native_matrix_options(
          matrix, local, gap_score: kwargs.fetch(:gap_score, -1),
          gap_open_score: kwargs[:gap_open_score], gap_extend_score: kwargs[:gap_extend_score]
        )
        scores = __native_backend.matrix_scores(query, targets, config)
        if [Scorer::SMITH_WATERMAN_NORMALIZED, Scorer::NEEDLEMAN_WUNSCH_NORMALIZED].include?(scorer)
          return normalize_alignment_result(scores, query, targets, local, kwargs.fetch(:match_score, 2))
        end
        return scores
      end
      options = native_score_options(scorer, **kwargs)
      __native_backend.batch_scores(scorer, query, targets, options)
    end

    def scorer_table
      @scorer_table ||= [
        ScorerEntry.new(names: %w[levenshtein levenshtein_score], id: 0,
                        batch_method: :levenshtein_scores, higher: false, normalized: false),
        ScorerEntry.new(names: %w[levenshtein_normalized levenshtein_normalized_score], id: 1,
                        batch_method: :levenshtein_normalized_scores, higher: true, normalized: true),
        ScorerEntry.new(names: %w[damerau_levenshtein osa damerau_levenshtein_score], id: 2,
                        batch_method: :damerau_levenshtein_scores, higher: false, normalized: false),
        ScorerEntry.new(names: %w[damerau_levenshtein_normalized osa_normalized], id: 3,
                        batch_method: :damerau_levenshtein_normalized_scores, higher: true, normalized: true),
        ScorerEntry.new(names: %w[hamming hamming_score], id: 4,
                        batch_method: :hamming_scores, higher: false, normalized: false),
        ScorerEntry.new(names: %w[hamming_normalized hamming_normalized_score], id: 5,
                        batch_method: :hamming_normalized_scores, higher: true, normalized: true),
        ScorerEntry.new(names: %w[jaro jaro_similarity], id: 6,
                        batch_method: :jaro_similarities, higher: true, normalized: true),
        ScorerEntry.new(names: %w[jaro_winkler jaro_winkler_similarity], id: 7,
                        batch_method: :jaro_winkler_similarities, higher: true, normalized: true),
        ScorerEntry.new(names: %w[indel indel_score], id: 8,
                        batch_method: :indel_scores, higher: false, normalized: false),
        ScorerEntry.new(names: %w[indel_normalized indel_normalized_score], id: 9,
                        batch_method: :indel_normalized_scores, higher: true, normalized: true),
        ScorerEntry.new(names: %w[true_damerau_levenshtein true_damerau_levenshtein_score], id: 10,
                        batch_method: :true_damerau_levenshtein_scores, higher: false, normalized: false),
        ScorerEntry.new(names: %w[true_damerau_levenshtein_normalized], id: 11,
                        batch_method: :true_damerau_levenshtein_normalized_scores, higher: true, normalized: true),
        ScorerEntry.new(names: %w[sw smith_waterman smith-waterman local smith_waterman_score], id: 12,
                        batch_method: :smith_waterman_scores, higher: true, normalized: false),
        ScorerEntry.new(names: %w[smith_waterman_normalized], id: 13,
                        batch_method: :smith_waterman_normalized_scores, higher: true, normalized: true),
        ScorerEntry.new(names: %w[nw needleman_wunsch needleman-wunsch global needleman_wunsch_score], id: 14,
                        batch_method: :needleman_wunsch_scores, higher: true, normalized: false),
        ScorerEntry.new(names: %w[needleman_wunsch_normalized], id: 15,
                        batch_method: :needleman_wunsch_normalized_scores, higher: true, normalized: true)
      ].freeze
    end

    def resolve_scorer(scorer)
      if scorer.respond_to?(:call)
        name = scorer.respond_to?(:name) ? scorer.name.to_s : ""
        entry = scorer_table.find { |candidate| candidate.batch_method.to_s == name }
        return entry if entry
        raise ArgumentError, "unknown stride-align scorer function"
      end
      entry = if scorer.is_a?(Numeric)
                scorer_table.find { |candidate| candidate.id == scorer.to_i }
              else
                name = scorer.to_s.downcase
                scorer_table.find { |candidate| candidate.names.include?(name) }
              end
      entry || raise(ArgumentError, "unknown stride-align scorer")
    end

    def ranked(targets, scores, k, higher)
      k = [non_negative_integer(k, "k"), scores.length].min
      return [] if k.zero?

      if k == 1
        best = nil
        scores.each_index do |index|
          next if scores[index].nil?
          if best.nil? || (higher ? scores[index] > scores[best] : scores[index] < scores[best])
            best = index
          end
        end
        indices = best.nil? ? [] : [best]
      else
        indices = scores.each_index.lazy.reject { |index| scores[index].nil? }.min_by(k) do |index|
          [higher ? -scores[index] : scores[index], index]
        end
      end
      indices.map { |index| { target: targets[index], score: scores[index], index: index } }
    end

    def top_k(query, targets, scorer, k: 5, **kwargs)
      query = scalar_query(query)
      targets = target_array(targets)
      k = [non_negative_integer(k, "k"), targets.length].min
      entry = resolve_scorer(scorer)
      return [] if k.zero?
      if kwargs[:matrix]
        return ranked(targets, native_scores(query, targets, entry.id, **kwargs), k, entry.higher)
      end
      native_top_k(query, targets, entry, k, native_score_options(entry.id, **kwargs))
    end

    def native_top_k(query, targets, entry, k, options, pruning: true, skip_invalid_hamming: false)
      return [] if k.zero?
      __native_backend.batch_top_k(
        entry.id, query, targets, k, options, pruning, skip_invalid_hamming
      ).map do |index, score|
        { target: targets[index], score: score, index: index }
      end
    end

    def best(query, targets, scorer, **kwargs)
      top_k(query, targets, scorer, k: 1, **kwargs).first
    end
  end
end
