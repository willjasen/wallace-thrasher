# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "fileutils"

module Jekyll
  module Hooks
    def self.register(*)
      # The exporter hooks are integration wiring; these tests exercise its
      # process invocation in isolation.
    end
  end

  module Errors
    class FatalException < StandardError; end
  end
end

require_relative "../_plugins/docfind_search_exporter"

class DocfindSearchExporterTest < Minitest::Test
  def test_prepare_uses_stable_content_based_versions
    Dir.mktmpdir("dataset version") do |root|
      json_root = File.join(root, "assets", "json")
      FileUtils.mkdir_p(json_root)
      data_path = File.join(json_root, "data.combined.json")
      File.write(data_path, '{"Albums":[]}')

      site = Struct.new(:source, :config).new(root, {})
      DocfindSearchExporter.prepare(site)
      unchanged_version = site.config.fetch("combined_data_cache_version")
      search_version = site.config.fetch("docfind_search_version")

      assert_equal unchanged_version, search_version
      assert_equal 16, unchanged_version.length

      DocfindSearchExporter.prepare(site)
      assert_equal unchanged_version, site.config.fetch("combined_data_cache_version")

      File.write(data_path, '{"Albums":[{"Album":"Changed"}]}')
      DocfindSearchExporter.prepare(site)
      refute_equal unchanged_version, site.config.fetch("combined_data_cache_version")
    end
  end

  def test_run_indexer_passes_paths_as_literal_arguments
    Dir.mktmpdir("docfind test ; touch should-not-exist") do |root|
      binary = File.join(root, "fake docfind")
      File.write(binary, <<~RUBY)
        #!/usr/bin/env ruby
        File.write(File.join(ARGV.fetch(1), "received-arguments.json"), ARGV.fetch(0))
      RUBY
      FileUtils.chmod(0o755, binary)

      output_dir = File.join(root, "output ; touch should-not-exist")
      FileUtils.mkdir_p(output_dir)
      DocfindSearchExporter.run_indexer(binary, [{ "text" => "safe" }], output_dir, "subtitles")

      input_path = File.join(root, "subtitles.json")
      assert File.file?(input_path)
      assert_equal '[{"text":"safe"}]', File.read(input_path)
      assert_equal input_path, File.read(File.join(output_dir, "received-arguments.json"))
      refute File.exist?(File.join(root, "should-not-exist"))
    end
  end

  def test_resolve_binary_returns_explicit_absolute_path
    Dir.mktmpdir("docfind binary") do |root|
      binary = File.join(root, "docfind")
      File.write(binary, "#!/bin/sh\nexit 0\n")
      FileUtils.chmod(0o755, binary)
      previous = ENV["DOCFIND_BIN"]
      ENV["DOCFIND_BIN"] = binary

      assert_equal binary, DocfindSearchExporter.resolve_binary
    ensure
      previous ? ENV["DOCFIND_BIN"] = previous : ENV.delete("DOCFIND_BIN")
    end
  end
end
