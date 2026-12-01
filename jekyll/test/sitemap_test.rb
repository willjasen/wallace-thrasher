# frozen_string_literal: true

require "fileutils"
require "json"
require "minitest/autorun"
require "open3"
require "rexml/document"
require "rexml/xpath"
require "tmpdir"
require "time"
require "jekyll"

require_relative "../_plugins/set_last_modified_at"
require_relative "../_plugins/generate_album_pages"
require_relative "../_plugins/generate_track_pages"

class SitemapTest < Minitest::Test
  def test_generated_sitemap_contains_indexable_pages_and_generated_content
    with_site do |root|
      with_indexable_pages do
        Jekyll::Site.new(configuration(root)).process
      end

      sitemap = REXML::Document.new(File.read(File.join(root, "_site", "sitemap.xml")))
      entries = sitemap_entries(sitemap)

      assert_includes entries.keys, "https://example.test/public/"
      assert_includes entries.keys, "https://example.test/transcription-data/"
      assert_includes entries.keys, "https://example.test/albums/sample-album/"
      assert_includes entries.keys, "https://example.test/tracks/sample-album/sample-track/"

      refute_includes entries.keys, "https://example.test/unpublished/"
      refute_includes entries.keys, "https://example.test/noindex/"
      refute_includes entries.keys, "https://example.test/hidden/"
      refute_includes entries.keys, "https://example.test/whisper-data/"
      refute_includes entries.keys, "https://example.test/layout-redirect/"

      assert_equal Time.parse("2024-01-02T03:04:05+00:00"),
                   entries.fetch("https://example.test/public/")
      assert_equal Time.parse("2024-01-04T05:06:07+00:00"),
                   entries.fetch("https://example.test/albums/sample-album/")
      assert_equal Time.parse("2024-01-04T05:06:07+00:00"),
                   entries.fetch("https://example.test/tracks/sample-album/sample-track/")
    end
  end

  private

  def with_site
    Dir.mktmpdir("generated sitemap") do |root|
      git(root, "init", "-q")
      git(root, "config", "user.name", "Sitemap Test")
      git(root, "config", "user.email", "sitemap-test@example.invalid")

      FileUtils.mkdir_p(File.join(root, "_data"))
      FileUtils.mkdir_p(File.join(root, "assets", "json", "sample-album", "disc-1"))
      FileUtils.mkdir_p(File.join(root, "_layouts"))
      write_source_file(root, "sitemap.xml", File.read(File.join(__dir__, "..", "sitemap.xml")),
                        "2024-01-01T00:00:00+00:00")
      write_source_file(root, "public.md", "---\npermalink: /public/\n---\nPublic page.",
                        "2024-01-02T03:04:05+00:00")
      write_source_file(root, "unpublished.md", "---\npermalink: /unpublished/\npublished: false\n---\nDraft.",
                        "2024-01-02T03:04:05+00:00")
      write_source_file(root, "noindex.md", "---\npermalink: /noindex/\nnoindex: true\n---\nNo index.",
                        "2024-01-02T03:04:05+00:00")
      write_source_file(root, "hidden.md", "---\npermalink: /hidden/\nsitemap: false\n---\nHidden.",
                        "2024-01-02T03:04:05+00:00")
      write_source_file(root, "whisper-data.html",
                        "---\npermalink: /whisper-data/\nlayout: none\nsitemap: false\n---\n<link rel=\"canonical\" href=\"https://example.test/transcription-data/\">",
                        "2024-01-02T03:04:05+00:00")
      write_source_file(root, "transcription-data.md",
                        "---\npermalink: /transcription-data/\n---\nCanonical page.",
                        "2024-01-02T03:04:05+00:00")
      write_source_file(root, "layout-redirect.md",
                        "---\npermalink: /layout-redirect/\nlayout: redirect\n---\nRedirect.",
                        "2024-01-02T03:04:05+00:00")

      album = {
        "Album" => "Sample Album",
        "Album_Slug" => "sample-album",
        "Year" => 1999,
        "Album_Picture" => "sample.jpg",
        "Tracks" => [{
          "Track_Title" => "Sample Track",
          "Track_Number" => 1,
          "Track_Length" => 12,
          "Track_JSONPath" => "disc-1/track-01.json",
          "Track_Slug" => "sample-track",
          "Subtitles" => []
        }]
      }
      write_source_file(root, "_data/albums.yml", {
        "Albums" => [album]
      }.to_yaml, "2024-01-03T04:05:06+00:00")
      write_source_file(root, "assets/json/data.json", "{}", "2024-01-03T04:05:06+00:00")
      write_source_file(root, "assets/json/data.combined.json",
                        JSON.generate("Albums" => [album]), "2024-01-03T04:05:06+00:00")
      write_source_file(root, "assets/json/sample-album/disc-1/track-01.json",
                        "{}", "2024-01-04T05:06:07+00:00")
    end
  end

  def configuration(root)
    Jekyll.configuration(
      "source" => root,
      "destination" => File.join(root, "_site"),
      "url" => "https://example.test",
      "collections" => {
        "albums" => { "output" => true, "permalink" => "/albums/:title/" },
        "tracks" => { "output" => true }
      }
    )
  end

  def sitemap_entries(document)
    REXML::XPath.match(document, "//*[local-name()='url']").to_h do |url|
      location = REXML::XPath.first(url, "./*[local-name()='loc']").text
      lastmod = REXML::XPath.first(url, "./*[local-name()='lastmod']")
      [location, lastmod && Time.parse(lastmod.text)]
    end
  end

  def write_source_file(root, relative_path, content, timestamp)
    path = File.join(root, relative_path)
    FileUtils.mkdir_p(File.dirname(path))
    File.write(path, content)
    git(root, "add", relative_path)
    env = {
      "GIT_AUTHOR_DATE" => timestamp,
      "GIT_COMMITTER_DATE" => timestamp
    }
    stdout, status = Open3.capture2e(env, "git", "-C", root, "commit", "-q", "-m", "add fixture")
    assert status.success?, "git commit failed: #{stdout}"
  end

  def with_indexable_pages
    previous_value = ENV["INDEXABLE"]
    ENV["INDEXABLE"] = "true"
    yield
  ensure
    previous_value ? ENV["INDEXABLE"] = previous_value : ENV.delete("INDEXABLE")
  end

  def git(root, *arguments)
    stdout, status = Open3.capture2e("git", "-C", root, *arguments)
    assert status.success?, "git #{arguments.join(' ')} failed: #{stdout}"
  end
end
