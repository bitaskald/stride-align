#pragma once

// Every Ruby native backend is a separate importable extension compiled for
// exactly one ISA.  Keep the selected profile and compiler feature macros in
// lock-step so a mislabeled binary fails while the gem is being built rather
// than crashing on a user's machine.

#if (defined(STRIDE_ALIGN_RUBY_TARGET_GENERIC) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_SSE41) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_AVX2) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_AVX512BWVL) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_NEON) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_SVE) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_SVE2) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_LSX) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_LASX) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_VSX) + \
     defined(STRIDE_ALIGN_RUBY_TARGET_RVV)) != 1
#error "Exactly one Ruby backend target must be selected"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_GENERIC) && \
    (defined(__x86_64__) || defined(__i386__)) && \
    (defined(__AVX__) || defined(__AVX2__) || defined(__AVX512F__))
#error "The generic x86 Ruby backend unexpectedly enables AVX"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_GENERIC) && defined(__loongarch__) && \
    (defined(__loongarch_sx) || defined(__loongarch_asx))
#error "The generic LoongArch Ruby backend unexpectedly enables LSX or LASX"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_SSE41) && \
    (!defined(__SSE4_1__) || defined(__AVX__))
#error "The SSE4.1 Ruby backend must select SSE4.1 without AVX"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_AVX2) && \
    (!defined(__AVX2__) || !defined(__BMI__) || !defined(__BMI2__) || \
     !defined(__F16C__) || !defined(__FMA__) || !defined(__LZCNT__) || \
     !defined(__MOVBE__) || defined(__AVX512F__))
#error "The AVX2 Ruby backend must select the x86-64-v3 feature set"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_AVX512BWVL) && \
    (!defined(__AVX512F__) || !defined(__AVX512BW__) || \
     !defined(__AVX512CD__) || !defined(__AVX512VL__) || \
     !defined(__AVX512DQ__))
#error "The AVX-512 Ruby backend requires the x86-64-v4 feature set"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_NEON) && \
    !defined(__ARM_NEON) && !defined(__ARM_NEON__)
#error "The NEON Ruby backend did not select NEON"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_SVE) && \
    (!defined(__ARM_FEATURE_SVE) || defined(__ARM_FEATURE_SVE2))
#error "The SVE Ruby backend must select SVE without SVE2"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_SVE2) && !defined(__ARM_FEATURE_SVE2)
#error "The SVE2 Ruby backend did not select SVE2"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_LSX) && \
    (!defined(__loongarch_sx) || defined(__loongarch_asx))
#error "The LSX Ruby backend must select LSX without LASX"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_LASX) && \
    (!defined(__loongarch_sx) || !defined(__loongarch_asx))
#error "The LASX Ruby backend did not select LASX"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_VSX) && !defined(__VSX__)
#error "The VSX Ruby backend did not select VSX"
#endif

#if defined(STRIDE_ALIGN_RUBY_TARGET_RVV) && !defined(__riscv_vector)
#error "The RVV Ruby backend did not select the vector extension"
#endif
