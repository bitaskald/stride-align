#include <cstddef>
#include <string>

#if defined(__linux__)
#include <sys/auxv.h>
#endif

#if defined(__linux__) && (defined(__aarch64__) || defined(__arm__))
#include <asm/hwcap.h>
#include <sys/prctl.h>
#if __has_include(<linux/prctl.h>)
#include <linux/prctl.h>
#endif
#endif

#if defined(__linux__) && defined(__loongarch__)
#include <asm/hwcap.h>
#endif

#if defined(__linux__) && \
    (defined(__powerpc64__) || defined(__ppc64__) || defined(__PPC64__))
#include <asm/cputable.h>
#endif

#if defined(__linux__) && defined(__riscv)
#include <asm/hwcap.h>
#endif

namespace {

bool has_sse41() {
#if defined(__x86_64__) || defined(__i386__)
  return __builtin_cpu_supports("sse4.1");
#else
  return false;
#endif
}

bool has_x86_v3() {
#if defined(__x86_64__) || defined(__i386__)
  return __builtin_cpu_supports("avx2") &&
      __builtin_cpu_supports("bmi") &&
      __builtin_cpu_supports("bmi2") &&
      __builtin_cpu_supports("f16c") &&
      __builtin_cpu_supports("fma") &&
      __builtin_cpu_supports("lzcnt") &&
      __builtin_cpu_supports("movbe");
#else
  return false;
#endif
}

bool has_x86_v4() {
#if defined(__x86_64__) || defined(__i386__)
  return has_x86_v3() &&
      __builtin_cpu_supports("avx512f") &&
      __builtin_cpu_supports("avx512bw") &&
      __builtin_cpu_supports("avx512cd") &&
      __builtin_cpu_supports("avx512vl") &&
      __builtin_cpu_supports("avx512dq");
#else
  return false;
#endif
}

bool has_neon() {
#if defined(__APPLE__) && defined(__aarch64__)
  return true;
#elif defined(__linux__) && defined(__aarch64__) && defined(HWCAP_ASIMD)
  return (getauxval(AT_HWCAP) & HWCAP_ASIMD) != 0;
#else
  return false;
#endif
}

bool has_sve(bool sve2) {
#if defined(__linux__) && defined(__aarch64__) && defined(HWCAP_SVE) && \
    defined(PR_SVE_GET_VL) && defined(PR_SVE_VL_LEN_MASK)
  if ((getauxval(AT_HWCAP) & HWCAP_SVE) == 0) return false;
#if defined(HWCAP2_SVE2)
  if (sve2 && (getauxval(AT_HWCAP2) & HWCAP2_SVE2) == 0) return false;
#else
  if (sve2) return false;
#endif
  const int vector_length = prctl(PR_SVE_GET_VL);
  return vector_length >= 0 &&
      (vector_length & PR_SVE_VL_LEN_MASK) == 16;
#else
  (void)sve2;
  return false;
#endif
}

bool has_lsx() {
#if defined(__linux__) && defined(__loongarch__) && defined(HWCAP_LOONGARCH_LSX)
  return (getauxval(AT_HWCAP) & HWCAP_LOONGARCH_LSX) != 0;
#else
  return false;
#endif
}

bool has_lasx() {
#if defined(__linux__) && defined(__loongarch__) && defined(HWCAP_LOONGARCH_LASX)
  return (getauxval(AT_HWCAP) & HWCAP_LOONGARCH_LASX) != 0;
#else
  return false;
#endif
}

bool has_vsx() {
#if defined(__linux__) && \
    (defined(__powerpc64__) || defined(__ppc64__) || defined(__PPC64__)) && \
    defined(PPC_FEATURE_HAS_VSX)
  return (getauxval(AT_HWCAP) & PPC_FEATURE_HAS_VSX) != 0;
#else
  return false;
#endif
}

bool has_rvv() {
#if defined(__linux__) && defined(__riscv) && defined(COMPAT_HWCAP_ISA_V)
  return (getauxval(AT_HWCAP) & COMPAT_HWCAP_ISA_V) != 0;
#elif defined(__linux__) && defined(__riscv) && defined(HWCAP_ISA_V)
  return (getauxval(AT_HWCAP) & HWCAP_ISA_V) != 0;
#else
  return false;
#endif
}

void add(std::string& result, const char* name) {
  if (!result.empty()) result.push_back(',');
  result.append(name);
}

}  // namespace

extern "C" const char* stride_rust_backend_candidates() {
  static const std::string candidates = [] {
#if defined(__x86_64__) || defined(__i386__)
    __builtin_cpu_init();
#endif
    std::string result;
#if defined(STRIDE_ALIGN_RUST_HAVE_AVX512BWVL)
    if (has_x86_v4()) add(result, "avx512bwvl");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_AVX2)
    if (has_x86_v3()) add(result, "avx2");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_SSE41)
    if (has_sse41()) add(result, "sse41");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_SVE2)
    if (has_sve(true)) add(result, "sve2");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_SVE)
    if (has_sve(false)) add(result, "sve");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_NEON)
    if (has_neon()) add(result, "neon");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_LASX)
    if (has_lasx()) add(result, "lasx");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_LSX)
    if (has_lsx()) add(result, "lsx");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_VSX)
    if (has_vsx()) add(result, "vsx");
#endif
#if defined(STRIDE_ALIGN_RUST_HAVE_RVV)
    if (has_rvv()) add(result, "rvv");
#endif
    add(result, "generic");
    return result;
  }();
  return candidates.c_str();
}
