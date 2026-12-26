# frozen_string_literal: true

require_relative "lib/stride_align/version"

Gem::Specification.new do |spec|
  spec.name = "stride-align"
  spec.version = StrideAlign::VERSION
  spec.authors = ["Bitaskáld"]
  spec.summary = "SIMD string distance and sequence alignment for Ruby"
  spec.description = <<~DESCRIPTION.strip
    Ruby bindings for stride-align's C++20 string-distance, sequence-alignment,
    batch-search, substitution-matrix, phonetic, and DTW APIs.
  DESCRIPTION
  spec.homepage = "https://github.com/bitaskald/stride-align"
  spec.license = "Apache-2.0"
  spec.required_ruby_version = Gem::Requirement.new(">= 2.6")

  spec.files = Dir.chdir(__dir__) do
    Dir[
      "lib/**/*",
      "ext/**/*",
      "data/**/*",
      "README.md",
      "LICENSE",
      "NOTICE"
    ].select { |path| File.file?(path) }
  end
  spec.require_paths = ["lib"]
  spec.extensions = ["ext/stride_align/extconf.rb"]
  spec.metadata = {
    "source_code_uri" => "https://github.com/bitaskald/stride-align/tree/main/bindings/ruby",
    "documentation_uri" => "https://github.com/bitaskald/stride-align/tree/main/bindings/ruby#readme"
  }
end
