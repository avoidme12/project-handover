#include "pulsedeck/metrics.hpp"

#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <cmath>
#include <iomanip>
#include <sstream>

namespace pulsedeck {

double MemorySnapshot::used_percent() const {
    if (total_bytes == 0) {
        return 0.0;
    }
    return static_cast<double>(used_bytes) * 100.0 / static_cast<double>(total_bytes);
}

double MemorySnapshot::swap_used_percent() const {
    if (swap_total_bytes == 0) {
        return 0.0;
    }
    return static_cast<double>(swap_used_bytes) * 100.0 / static_cast<double>(swap_total_bytes);
}

double clamp_percent(double value) {
    if (!std::isfinite(value)) {
        return 0.0;
    }
    return std::clamp(value, 0.0, 100.0);
}

CpuSnapshot compute_cpu_delta(const CpuSnapshot& previous, const CpuSnapshot& current) {
    CpuSnapshot result = current;
    if (current.total_ticks <= previous.total_ticks) {
        result.usage_percent = 0.0;
        return result;
    }
    const double total_delta = static_cast<double>(current.total_ticks - previous.total_ticks);
    const double idle_delta = static_cast<double>(current.idle_ticks - previous.idle_ticks);
    const double busy = std::max(0.0, total_delta - idle_delta);
    result.usage_percent = clamp_percent(busy * 100.0 / total_delta);

    auto positive_delta = [](std::uint64_t now, std::uint64_t before) {
        return now >= before ? static_cast<double>(now - before) : 0.0;
    };
    const double user_delta = positive_delta(current.user_ticks, previous.user_ticks);
    const double system_delta = positive_delta(current.system_ticks, previous.system_ticks);
    const double iowait_delta = positive_delta(current.iowait_ticks, previous.iowait_ticks);
    result.user_percent = clamp_percent(user_delta * 100.0 / total_delta);
    result.system_percent = clamp_percent(system_delta * 100.0 / total_delta);
    result.iowait_percent = clamp_percent(iowait_delta * 100.0 / total_delta);
    return result;
}

std::string format_bytes(std::uint64_t bytes) {
    return format::bytes(bytes);
}

std::string format_rate(double bytes_per_second) {
    return format::rate(bytes_per_second);
}

std::string format_percent(double value, int precision) {
    return format::percent(value, precision);
}

SystemSnapshot make_demo_snapshot(std::uint64_t sequence) {
    SystemSnapshot snapshot;
    snapshot.sequence = sequence;
    snapshot.timestamp_ms = sequence * 1000;
    snapshot.hostname = "demo-host";
    snapshot.kernel_version = "demo";
    snapshot.uptime_text = format::duration(sequence * 7 + 3600);

    const double phase = static_cast<double>(sequence % 60) / 60.0;
    snapshot.cpu.usage_percent = 25.0 + 20.0 * std::sin(phase * 6.2831853);
    snapshot.cpu.user_percent = snapshot.cpu.usage_percent * 0.7;
    snapshot.cpu.system_percent = snapshot.cpu.usage_percent * 0.25;
    snapshot.cpu.iowait_percent = snapshot.cpu.usage_percent * 0.05;

    snapshot.memory.total_bytes = 32ULL * 1024ULL * 1024ULL * 1024ULL;
    snapshot.memory.used_bytes = 14ULL * 1024ULL * 1024ULL * 1024ULL;
    snapshot.memory.available_bytes = snapshot.memory.total_bytes - snapshot.memory.used_bytes;
    snapshot.memory.swap_total_bytes = 8ULL * 1024ULL * 1024ULL * 1024ULL;
    snapshot.memory.swap_used_bytes = 1ULL * 1024ULL * 1024ULL * 1024ULL;

    DiskDeviceSnapshot disk;
    disk.name = "nvme0n1";
    disk.reads = 1200 + sequence;
    disk.writes = 800 + sequence * 2;
    disk.read_bytes_per_sec = 4.0 * 1024.0 * 1024.0;
    disk.write_bytes_per_sec = 1.5 * 1024.0 * 1024.0;
    snapshot.disk.devices.push_back(disk);
    snapshot.disk.total_read_bytes_per_sec = disk.read_bytes_per_sec;
    snapshot.disk.total_write_bytes_per_sec = disk.write_bytes_per_sec;

    NetworkInterfaceSnapshot net;
    net.name = "eth0";
    net.rx_bytes = 5ULL * 1024ULL * 1024ULL * 1024ULL + sequence * 4096;
    net.tx_bytes = 2ULL * 1024ULL * 1024ULL * 1024ULL + sequence * 2048;
    net.rx_bytes_per_sec = 300.0 * 1024.0;
    net.tx_bytes_per_sec = 120.0 * 1024.0;
    snapshot.network.interfaces.push_back(net);
    snapshot.network.total_rx_bytes_per_sec = net.rx_bytes_per_sec;
    snapshot.network.total_tx_bytes_per_sec = net.tx_bytes_per_sec;

    ProcessInfo proc;
    proc.pid = 1000 + static_cast<std::int32_t>(sequence % 50);
    proc.parent_pid = 1;
    proc.name = sequence % 2 == 0 ? "pulsedeck" : "systemd";
    proc.state = 'R';
    proc.cpu_percent = 6.5;
    proc.memory_bytes = 220ULL * 1024ULL * 1024ULL;
    proc.threads = 8;
    snapshot.processes.push_back(proc);
    return snapshot;
}

}  // namespace pulsedeck
