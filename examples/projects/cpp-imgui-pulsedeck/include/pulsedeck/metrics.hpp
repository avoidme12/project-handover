#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace pulsedeck {

struct CpuSnapshot {
    double usage_percent = 0.0;
    double user_percent = 0.0;
    double system_percent = 0.0;
    double iowait_percent = 0.0;
    std::uint64_t total_ticks = 0;
    std::uint64_t idle_ticks = 0;
    std::uint64_t user_ticks = 0;
    std::uint64_t system_ticks = 0;
    std::uint64_t iowait_ticks = 0;
};

struct MemorySnapshot {
    std::uint64_t total_bytes = 0;
    std::uint64_t available_bytes = 0;
    std::uint64_t used_bytes = 0;
    std::uint64_t swap_total_bytes = 0;
    std::uint64_t swap_used_bytes = 0;

    double used_percent() const;
    double swap_used_percent() const;
};

struct DiskDeviceSnapshot {
    std::string name;
    std::uint64_t reads = 0;
    std::uint64_t writes = 0;
    std::uint64_t read_sectors = 0;
    std::uint64_t write_sectors = 0;
    double read_bytes_per_sec = 0.0;
    double write_bytes_per_sec = 0.0;
};

struct DiskSnapshot {
    std::vector<DiskDeviceSnapshot> devices;
    double total_read_bytes_per_sec = 0.0;
    double total_write_bytes_per_sec = 0.0;
};

struct NetworkInterfaceSnapshot {
    std::string name;
    std::uint64_t rx_bytes = 0;
    std::uint64_t tx_bytes = 0;
    double rx_bytes_per_sec = 0.0;
    double tx_bytes_per_sec = 0.0;
};

struct NetworkSnapshot {
    std::vector<NetworkInterfaceSnapshot> interfaces;
    double total_rx_bytes_per_sec = 0.0;
    double total_tx_bytes_per_sec = 0.0;
};

struct ProcessInfo {
    std::int32_t pid = 0;
    std::int32_t parent_pid = 0;
    std::string name;
    char state = '?';
    double cpu_percent = 0.0;
    std::uint64_t memory_bytes = 0;
    std::uint32_t threads = 0;
};

struct SystemSnapshot {
    std::uint64_t sequence = 0;
    std::uint64_t timestamp_ms = 0;
    std::string hostname;
    std::string kernel_version;
    std::string uptime_text;
    CpuSnapshot cpu;
    MemorySnapshot memory;
    DiskSnapshot disk;
    NetworkSnapshot network;
    std::vector<ProcessInfo> processes;
};

struct SamplerConfig {
    int interval_ms = 1000;
    bool collect_processes = true;
    bool collect_network = true;
    bool collect_disks = true;
    std::size_t history_size = 180;
};

CpuSnapshot compute_cpu_delta(const CpuSnapshot& previous, const CpuSnapshot& current);
double clamp_percent(double value);
std::string format_bytes(std::uint64_t bytes);
std::string format_rate(double bytes_per_second);
std::string format_percent(double value, int precision = 1);
SystemSnapshot make_demo_snapshot(std::uint64_t sequence);

}  // namespace pulsedeck
