# frozen_string_literal: true

require "minitest/autorun"
require "liquid"
require "jekyll"

require_relative "../_plugins/readme_tag"

class ReadmeTagTest < Minitest::Test
  def test_unavailable_stats_render_no_call_stat_markup
    rendered = render_tag("available" => false)

    refute_includes rendered, "class=\"call-stats\""
  end

  def test_available_stats_format_caller_counts
    rendered = render_tag(
      "available" => true,
      "total" => 12345,
      "phone" => 7890,
      "web" => 4455
    )

    assert_includes rendered, "12,345 unique callers"
    assert_includes rendered, "7,890 by phone"
    assert_includes rendered, "4,455 through the web app"
  end

  def test_last_call_timestamp_uses_configured_timezone
    rendered = render_tag(
      "available" => true,
      "total" => 1,
      "phone" => 1,
      "web" => 0,
      "last_call_at" => "2024-03-01T10:15:30Z"
    )

    assert_includes rendered, "Last call: March 1, 2024 at 5:15 AM EST"
  end

  def test_missing_last_call_timestamp_is_omitted
    rendered = render_tag(
      "available" => true,
      "total" => 1,
      "phone" => 1,
      "web" => 0
    )

    refute_includes rendered, "Last call:"
  end

  def test_invalid_last_call_timestamp_does_not_break_rendering
    rendered = render_tag(
      "available" => true,
      "total" => 1,
      "phone" => 1,
      "web" => 0,
      "last_call_at" => "not-a-timestamp"
    )

    assert_includes rendered, "1 unique callers"
    refute_includes rendered, "Last call:"
  end

  private

  def render_tag(stats)
    site = Struct.new(:data, :config).new(
      { "twilio_call_stats" => stats },
      { "timezone" => "America/New_York" }
    )
    context = Liquid::Context.new({}, {}, { site: site })

    Liquid::Template.parse("{% readme %}").render(context)
  end
end
