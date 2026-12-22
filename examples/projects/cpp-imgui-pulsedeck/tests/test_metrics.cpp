#include "pulsedeck/metrics.hpp"
#include "pulsedeck/util/format.hpp"

#include <cmath>
#include <cstdlib>
#include <iostream>
#include <string>

void run_sampler_tests();
void run_ring_buffer_tests();
void run_format_tests();

namespace {

int failures = 0;

void expect(bool condition, const std::string& message) {
    if (!condition) {
        ++failures;
        std::cerr << "FAIL: " << message << "\n";
    }
}

void expect_near(double actual, double expected, double epsilon, const std::string& message) {
    if (std::fabs(actual - expected) > epsilon) {
        ++failures;
        std::cerr << "FAIL: " << message << " (actual=" << actual << " expected=" << expected << ")\n";
    }
}

void test_memory_percent() {
    pulsedeck::MemorySnapshot memory;
    memory.total_bytes = 1600;
    memory.used_bytes = 400;
    memory.swap_total_bytes = 200;
    memory.swap_used_bytes = 50;
    expect_near(memory.used_percent(), 25.0, 0.001, "memory used percent");
    expect_near(memory.swap_used_percent(), 25.0, 0.001, "swap used percent");
    memory.total_bytes = 0;
    expect_near(memory.used_percent(), 0.0, 0.001, "zero total memory");
}

void test_cpu_delta() {
    pulsedeck::CpuSnapshot previous;
    previous.total_ticks = 1000;
    previous.idle_ticks = 600;
    previous.user_ticks = 300;
    previous.system_ticks = 80;
    previous.iowait_ticks = 20;

    pulsedeck::CpuSnapshot current;
    current.total_ticks = 1200;
    current.idle_ticks = 660;
    current.user_ticks = 400;
    current.system_ticks = 110;
    current.iowait_ticks = 30;

    const pulsedeck::CpuSnapshot delta = pulsedeck::compute_cpu_delta(previous, current);
    expect_near(delta.usage_percent, 70.0, 0.001, "cpu usage delta");
    expect_near(delta.user_percent, 50.0, 0.001, "cpu user delta");
    expect_near(delta.system_percent, 15.0, 0.001, "cpu system delta");
    expect_near(delta.iowait_percent, 5.0, 0.001, "cpu iowait delta");
}

void test_clamp_and_demo() {
    expect_near(pulsedeck::clamp_percent(-10.0), 0.0, 0.001, "clamp lower");
    expect_near(pulsedeck::clamp_percent(150.0), 100.0, 0.001, "clamp upper");
    expect_near(pulsedeck::clamp_percent(std::nan("")), 0.0, 0.001, "clamp nan");

    const pulsedeck::SystemSnapshot snapshot = pulsedeck::make_demo_snapshot(3);
    expect(snapshot.sequence == 3, "demo sequence");
    expect(!snapshot.processes.empty(), "demo processes");
    expect(snapshot.memory.used_percent() > 0.0, "demo memory used");
    expect(snapshot.disk.devices.size() == 1, "demo disk devices");
    expect(snapshot.network.interfaces.size() == 1, "demo network interfaces");
}

}  // namespace

int main() {
    test_memory_percent();
    test_cpu_delta();
    test_clamp_and_demo();
    run_sampler_tests();
    run_ring_buffer_tests();
    run_format_tests();

    if (failures > 0) {
        std::cerr << failures << " test(s) failed\n";
        return 1;
    }
    std::cout << "All PulseDeck tests passed\n";
    return 0;
}
