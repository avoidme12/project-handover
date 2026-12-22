#include "pulsedeck/platform/linux_platform.hpp"

#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <cctype>
#include <chrono>
#include <cstdlib>
#include <cstring>
#include <dirent.h>
#include <fstream>
#include <sstream>
#include <string>
#include <unistd.h>
#include <utility>
#include <vector>

namespace pulsedeck {

namespace {

std::string read_first_line(const std::string& path) {
    std::ifstream file(path);
    std::string line;
    if (file) {
        std::getline(file, line);
    }
    return format::trim(line);
}

bool is_numeric_name(const char* name) {
    if (name == nullptr || *name == '\0') {
        return false;
    }
    for (const char* cursor = name; *cursor != '\0'; ++cursor) {
        if (std::isdigit(static_cast<unsigned char>(*cursor)) == 0) {
            return false;
        }
    }
    return true;
}

}  // namespace

LinuxPlatform::LinuxPlatform() = default;
LinuxPlatform::~LinuxPlatform() = default;

PlatformInfo LinuxPlatform::info() const {
    PlatformInfo result;
    result.os_name = "Linux";
    result.os_version = read_first_line("/proc/sys/kernel/osrelease");
    result.kernel_version = result.os_version;
    result.hostname = read_first_line("/proc/sys/kernel/hostname");
    result.logical_cores = static_cast<int>(sysconf(_SC_NPROCESSORS_ONLN));
    if (result.logical_cores <= 0) {
        result.logical_cores = 1;
    }
    result.total_memory_bytes = read_memory().total_bytes;
    return result;
}

bool LinuxPlatform::initialize() {
    previous_cpu_at_ = std::chrono::steady_clock::now();
    previous_disk_at_ = previous_cpu_at_;
    previous_net_at_ = previous_cpu_at_;
    return read_cpu_times(previous_cpu_);
}

bool LinuxPlatform::read_cpu_times(CpuTimes& out) const {
    std::ifstream file("/proc/stat");
    if (!file) {
        return false;
    }
    std::string label;
    std::uint64_t user = 0, nice = 0, system = 0, idle = 0, iowait = 0;
    std::uint64_t irq = 0, softirq = 0, steal = 0;
    file >> label >> user >> nice >> system >> idle >> iowait >> irq >> softirq >> steal;
    if (label != "cpu") {
        return false;
    }
    out.user = user + nice;
    out.system = system + irq + softirq;
    out.idle = idle + iowait;
    out.iowait = iowait;
    out.total = out.user + out.system + out.idle + steal;
    return true;
}

std::uint64_t LinuxPlatform::read_uptime_seconds() const {
    std::ifstream file("/proc/uptime");
    double seconds = 0.0;
    if (file) {
        file >> seconds;
    }
    return static_cast<std::uint64_t>(seconds);
}

std::uint64_t LinuxPlatform::elapsed_ms(
    const std::chrono::steady_clock::time_point& previous,
    const std::chrono::steady_clock::time_point& current) {
    const auto delta = std::chrono::duration_cast<std::chrono::milliseconds>(current - previous);
    return static_cast<std::uint64_t>(std::max<std::int64_t>(1, delta.count()));
}

CpuSnapshot LinuxPlatform::read_cpu() {
    CpuTimes times;
    if (!read_cpu_times(times)) {
        return {};
    }
    CpuSnapshot snapshot;
    snapshot.total_ticks = times.total;
    snapshot.idle_ticks = times.idle;
    snapshot.user_ticks = times.user;
    snapshot.system_ticks = times.system;
    snapshot.iowait_ticks = times.iowait;

    if (has_cpu_sample_ && times.total > previous_cpu_.total) {
        const double total_delta = static_cast<double>(times.total - previous_cpu_.total);
        const double idle_delta = static_cast<double>(times.idle - previous_cpu_.idle);
        snapshot.usage_percent = clamp_percent((total_delta - idle_delta) * 100.0 / total_delta);
        snapshot.user_percent = clamp_percent(
            static_cast<double>(times.user - previous_cpu_.user) * 100.0 / total_delta);
        snapshot.system_percent = clamp_percent(
            static_cast<double>(times.system - previous_cpu_.system) * 100.0 / total_delta);
        snapshot.iowait_percent = clamp_percent(
            static_cast<double>(times.iowait - previous_cpu_.iowait) * 100.0 / total_delta);
    } else {
        const double total = times.total > 0 ? static_cast<double>(times.total) : 1.0;
        snapshot.usage_percent = clamp_percent(
            (total - static_cast<double>(times.idle)) * 100.0 / total);
    }
    previous_cpu_ = times;
    has_cpu_sample_ = true;
    previous_cpu_at_ = std::chrono::steady_clock::now();
    return snapshot;
}

MemorySnapshot LinuxPlatform::read_memory() const {
    MemorySnapshot snapshot;
    std::ifstream file("/proc/meminfo");
    std::string key;
    std::uint64_t value = 0;
    std::string unit;
    while (file >> key >> value >> unit) {
        if (key == "MemTotal:") {
            snapshot.total_bytes = value * 1024ULL;
        } else if (key == "MemAvailable:") {
            snapshot.available_bytes = value * 1024ULL;
        } else if (key == "SwapTotal:") {
            snapshot.swap_total_bytes = value * 1024ULL;
        } else if (key == "SwapFree:") {
            snapshot.swap_used_bytes = value * 1024ULL;
        }
    }
    if (snapshot.total_bytes >= snapshot.available_bytes) {
        snapshot.used_bytes = snapshot.total_bytes - snapshot.available_bytes;
    }
    if (snapshot.swap_total_bytes >= snapshot.swap_used_bytes) {
        snapshot.swap_used_bytes = snapshot.swap_total_bytes - snapshot.swap_used_bytes;
    } else {
        snapshot.swap_used_bytes = 0;
    }
    return snapshot;
}

DiskSnapshot LinuxPlatform::read_disks() {
    DiskSnapshot snapshot;
    std::ifstream file("/proc/diskstats");
    if (!file) {
        return snapshot;
    }
    const auto now = std::chrono::steady_clock::now();
    const auto previous_at = previous_disk_at_;
    const std::uint64_t elapsed = elapsed_ms(previous_at, now);
    std::unordered_map<std::string, DeviceCounters> current;

    std::string line;
    while (std::getline(file, line)) {
        std::istringstream stream(line);
        int major = 0, minor = 0;
        std::string name;
        std::uint64_t reads = 0, reads_merged = 0, read_sectors = 0, read_ms = 0;
        std::uint64_t writes = 0, writes_merged = 0, write_sectors = 0, write_ms = 0;
        std::uint64_t in_flight = 0, io_ms = 0, weighted_ms = 0;
        if (!(stream >> major >> minor >> name >> reads >> reads_merged >> read_sectors >> read_ms
                      >> writes >> writes_merged >> write_sectors >> write_ms >> in_flight >> io_ms
                      >> weighted_ms)) {
            continue;
        }
        if (format::starts_with(name, "loop") || format::starts_with(name, "ram") ||
            format::starts_with(name, "dm-")) {
            continue;
        }
        DiskDeviceSnapshot device;
        device.name = name;
        device.reads = reads;
        device.writes = writes;
        device.read_sectors = read_sectors;
        device.write_sectors = write_sectors;

        auto previous = previous_disks_.find(name);
        if (previous != previous_disks_.end()) {
            const DeviceCounters& prev = previous->second;
            const double seconds = static_cast<double>(elapsed) / 1000.0;
            const double read_delta = read_sectors >= prev.read_sectors
                                          ? static_cast<double>(read_sectors - prev.read_sectors)
                                          : 0.0;
            const double write_delta = write_sectors >= prev.write_sectors
                                           ? static_cast<double>(write_sectors - prev.write_sectors)
                                           : 0.0;
            device.read_bytes_per_sec = read_delta * 512.0 / seconds;
            device.write_bytes_per_sec = write_delta * 512.0 / seconds;
        }
        snapshot.total_read_bytes_per_sec += device.read_bytes_per_sec;
        snapshot.total_write_bytes_per_sec += device.write_bytes_per_sec;
        snapshot.devices.push_back(device);
        current[name] = DeviceCounters{reads, writes, read_sectors, write_sectors};
    }

    previous_disks_ = std::move(current);
    previous_disk_at_ = now;
    return snapshot;
}

NetworkSnapshot LinuxPlatform::read_network() {
    NetworkSnapshot snapshot;
    std::ifstream file("/proc/net/dev");
    if (!file) {
        return snapshot;
    }
    const auto now = std::chrono::steady_clock::now();
    const std::uint64_t elapsed = elapsed_ms(previous_net_at_, now);
    std::unordered_map<std::string, NetCounters> current;

    std::string line;
    std::getline(file, line);
    std::getline(file, line);
    while (std::getline(file, line)) {
        const auto colon = line.find(':');
        if (colon == std::string::npos) {
            continue;
        }
        const std::string name = format::trim(line.substr(0, colon));
        if (name.empty() || name == "lo") {
            continue;
        }
        std::istringstream stream(line.substr(colon + 1));
        std::uint64_t rx_bytes = 0, rx_packets = 0, rx_errs = 0, rx_drop = 0;
        std::uint64_t rx_fifo = 0, rx_frame = 0, rx_compressed = 0, rx_multicast = 0;
        std::uint64_t tx_bytes = 0, tx_packets = 0, tx_errs = 0, tx_drop = 0;
        std::uint64_t tx_fifo = 0, tx_colls = 0, tx_carrier = 0, tx_compressed = 0;
        stream >> rx_bytes >> rx_packets >> rx_errs >> rx_drop >> rx_fifo >> rx_frame
            >> rx_compressed >> rx_multicast >> tx_bytes >> tx_packets >> tx_errs >> tx_drop
            >> tx_fifo >> tx_colls >> tx_carrier >> tx_compressed;

        NetworkInterfaceSnapshot item;
        item.name = name;
        item.rx_bytes = rx_bytes;
        item.tx_bytes = tx_bytes;
        auto previous = previous_net_.find(name);
        if (previous != previous_net_.end()) {
            const double seconds = static_cast<double>(elapsed) / 1000.0;
            const double rx_delta = rx_bytes >= previous->second.rx
                                        ? static_cast<double>(rx_bytes - previous->second.rx)
                                        : 0.0;
            const double tx_delta = tx_bytes >= previous->second.tx
                                        ? static_cast<double>(tx_bytes - previous->second.tx)
                                        : 0.0;
            item.rx_bytes_per_sec = rx_delta / seconds;
            item.tx_bytes_per_sec = tx_delta / seconds;
        }
        snapshot.total_rx_bytes_per_sec += item.rx_bytes_per_sec;
        snapshot.total_tx_bytes_per_sec += item.tx_bytes_per_sec;
        snapshot.interfaces.push_back(item);
        current[name] = NetCounters{rx_bytes, tx_bytes};
    }

    previous_net_ = std::move(current);
    previous_net_at_ = now;
    return snapshot;
}

std::vector<ProcessInfo> LinuxPlatform::read_processes(std::size_t limit) {
    std::vector<ProcessInfo> result;
    DIR* dir = opendir("/proc");
    if (dir == nullptr) {
        return result;
    }
    const long page_size = sysconf(_SC_PAGESIZE);
    while (dirent* entry = readdir(dir)) {
        if (!is_numeric_name(entry->d_name)) {
            continue;
        }
        ProcessInfo info;
        info.pid = std::atoi(entry->d_name);
        const std::string base = std::string("/proc/") + entry->d_name;

        const std::string comm = read_first_line(base + "/comm");
        info.name = comm.empty() ? std::string(entry->d_name) : comm;

        std::ifstream stat_file(base + "/stat");
        std::string stat_line;
        std::getline(stat_file, stat_line);
        const auto open_paren = stat_line.find('(');
        const auto close_paren = stat_line.rfind(')');
        if (open_paren != std::string::npos && close_paren != std::string::npos &&
            close_paren + 2 < stat_line.size()) {
            info.state = stat_line[close_paren + 2];
            std::istringstream rest(stat_line.substr(close_paren + 2));
            std::string state_token;
            std::int32_t ppid = 0;
            rest >> state_token >> ppid;
            info.parent_pid = ppid;
        }

        std::ifstream statm(base + "/statm");
        std::uint64_t size_pages = 0, resident_pages = 0;
        if (statm >> size_pages >> resident_pages) {
            info.memory_bytes = resident_pages * static_cast<std::uint64_t>(page_size);
        }

        std::ifstream status(base + "/status");
        std::string line;
        while (std::getline(status, line)) {
            if (format::starts_with(line, "Threads:")) {
                std::istringstream threads_stream(line.substr(8));
                threads_stream >> info.threads;
            }
        }

        info.cpu_percent = 0.0;
        result.push_back(std::move(info));
    }
    closedir(dir);

    std::sort(result.begin(), result.end(), [](const ProcessInfo& left, const ProcessInfo& right) {
        return left.memory_bytes > right.memory_bytes;
    });
    if (result.size() > limit) {
        result.resize(limit);
    }
    return result;
}

}  // namespace pulsedeck
