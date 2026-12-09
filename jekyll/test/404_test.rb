# frozen_string_literal: true

require "minitest/autorun"

class NotFoundPageTest < Minitest::Test
  def setup
    @source = File.read(File.expand_path("../404.html", __dir__))
  end

  def test_404_uses_the_site_layout_and_base_relative_links
    assert_match(/^layout: base$/, @source)
    assert_match(%r{href="\{\{ '/' \| relative_url \}\}"}, @source)
    assert_match(%r{href="\{\{ '/subtitles/' \| relative_url \}\}"}, @source)
    assert_match(%r{href="\{\{ '/albums/' \| relative_url \}\}"}, @source)
  end

  def test_404_does_not_request_the_stale_missing_assets
    refute_match(%r{(?:css/style\.min\.css|lib/fontawesome-free/all\.min\.css|js/theme\.min\.js)}, @source)
  end

  def test_404_is_excluded_from_search_and_sitemap_metadata
    assert_match(/^noindex: true$/, @source)
    assert_match(/^sitemap: false$/, @source)
  end
end
