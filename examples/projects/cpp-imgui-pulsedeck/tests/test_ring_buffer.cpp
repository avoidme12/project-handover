#include "pulsedeck/util/ring_buffer.hpp"

#include <cmath>
#include <iostream>
#include <stdexcept>
#include <string>

namespace {

int failures = 0;

void expect(bool condition, const std::string& message) {
    if (!condition) {
        ++failures;
        std::cerr << "FAIL: " << message << "\n";
    }
}

void test_push_and_overflow() {
    pulsedeck::RingBuffer<double> buffer(4);
    expect(buffer.empty(), "ring buffer starts empty");
    expect(!buffer.full(), "ring buffer not full");

    for (int i = 1; i <= 6; ++i) {
        buffer.push(static_cast<double>(i));
    }
    expect(buffer.full(), "ring buffer full after overflow");
    expect(buffer.size() == 4, "ring buffer size capped");
    expect(buffer.at(0) == 3.0, "oldest value after overflow");
    expect(buffer.at(1) == 4.0, "second value after overflow");
    expect(buffer.at(3) == 6.0, "newest value after overflow");
    expect(buffer.latest() == 6.0, "latest value");

    const auto values = buffer.to_vector();
    expect(values.size() == 4, "to_vector size");
    expect(values.front() == 3.0 && values.back() == 6.0, "to_vector order");
}

void test_average_and_clear() {
    pulsedeck::RingBuffer<double> buffer(3);
    buffer.push(10.0);
    buffer.push(20.0);
    buffer.push(30.0);
    expect(std::fabs(buffer.average() - 20.0) < 1e-9, "average value");
    buffer.clear();
    expect(buffer.empty(), "clear empties buffer");
    expect(std::fabs(buffer.average()) < 1e-9, "average after clear");
    expect(buffer.latest() == 0.0, "latest on empty returns zero");
}

void test_bounds() {
    pulsedeck::RingBuffer<int> buffer(2);
    buffer.push(7);
    bool threw = false;
    try {
        (void)buffer.at(5);
    } catch (const std::out_of_range&) {
        threw = true;
    }
    expect(threw, "at() throws out_of_range");
    expect(buffer.at(0) == 7, "first element accessible");
}

}  // namespace

void run_ring_buffer_tests() {
    test_push_and_overflow();
    test_average_and_clear();
    test_bounds();
}
