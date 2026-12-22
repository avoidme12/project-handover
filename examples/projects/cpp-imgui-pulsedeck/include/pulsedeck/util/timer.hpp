#pragma once

#include <chrono>
#include <cstdint>
#include <string>

namespace pulsedeck {

class Timer {
public:
    Timer();
    explicit Timer(bool start_immediately);
    void start();
    void stop();
    void reset();
    bool running() const;
    std::uint64_t elapsed_ms() const;
    double elapsed_seconds() const;
    std::string elapsed_text() const;

private:
    using Clock = std::chrono::steady_clock;
    Clock::time_point started_at_;
    Clock::time_point stopped_at_;
    bool running_ = false;
};

class FpsCounter {
public:
    explicit FpsCounter(double smoothing = 0.1);
    void tick();
    double fps() const;
    double frame_time_ms() const;
    void reset();

private:
    using Clock = std::chrono::steady_clock;
    Clock::time_point last_tick_;
    double smoothing_;
    double fps_ = 0.0;
    double frame_time_ms_ = 0.0;
    bool initialized_ = false;
};

std::uint64_t unix_timestamp_ms();
std::uint64_t monotonic_ms();

}  // namespace pulsedeck
