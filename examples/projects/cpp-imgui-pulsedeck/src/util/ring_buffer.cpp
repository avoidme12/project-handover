#include "pulsedeck/util/ring_buffer.hpp"

#include <cstdint>

namespace pulsedeck {

template class RingBuffer<double>;
template class RingBuffer<int>;
template class RingBuffer<std::uint64_t>;

}  // namespace pulsedeck
