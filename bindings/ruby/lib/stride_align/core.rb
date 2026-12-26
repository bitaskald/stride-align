# frozen_string_literal: true

module StrideAlign
  class << self
    private

    def utf8_string(value, name)
      return nil if value.nil?
      raise ArgumentError, "#{name} must be a String or nil" unless value.is_a?(String)

      value.encoding == Encoding::UTF_8 ? value : value.encode(Encoding::UTF_8)
    end

    def pairwise(query, target)
      query_is_array = query.is_a?(Array)
      target_is_array = target.is_a?(Array)
      queries = query_is_array ? query : [query]
      targets = target_is_array ? target : [target]

      output_size = if queries.length == targets.length
                      queries.length
                    elsif queries.length == 1
                      targets.length
                    elsif targets.length == 1
                      queries.length
                    else
                      raise ArgumentError,
                            "query and target must have equal lengths, or one must have length one"
                    end

      output = Array.new(output_size) do |index|
        left = queries.length == 1 ? queries[0] : queries[index]
        right = targets.length == 1 ? targets[0] : targets[index]
        yield(utf8_string(left, "query"), utf8_string(right, "target"))
      end
      query_is_array || target_is_array ? output : output[0]
    end

    def unary(input)
      is_array = input.is_a?(Array)
      values = is_array ? input : [input]
      output = values.map { |value| yield(utf8_string(value, "input")) }
      is_array ? output : output[0]
    end

    def scalar_query(query)
      return nil if query.nil?
      raise ArgumentError, "query must be one String or nil" unless query.is_a?(String)

      utf8_string(query, "query")
    end

    def target_array(targets)
      raise ArgumentError, "targets must be an Array" unless targets.is_a?(Array)

      targets.map { |target| utf8_string(target, "target") }
    end

    def non_negative_integer(value, name)
      unless value.is_a?(Numeric) && value.finite? && value >= 0 && value == value.to_i
        raise ArgumentError, "#{name} must be one non-negative integer"
      end
      value.to_i
    end

    def finite_number(value, name)
      unless value.is_a?(Numeric) && value.finite?
        raise ArgumentError, "#{name} must be one finite number"
      end
      value
    end

    public

    def stride_levenshtein(query, target)
      pairwise(query, target) { |left, right| __native_backend.levenshtein(left, right) }
    end

    def stride_levenshtein_similarity(query, target)
      pairwise(query, target) do |left, right|
        __native_backend.levenshtein_similarity(left, right)
      end
    end

    def stride_osa(query, target)
      pairwise(query, target) { |left, right| __native_backend.osa(left, right) }
    end

    def stride_osa_similarity(query, target)
      pairwise(query, target) { |left, right| __native_backend.osa_similarity(left, right) }
    end

    def stride_true_damerau_levenshtein(query, target)
      pairwise(query, target) do |left, right|
        __native_backend.true_damerau_levenshtein(left, right)
      end
    end

    def stride_true_damerau_levenshtein_similarity(query, target)
      pairwise(query, target) do |left, right|
        __native_backend.true_damerau_levenshtein_similarity(left, right)
      end
    end

    def stride_indel(query, target)
      pairwise(query, target) { |left, right| __native_backend.indel(left, right) }
    end

    def stride_indel_similarity(query, target)
      pairwise(query, target) do |left, right|
        __native_backend.indel_similarity(left, right)
      end
    end

    def stride_hamming(query, target)
      pairwise(query, target) { |left, right| __native_backend.hamming(left, right) }
    end

    def stride_hamming_similarity(query, target)
      pairwise(query, target) do |left, right|
        __native_backend.hamming_similarity(left, right)
      end
    end

    def stride_jaro(query, target)
      pairwise(query, target) { |left, right| __native_backend.jaro(left, right) }
    end

    def stride_jaro_winkler(query, target, prefix_weight: 0.1,
                            prefix_threshold: 0.7, prefix_cap: 4)
      pairwise(query, target) do |left, right|
        __native_backend.jaro_winkler(
          left, right, prefix_weight, prefix_threshold, prefix_cap
        )
      end
    end

    def stride_smith_waterman(query, target, match_score: 2,
                              mismatch_score: -1, gap_score: -1)
      pairwise(query, target) do |left, right|
        __native_backend.smith_waterman(
          left, right, match_score, mismatch_score, gap_score
        )
      end
    end

    def stride_needleman_wunsch(query, target, match_score: 2,
                                mismatch_score: -1, gap_score: -1)
      pairwise(query, target) do |left, right|
        __native_backend.needleman_wunsch(
          left, right, match_score, mismatch_score, gap_score
        )
      end
    end

    def stride_smith_waterman_affine(query, target, match_score: 2,
                                     mismatch_score: -1,
                                     gap_open_score: -2,
                                     gap_extend_score: -1)
      pairwise(query, target) do |left, right|
        __native_backend.smith_waterman_affine(
          left, right, match_score, mismatch_score,
          gap_open_score, gap_extend_score
        )
      end
    end

    def stride_needleman_wunsch_affine(query, target, match_score: 2,
                                       mismatch_score: -1,
                                       gap_open_score: -2,
                                       gap_extend_score: -1)
      pairwise(query, target) do |left, right|
        __native_backend.needleman_wunsch_affine(
          left, right, match_score, mismatch_score,
          gap_open_score, gap_extend_score
        )
      end
    end
  end
end
