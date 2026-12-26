# frozen_string_literal: true

module StrideAlign
  module MetaphoneVariant
    PHILIPS = 0
    JELLYFISH = 1
  end

  module DoubleMetaphoneVariant
    COMMONS = 0
    PYTHON = 1
  end

  module BmpmRuleType
    APPROX = 0
    EXACT = 1
  end

  class << self
    def lcs_length(query, target)
      pairwise(query, target) { |left, right| __primary_backend.lcs_length(left, right) }
    end

    def lcs_substring_length(query, target)
      pairwise(query, target) do |left, right|
        __primary_backend.lcs_substring_length(left, right)
      end
    end

    def lcs_substring(query, target)
      pairwise(query, target) { |left, right| __primary_backend.lcs_substring(left, right) }
    end

    def jaccard(query, target, n: 2)
      pairwise(query, target) { |left, right| __primary_backend.jaccard(left, right, n) }
    end

    def dice(query, target, n: 2)
      pairwise(query, target) { |left, right| __primary_backend.dice(left, right, n) }
    end

    def cosine(query, target, n: 2)
      pairwise(query, target) { |left, right| __primary_backend.cosine(left, right, n) }
    end

    def overlap(query, target, n: 2)
      pairwise(query, target) { |left, right| __primary_backend.overlap(left, right, n) }
    end

    def jaccard_similarities(query, targets, n: 2)
      one_to_many(query, targets) { |left, right| jaccard(left, right, n: n) }
    end

    def dice_similarities(query, targets, n: 2)
      one_to_many(query, targets) { |left, right| dice(left, right, n: n) }
    end

    def cosine_similarities(query, targets, n: 2)
      one_to_many(query, targets) { |left, right| cosine(left, right, n: n) }
    end

    def overlap_similarities(query, targets, n: 2)
      one_to_many(query, targets) { |left, right| overlap(left, right, n: n) }
    end

    def ratcliff_obershelp_similarity(query, target)
      pairwise(query, target) do |left, right|
        __primary_backend.ratcliff_obershelp(left, right)
      end
    end

    def ratcliff_obershelp_similarities(query, targets)
      one_to_many(query, targets) do |left, right|
        ratcliff_obershelp_similarity(left, right)
      end
    end

    def partial_ratio(query, target, processor: nil)
      processed_pairwise(query, target, processor) do |left, right|
        __primary_backend.partial_ratio(left, right)
      end
    end

    def token_sort_ratio(query, target, processor: nil)
      processed_pairwise(query, target, processor) do |left, right|
        __primary_backend.token_sort_ratio(left, right)
      end
    end

    def token_set_ratio(query, target, processor: nil)
      processed_pairwise(query, target, processor) do |left, right|
        __primary_backend.token_set_ratio(left, right)
      end
    end

    def partial_token_sort_ratio(query, target, processor: nil)
      processed_pairwise(query, target, processor) do |left, right|
        __primary_backend.partial_token_sort_ratio(left, right)
      end
    end

    def partial_token_set_ratio(query, target, processor: nil)
      processed_pairwise(query, target, processor) do |left, right|
        __primary_backend.partial_token_set_ratio(left, right)
      end
    end

    def WRatio(query, target, processor: nil)
      processed_pairwise(query, target, processor) do |left, right|
        if left.nil? || right.nil?
          nil
        elsif left.empty? && right.empty?
          1.0
        else
          __primary_backend.wratio(left, right)
        end
      end
    end

    def monge_elkan(query, target, inner: :jaro, processor: nil,
                    symmetric: false)
      query = scalar_query(query)
      target = scalar_query(target)
      raise ArgumentError, "query and target cannot be nil" if query.nil? || target.nil?
      query = apply_processor(query, processor)
      target = apply_processor(target, processor)
      scorer = resolve_inner_scorer(inner)
      left = query.split
      right = target.split
      return 1.0 if left.empty? && right.empty?
      return 0.0 if left.empty? || right.empty?

      forward = monge_direction(left, right, scorer)
      return forward unless symmetric
      (forward + monge_direction(right, left, scorer)) / 2.0
    end

    def soundex(input)
      unary(input) { |value| __primary_backend.soundex(value) }
    end

    def soundex_equal(query, target)
      phonetic_equal(query, target, :soundex, MetaphoneVariant::PHILIPS)
    end

    def metaphone(input, variant: MetaphoneVariant::PHILIPS)
      unary(input) { |value| __primary_backend.metaphone(value, variant) }
    end

    def metaphone_equal(query, target, variant: MetaphoneVariant::PHILIPS)
      phonetic_equal(query, target, :metaphone, variant)
    end

    def nysiis(input)
      unary(input) { |value| __primary_backend.nysiis(value) }
    end

    def nysiis_equal(query, target)
      phonetic_equal(query, target, :nysiis, MetaphoneVariant::PHILIPS)
    end

    def match_rating_codex(input)
      unary(input) { |value| __primary_backend.match_rating_codex(value) }
    end

    def match_rating_compare(query, target)
      pairwise(query, target) do |left, right|
        __primary_backend.match_rating_compare(left, right)
      end
    end

    def caverphone(input)
      unary(input) { |value| __primary_backend.caverphone(value) }
    end

    def cologne_phonetic(input)
      unary(input) { |value| __primary_backend.cologne_phonetic(value) }
    end

    def daitch_mokotoff(input, branching: true, folding: true)
      unary(input) do |value|
        __primary_backend.daitch_mokotoff(value, branching, folding)
      end
    end

    def double_metaphone(input, max_length: 64,
                         variant: DoubleMetaphoneVariant::COMMONS)
      unary(input) do |value|
        result = __primary_backend.double_metaphone(value, max_length, variant)
        result.nil? ? nil : { primary: result[0], alternate: result[1] }
      end
    end

    def beider_morse(input, rule_type: BmpmRuleType::APPROX,
                     concat: true, max_phonemes: 20)
      register_bmpm_resources
      unary(input) do |value|
        __primary_backend.beider_morse(value, rule_type, concat, max_phonemes)
      end
    end

    def dtw(query, target, window: nil, distance: nil, score_cutoff: nil)
      unless query.is_a?(Array) && target.is_a?(Array)
        raise ArgumentError, "query and target must be numeric Arrays"
      end
      distance ||= query.all? { |value| value.is_a?(Integer) } ? "l1" : "l2_squared"
      __primary_backend.dtw(query, target, window, distance.to_s, score_cutoff)
    end

    def dtw_distances(query, targets, window: nil, distance: nil,
                      score_cutoff: nil)
      raise ArgumentError, "targets must be an Array of numeric Arrays" unless targets.is_a?(Array)
      targets.map do |target|
        dtw(
          query, target, window: window, distance: distance,
          score_cutoff: score_cutoff
        )
      end
    end

    private

    def apply_processor(value, processor)
      return value if processor.nil? || value.nil?
      raise ArgumentError, "processor must respond to call or be nil" unless processor.respond_to?(:call)
      result = processor.call(value)
      raise ArgumentError, "processor must return one non-nil String" unless result.is_a?(String)
      result.encode(Encoding::UTF_8)
    end

    def processed_pairwise(query, target, processor)
      pairwise(query, target) do |left, right|
        yield(apply_processor(left, processor), apply_processor(right, processor))
      end
    end

    def resolve_inner_scorer(inner)
      return inner if inner.respond_to?(:call)
      case inner.to_s
      when "jaro" then method(:jaro_similarity)
      when "jaro_winkler" then method(:jaro_winkler_similarity)
      when "levenshtein_ratio" then method(:levenshtein_normalized_score)
      when "indel_ratio" then method(:indel_normalized_score)
      else
        raise ArgumentError, "unknown inner similarity: #{inner}"
      end
    end

    def monge_direction(left, right, scorer)
      left.sum do |token|
        right.map do |candidate|
          value = scorer.call(token, candidate)
          unless value.is_a?(Numeric) && value.finite?
            raise ArgumentError, "inner must return one finite numeric score"
          end
          value.to_f
        end.max
      end / left.length.to_f
    end

    def phonetic_equal(query, target, algorithm, variant)
      pairwise(query, target) do |left, right|
        if left.nil? || right.nil?
          nil
        else
          left_code, right_code, equal = case algorithm
                                         when :soundex
                                           [__primary_backend.soundex(left),
                                            __primary_backend.soundex(right),
                                            __primary_backend.soundex_equal(left, right)]
                                         when :metaphone
                                           [__primary_backend.metaphone(left, variant),
                                            __primary_backend.metaphone(right, variant),
                                            __primary_backend.metaphone_equal(left, right, variant)]
                                         else
                                           [__primary_backend.nysiis(left),
                                            __primary_backend.nysiis(right),
                                            __primary_backend.nysiis_equal(left, right)]
                                         end
          !left_code.empty? && !right_code.empty? && equal
        end
      end
    end

    def register_bmpm_resources
      return if @bmpm_registered
      directory = __data_directory("bmpm_data")
      resources = Dir[File.join(directory, "*.txt")].each_with_object({}) do |path, output|
        output[File.basename(path, ".txt")] = File.binread(path)
      end
      raise LoadError, "stride-align BMPM rule resources are missing" if resources.empty?
      __primary_backend.bmpm_register(resources)
      @bmpm_registered = true
    end
  end
end
