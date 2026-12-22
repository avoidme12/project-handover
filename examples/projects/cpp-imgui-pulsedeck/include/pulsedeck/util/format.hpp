#pragma once

#include <cstdint>
#include <string>

namespace pulsedeck::format {

std::string bytes(std::uint64_t value);
std::string rate(double bytes_per_second);
std::string percent(double value, int precision = 1);
std::string duration(std::uint64_t seconds);
std::string number_with_spaces(std::uint64_t value);
std::string trim(const std::string& value);
std::string lower(const std::string& value);
std::string shorten(const std::string& value, std::size_t max_length);
bool starts_with(const std::string& value, const std::string& prefix);
bool parse_uint64(const std::string& text, std::uint64_t& out);

}  // namespace pulsedeck::format
