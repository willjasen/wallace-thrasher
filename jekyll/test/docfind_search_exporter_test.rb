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

  class Logger
    def info(*)
    end
  end

  def self.logger
    @logger ||= Logger.new
  end
end

require_relative "../_plugins/docfind_search_exporter"

class DocfindSearchExporterTest < Minitest::Test
  def with_fake_docfind(script)
    Dir.mktmpdir("docfind pipeline") do |root|
      binary = File.join(root, "docfind")
      File.write(binary, script)
      FileUtils.chmod(0o755, binary)

      previous = ENV["DOCFIND_BIN"]
      ENV["DOCFIND_BIN"] = binary
      yield root
    ensure
      previous ? ENV["DOCFIND_BIN"] = previous : ENV.delete("DOCFIND_BIN")
    end
  end

  def sample_albums
    [
      {
        "Album" => "Album One",
        "Tracks" => [
          {
            "Track_Title" => "Track One",
            "Subtitles" => [
              { "Speaker" => " Alex  ", "Text" => "Hello, hello! WORLD." },
              { "Speaker" => "Jamie", "Text" => "A well-known phrase." },
              { "Speaker" => "Alex", "Text" => "Same speaker, next line." }
            ]
          },
          {
            "Track_Title" => "Track Two",
            "Subtitles" => [
              { "Speaker" => "Alex", "Text" => "New track." }
            ]
          }
        ]
      }
    ]
  end

  def test_subtitle_documents_use_stable_ids_and_unique_tokens
    documents = DocfindSearchExporter.subtitle_documents(sample_albums)

    assert_equal 4, documents.length
    assert_equal [
      "subtitle|||album-one|||track-one|||1",
      "subtitle|||album-one|||track-one|||2",
      "subtitle|||album-one|||track-one|||3",
      "subtitle|||album-one|||track-two|||1"
    ], documents.map { |document| document["href"] }
    assert_equal %w[hello world], documents.first["keywords"]
    assert_equal %w[a well-known phrase], documents[1]["keywords"]
  end

  def test_speaker_documents_deduplicate_by_album_track_and_speaker
    documents = DocfindSearchExporter.speaker_documents(sample_albums)

    assert_equal [
      ["Alex", "speaker|||album-one|||track-one|||1", %w[alex]],
      ["Jamie", "speaker|||album-one|||track-one|||2", %w[jamie]],
      ["Alex", "speaker|||album-one|||track-two|||1", %w[alex]]
    ], documents.map { |document| [document["title"], document["href"], document["keywords"]] }
  end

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

  def test_generate_builds_both_indexes_and_publishes_artifacts
    script = <<~RUBY
      #!/usr/bin/env ruby
      require "json"
      input_path, output_dir = ARGV
      kind = File.basename(input_path, ".json")
      documents = JSON.parse(File.read(input_path))
      File.write(File.join(output_dir, "docfind.js"), JSON.generate(documents))
      File.write(File.join(output_dir, "docfind_bg.wasm"), "wasm for \#{kind}")
    RUBY

    with_fake_docfind(script) do |root|
      source = File.join(root, "source")
      destination = File.join(root, "destination")
      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(json_root)
      data_path = File.join(json_root, "data.combined.json")
      File.write(data_path, JSON.generate("Albums" => sample_albums))

      site = Struct.new(:source, :dest, :config).new(source, destination, {})
      DocfindSearchExporter.prepare(site)
      DocfindSearchExporter.generate(site)

      version = site.config.fetch("docfind_search_version")
      %w[subtitles speakers].each do |kind|
        target_dir = File.join(destination, "assets", "docfind", version, kind)
        assert File.file?(File.join(target_dir, "docfind.js"))
        assert File.file?(File.join(target_dir, "docfind_bg.wasm"))
        assert_equal "wasm for #{kind}", File.read(File.join(target_dir, "docfind_bg.wasm"))
        documents = JSON.parse(File.read(File.join(target_dir, "docfind.js")))
        assert_equal(kind == "subtitles" ? 4 : 3, documents.length)
      end
      manifest = JSON.parse(File.read(File.join(destination, "assets", "docfind", version, "search.json")))
      assert_equal({ "subtitles" => 4, "speakers" => 3 }, manifest)
    end
  end

  def test_generate_reports_missing_generated_artifact
    script = <<~RUBY
      #!/usr/bin/env ruby
      input_path, output_dir = ARGV
      kind = File.basename(input_path, ".json")
      File.write(File.join(output_dir, "docfind.js"), kind)
    RUBY

    with_fake_docfind(script) do |root|
      source = File.join(root, "source")
      destination = File.join(root, "destination")
      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(json_root)
      File.write(File.join(json_root, "data.combined.json"), JSON.generate("Albums" => sample_albums))

      site = Struct.new(:source, :dest, :config).new(source, destination, {})
      DocfindSearchExporter.prepare(site)

      error = assert_raises(Jekyll::Errors::FatalException) do
        DocfindSearchExporter.generate(site)
      end
      assert_includes error.message, "docfind did not generate docfind_bg.wasm for the subtitles index"
    end
  end

  def test_generate_reports_missing_javascript_artifact
    script = <<~RUBY
      #!/usr/bin/env ruby
      input_path, output_dir = ARGV
      File.write(File.join(output_dir, "docfind_bg.wasm"), "wasm")
    RUBY

    with_fake_docfind(script) do |root|
      source = File.join(root, "source")
      destination = File.join(root, "destination")
      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(json_root)
      File.write(File.join(json_root, "data.combined.json"), JSON.generate("Albums" => sample_albums))

      site = Struct.new(:source, :dest, :config).new(source, destination, {})
      DocfindSearchExporter.prepare(site)

      error = assert_raises(Jekyll::Errors::FatalException) do
        DocfindSearchExporter.generate(site)
      end
      assert_includes error.message, "docfind did not generate docfind.js for the subtitles index"
    end
  end

  def test_generate_reports_indexer_failures
    script = <<~RUBY
      #!/usr/bin/env ruby
      warn "indexer exploded"
      warn "second diagnostic"
      exit 23
    RUBY

    with_fake_docfind(script) do |root|
      source = File.join(root, "source")
      destination = File.join(root, "destination")
      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(json_root)
      File.write(File.join(json_root, "data.combined.json"), JSON.generate("Albums" => sample_albums))

      site = Struct.new(:source, :dest, :config).new(source, destination, {})
      DocfindSearchExporter.prepare(site)

      error = assert_raises(Jekyll::Errors::FatalException) do
        DocfindSearchExporter.generate(site)
      end
      assert_includes error.message, "docfind failed to build the subtitles search index"
      assert_includes error.message, "indexer exploded"
      assert_includes error.message, "second diagnostic"
    end
  end
end
