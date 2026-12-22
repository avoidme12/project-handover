#include "pulsedeck/platform/windows_platform.hpp"

#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <chrono>
#include <cstring>
#include <string>
#include <vector>

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <pdh.h>
#include <psapi.h>
#include <tlhelp32.h>
#endif

namespace pulsedeck {

WindowsPlatform::WindowsPlatform() = default;
WindowsPlatform::~WindowsPlatform() = default;

PlatformInfo WindowsPlatform::info() const {
    PlatformInfo result;
    result.os_name = "Windows";
#ifdef _WIN32
    result.hostname = "windows-host";
    result.logical_cores = static_cast<int>(GetActiveProcessorCount(ALL_PROCESSOR_GROUPS));
    MEMORYSTATUSEX memory;
    memory.dwLength = sizeof(memory);
    if (GlobalMemoryStatusEx(&memory)) {
        result.total_memory_bytes = memory.ullTotalPhys;
    }
#else
    result.logical_cores = 1;
    result.total_memory_bytes = 0;
#endif
    if (result.logical_cores <= 0) {
        result.logical_cores = 1;
    }
    result.os_version = "10";
    result.kernel_version = result.os_version;
    return result;
}

bool WindowsPlatform::initialize() {
    previous_cpu_at_ = std::chrono::steady_clock::now();
    previous_disk_at_ = previous_cpu_at_;
    previous_net_at_ = previous_cpu_at_;
    return read_cpu_counters(previous_cpu_);
}

bool WindowsPlatform::read_cpu_counters(CpuCounters& out) const {
#ifdef _WIN32
    FILETIME idle_time;
    FILETIME kernel_time;
    FILETIME user_time;
    if (!GetSystemTimes(&idle_time, &kernel_time, &user_time)) {
        return false;
    }
    auto to_u64 = [](const FILETIME& value) -> std::uint64_t {
        ULARGE_INTEGER combined;
        combined.LowPart = value.dwLowDateTime;
        combined.HighPart = value.dwHighDateTime;
        return combined.QuadPart;
    };
    out.idle = to_u64(idle_time);
    out.kernel = to_u64(kernel_time);
    out.user = to_u64(user_time);
    return true;
#else
    out = CpuCounters{};
    return false;
#endif
}

CpuSnapshot WindowsPlatform::read_cpu() {
    CpuCounters current;
    if (!read_cpu_counters(current)) {
        return {};
    }
    CpuSnapshot snapshot;
    snapshot.total_ticks = current.kernel + current.user;
    snapshot.idle_ticks = current.idle;
    snapshot.user_ticks = current.user;
    snapshot.system_ticks = current.kernel;

    if (has_cpu_sample_) {
        const std::uint64_t total_delta = (current.kernel - previous_cpu_.kernel) +
                                          (current.user - previous_cpu_.user);
        const std::uint64_t idle_delta = current.idle - previous_cpu_.idle;
        if (total_delta > 0) {
            snapshot.usage_percent = clamp_percent(
                static_cast<double>(total_delta - idle_delta) * 100.0 /
                static_cast<double>(total_delta));
            snapshot.system_percent = clamp_percent(
                static_cast<double>(current.kernel - previous_cpu_.kernel) * 100.0 /
                static_cast<double>(total_delta));
            snapshot.user_percent = clamp_percent(
                static_cast<double>(current.user - previous_cpu_.user) * 100.0 /
                static_cast<double>(total_delta));
        }
    }
    previous_cpu_ = current;
    has_cpu_sample_ = true;
    previous_cpu_at_ = std::chrono::steady_clock::now();
    return snapshot;
}

MemorySnapshot WindowsPlatform::read_memory() const {
    MemorySnapshot snapshot;
#ifdef _WIN32
    MEMORYSTATUSEX status;
    status.dwLength = sizeof(status);
    if (GlobalMemoryStatusEx(&status)) {
        snapshot.total_bytes = status.ullTotalPhys;
        snapshot.available_bytes = status.ullAvailPhys;
        snapshot.used_bytes = status.ullTotalPhys - status.ullAvailPhys;
        snapshot.swap_total_bytes = status.ullTotalPageFile;
        snapshot.swap_used_bytes = status.ullTotalPageFile - status.ullAvailPageFile;
    }
#endif
    return snapshot;
}

DiskSnapshot WindowsPlatform::read_disks() {
    DiskSnapshot snapshot;
    const auto now = std::chrono::steady_clock::now();
    const double seconds = std::max(
        0.001,
        std::chrono::duration<double>(now - previous_disk_at_).count());
    previous_disk_at_ = now;
    std::vector<DiskDeviceSnapshot> devices;
    for (char letter = 'C'; letter <= 'Z'; ++letter) {
        const std::string root = std::string(1, letter) + ":\\";
#ifdef _WIN32
        const UINT type = GetDriveTypeA(root.c_str());
        if (type != DRIVE_FIXED) {
            continue;
        }
        ULARGE_INTEGER free_bytes;
        ULARGE_INTEGER total_bytes;
        ULARGE_INTEGER total_free;
        if (!GetDiskFreeSpaceExA(root.c_str(), &free_bytes, &total_bytes, &total_free)) {
            continue;
        }
        DiskDeviceSnapshot device;
        device.name = std::string(1, letter) + ":";
        device.reads = 0;
        device.writes = 0;
        device.read_sectors = 0;
        device.write_sectors = 0;
        device.read_bytes_per_sec = 0.0;
        device.write_bytes_per_sec = 0.0;
        devices.push_back(device);
#endif
    }
    snapshot.devices = std::move(devices);
    (void)seconds;
    return snapshot;
}

NetworkSnapshot WindowsPlatform::read_network() {
    NetworkSnapshot snapshot;
    previous_net_at_ = std::chrono::steady_clock::now();
    return snapshot;
}

std::vector<ProcessInfo> WindowsPlatform::read_processes(std::size_t limit) {
    std::vector<ProcessInfo> result;
#ifdef _WIN32
    HANDLE snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
    if (snapshot == INVALID_HANDLE_VALUE) {
        return result;
    }
    PROCESSENTRY32 entry;
    entry.dwSize = sizeof(entry);
    if (Process32First(snapshot, &entry)) {
        do {
            ProcessInfo info;
            info.pid = static_cast<std::int32_t>(entry.th32ProcessID);
            info.parent_pid = static_cast<std::int32_t>(entry.th32ParentProcessID);
            info.name = entry.szExeFile;
            info.state = 'R';
            info.threads = entry.cntThreads;
            info.cpu_percent = 0.0;
            info.memory_bytes = 0;

            HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, entry.th32ProcessID);
            if (process != nullptr) {
                PROCESS_MEMORY_COUNTERS counters;
                counters.cb = sizeof(counters);
                if (GetProcessMemoryInfo(process, &counters, sizeof(counters))) {
                    info.memory_bytes = counters.WorkingSetSize;
                }
                CloseHandle(process);
            }
            result.push_back(std::move(info));
        } while (Process32Next(snapshot, &entry));
    }
    CloseHandle(snapshot);
#endif
    std::sort(result.begin(), result.end(), [](const ProcessInfo& left, const ProcessInfo& right) {
        return left.memory_bytes > right.memory_bytes;
    });
    if (result.size() > limit) {
        result.resize(limit);
    }
    return result;
}

}  // namespace pulsedeck
