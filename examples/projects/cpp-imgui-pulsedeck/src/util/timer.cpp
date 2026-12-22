#include "pulsedeck/util/timer.hpp"

#include "pulsedeck/util/format.hpp"

#include <iomanip>
#include <sstream>

namespace pulsedeck {

Timer::Timer()
    : started_at_(Clock::now()), stopped_at_(started_at_), running_(true) {}

Timer::Timer(bool start_immediately)
    : started_at_(Clock::now()), stopped_at_(started_at_), running_(start_immediately) {}

void Timer::start() {
    started_at_ = Clock::now();
    stopped_at_ = started_at_;
    running_ = true;
}

void Timer::stop() {
    if (running_) {
        stopped_at_ = Clock::now();
        running_ = false;
    }
}

void Timer::reset() {
    started_at_ = Clock::now();
    stopped_at_ = started_at_;
}

bool Timer::running() const {
    return running_;
}

std::uint64_t Timer::elapsed_ms() const {
    const auto end = running_ ? Clock::now() : stopped_at_;
    return static_cast<std::uint64_t>(
        std::chrono::duration_cast<std::chrono::milliseconds>(end - started_at_).count());
}

double Timer::elapsed_seconds() const {
    return static_cast<double>(elapsed_ms()) / 1000.0;
}

std::string Timer::elapsed_text() const {
    const std::uint64_t total_seconds = elapsed_ms() / 1000;
    return format::duration(total_seconds);
}

FpsCounter::FpsCounter(double smoothing)
    : last_tick_(Clock::now()), smoothing_(smoothing) {}

void FpsCounter::tick() {
    const auto now = Clock::now();
    const double dt = std::chrono::duration<double>(now - last_tick_).count();
    last_tick_ = now;
    if (dt <= 0.0) {
        return;
    }
    const double instant = 1.0 / dt;
    if (!initialized_) {
        fps_ = instant;
        initialized_ = true;
    } else {
        fps_ = fps_ * (1.0 - smoothing_) + instant * smoothing_;
    }
    frame_time_ms_ = dt * 1000.0;
}

double FpsCounter::fps() const {
    return fps_;
}

double FpsCounter::frame_time_ms() const {
    return frame_time_ms_;
}

void FpsCounter::reset() {
    last_tick_ = Clock::now();
    fps_ = 0.0;
    frame_time_ms_ = 0.0;
    initialized_ = false;
}

std::uint64_t unix_timestamp_ms() {
    const auto now = std::chrono::system_clock::now();
    return static_cast<std::uint64_t>(
        std::chrono::duration_cast<std::chrono::milliseconds>(now.time_since_epoch()).count());
}

std::uint64_t monotonic_ms() {
    const auto now = std::chrono::steady_clock::now();
    return static_cast<std::uint64_t>(
        std::chrono::duration_cast<std::chrono::milliseconds>(now.time_since_epoch()).count());
}

}  // namespace pulsedeck
