#pragma once

#include "pulsedeck/app.hpp"

namespace pulsedeck {

class ProcessPanel {
public:
    ProcessPanel() = default;
    const char* title() const;
    const char* subtitle() const;
    void draw(AppState& state);

private:
    bool auto_scroll_ = false;
    bool only_active_ = false;
    float min_cpu_percent_ = 0.0f;
    int sort_column_ = 2;
    bool sort_descending_ = true;
};

}  // namespace pulsedeck
