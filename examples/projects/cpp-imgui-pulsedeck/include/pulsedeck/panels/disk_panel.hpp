#pragma once

#include "pulsedeck/app.hpp"

namespace pulsedeck {

class DiskPanel {
public:
    DiskPanel() = default;
    const char* title() const;
    const char* subtitle() const;
    void draw(AppState& state);

private:
    bool sort_by_activity_ = true;
    bool hide_idle_ = true;
    float activity_threshold_ = 1024.0f;
    int selected_device_ = -1;
};

}  // namespace pulsedeck
