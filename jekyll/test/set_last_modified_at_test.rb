# frozen_string_literal: true

require "minitest/autorun"
require "tmpdir"
require "fileutils"
require "open3"
require "time"

module Jekyll
  module Hooks
    def self.register(*, &block)
      @hook = block
    end

    def self.hook
      @hook
    end
  end
end

require_relative "../_plugins/set_last_modified_at"

class SetLastModifiedAtTest < Minitest::Test
  def test_git_timestamp_uses_latest_commit_for_source_file
    with_git_repository do |root|
      path = File.join(root, "page.md")
      File.write(path, "committed")
      commit_file(root, "page.md", "2024-01-02T03:04:05+00:00")
      File.write(path, "uncommitted edit")

      assert_equal Time.parse("2024-01-02T03:04:05+00:00"), Jekyll.git_timestamp(root, path)
    end
  end

  def test_post_read_hook_falls_back_to_file_mtime_for_untracked_source
    with_git_repository do |root|
      path = File.join(root, "untracked.md")
      File.write(path, "untracked")
      mtime = Time.at(1_700_000_000).utc
      File.utime(mtime, mtime, path)
      document = Struct.new(:data, :path).new({}, path)
      site = Struct.new(:pages, :collections, :source).new([document], {}, root)

      Jekyll::Hooks.hook.call(site)

      assert_equal mtime, document.data["last_modified_at"]
    end
  end

  def test_track_timestamp_resolves_generated_track_json_path
    with_git_repository do |root|
      album_slug = "album-slug"
      track_json_path = "disc-1/track-01.json"
      relative_path = File.join("assets", "json", album_slug, track_json_path)
      path = File.join(root, relative_path)
      FileUtils.mkdir_p(File.dirname(path))
      File.write(path, "{}")
      commit_file(root, relative_path, "2024-05-06T07:08:09+00:00")

      assert_equal Time.parse("2024-05-06T07:08:09+00:00"),
                   Jekyll.track_timestamp(root, album_slug, track_json_path)
    end
  end

  def test_timestamp_plugins_do_not_use_global_site_time
    plugin_sources = %w[set_last_modified_at.rb generate_track_pages.rb generate_album_pages.rb].map do |filename|
      File.read(File.join(__dir__, "..", "_plugins", filename))
    end

    refute_match(/\bsite\.time\b/, plugin_sources.join("\n"))
  end

  private

  def with_git_repository
    Dir.mktmpdir("sitemap git source") do |root|
      git(root, "init", "-q")
      git(root, "config", "user.name", "Timestamp Test")
      git(root, "config", "user.email", "timestamp-test@example.invalid")
      File.write(File.join(root, "baseline.txt"), "baseline")
      git(root, "add", "baseline.txt")
      stdout, status = Open3.capture2e("git", "-C", root, "commit", "-q", "-m", "baseline")
      assert status.success?, "git baseline commit failed: #{stdout}"
      yield root
    end
  end

  def commit_file(root, relative_path, timestamp)
    git(root, "add", relative_path)
    env = {
      "GIT_AUTHOR_DATE" => timestamp,
      "GIT_COMMITTER_DATE" => timestamp
    }
    stdout, status = Open3.capture2e(env, "git", "-C", root, "commit", "-q", "-m", "add source")
    assert status.success?, "git commit failed: #{stdout}"
  end

  def git(root, *arguments)
    stdout, status = Open3.capture2e("git", "-C", root, *arguments)
    assert status.success?, "git #{arguments.join(' ')} failed: #{stdout}"
  end
end
