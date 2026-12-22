#pragma once

#include "pulsedeck/metrics.hpp"

#include <memory>
#include <string>

namespace pulsedeck {

struct PlatformInfo {
    std::string os_name;
    std::string os_version;
    std::string hostname;
    std::string kernel_version;
    int logical_cores = 0;
    std::uint64_t total_memory_bytes = 0;
};

class Platform {
public:
    virtual ~Platform() = default;
    virtual PlatformInfo info() const = 0;
    virtual bool initialize() = 0;
    virtual CpuSnapshot read_cpu() = 0;
    virtual MemorySnapshot read_memory() const = 0;
    virtual DiskSnapshot read_disks() = 0;
    virtual NetworkSnapshot read_network() = 0;
    virtual std::vector<ProcessInfo> read_processes(std::size_t limit) = 0;
    virtual SystemSnapshot sample(std::uint64_t sequence, const SamplerConfig& config);
};

std::unique_ptr<Platform> create_platform();
std::string platform_name();

}  // namespace pulsedeck
