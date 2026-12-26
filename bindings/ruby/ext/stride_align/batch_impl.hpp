#pragma once

// Included inside backend_impl.hpp's anonymous namespace. All Ruby values are
// copied before releasing the GVL; the worker only touches owned C++ data.
template <typename Function>
void without_gvl(Function&& function) {
  struct Work {
    Function& function;
    std::exception_ptr error;
  } work{function, {}};
  int state = 0;
  rb_protect(
      [](VALUE opaque) -> VALUE {
        rb_thread_call_without_gvl(
            [](void* pointer) -> void* {
              auto& task = *static_cast<Work*>(pointer);
              try {
                task.function();
              } catch (...) {
                task.error = std::current_exception();
              }
              return nullptr;
            },
            reinterpret_cast<void*>(opaque), RUBY_UBF_IO, nullptr);
        return Qnil;
      },
      reinterpret_cast<VALUE>(&work), &state);
  // Unwind the C++ buffers before propagating Ruby interrupts/exceptions.
  if (state != 0) throw RubyJump{state};
  if (work.error) std::rethrow_exception(work.error);
}

namespace ruby_batch = ::stride_align::batch;

ruby_batch::Scorer batch_scorer(VALUE value) {
  const auto id = size_value(value, "scorer");
  if (id > 15U) throw std::invalid_argument("unknown scorer");
  return static_cast<ruby_batch::Scorer>(id);
}

struct BatchOptions {
  ruby_batch::ScoreOptions scoring;
  std::optional<std::size_t> distance_cutoff;
  std::optional<double> similarity_cutoff;

  explicit BatchOptions(VALUE values) {
    if (!RB_TYPE_P(values, T_ARRAY) || RARRAY_LEN(values) != 9) {
      throw std::invalid_argument("expected nine batch options");
    }
    scoring.match_score = score_value(rb_ary_entry(values, 0), "match_score");
    scoring.mismatch_score = score_value(rb_ary_entry(values, 1), "mismatch_score");
    scoring.gap_open_score = score_value(rb_ary_entry(values, 2), "gap_open_score");
    scoring.gap_extend_score = score_value(rb_ary_entry(values, 3), "gap_extend_score");
    scoring.prefix_weight = numeric_value(rb_ary_entry(values, 4), "prefix_weight");
    scoring.prefix_threshold = numeric_value(rb_ary_entry(values, 5), "prefix_threshold");
    scoring.prefix_cap = size_value(rb_ary_entry(values, 6), "prefix_cap");
    const VALUE cutoff = rb_ary_entry(values, 7);
    if (!NIL_P(cutoff)) {
      if ((!RB_TYPE_P(cutoff, T_FIXNUM) && !RB_TYPE_P(cutoff, T_BIGNUM)) ||
          RTEST(rb_funcall(cutoff, rb_intern("<"), 1, INT2FIX(0)))) {
        throw std::invalid_argument("score_cutoff must be a non-negative integer");
      }
      // Ruby integers can exceed size_t. Such cutoffs cannot exclude any
      // representable distance, so leave the native cutoff disabled.
      if (!RTEST(rb_funcall(cutoff, rb_intern(">="), 1,
                           ULL2NUM(std::numeric_limits<std::size_t>::max())))) {
        distance_cutoff = static_cast<std::size_t>(NUM2ULL(cutoff));
      }
    }
    if (!NIL_P(rb_ary_entry(values, 8))) {
      similarity_cutoff = numeric_value(rb_ary_entry(values, 8), "score_cutoff");
      if (*similarity_cutoff < 0.0 || *similarity_cutoff > 1.0) {
        throw std::invalid_argument("score_cutoff must be between 0 and 1");
      }
    }
  }

  double score(ruby_batch::Scorer scorer, const std::string& query,
               const std::string& target) const {
    const auto pair = prepare_pair(query, target);
    auto limit = distance_cutoff;
    if (limit && *limit >= pair.query_size() + pair.target_size()) {
      limit.reset();
    }
    // Ruby's normalized Levenshtein API uses an integer distance cutoff.
    if (scorer == ruby_batch::Scorer::levenshtein_normalized && limit) {
      return ::stride_align::levenshtein::normalize(
          std::min(::stride_align::core::levenshtein_distance(pair, *limit),
                   *limit + 1U),
          pair.query_size(), pair.target_size());
    }
    double value = ruby_batch::score_prepared(
        scorer, pair, scoring, similarity_cutoff, limit);
    if (limit) value = std::min(value, static_cast<double>(*limit) + 1.0);
    return similarity_cutoff && value < *similarity_cutoff ? 0.0 : value;
  }

  ::stride_align::Score alignment_score(
      ruby_batch::Scorer scorer, const std::string& query,
      const std::string& target) const {
    const auto pair = prepare_pair(query, target);
    const bool local = scorer == ruby_batch::Scorer::smith_waterman;
    if (scoring.gap_open_score == scoring.gap_extend_score) {
      return local
          ? ::stride_align::core::smith_waterman_score(
                pair, scoring.match_score, scoring.mismatch_score, scoring.gap_open_score)
          : ::stride_align::core::needleman_wunsch_score(
                pair, scoring.match_score, scoring.mismatch_score, scoring.gap_open_score);
    }
    return local
        ? ::stride_align::core::smith_waterman_affine_score(
              pair, scoring.match_score, scoring.mismatch_score,
              scoring.gap_open_score, scoring.gap_extend_score)
        : ::stride_align::core::needleman_wunsch_affine_score(
              pair, scoring.match_score, scoring.mismatch_score,
              scoring.gap_open_score, scoring.gap_extend_score);
  }
};

bool integral_alignment(ruby_batch::Scorer scorer) {
  return scorer == ruby_batch::Scorer::smith_waterman ||
         scorer == ruby_batch::Scorer::needleman_wunsch;
}

std::vector<std::optional<ruby_batch::Text>> batch_texts(VALUE values) {
  if (!RB_TYPE_P(values, T_ARRAY)) {
    throw std::invalid_argument("targets must be an Array");
  }
  std::vector<std::optional<ruby_batch::Text>> result;
  result.reserve(static_cast<std::size_t>(RARRAY_LEN(values)));
  for (long index = 0; index < RARRAY_LEN(values); ++index) {
    const VALUE value = rb_ary_entry(values, index);
    if (NIL_P(value)) result.emplace_back(std::nullopt);
    else result.emplace_back(ruby_batch::Text(ruby_string(value, "target")));
  }
  return result;
}

VALUE batch_score_value(double value, ruby_batch::Scorer scorer) {
  return ruby_batch::is_normalized_or_similarity(scorer)
      ? DBL2NUM(value) : LL2NUM(static_cast<long long>(value));
}

VALUE rb_score_cutoff(VALUE, VALUE scorer_value, VALUE query, VALUE target,
                      VALUE option_values) {
  return guarded([&] {
    const auto scorer = batch_scorer(scorer_value);
    const BatchOptions options(option_values);
    if (NIL_P(query) || NIL_P(target)) return Qnil;
    const auto left = ruby_string(query, "query");
    const auto right = ruby_string(target, "target");
    double score = 0.0;
    without_gvl([&] { score = options.score(scorer, left, right); });
    return batch_score_value(score, scorer);
  });
}

VALUE rb_batch_scores(VALUE, VALUE scorer_value, VALUE query, VALUE targets,
                      VALUE option_values) {
  return guarded([&] {
    const auto scorer = batch_scorer(scorer_value);
    const BatchOptions options(option_values);
    const auto right = batch_texts(targets);
    const auto left = NIL_P(query) ? std::optional<std::string>{}
        : std::optional<std::string>{ruby_string(query, "query")};
    if (integral_alignment(scorer)) {
      // Raw alignment scores must not round through double above 2^53.
      std::vector<std::optional<::stride_align::Score>> scores(right.size());
      without_gvl([&] {
        if (!left) return;
        for (std::size_t index = 0; index < right.size(); ++index) {
          if (right[index]) {
            scores[index] = options.alignment_score(scorer, *left, right[index]->bytes);
          }
        }
      });
      VALUE result = rb_ary_new_capa(static_cast<long>(scores.size()));
      for (const auto& score : scores) rb_ary_push(result, score ? LL2NUM(*score) : Qnil);
      return result;
    }
    std::vector<std::optional<double>> scores(right.size());
    without_gvl([&] {
      if (!left) return;
      for (std::size_t index = 0; index < right.size(); ++index) {
        if (right[index]) scores[index] = options.score(scorer, *left, right[index]->bytes);
      }
    });
    VALUE result = rb_ary_new_capa(static_cast<long>(scores.size()));
    for (const auto& score : scores) {
      rb_ary_push(result, score ? batch_score_value(*score, scorer) : Qnil);
    }
    return result;
  });
}

VALUE rb_batch_top_k(VALUE, VALUE scorer_value, VALUE query, VALUE targets,
                     VALUE count, VALUE option_values, VALUE pruning,
                     VALUE skip_invalid_hamming) {
  return guarded([&] {
    const auto scorer = batch_scorer(scorer_value);
    const auto k = size_value(count, "k");
    const BatchOptions options(option_values);
    const auto right = batch_texts(targets);
    const auto left = NIL_P(query) ? std::optional<ruby_batch::Text>{}
        : std::optional<ruby_batch::Text>{ruby_batch::Text(ruby_string(query, "query"))};
    if (integral_alignment(scorer)) {
      struct Match {
        ::stride_align::Score score;
        std::size_t index;
      };
      std::vector<Match> matches;
      const auto better = [](const Match& a, const Match& b) {
        return a.score != b.score ? a.score > b.score : a.index < b.index;
      };
      without_gvl([&] {
        if (!left || k == 0) return;
        matches.reserve(std::min(k, right.size()));
        for (std::size_t index = 0; index < right.size(); ++index) {
          if (!right[index]) continue;
          const Match candidate{
              options.alignment_score(scorer, left->bytes, right[index]->bytes), index};
          if (matches.size() < k) {
            matches.push_back(candidate);
            std::push_heap(matches.begin(), matches.end(), better);
          } else if (better(candidate, matches.front())) {
            std::pop_heap(matches.begin(), matches.end(), better);
            matches.back() = candidate;
            std::push_heap(matches.begin(), matches.end(), better);
          }
        }
        std::sort(matches.begin(), matches.end(), better);
      });
      VALUE result = rb_ary_new_capa(static_cast<long>(matches.size()));
      for (const auto& match : matches) {
        rb_ary_push(result, rb_ary_new_from_args(2, ULL2NUM(match.index), LL2NUM(match.score)));
      }
      return result;
    }
    const bool higher = ruby_batch::higher_is_better(scorer);
    const bool skip_hamming = RTEST(skip_invalid_hamming);
    const bool prune = RTEST(pruning) && !options.distance_cutoff && !options.similarity_cutoff;
    std::vector<ruby_batch::RankedMatch> matches;
    without_gvl([&] {
      if (!left || k == 0) return;
      if (prune) {
        // The core calls with string_view; ASCII inputs can borrow their bytes.
        matches = ruby_batch::top_k_with(
            *left, right, scorer, k,
            prepare_pair, options.scoring, skip_hamming);
      } else {
        matches.reserve(std::min(k, right.size()));
        for (std::size_t index = 0; index < right.size(); ++index) {
          if (!right[index]) continue;
          if (skip_hamming && ruby_batch::is_hamming(scorer) &&
              left->length != right[index]->length) continue;
          ruby_batch::insert_ranked(matches,
              {options.score(scorer, left->bytes, right[index]->bytes), index}, k, higher);
        }
        std::sort(matches.begin(), matches.end(), [higher](const auto& a, const auto& b) {
          return ruby_batch::better_than(a, b, higher);
        });
      }
    });
    VALUE result = rb_ary_new_capa(static_cast<long>(matches.size()));
    for (const auto& match : matches) {
      rb_ary_push(result, rb_ary_new_from_args(
          2, ULL2NUM(match.index), batch_score_value(match.score, scorer)));
    }
    return result;
  });
}

struct RubyMatrix {
  std::unordered_map<std::uint32_t, std::uint16_t> indices;
  std::string values;
  std::size_t stride;
  std::uint16_t wildcard;
  ::stride_align::Score gap_open;
  ::stride_align::Score gap_extend;
  bool local;

  explicit RubyMatrix(VALUE config) {
    if (!RB_TYPE_P(config, T_ARRAY) || RARRAY_LEN(config) != 6) {
      throw std::invalid_argument("expected six matrix options");
    }
    const auto alphabet = ::stride_align::utf8::prepare_streaming(ruby_string(rb_ary_entry(config, 0), "alphabet"));
    stride = alphabet.size();
    if (stride == 0 || stride > 65536U) {
      throw std::invalid_argument("matrix alphabet must contain 1 to 65536 symbols");
    }
    for (std::size_t index = 0; index < stride; ++index) {
      if (!indices.emplace(alphabet[index], static_cast<std::uint16_t>(index)).second) {
        throw std::invalid_argument("alphabet has duplicate symbols");
      }
    }
    values = ruby_string(rb_ary_entry(config, 1), "matrix_bytes");
    if (stride > std::numeric_limits<std::size_t>::max() / stride ||
        values.size() != stride * stride) {
      throw std::invalid_argument("matrix dimensions must match the alphabet");
    }
    const auto wildcard_index = size_value(rb_ary_entry(config, 2), "wildcard_index");
    if (wildcard_index >= stride) throw std::invalid_argument("invalid wildcard index");
    wildcard = static_cast<std::uint16_t>(wildcard_index);
    gap_open = score_value(rb_ary_entry(config, 3), "gap_open_score");
    gap_extend = score_value(rb_ary_entry(config, 4), "gap_extend_score");
    local = RTEST(rb_ary_entry(config, 5));
  }

  std::vector<std::uint16_t> encode(const std::string& text) const {
    const auto points = ::stride_align::utf8::prepare_streaming(text);
    std::vector<std::uint16_t> result;
    result.reserve(points.size());
    for (const auto point : points) {
      const auto found = indices.find(point);
      result.push_back(found == indices.end() ? wildcard : found->second);
    }
    return result;
  }

  ::stride_align::Score operator()(std::uint16_t q, std::uint16_t t) const {
    return static_cast<std::int8_t>(values[q * stride + t]);
  }
};

VALUE rb_matrix_scores(VALUE, VALUE query, VALUE targets, VALUE config) {
  return guarded([&] {
    const RubyMatrix matrix(config);
    const auto right = batch_texts(targets);
    const auto left = NIL_P(query) ? std::optional<std::string>{}
        : std::optional<std::string>{ruby_string(query, "query")};
    std::vector<std::optional<::stride_align::Score>> scores(right.size());
    without_gvl([&] {
      if (!left) return;
      const auto q = matrix.encode(*left);
      for (std::size_t index = 0; index < right.size(); ++index) {
        if (!right[index]) continue;
        const auto t = matrix.encode(right[index]->bytes);
        scores[index] = matrix.local
            ? ::stride_align::core::substitution_matrix_affine_score<true>(q, t, matrix, matrix.gap_open, matrix.gap_extend)
            : ::stride_align::core::substitution_matrix_affine_score<false>(q, t, matrix, matrix.gap_open, matrix.gap_extend);
      }
    });
    VALUE result = rb_ary_new_capa(static_cast<long>(scores.size()));
    for (const auto& score : scores) rb_ary_push(result, score ? LL2NUM(*score) : Qnil);
    return result;
  });
}

VALUE rb_matrix_path(VALUE, VALUE query, VALUE target, VALUE config) {
  return guarded([&] {
    const RubyMatrix matrix(config);
    const auto left = ruby_string(query, "query");
    const auto right = ruby_string(target, "target");
    ::stride_align::AlignmentPath path;
    without_gvl([&] {
      const auto q = matrix.encode(left);
      const auto t = matrix.encode(right);
      path = matrix.local
          ? ::stride_align::core::substitution_matrix_affine_path<true>(q, t, matrix, matrix.gap_open, matrix.gap_extend)
          : ::stride_align::core::substitution_matrix_affine_path<false>(q, t, matrix, matrix.gap_open, matrix.gap_extend);
    });
    VALUE result = rb_hash_new();
    const auto set = [&](const char* name, VALUE value) {
      rb_hash_aset(result, ID2SYM(rb_intern(name)), value);
    };
    set("score", LL2NUM(path.score));
    set("query_start", ULL2NUM(path.query_start));
    set("query_end", ULL2NUM(path.query_end));
    set("target_start", ULL2NUM(path.target_start));
    set("target_end", ULL2NUM(path.target_end));
    set("operations", rb_utf8_str_new(path.operations.data(), static_cast<long>(path.operations.size())));
    set("cigar", rb_utf8_str_new(path.cigar.data(), static_cast<long>(path.cigar.size())));
    set("matches", ULL2NUM(path.matches));
    set("mismatches", ULL2NUM(path.mismatches));
    set("insertions", ULL2NUM(path.insertions));
    set("deletions", ULL2NUM(path.deletions));
    set("aligned_length", ULL2NUM(path.aligned_length));
    return result;
  });
}
