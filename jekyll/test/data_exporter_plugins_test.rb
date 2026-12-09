# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "fileutils"
require "json"
require "jekyll"

module Jekyll
  class PageWithoutAFile
    attr_accessor :content, :data

    def initialize(site, base, dir, name)
      @content = nil
      @data = {}
    end
  end
end

require_relative "../_plugins/transcription_data_exporter"
require_relative "../_plugins/wiki_data_exporter"

class DataExporterPluginsTest < Minitest::Test
  def test_transcription_manifest_is_sorted_counted_and_has_safe_paths
    Dir.mktmpdir("transcription exporter") do |root|
      data_root = File.join(root, "whisper")
      write_json(File.join(data_root, "album-b", "track-b", "older"), "comparison.json", {
        "generated_at" => "2024-01-01T00:00:00Z",
        "alignments" => [
          { "text_action" => "review" },
          { "speaker_action" => "approved" }
        ],
        "speaker_mappings" => [{}],
        "metadata" => { "aliases" => [{}] },
        "source" => { "model" => "model-b" },
        "target" => { "album" => "Album B", "album_slug" => "album-b", "track" => "Track B", "track_slug" => "track-b" }
      })
      write_json(File.join(data_root, "album-b", "track-b", "older"), "manifest.json", { "created_at" => "2024-01-01", "track" => {} })
      write_json(File.join(data_root, "album-a", "track-a", "newer"), "comparison.json", {
        "generated_at" => "2024-02-01T00:00:00Z",
        "alignments" => [{ "text_action" => "approved" }],
        "metadata" => { "establishments" => [{}, {}] },
        "target" => { "album" => "Album A", "album_slug" => "album-a", "track" => "Track A", "track_slug" => "track-a" }
      })
      write_json(File.join(data_root, "album-a", "track-a", "newer"), "manifest.json", {
        "created_at" => "2024-02-01",
        "request" => { "model" => "model-a" },
        "track" => {}
      })
      FileUtils.mkdir_p(File.join(data_root, "album-a", "track-a", "newer", "merge-receipts"))
      File.write(File.join(data_root, "album-a", "track-a", "newer", "merge-receipts", "one.json"), "{}")

      with_constant(TranscriptionDataExporter, :DATA_ROOT, data_root) do
        manifest = TranscriptionDataExporter::Generator.new.send(:build_manifest)

        assert_equal 2, manifest.dig("stats", "comparison_runs")
        assert_equal 2, manifest.dig("stats", "tracks")
        assert_equal 1, manifest.dig("stats", "review_lines")
        assert_equal 2, manifest.dig("stats", "approved_lines")
        assert_equal 1, manifest.dig("stats", "merge_receipts")
        assert_equal "album-a/track-a/newer", manifest.dig("runs", 0, "id")
        assert_equal "/assets/transcription-data/album-a/track-a/newer/comparison.json",
                     manifest.dig("runs", 0, "comparison_path")
        assert_equal ["/assets/transcription-data/album-a/track-a/newer/merge-receipts/one.json"],
                     manifest.dig("runs", 0, "receipt_paths")
      end
    end
  end

  def test_transcription_read_json_missing_or_malformed_is_safe
    generator = TranscriptionDataExporter::Generator.new
    Dir.mktmpdir("safe transcription") do |root|
      assert_equal({}, generator.send(:read_json, File.join(root, "missing.json")))
      path = File.join(root, "malformed.json")
      File.write(path, "{")
      assert_equal({}, generator.send(:read_json, path))
    end
  end

  def test_wiki_manifest_counts_sorts_and_copies_catalog_titles
    Dir.mktmpdir("wiki exporter") do |root|
      data_root = File.join(root, "wiki")
      catalog_path = File.join(root, "data.json")
      scrapes = File.join(data_root, "scrapes", "1700000000000-beta")
      comparisons = File.join(data_root, "comparisons", "1700000000000-beta", "album-a")
      merge_backups = File.join(data_root, "merge-backups", "1800000000000-merge")
      FileUtils.mkdir_p(File.join(scrapes, "album-a"))
      FileUtils.mkdir_p(comparisons)
      FileUtils.mkdir_p(File.join(merge_backups, "album-a"))
      write_json(File.join(scrapes, "album-a"), "track-a.json", {
        "album_slug" => "album-a", "track_slug" => "track-a", "track_title" => "Track A",
        "wiki_title" => "Wiki Track", "wiki_url" => "https://example.test/wiki",
        "transcript" => [{ "text" => "line" }]
      })
      write_json(comparisons, "track-a.json", {
        "album_slug" => "album-a", "track_slug" => "track-a", "generated_at" => "2024-01-01"
      })
      File.write(File.join(merge_backups, "album-a", "track.json"), "{}")
      File.write(File.join(data_root, "latest-scrape"), "1700000000000-beta")
      write_json(root, "data.json", {
        "Albums" => [
          { "Album_Slug" => "album-a", "Album" => "Catalog Album", "Tracks" => [{ "Track_Slug" => "track-a", "Track_Title" => "Catalog Track" }] }
        ]
      })

      with_constants(WikiDataExporter,
                     DATA_ROOT: data_root,
                     CATALOG_PATH: catalog_path) do
        manifest = WikiDataExporter::Generator.new.send(:build_manifest)

        assert_equal 1, manifest.dig("stats", "scrape_runs")
        assert_equal 1, manifest.dig("stats", "comparison_runs")
        assert_equal 1, manifest.dig("stats", "merge_backup_runs")
        assert_equal 1, manifest.dig("stats", "merge_backup_files")
        assert_equal "1700000000000-beta", manifest.dig("runs", 0, "id")
        assert_equal true, manifest.dig("runs", 0, "latest")
        assert_equal "Catalog Album", manifest.dig("runs", 0, "albums", 0, "title")
        assert_equal "/assets/wiki-data/comparisons/1700000000000-beta/album-a/track-a.json",
                     manifest.dig("runs", 0, "albums", 0, "tracks", 0, "comparison_path")
      end
    end
  end

  def test_transcription_post_write_copies_comparisons_and_receipts_and_replaces_stale_files
    Dir.mktmpdir("transcription post write") do |root|
      data_root = File.join(root, "source", "whisper")
      run_root = File.join(data_root, "album-a", "track-a", "20240101")
      receipt_dir = File.join(run_root, "merge-receipts")
      FileUtils.mkdir_p(receipt_dir)
      File.write(File.join(run_root, "comparison.json"), '{"comparison":"current"}')
      File.write(File.join(receipt_dir, "receipt.json"), '{"receipt":"current"}')

      destination_root = File.join(root, "_site")
      stale_path = File.join(destination_root, "assets", "transcription-data", "album-a", "track-a", "stale.json")
      FileUtils.mkdir_p(File.dirname(stale_path))
      File.write(stale_path, "stale")
      exported_root = File.join(destination_root, "assets", "transcription-data")
      manifest_path = File.join(exported_root, "manifest.json")
      FileUtils.mkdir_p(exported_root)
      File.write(manifest_path, '{"format_version":1,"runs":[]}')
      site = Struct.new(:dest).new(destination_root)

      with_constant(TranscriptionDataExporter, :DATA_ROOT, data_root) do
        Jekyll::Hooks.trigger(:site, :post_write, site)
      end

      assert_equal '{"comparison":"current"}',
                   File.read(File.join(exported_root, "album-a", "track-a", "20240101", "comparison.json"))
      assert_equal '{"receipt":"current"}',
                   File.read(File.join(exported_root, "album-a", "track-a", "20240101", "merge-receipts", "receipt.json"))
      assert_equal '{"format_version":1,"runs":[]}', File.read(manifest_path)
      refute File.exist?(stale_path)
    end
  end

  def test_wiki_post_write_copies_supported_directories_and_replaces_stale_files
    Dir.mktmpdir("wiki post write") do |root|
      data_root = File.join(root, "source", "wiki")
      scrape_root = File.join(data_root, "scrapes", "1700000000000-alpha", "album-a")
      comparison_root = File.join(data_root, "comparisons", "1700000000000-alpha", "album-a")
      backup_root = File.join(data_root, "merge-backups", "1800000000000-alpha", "album-a")
      [scrape_root, comparison_root, backup_root].each { |directory| FileUtils.mkdir_p(directory) }
      File.write(File.join(scrape_root, "track-a.json"), '{"scrape":"current"}')
      File.write(File.join(comparison_root, "track-a.json"), '{"comparison":"current"}')
      File.write(File.join(backup_root, "track-a.json"), '{"backup":"current"}')

      destination_root = File.join(root, "_site")
      stale_root = File.join(destination_root, "assets", "wiki-data", "scrapes")
      FileUtils.mkdir_p(stale_root)
      File.write(File.join(stale_root, "stale.json"), "stale")
      site = Struct.new(:dest).new(destination_root)

      with_constant(WikiDataExporter, :DATA_ROOT, data_root) do
        Jekyll::Hooks.trigger(:site, :post_write, site)
      end

      exported_root = File.join(destination_root, "assets", "wiki-data")
      assert_equal '{"scrape":"current"}',
                   File.read(File.join(exported_root, "scrapes", "1700000000000-alpha", "album-a", "track-a.json"))
      assert_equal '{"comparison":"current"}',
                   File.read(File.join(exported_root, "comparisons", "1700000000000-alpha", "album-a", "track-a.json"))
      assert_equal '{"backup":"current"}',
                   File.read(File.join(exported_root, "merge-backups", "1800000000000-alpha", "album-a", "track-a.json"))
      refute File.exist?(File.join(stale_root, "stale.json"))
    end
  end

  def test_post_write_hooks_do_not_copy_outside_the_site_destination
    Dir.mktmpdir("exporter destination boundary") do |root|
      destination_root = File.join(root, "_site")
      outside_root = File.join(root, "outside")
      transcription_root = File.join(root, "source", "whisper")
      wiki_root = File.join(root, "source", "wiki")
      transcription_run = File.join(transcription_root, "album-a", "track-a", "20240101")
      FileUtils.mkdir_p(transcription_run)
      FileUtils.mkdir_p(File.join(wiki_root, "scrapes", "1700000000000-alpha"))
      File.write(File.join(transcription_run, "comparison.json"), "{}")
      File.write(File.join(wiki_root, "scrapes", "1700000000000-alpha", "track-a.json"), "{}")
      site = Struct.new(:dest).new(destination_root)

      with_constants(TranscriptionDataExporter,
                     DATA_ROOT: transcription_root,
                     PUBLIC_ROOT: "../outside") do
        Jekyll::Hooks.trigger(:site, :post_write, site)
      end
      refute Dir.exist?(outside_root),
             "transcription exporter copied outside the Jekyll destination"

      with_constants(WikiDataExporter,
                     DATA_ROOT: wiki_root,
                     PUBLIC_ROOT: "../outside") do
        Jekyll::Hooks.trigger(:site, :post_write, site)
      end
      refute Dir.exist?(outside_root),
             "wiki exporter copied outside the Jekyll destination"
    end
  end

  private

  def write_json(directory, filename, value)
    FileUtils.mkdir_p(directory)
    File.write(File.join(directory, filename), JSON.generate(value))
  end

  def with_constant(mod, name, value)
    old = mod.const_get(name)
    mod.send(:remove_const, name)
    mod.const_set(name, value)
    yield
  ensure
    mod.send(:remove_const, name)
    mod.const_set(name, old)
  end

  def with_constants(mod, values)
    old = values.to_h { |name, _| [name, mod.const_get(name)] }
    values.each do |name, value|
      mod.send(:remove_const, name)
      mod.const_set(name, value)
    end
    yield
  ensure
    values.each_key do |name|
      mod.send(:remove_const, name)
      mod.const_set(name, old.fetch(name))
    end
  end
end
