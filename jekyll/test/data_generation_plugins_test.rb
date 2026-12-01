# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "fileutils"
require "json"
require "jekyll"

require_relative "../_plugins/combine_json_data"
require_relative "../_plugins/load_json_data"

class DataGenerationPluginsTest < Minitest::Test
  def test_combine_json_data_handles_valid_missing_and_malformed_tracks
    Dir.mktmpdir("combine data") do |source|
      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(File.join(json_root, "sample-album"))

      catalog = {
        "Albums" => [
          {
            "Album" => "Sample Album",
            "Tracks" => [
              { "Track_JSONPath" => "valid.json" },
              { "Track_JSONPath" => "missing.json" },
              { "Track_JSONPath" => "malformed.json" }
            ]
          }
        ]
      }
      File.write(File.join(json_root, "data.json"), JSON.generate(catalog))
      File.write(File.join(json_root, "sample-album", "valid.json"), JSON.generate([{ "Text" => "Hello" }]))
      File.write(File.join(json_root, "sample-album", "malformed.json"), "{")

      site = Struct.new(:source, :static_files).new(source, [])
      Jekyll::CombineData.new.generate(site)

      combined = JSON.parse(File.read(File.join(json_root, "data.combined.json")))
      track = combined.dig("Albums", 0, "Tracks", 0)
      assert_equal [{ "Text" => "Hello" }], track["Subtitles"]
      assert_equal 1, combined.dig("Albums", 0, "Tracks").length
    end
  end

  def test_load_json_data_sets_albums_for_valid_json
    Dir.mktmpdir("load data") do |source|
      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(json_root)
      File.write(File.join(json_root, "data.json"), JSON.generate("Albums" => [{ "Album" => "Test" }]))
      site = Struct.new(:source, :data).new(source, {})

      Jekyll::LoadJsonData.new.generate(site)

      assert_equal [{ "Album" => "Test" }], site.data.dig("albums", "Albums")
    end
  end

  def test_load_json_data_handles_empty_missing_and_malformed_files
    Dir.mktmpdir("load data safe") do |source|
      site = Struct.new(:source, :data).new(source, {})
      Jekyll::LoadJsonData.new.generate(site)
      refute site.data.key?("albums")

      json_root = File.join(source, "assets", "json")
      FileUtils.mkdir_p(json_root)
      data_path = File.join(json_root, "data.json")
      File.write(data_path, "")
      Jekyll::LoadJsonData.new.generate(site)
      refute site.data.key?("albums")

      File.write(data_path, "{")
      Jekyll::LoadJsonData.new.generate(site)
      assert_equal({}, site.data["albums"])
    end
  end
end
