#include "pulsedeck/metrics.hpp"
#include "pulsedeck/sampler.hpp"

#include <cmath>
#include <iostream>
#include <string>

namespace {

int failures = 0;

void expect(bool condition, const std::string& message) {
    if (!condition) {
        ++failures;
        std::cerr << "FAIL: " << message << "\n";
    }
}

void test_metric_store_history() {
    pulsedeck::MetricStore store(3);
    for (std::uint64_t i = 1; i <= 5; ++i) {
        store.push(pulsedeck::make_demo_snapshot(i));
    }
    expect(store.size() == 3, "store keeps history limit");
    pulsedeck::SystemSnapshot latest;
    expect(store.latest(latest), "store latest exists");
    expect(latest.sequence == 5, "store latest sequence");

    const auto cpu = store.cpu_history();
    expect(cpu.size() == 3, "cpu history size");
    const auto memory = store.memory_history();
    expect(memory.size() == 3, "memory history size");
    const auto rx = store.network_rx_history();
    expect(rx.size() == 3, "network rx history size");

    store.clear();
    expect(store.size() == 0, "store clear");
    expect(!store.latest(latest), "store latest after clear");
}

void test_store_empty() {
    pulsedeck::MetricStore store;
    pulsedeck::SystemSnapshot snapshot;
    expect(!store.latest(snapshot), "empty store latest");
    expect(store.cpu_history().empty(), "empty cpu history");
    expect(store.memory_history().empty(), "empty memory history");
}

void test_summary_text() {
    const pulsedeck::SystemSnapshot snapshot = pulsedeck::make_demo_snapshot(2);
    const std::string summary = pulsedeck::sampler_summary(snapshot);
    expect(summary.find("seq=2") != std::string::npos, "summary has sequence");
    expect(summary.find("cpu=") != std::string::npos, "summary has cpu");
    expect(summary.find("mem=") != std::string::npos, "summary has memory");
}

}  // namespace

void run_sampler_tests() {
    test_metric_store_history();
    test_store_empty();
    test_summary_text();
}
