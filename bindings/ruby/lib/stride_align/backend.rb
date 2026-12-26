# frozen_string_literal: true

module StrideAlign
  module BackendKind
    GENERIC = "generic"
    SWAR = "swar"
    X86_SSE41 = "sse41"
    X86_AVX2 = "avx2"
    X86_AVX512BWVL = "avx512bwvl"
    X86_AVX10_256 = "avx10_256"
    X86_AVX10_512 = "avx10_512"
    LINUX_AARCH64_NEON = "neon"
    LINUX_AARCH64_SVE = "sve"
    LINUX_AARCH64_SVE2 = "sve2"
    MACOS_ARM64_NEON = "neon"
    LINUX_LOONGARCH64_LSX = "lsx"
    LINUX_LOONGARCH64_LASX = "lasx"
    LINUX_POWERPC64_VSX = "vsx"
    LINUX_RISCV64_RVV = "rvv"
  end

  BackendRecord = Struct.new(:kind, :name, :compiled, :available, keyword_init: true)

  class << self
    def stride_backend
      @backend_name
    end

    def stride_available_backends
      __available_backend_names.dup
    end

    def available_backends
      stride_available_backends.map do |name|
        BackendRecord.new(kind: name, name: name, compiled: true, available: true)
      end
    end

    def backend_is_available(kind)
      __available_backend_names.include?(kind.to_s)
    end

    def detect_best_backend
      stride_backend
    end
  end
end
