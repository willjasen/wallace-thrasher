# frozen_string_literal: true

require "fileutils"
require "json"
require "minitest/autorun"
require "open3"
require "tmpdir"
require "time"
require "jekyll"

require_relative "../_plugins/set_last_modified_at"
require_relative "../_plugins/generate_album_pages"
require_relative "../_plugins/generate_track_pages"

class GeneratePagesTest < Minitest::Test
  def test_album_generator_creates_collection_pages_with_metadata_and_source_timestamps
    with_site do |root, site|
      album = album_data
      site.data["albums"] = { "Albums" => [album, empty_album_data] }
      write_source_file(root, "assets/json/data.json", "{}", "2024-01-01T01:02:03+00:00")
      write_track_source(root, album["Album_Slug"], album["Tracks"][0], "2024-01-03T03:04:05+00:00")
      write_track_source(root, album["Album_Slug"], album["Tracks"][1], "2024-01-04T04:05:06+00:00")

      Jekyll::AlbumPagesGenerator.new.generate(site)

      generated_album, empty_album = site.collections["albums"].docs
      assert_equal File.join(root, "_albums", "sample-album.md"), generated_album.path
      assert_equal "/albums/sample-album/", generated_album.url
      assert_equal "Sample Album", generated_album.data["album_title"]
      assert_equal 1999, generated_album.data["album_year"]
      assert_equal "Sample Album (1999)", generated_album.data["title"]
      assert_equal "Track list and subtitle links for Sample Album by Longmont Potion Castle.",
                   generated_album.data["description"]
      assert_equal "/assets/img/albums/sample-cover.jpg", generated_album.data["image"]
      assert_equal Time.parse("2024-01-04T04:05:06+00:00"), generated_album.data["last_modified_at"]

      assert_equal File.join(root, "_albums", "empty-album.md"), empty_album.path
      assert_equal "/albums/empty-album/", empty_album.url
      assert_equal Time.parse("2024-01-01T01:02:03+00:00"), empty_album.data["last_modified_at"]
    end
  end

  def test_track_generator_creates_pages_with_metadata_summaries_and_source_timestamps
    with_site do |root, site|
      album = album_data
      combined_data = { "Albums" => [album] }
      write_source_file(
        root,
        "assets/json/data.combined.json",
        JSON.generate(combined_data),
        "2024-02-01T01:02:03+00:00"
      )
      write_track_source(root, album["Album_Slug"], album["Tracks"][0], "2024-02-03T03:04:05+00:00")

      with_indexable_pages do
        Jekyll::TrackPagesGenerator.new.generate(site)
      end

      without_subtitles, with_subtitles = site.collections["tracks"].docs
      assert_equal File.join(root, "_tracks", "sample-album-no-subtitles.md"), without_subtitles.path
      assert_equal "/tracks/sample-album/no-subtitles/", without_subtitles.data["permalink"]
      assert_equal without_subtitles.data["permalink"], without_subtitles.url
      assert_equal "Sample Album", without_subtitles.data["album_title"]
      assert_equal 1999, without_subtitles.data["album_year"]
      assert_equal "sample-album", without_subtitles.data["album_slug"]
      assert_equal "No Subtitles", without_subtitles.data["track_title"]
      assert_equal 1, without_subtitles.data["track_number"]
      assert_equal "no-subtitles", without_subtitles.data["track_slug"]
      assert_equal 42, without_subtitles.data["track_length"]
      assert_equal [], without_subtitles.data["track_subtitles"]
      assert_equal "No Subtitles - Sample Album", without_subtitles.data["title"]
      assert_equal "No Subtitles from Sample Album by Longmont Potion Castle. Track details and subtitles.",
                   without_subtitles.data["description"]
      assert_equal "/assets/img/albums/sample-cover.jpg", without_subtitles.data["image"]
      assert_equal Time.parse("2024-02-03T03:04:05+00:00"), without_subtitles.data["last_modified_at"]

      assert_equal File.join(root, "_tracks", "sample-album-with-subtitles.md"), with_subtitles.path
      assert_equal "/tracks/sample-album/with-subtitles/", with_subtitles.url
      assert_equal "With Subtitles from Sample Album by Longmont Potion Castle. First subtitle. Second subtitle.",
                   with_subtitles.data["description"]
      assert_equal album["Tracks"][1], with_subtitles.data["track_data"]
      assert_equal Time.parse("2024-02-01T01:02:03+00:00"), with_subtitles.data["last_modified_at"]
      assert site.config["indexable"]
    end
  end

  def test_track_description_limits_long_subtitle_excerpts
    with_site do |root, site|
      album = album_data
      album["Tracks"][1]["Subtitles"] = [{ "Text" => "A long subtitle. " * 20 }]
      write_source_file(root, "assets/json/data.combined.json", JSON.generate("Albums" => [album]), "2024-02-01T01:02:03+00:00")

      with_indexable_pages { Jekyll::TrackPagesGenerator.new.generate(site) }

      description = site.collections["tracks"].docs.last.data["description"]
      assert description.start_with?("With Subtitles from Sample Album by Longmont Potion Castle. ")
      assert_operator description.length, :<=, 155
      assert description.end_with?("...")
    end
  end

  private

  def with_site
    Dir.mktmpdir("generated Jekyll pages") do |root|
      git(root, "init", "-q")
      git(root, "config", "user.name", "Generated Pages Test")
      git(root, "config", "user.email", "generated-pages-test@example.invalid")
      site = Jekyll::Site.new(
        Jekyll.configuration(
          "source" => root,
          "destination" => File.join(root, "_site"),
          "collections" => {
            "albums" => { "output" => true, "permalink" => "/albums/:title/" },
            "tracks" => { "output" => true }
          }
        )
      )
      site.reset
      yield root, site
    end
  end

  def album_data
    {
      "Album" => "Sample Album",
      "Album_Slug" => "sample-album",
      "Year" => 1999,
      "Album_Picture" => "sample-cover.jpg",
      "Tracks" => [
        {
          "Track_Title" => "No Subtitles",
          "Track_Number" => 1,
          "Track_Length" => 42,
          "Track_JSONPath" => "disc-1/track-01.json",
          "Subtitles" => []
        },
        {
          "Track_Title" => "With Subtitles",
          "Track_Number" => 2,
          "Track_Length" => 84,
          "Track_JSONPath" => "disc-1/track-02.json",
          "Subtitles" => [
            { "Text" => "  First subtitle. " },
            { "Text" => "Second subtitle." }
          ]
        }
      ]
    }
  end

  def empty_album_data
    {
      "Album" => "Empty Album",
      "Year" => 2000,
      "Album_Picture" => "empty-cover.jpg",
      "Tracks" => []
    }
  end

  def write_track_source(root, album_slug, track, timestamp)
    relative_path = File.join(
      "assets", "json", album_slug, track.fetch("Track_JSONPath")
    )
    write_source_file(root, relative_path, "{}", timestamp)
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
