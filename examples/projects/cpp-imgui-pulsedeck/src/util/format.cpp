#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <cctype>
#include <cmath>
#include <iomanip>
#include <sstream>

namespace pulsedeck::format {

std::string bytes(std::uint64_t value) {
    static const char* units[] = {"B", "KiB", "MiB", "GiB", "TiB"};
    double amount = static_cast<double>(value);
    std::size_t unit = 0;
    while (amount >= 1024.0 && unit + 1 < sizeof(units) / sizeof(units[0])) {
        amount /= 1024.0;
        ++unit;
    }
    std::ostringstream out;
    if (unit == 0) {
        out << value << " " << units[unit];
    } else {
        out << std::fixed << std::setprecision(1) << amount << " " << units[unit];
    }
    return out.str();
}

std::string rate(double bytes_per_second) {
    if (bytes_per_second < 0.0) {
        bytes_per_second = 0.0;
    }
    return bytes(static_cast<std::uint64_t>(std::llround(bytes_per_second))) + "/s";
}

std::string percent(double value, int precision) {
    if (!std::isfinite(value)) {
        value = 0.0;
    }
    value = std::clamp(value, 0.0, 100.0);
    std::ostringstream out;
    out << std::fixed << std::setprecision(precision) << value << "%";
    return out.str();
}

std::string duration(std::uint64_t seconds) {
    const std::uint64_t days = seconds / 86400;
    const std::uint64_t hours = (seconds % 86400) / 3600;
    const std::uint64_t minutes = (seconds % 3600) / 60;
    const std::uint64_t secs = seconds % 60;
    std::ostringstream out;
    if (days > 0) {
        out << days << "d ";
    }
    out << std::setw(2) << std::setfill('0') << hours << ":"
        << std::setw(2) << std::setfill('0') << minutes << ":"
        << std::setw(2) << std::setfill('0') << secs;
    return out.str();
}

std::string number_with_spaces(std::uint64_t value) {
    std::string raw = std::to_string(value);
    std::string out;
    const std::size_t n = raw.size();
    for (std::size_t i = 0; i < n; ++i) {
        if (i > 0 && (n - i) % 3 == 0) {
            out.push_back(' ');
        }
        out.push_back(raw[i]);
    }
    return out;
}

std::string trim(const std::string& value) {
    auto begin = std::find_if_not(value.begin(), value.end(), [](unsigned char ch) {
        return std::isspace(ch) != 0;
    });
    auto end = std::find_if_not(value.rbegin(), value.rend(), [](unsigned char ch) {
        return std::isspace(ch) != 0;
    }).base();
    if (begin >= end) {
        return {};
    }
    return std::string(begin, end);
}

std::string lower(const std::string& value) {
    std::string out = value;
    std::transform(out.begin(), out.end(), out.begin(), [](unsigned char ch) {
        return static_cast<char>(std::tolower(ch));
    });
    return out;
}

std::string shorten(const std::string& value, std::size_t max_length) {
    if (value.size() <= max_length) {
        return value;
    }
    if (max_length <= 3) {
        return value.substr(0, max_length);
    }
    return value.substr(0, max_length - 3) + "...";
}

bool starts_with(const std::string& value, const std::string& prefix) {
    return value.size() >= prefix.size() &&
           value.compare(0, prefix.size(), prefix) == 0;
}

bool parse_uint64(const std::string& text, std::uint64_t& out) {
    if (text.empty()) {
        return false;
    }
    std::uint64_t result = 0;
    for (char ch : text) {
        if (ch < '0' || ch > '9') {
            return false;
        }
        result = result * 10 + static_cast<std::uint64_t>(ch - '0');
    }
    out = result;
    return true;
}

}  // namespace pulsedeck::format
