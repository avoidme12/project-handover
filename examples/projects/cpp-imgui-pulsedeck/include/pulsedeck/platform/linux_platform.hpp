#pragma once

#include "pulsedeck/platform/platform.hpp"

#include <chrono>
#include <cstdint>
#include <unordered_map>

namespace pulsedeck {

class LinuxPlatform final : public Platform {
public:
    LinuxPlatform();
    ~LinuxPlatform() override;

    PlatformInfo info() const override;
    bool initialize() override;
    CpuSnapshot read_cpu() override;
    MemorySnapshot read_memory() const override;
    DiskSnapshot read_disks() override;
    NetworkSnapshot read_network() override;
    std::vector<ProcessInfo> read_processes(std::size_t limit) override;

private:
    struct CpuTimes {
        std::uint64_t total = 0;
        std::uint64_t idle = 0;
        std::uint64_t user = 0;
        std::uint64_t system = 0;
        std::uint64_t iowait = 0;
    };

    struct DeviceCounters {
        std::uint64_t reads = 0;
        std::uint64_t writes = 0;
        std::uint64_t read_sectors = 0;
        std::uint64_t write_sectors = 0;
    };

    struct NetCounters {
        std::uint64_t rx = 0;
        std::uint64_t tx = 0;
    };

    bool read_cpu_times(CpuTimes& out) const;
    std::uint64_t read_uptime_seconds() const;
    static std::uint64_t elapsed_ms(
        const std::chrono::steady_clock::time_point& previous,
        const std::chrono::steady_clock::time_point& current);

    CpuTimes previous_cpu_;
    std::unordered_map<std::string, DeviceCounters> previous_disks_;
    std::unordered_map<std::string, NetCounters> previous_net_;
    std::chrono::steady_clock::time_point previous_cpu_at_;
    std::chrono::steady_clock::time_point previous_disk_at_;
    std::chrono::steady_clock::time_point previous_net_at_;
    bool has_cpu_sample_ = false;
};

}  // namespace pulsedeck
