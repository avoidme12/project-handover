#pragma once

#include "pulsedeck/app.hpp"

namespace pulsedeck {

class CpuPanel {
public:
    CpuPanel() = default;
    const char* title() const;
    const char* subtitle() const;
    void draw(AppState& state);

private:
    std::vector<double> per_core_history_;
    float core_average_ = 0.0f;
    bool show_per_core_ = true;
};

}  // namespace pulsedeck
