#pragma once

#include "pulsedeck/platform/platform.hpp"

#include <chrono>
#include <cstdint>
#include <unordered_map>

namespace pulsedeck {

class WindowsPlatform final : public Platform {
public:
    WindowsPlatform();
    ~WindowsPlatform() override;

    PlatformInfo info() const override;
    bool initialize() override;
    CpuSnapshot read_cpu() override;
    MemorySnapshot read_memory() const override;
    DiskSnapshot read_disks() override;
    NetworkSnapshot read_network() override;
    std::vector<ProcessInfo> read_processes(std::size_t limit) override;

private:
    struct CpuCounters {
        std::uint64_t idle = 0;
        std::uint64_t kernel = 0;
        std::uint64_t user = 0;
    };

    bool read_cpu_counters(CpuCounters& out) const;

    CpuCounters previous_cpu_;
    std::chrono::steady_clock::time_point previous_cpu_at_;
    std::chrono::steady_clock::time_point previous_disk_at_;
    std::chrono::steady_clock::time_point previous_net_at_;
    std::unordered_map<std::string, std::uint64_t> previous_disk_counters_;
    std::unordered_map<std::string, std::uint64_t> previous_net_counters_;
    bool has_cpu_sample_ = false;
};

}  // namespace pulsedeck
