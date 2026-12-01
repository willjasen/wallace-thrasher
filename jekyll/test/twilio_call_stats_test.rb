# frozen_string_literal: true

require "minitest/autorun"
require "json"
require "net/http"

module Jekyll
  class Generator
    def self.safe(*) = nil
    def self.priority(*) = nil
  end

  module Errors
    class FatalException < StandardError; end
  end

  module Logger
    def self.info(*) = nil
  end
end

require_relative "../_plugins/twilio_call_stats"

class TwilioCallStatsTest < Minitest::Test
  class FakeResponse
    attr_reader :body, :code

    def initialize(body, code = "200")
      @body = body
      @code = code
    end

    def is_a?(klass)
      klass == Net::HTTPSuccess ? @code == "200" : super
    end
  end

  def test_fetch_paginates_deduplicates_filters_and_finds_latest_call
    env = base_env
    stats = Stretchie::TwilioCallStats.new(env)
    stats.define_singleton_method(:request) do |path|
      case path
      when /PageSize=1000\z/
        FakeResponse.new(JSON.generate(
          "calls" => [
            { "status" => "completed", "direction" => "inbound", "from" => "+15550000001", "to" => "+15550009999", "start_time" => "2024-01-01T10:00:00Z" },
            { "status" => "completed", "direction" => "outbound", "from" => "+15550000001", "to" => "+15550009999", "start_time" => "2024-01-02T10:00:00Z" },
            { "status" => "completed", "direction" => "outbound", "from" => "client:web_alice", "to" => "+15550009999", "start_time" => "2024-01-03T10:00:00Z" },
            { "status" => "busy", "direction" => "inbound", "from" => "+15550000002", "to" => "+15550009999", "start_time" => "2024-01-04T10:00:00Z" }
          ],
          "next_page_uri" => "/next-page"
        ))
      when "/next-page"
        FakeResponse.new(JSON.generate(
          "calls" => [
            { "status" => "completed", "direction" => "inbound", "from" => "+15550000001", "to" => "+15550009999", "date_created" => "2024-03-01T10:00:00Z" },
            { "status" => "completed", "direction" => "outbound", "from" => "client:web_alice", "to" => "+15550009999", "start_time" => "2024-02-01T10:00:00Z" },
            { "status" => "completed", "direction" => "inbound", "from" => "+15550000002", "to" => "+15550008888", "start_time" => "2024-03-02T10:00:00Z" }
          ]
        ))
      else
        raise "unexpected path: #{path}"
      end
    end

    result = stats.fetch

    assert_equal true, result["available"]
    assert_equal 2, result["total"]
    assert_equal 1, result["phone"]
    assert_equal 1, result["web"]
    assert_equal "2024-03-01T10:00:00Z", result["last_call_at"]
  end

  def test_api_key_credentials_take_precedence_over_auth_token
    env = base_env.merge("TWILIO_API_KEY" => "SK-key", "TWILIO_API_SECRET" => "secret")
    stats = Stretchie::TwilioCallStats.new(env)

    assert_equal "SK-key", stats.instance_variable_get(:@username)
    assert_equal "secret", stats.instance_variable_get(:@password)
  end

  def test_account_auth_credentials_are_used_without_api_key
    stats = Stretchie::TwilioCallStats.new(base_env)

    assert_equal "AC-account", stats.instance_variable_get(:@username)
    assert_equal "auth-token", stats.instance_variable_get(:@password)
  end

  def test_missing_credentials_raise_key_error
    assert_raises(KeyError) do
      Stretchie::TwilioCallStats.new({})
    end
  end

  def test_request_raises_for_http_api_error
    stats = Stretchie::TwilioCallStats.new(base_env)
    http_error = Object.new
    http_error.define_singleton_method(:code) { "401" }
    http_error.define_singleton_method(:body) { "Unauthorized" }
    http_error.define_singleton_method(:is_a?) { |klass| klass == Net::HTTPSuccess ? false : super(klass) }

    original_start = Net::HTTP.method(:start)
    Net::HTTP.define_singleton_method(:start) do |*|
      http_error
    end

    error = assert_raises(RuntimeError) do
      stats.send(:request, "/2010-04-01/Accounts/AC-account/Calls.json")
    end
    assert_equal "Twilio Calls API returned HTTP 401", error.message
  ensure
    Net::HTTP.define_singleton_method(:start, original_start)
  end

  def test_generator_disables_stats_outside_netlify
    site = Struct.new(:data).new({})
    with_environment("NETLIFY", "false") do
      Stretchie::TwilioCallStatsGenerator.new.generate(site)
    end
    assert_equal({ "available" => false }, site.data["twilio_call_stats"])
  end

  private

  def base_env
    {
      "TWILIO_ACCOUNT_SID" => "AC-account",
      "TWILIO_AUTH_TOKEN" => "auth-token",
      "TWILIO_PHONE_NUMBER" => "+15550009999"
    }
  end

  def with_environment(name, value)
    original = ENV[name]
    ENV[name] = value
    yield
  ensure
    original.nil? ? ENV.delete(name) : ENV[name] = original
  end
end
