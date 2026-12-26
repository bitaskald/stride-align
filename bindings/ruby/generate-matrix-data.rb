# frozen_string_literal: true

require "fileutils"

abort "usage: generate-matrix-data.rb PYTHON_MATRIX_MODULE OUTPUT_DIRECTORY" unless ARGV.length == 2

source_file, output_directory = ARGV
lines = File.readlines(source_file, encoding: Encoding::UTF_8)
alphabet = "ARNDCQEGHILKMFPSTWYVBZX*".chars
FileUtils.mkdir_p(output_directory)

def extract_matrix(lines, symbol, size)
  start = lines.index { |line| line.match?(/^#{Regexp.escape(symbol)} = (?:np\.array|_matrix)\(/) }
  raise "could not locate #{symbol}" unless start

  rows = []
  lines.drop(start + 1).each do |line|
    break if rows.length == size
    row = line.sub(/#.*/, "")
    next unless row.match?(/^\s*\[.*\],?\s*$/)

    values = row.scan(/-?\d+/).map(&:to_i)
    raise "#{symbol} row #{rows.length + 1} has #{values.length} values; expected #{size}" unless values.length == size
    rows << values
  end
  raise "#{symbol} has only #{rows.length} rows" unless rows.length == size
  rows
end

symbols = {
  "BLOSUM45" => "_BLOSUM45_VALUES",
  "BLOSUM50" => "_BLOSUM50_VALUES",
  "BLOSUM62" => "_BLOSUM62_VALUES",
  "BLOSUM80" => "_BLOSUM80_VALUES",
  "BLOSUM90" => "_BLOSUM90_VALUES",
  "PAM30" => "_PAM30_VALUES",
  "PAM70" => "_PAM70_VALUES",
  "PAM250" => "_PAM250_VALUES"
}.freeze

symbols.each do |filename, symbol|
  rows = extract_matrix(lines, symbol, alphabet.length)
  text = ["  #{alphabet.join('  ')}"]
  rows.each_with_index do |values, index|
    text << format("%s %s", alphabet[index], values.map { |value| format("%3d", value) }.join(" "))
  end
  File.write(File.join(output_directory, filename), "#{text.join("\n")}\n")
end
