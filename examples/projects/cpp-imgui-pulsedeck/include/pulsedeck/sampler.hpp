#pragma once

#include "pulsedeck/metrics.hpp"
#include "pulsedeck/platform/platform.hpp"

#include <atomic>
#include <chrono>
#include <condition_variable>
#include <cstddef>
#include <functional>
#include <memory>
#include <mutex>
#include <thread>
#include <vector>

namespace pulsedeck {

using SnapshotCallback = std::function<void(const SystemSnapshot&)>;

class MetricStore {
public:
    explicit MetricStore(std::size_t history_size = 180);

    void push(const SystemSnapshot& snapshot);
    bool latest(SystemSnapshot& out) const;
    std::vector<SystemSnapshot> history() const;
    std::vector<double> cpu_history() const;
    std::vector<double> memory_history() const;
    std::vector<double> network_rx_history() const;
    std::vector<double> network_tx_history() const;
    void clear();
    std::size_t size() const;

private:
    mutable std::mutex mutex_;
    std::vector<SystemSnapshot> snapshots_;
    std::size_t history_size_;
};

class Sampler {
public:
    Sampler(std::unique_ptr<Platform> platform, SamplerConfig config);
    ~Sampler();

    Sampler(const Sampler&) = delete;
    Sampler& operator=(const Sampler&) = delete;

    void start();
    void stop();
    void pause();
    void resume();
    void set_interval_ms(int interval_ms);
    int interval_ms() const;
    bool running() const;
    bool paused() const;
    void set_callback(SnapshotCallback callback);
    MetricStore& store();

private:
    void run();
    void collect_once();

    std::unique_ptr<Platform> platform_;
    SamplerConfig config_;
    MetricStore store_;
    SnapshotCallback callback_;
    mutable std::mutex mutex_;
    std::condition_variable wake_;
    std::thread worker_;
    std::atomic<bool> running_{false};
    std::atomic<bool> paused_{false};
    std::atomic<int> interval_ms_{1000};
};

std::string sampler_summary(const SystemSnapshot& snapshot);

}  // namespace pulsedeck
