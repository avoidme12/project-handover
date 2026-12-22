#pragma once

#include "pulsedeck/app.hpp"

namespace pulsedeck {

class MemoryPanel {
public:
    MemoryPanel() = default;
    const char* title() const;
    const char* subtitle() const;
    void draw(AppState& state);

private:
    bool show_swap_ = true;
    bool show_legend_ = true;
    float graph_scale_ = 1.0f;
};

}  // namespace pulsedeck
