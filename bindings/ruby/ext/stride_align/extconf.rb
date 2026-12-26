# frozen_string_literal: true

require "mkmf"
require "rbconfig"
require "shellwords"

extension_root = File.expand_path(__dir__)
repository_root = File.expand_path("../../../../", extension_root)
vendored_include = File.join(extension_root, "vendor")
include_root = if File.directory?(File.join(vendored_include, "stride_align"))
                 vendored_include
               else
                 File.join(repository_root, "include")
               end

abort "stride-align C++ headers were not found" unless File.file?(
  File.join(include_root, "stride_align", "core.hpp")
)

$INCFLAGS = "-I#{Shellwords.escape(include_root)} #{$INCFLAGS}"
$CXXFLAGS = "#{$CXXFLAGS} -std=c++20 -O3 -Wall -Wextra -Wpedantic -Wno-register"

host_cpu = RbConfig::CONFIG.fetch("host_cpu", "").downcase
host_os = RbConfig::CONFIG.fetch("host_os", "").downcase

def supports_flags?(flags)
  try_compile("int main() { return 0; }", flags)
end

base_flags = ""
profiles = {}

case host_cpu
when /x86_64|amd64/
  base_flags = "-march=x86-64 -mtune=generic -msse2 -mno-avx -mno-avx2 -mno-avx512f"
  candidates = {
    "sse41" => "-march=x86-64 -mtune=generic -msse4.1 -mno-avx -mno-avx2 -mno-avx512f",
    # The generic flags are part of CXXFLAGS and explicitly disable AVX. GCC
    # preserves those -mno-* choices across a later -march, so re-enable the
    # profile features here instead of relying on -march alone.
    "avx2" => "-march=x86-64-v3 -mtune=generic -mavx -mavx2",
    "avx512bwvl" => "-march=x86-64-v4 -mtune=generic -mavx -mavx2 -mavx512f -mavx512bw -mavx512cd -mavx512vl -mavx512dq"
  }
  candidates.each { |name, flags| profiles[name] = flags if supports_flags?(flags) }
when /aarch64|arm64/
  neon_flags = host_os.include?("darwin") ? "-mcpu=apple-m1" : "-march=armv8-a+simd -mtune=generic"
  profiles["neon"] = neon_flags if supports_flags?(neon_flags)
  if host_os.include?("linux")
    sve_flags = "-march=armv8.2-a+sve -msve-vector-bits=128 -mtune=generic"
    sve2_flags = "-march=armv9-a+sve2 -msve-vector-bits=128 -mtune=generic"
    profiles["sve"] = sve_flags if supports_flags?(sve_flags)
    profiles["sve2"] = sve2_flags if supports_flags?(sve2_flags)
  end
when /loongarch64/
  base_flags = "-march=loongarch64 -mtune=generic -mno-lsx -mno-lasx"
  $LDFLAGS = "#{$LDFLAGS} -static-libstdc++ -static-libgcc" if host_os.include?("linux")
  candidates = {
    "lsx" => "-march=la464 -mtune=la464 -mlsx -mno-lasx",
    "lasx" => "-march=la464 -mtune=la464 -mlsx -mlasx"
  }
  candidates.each { |name, flags| profiles[name] = flags if supports_flags?(flags) }
when /ppc64|powerpc64/
  $LDFLAGS = "#{$LDFLAGS} -static-libstdc++ -static-libgcc" if host_os.include?("linux")
  flags = "-mcpu=power8 -mtune=power8 -mvsx"
  profiles["vsx"] = flags if supports_flags?(flags)
when /riscv64/
  base_flags = "-march=rv64gc -mabi=lp64d"
  flags = "-march=rv64gcv -mabi=lp64d"
  profiles["rvv"] = flags if supports_flags?(flags)
end

have_defines = profiles.keys.map do |name|
  "-DSTRIDE_ALIGN_RUBY_HAVE_#{name.upcase}=1"
end

$CPPFLAGS = "#{$CPPFLAGS} #{have_defines.join(' ')}"
$CXXFLAGS = "#{$CXXFLAGS} #{base_flags}" unless base_flags.empty?
$srcs = %w[backend_generic.cpp cpu_detect.cpp beider_morse_impl.cpp]
$objs = $srcs.map { |source| source.sub(/\.cpp\z/, ".o") }

create_makefile("stride_align/_generic")

dlext = RbConfig::CONFIG.fetch("DLEXT")
backend_targets = profiles.keys.map { |name| "_#{name}.#{dlext}" }

File.open("Makefile", "a") do |makefile|
  makefile.puts
  makefile.puts "STRIDE_ALIGN_RUBY_BACKENDS = #{profiles.keys.join(' ')}"
  makefile.puts "STRIDE_ALIGN_RUBY_BACKEND_TARGETS = #{backend_targets.join(' ')}"
  makefile.puts "CLEANOBJS += $(STRIDE_ALIGN_RUBY_BACKEND_TARGETS)"
  makefile.puts "all: $(STRIDE_ALIGN_RUBY_BACKEND_TARGETS)"
  makefile.puts

  profiles.each do |name, flags|
    object = "backend_#{name}.o"
    target = "_#{name}.#{dlext}"
    makefile.puts "#{object}: backend_#{name}.cpp backend_impl.hpp target_profile.hpp"
    makefile.puts "\t$(CXX) $(INCFLAGS) $(CPPFLAGS) $(CXXFLAGS) #{flags} -c $< -o $@"
    makefile.puts
    makefile.puts "#{target}: #{object}"
    makefile.puts "\t$(LDSHAREDXX) $(DLDFLAGS) $(ARCH_FLAG) $(LDFLAGS) -o $@ $^ $(LOCAL_LIBS) $(LIBS)"
    makefile.puts
  end

  makefile.puts "install-so: install-stride-align-backends"
  makefile.puts "install-stride-align-backends: $(STRIDE_ALIGN_RUBY_BACKEND_TARGETS)"
  makefile.puts "\t$(MAKEDIRS) $(DESTDIR)$(sitearchdir)/stride_align"
  unless backend_targets.empty?
    makefile.puts "\t$(INSTALL_PROG) $(STRIDE_ALIGN_RUBY_BACKEND_TARGETS) $(DESTDIR)$(sitearchdir)/stride_align"
  end
  makefile.puts ".PHONY: install-stride-align-backends"
end

puts "stride-align Ruby backends: #{profiles.empty? ? 'generic only' : profiles.keys.join(', ')}"
