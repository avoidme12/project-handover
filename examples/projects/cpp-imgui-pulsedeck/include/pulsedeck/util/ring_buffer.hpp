#pragma once

#include <cstddef>
#include <stdexcept>
#include <vector>

namespace pulsedeck {

template <typename T>
class RingBuffer {
public:
    explicit RingBuffer(std::size_t capacity = 64)
        : capacity_(capacity == 0 ? 1 : capacity) {
        data_.reserve(capacity_);
    }

    void push(const T& value) {
        if (data_.size() < capacity_) {
            data_.push_back(value);
            return;
        }
        data_[write_index_] = value;
        write_index_ = (write_index_ + 1) % capacity_;
    }

    void clear() {
        data_.clear();
        write_index_ = 0;
    }

    std::size_t size() const {
        return data_.size();
    }

    std::size_t capacity() const {
        return capacity_;
    }

    bool empty() const {
        return data_.empty();
    }

    bool full() const {
        return data_.size() == capacity_;
    }

    T at(std::size_t logical_index) const {
        if (logical_index >= data_.size()) {
            throw std::out_of_range("RingBuffer::at");
        }
        if (data_.size() < capacity_) {
            return data_[logical_index];
        }
        return data_[(write_index_ + logical_index) % capacity_];
    }

    T latest() const {
        if (data_.empty()) {
            return T{};
        }
        if (data_.size() < capacity_) {
            return data_.back();
        }
        const std::size_t index = (write_index_ + capacity_ - 1) % capacity_;
        return data_[index];
    }

    std::vector<T> to_vector() const {
        std::vector<T> out;
        out.reserve(data_.size());
        for (std::size_t i = 0; i < data_.size(); ++i) {
            out.push_back(at(i));
        }
        return out;
    }

    double average() const {
        if (data_.empty()) {
            return 0.0;
        }
        double sum = 0.0;
        for (const auto& item : data_) {
            sum += static_cast<double>(item);
        }
        return sum / static_cast<double>(data_.size());
    }

private:
    std::vector<T> data_;
    std::size_t capacity_;
    std::size_t write_index_ = 0;
};

}  // namespace pulsedeck
