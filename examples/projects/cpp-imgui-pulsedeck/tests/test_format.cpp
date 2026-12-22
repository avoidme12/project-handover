#include "pulsedeck/util/format.hpp"

#include <iostream>
#include <string>

namespace {

int failures = 0;

void expect(bool condition, const std::string& message) {
    if (!condition) {
        ++failures;
        std::cerr << "FAIL: " << message << "\n";
    }
}

void test_bytes_and_rates() {
    expect(pulsedeck::format::bytes(512) == "512 B", "format bytes small");
    expect(pulsedeck::format::bytes(2048) == "2.0 KiB", "format bytes kib");
    expect(pulsedeck::format::bytes(5ULL * 1024ULL * 1024ULL) == "5.0 MiB", "format bytes mib");
    expect(pulsedeck::format::rate(-5.0) == "0 B/s", "negative rate clamps to zero");
    expect(pulsedeck::format::rate(2048.0) == "2.0 KiB/s", "rate formatting");
}

void test_percent_and_duration() {
    expect(pulsedeck::format::percent(42.126, 1) == "42.1%", "percent precision");
    expect(pulsedeck::format::percent(150.0) == "100.0%", "percent clamps high");
    expect(pulsedeck::format::percent(-1.0) == "0.0%", "percent clamps low");
    expect(pulsedeck::format::duration(3661) == "01:01:01", "duration hour minute second");
    expect(pulsedeck::format::duration(90061) == "1d 01:01:01", "duration with days");
}

void test_strings_and_parsing() {
    expect(pulsedeck::format::number_with_spaces(1234567) == "1 234 567", "number spaces");
    expect(pulsedeck::format::trim("  pulse deck \t") == "pulse deck", "trim spaces");
    expect(pulsedeck::format::lower("PulseDeck") == "pulsedeck", "lowercase");
    expect(pulsedeck::format::shorten("abcdefghij", 6) == "abc...", "shorten long string");
    expect(pulsedeck::format::shorten("abc", 6) == "abc", "shorten short string");
    expect(pulsedeck::format::starts_with("/proc/stat", "/proc"), "starts_with true");
    expect(!pulsedeck::format::starts_with("stat", "/proc"), "starts_with false");

    std::uint64_t value = 0;
    expect(pulsedeck::format::parse_uint64("12345", value) && value == 12345, "parse uint64");
    expect(!pulsedeck::format::parse_uint64("12x", value), "parse uint64 rejects letters");
    expect(!pulsedeck::format::parse_uint64("", value), "parse uint64 rejects empty");
}

}  // namespace

void run_format_tests() {
    test_bytes_and_rates();
    test_percent_and_duration();
    test_strings_and_parsing();
}
