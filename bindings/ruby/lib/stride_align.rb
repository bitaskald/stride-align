# frozen_string_literal: true

require_relative "stride_align/version"
require "stride_align/_generic"

module StrideAlign
  NATIVE_MODULES = {
    "generic" => "Generic",
    "sse41" => "Sse41",
    "avx2" => "Avx2",
    "avx512bwvl" => "Avx512bwvl",
    "neon" => "Neon",
    "sve" => "Sve",
    "sve2" => "Sve2",
    "lsx" => "Lsx",
    "lasx" => "Lasx",
    "vsx" => "Vsx",
    "rvv" => "Rvv"
  }.freeze

  @primary_backend = Native::Generic
  @available_backend_names = @primary_backend.backend_candidates
                                             .map { |name| name.freeze }
                                             .freeze
  requested_backend = ENV.fetch("STRIDE_ALIGN_RUBY_BACKEND", "").strip

  if !requested_backend.empty? && !@available_backend_names.include?(requested_backend)
    raise LoadError,
          "requested stride-align backend is unavailable or CPU-incompatible: " \
          "#{requested_backend}; compatible packaged backends: " \
          "#{@available_backend_names.join(', ')}"
  end

  dispatch_order = requested_backend.empty? ? @available_backend_names : [requested_backend]
  @backend_name = "generic"
  @native_backend = @primary_backend

  dispatch_order.each do |candidate|
    break if candidate == "generic"

    begin
      require "stride_align/_#{candidate}"
      @backend_name = candidate
      @native_backend = Native.const_get(NATIVE_MODULES.fetch(candidate), false)
      break
    rescue LoadError
      raise if !requested_backend.empty?
    end
  end

  class << self
    def __native_backend
      @native_backend
    end

    def __primary_backend
      @primary_backend
    end

    def __available_backend_names
      @available_backend_names
    end

    def __data_directory(kind)
      installed = File.expand_path("../data/#{kind}", __dir__)
      return installed if File.directory?(installed)

      repository_relative = case kind
                            when "keyboard_data"
                              "../../../src/stride_align/matrices/keyboard_data"
                            else
                              "../../../src/stride_align/#{kind}"
                            end
      File.expand_path(repository_relative, __dir__)
    end
  end
end

require_relative "stride_align/backend"
require_relative "stride_align/core"
require_relative "stride_align/matrices"
require_relative "stride_align/alignment_path"
require_relative "stride_align/batch"
require_relative "stride_align/algorithms"
require_relative "stride_align/keyboard"

StrideAlign.__send__(:load_bundled_keyboards)
