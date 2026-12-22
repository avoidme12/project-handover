#include "pulsedeck/platform/platform.hpp"

#include "pulsedeck/platform/linux_platform.hpp"
#include "pulsedeck/platform/windows_platform.hpp"

#include <cstdlib>
#include <memory>

namespace pulsedeck {

SystemSnapshot Platform::sample(std::uint64_t sequence, const SamplerConfig& config) {
    SystemSnapshot snapshot;
    snapshot.sequence = sequence;
    snapshot.timestamp_ms = static_cast<std::uint64_t>(
        std::chrono::duration_cast<std::chrono::milliseconds>(
            std::chrono::system_clock::now().time_since_epoch())
            .count());

    const PlatformInfo platform_info = info();
    snapshot.hostname = platform_info.hostname;
    snapshot.kernel_version = platform_info.kernel_version;
    snapshot.cpu = read_cpu();
    snapshot.memory = read_memory();
    if (config.collect_disks) {
        snapshot.disk = read_disks();
    }
    if (config.collect_network) {
        snapshot.network = read_network();
    }
    if (config.collect_processes) {
        snapshot.processes = read_processes(256);
    }
    return snapshot;
}

std::unique_ptr<Platform> create_platform() {
#ifdef _WIN32
    return std::make_unique<WindowsPlatform>();
#elif defined(__linux__)
    return std::make_unique<LinuxPlatform>();
#else
    return nullptr;
#endif
}

std::string platform_name() {
#ifdef _WIN32
    return "windows";
#elif defined(__linux__)
    return "linux";
#elif defined(__APPLE__)
    return "macos";
#else
    return "unknown";
#endif
}

}  // namespace pulsedeck
