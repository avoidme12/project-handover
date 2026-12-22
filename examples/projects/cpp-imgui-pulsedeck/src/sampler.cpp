#include "pulsedeck/sampler.hpp"

#include "pulsedeck/panel.hpp"
#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <utility>

namespace pulsedeck {

MetricStore::MetricStore(std::size_t history_size)
    : history_size_(history_size == 0 ? 1 : history_size) {
    snapshots_.reserve(history_size_);
}

void MetricStore::push(const SystemSnapshot& snapshot) {
    std::lock_guard<std::mutex> lock(mutex_);
    if (snapshots_.size() >= history_size_) {
        snapshots_.erase(snapshots_.begin());
    }
    snapshots_.push_back(snapshot);
}

bool MetricStore::latest(SystemSnapshot& out) const {
    std::lock_guard<std::mutex> lock(mutex_);
    if (snapshots_.empty()) {
        return false;
    }
    out = snapshots_.back();
    return true;
}

std::vector<SystemSnapshot> MetricStore::history() const {
    std::lock_guard<std::mutex> lock(mutex_);
    return snapshots_;
}

std::vector<double> MetricStore::cpu_history() const {
    std::lock_guard<std::mutex> lock(mutex_);
    std::vector<double> out;
    out.reserve(snapshots_.size());
    for (const auto& snapshot : snapshots_) {
        out.push_back(snapshot.cpu.usage_percent);
    }
    return out;
}

std::vector<double> MetricStore::memory_history() const {
    std::lock_guard<std::mutex> lock(mutex_);
    std::vector<double> out;
    out.reserve(snapshots_.size());
    for (const auto& snapshot : snapshots_) {
        out.push_back(snapshot.memory.used_percent());
    }
    return out;
}

std::vector<double> MetricStore::network_rx_history() const {
    std::lock_guard<std::mutex> lock(mutex_);
    std::vector<double> out;
    out.reserve(snapshots_.size());
    for (const auto& snapshot : snapshots_) {
        out.push_back(snapshot.network.total_rx_bytes_per_sec / 1024.0);
    }
    return out;
}

std::vector<double> MetricStore::network_tx_history() const {
    std::lock_guard<std::mutex> lock(mutex_);
    std::vector<double> out;
    out.reserve(snapshots_.size());
    for (const auto& snapshot : snapshots_) {
        out.push_back(snapshot.network.total_tx_bytes_per_sec / 1024.0);
    }
    return out;
}

void MetricStore::clear() {
    std::lock_guard<std::mutex> lock(mutex_);
    snapshots_.clear();
}

std::size_t MetricStore::size() const {
    std::lock_guard<std::mutex> lock(mutex_);
    return snapshots_.size();
}

Sampler::Sampler(std::unique_ptr<Platform> platform, SamplerConfig config)
    : platform_(std::move(platform)),
      config_(config),
      store_(config.history_size),
      interval_ms_(config.interval_ms) {}

Sampler::~Sampler() {
    stop();
}

void Sampler::start() {
    if (running_.exchange(true)) {
        return;
    }
    worker_ = std::thread(&Sampler::run, this);
}

void Sampler::stop() {
    if (!running_.exchange(false)) {
        return;
    }
    wake_.notify_all();
    if (worker_.joinable()) {
        worker_.join();
    }
}

void Sampler::pause() {
    paused_.store(true);
}

void Sampler::resume() {
    paused_.store(false);
    wake_.notify_all();
}

void Sampler::set_interval_ms(int interval_ms) {
    const int clamped = std::clamp(interval_ms, 100, 60000);
    interval_ms_.store(clamped);
    wake_.notify_all();
}

int Sampler::interval_ms() const {
    return interval_ms_.load();
}

bool Sampler::running() const {
    return running_.load();
}

bool Sampler::paused() const {
    return paused_.load();
}

void Sampler::set_callback(SnapshotCallback callback) {
    std::lock_guard<std::mutex> lock(mutex_);
    callback_ = std::move(callback);
}

MetricStore& Sampler::store() {
    return store_;
}

void Sampler::run() {
    collect_once();
    while (running_.load()) {
        std::unique_lock<std::mutex> lock(mutex_);
        const int wait_ms = interval_ms_.load();
        wake_.wait_for(lock, std::chrono::milliseconds(wait_ms), [this]() {
            return !running_.load();
        });
        lock.unlock();
        if (!running_.load()) {
            break;
        }
        if (paused_.load()) {
            continue;
        }
        collect_once();
    }
}

void Sampler::collect_once() {
    if (!platform_) {
        return;
    }
    static std::uint64_t sequence = 0;
    SystemSnapshot snapshot = platform_->sample(++sequence, config_);
    store_.push(snapshot);

    SnapshotCallback callback;
    {
        std::lock_guard<std::mutex> lock(mutex_);
        callback = callback_;
    }
    if (callback) {
        callback(snapshot);
    }
}

std::string sampler_summary(const SystemSnapshot& snapshot) {
    std::string out = "seq=" + std::to_string(snapshot.sequence);
    out += " cpu=" + format_percent(snapshot.cpu.usage_percent);
    out += " mem=" + format_percent(snapshot.memory.used_percent());
    out += " proc=" + std::to_string(snapshot.processes.size());
    return out;
}

}  // namespace pulsedeck
