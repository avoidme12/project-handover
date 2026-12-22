#pragma once

#include "pulsedeck/app.hpp"
#include "pulsedeck/metrics.hpp"
#include "pulsedeck/panels/cpu_panel.hpp"
#include "pulsedeck/panels/disk_panel.hpp"
#include "pulsedeck/panels/memory_panel.hpp"
#include "pulsedeck/panels/network_panel.hpp"
#include "pulsedeck/panels/process_panel.hpp"

namespace pulsedeck {

enum class PanelKind {
    Cpu,
    Memory,
    Disk,
    Network,
    Processes,
};

class Panel {
public:
    virtual ~Panel() = default;
    virtual PanelKind kind() const = 0;
    virtual const char* title() const = 0;
    virtual const char* subtitle() const = 0;
    virtual void draw(AppState& state) = 0;
};

std::unique_ptr<Panel> make_panel(PanelKind kind);

}  // namespace pulsedeck
