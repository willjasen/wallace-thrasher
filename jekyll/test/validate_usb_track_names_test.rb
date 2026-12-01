# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "fileutils"
require "json"

module Jekyll
  class Generator
    def self.safe(*) = nil unless respond_to?(:safe)
    def self.priority(*) = nil unless respond_to?(:priority)
  end

  module Errors
    class FatalException < StandardError; end unless const_defined?(:FatalException)
  end
end

require_relative "../_plugins/validate_usb_track_names"

class ValidateUsbTrackNamesTest < Minitest::Test
  def test_validation_is_skipped_when_usb_root_is_unset
    with_fixture do |source, _usb_root, _root|
      with_environment("LPC_USB_ROOT", nil) do
        Jekyll::ValidateUsbTrackNames.new.generate(site_for(source))
      end
    end
  end

  def test_matching_catalog_filename_passes_without_modifying_files
    with_fixture do |source, usb_root, root|
      album_path = File.join(usb_root, "album")
      FileUtils.mkdir_p(album_path)
      File.write(File.join(album_path, "track-one.wav"), "audio")
      write_catalog(source, [
        {
          "USB_Directory" => "album",
          "Tracks" => [
            { "USB_Filename" => "track-one.wav", "Track_Title" => "Track One" }
          ]
        }
      ])
      before = tree_snapshot(root)

      with_environment("LPC_USB_ROOT", usb_root) do
        assert_output(/LPC USB track-name validation passed/) do
          Jekyll::ValidateUsbTrackNames.new.generate(site_for(source))
        end
      end

      assert_equal before, tree_snapshot(root)
    end
  end

  def test_missing_file_raises_useful_fatal_error_without_modifying_files
    with_fixture do |source, usb_root, root|
      FileUtils.mkdir_p(File.join(usb_root, "album"))
      write_catalog(source, [
        {
          "USB_Directory" => "album",
          "Tracks" => [
            { "USB_Filename" => "missing.wav", "Track_Title" => "Missing Track" }
          ]
        }
      ])
      before = tree_snapshot(root)

      error = with_environment("LPC_USB_ROOT", usb_root) do
        assert_raises(Jekyll::Errors::FatalException) do
          Jekyll::ValidateUsbTrackNames.new.generate(site_for(source))
        end
      end

      assert_includes error.message, "album/missing.wav"
      assert_includes error.message, "catalog title: Missing Track"
      assert_includes error.message, "unset LPC_USB_ROOT"
      assert_equal before, tree_snapshot(root)
    end
  end

  def test_mismatched_filename_raises_useful_fatal_error
    with_fixture do |source, usb_root, root|
      album_path = File.join(usb_root, "album")
      FileUtils.mkdir_p(album_path)
      File.write(File.join(album_path, "different-name.wav"), "audio")
      write_catalog(source, [
        {
          "USB_Directory" => "album",
          "Tracks" => [
            { "USB_Filename" => "expected-name.wav", "Track_Title" => "Expected Track" }
          ]
        }
      ])
      before = tree_snapshot(root)

      error = with_environment("LPC_USB_ROOT", usb_root) do
        assert_raises(Jekyll::Errors::FatalException) do
          Jekyll::ValidateUsbTrackNames.new.generate(site_for(source))
        end
      end

      assert_includes error.message, "album/expected-name.wav"
      assert_includes error.message, "catalog title: Expected Track"
      assert_equal before, tree_snapshot(root)
    end
  end

  private

  def with_fixture
    Dir.mktmpdir("usb track-name validation") do |root|
      source = File.join(root, "site")
      usb_root = File.join(root, "usb")
      FileUtils.mkdir_p(File.join(source, "assets", "json"))
      FileUtils.mkdir_p(usb_root)
      yield source, usb_root, root
    end
  end

  def write_catalog(source, albums)
    path = File.join(source, "assets", "json", "data.json")
    File.write(path, JSON.pretty_generate("Albums" => albums))
  end

  def site_for(source)
    Struct.new(:source).new(source)
  end

  def tree_snapshot(root)
    Dir.glob(File.join(root, "**", "*"), File::FNM_DOTMATCH).sort.each_with_object({}) do |path, snapshot|
      next if [".", ".."].include?(File.basename(path))

      relative_path = path.delete_prefix("#{root}/")
      content = File.file?(path) ? File.binread(path) : :directory
      snapshot[relative_path] = content
    end
  end

  def with_environment(name, value)
    original = ENV[name]
    value.nil? ? ENV.delete(name) : ENV[name] = value
    yield
  ensure
    original.nil? ? ENV.delete(name) : ENV[name] = original
  end
end
