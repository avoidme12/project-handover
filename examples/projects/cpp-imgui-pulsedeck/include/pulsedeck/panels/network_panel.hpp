#pragma once

#include "pulsedeck/app.hpp"

namespace pulsedeck {

class NetworkPanel {
public:
    NetworkPanel() = default;
    const char* title() const;
    const char* subtitle() const;
    void draw(AppState& state);

private:
    bool show_loopback_ = false;
    bool use_bits_per_second_ = false;
    float graph_height_ = 110.0f;
};

}  // namespace pulsedeck
