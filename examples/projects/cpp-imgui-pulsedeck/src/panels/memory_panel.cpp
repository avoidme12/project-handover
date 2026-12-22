#include "pulsedeck/panels/memory_panel.hpp"

#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/ui/widgets.hpp"
#include "pulsedeck/util/format.hpp"

#include <imgui.h>

namespace pulsedeck {

const char* MemoryPanel::title() const {
    return "Память";
}

const char* MemoryPanel::subtitle() const {
    return "Оперативная память и подкачка";
}

void MemoryPanel::draw(AppState& state) {
    const MemorySnapshot& memory = state.last_snapshot.memory;
    const ui::Palette& palette = ui::dark_palette();

    ImGui::TextColored(palette.accent, "%s", title());
    ImGui::SameLine();
    ImGui::TextDisabled("%s", subtitle());
    ImGui::Separator();

    ImGui::Columns(3, "memory-tiles", false);
    ui::draw_metric_tile("Занято", format_bytes(memory.used_bytes),
                         format_percent(memory.used_percent()) + " от общей", palette.accent);
    ImGui::NextColumn();
    ui::draw_metric_tile("Доступно", format_bytes(memory.available_bytes),
                         "без вытеснения", palette.good);
    ImGui::NextColumn();
    ui::draw_metric_tile("Всего", format_bytes(memory.total_bytes),
                         "физическая память", palette.muted);
    ImGui::Columns(1);

    ImGui::Spacing();
    ui::GraphOptions options;
    options.height = 150.0f;
    options.max_scale = 100.0f;
    options.line_color = ui::to_u32(palette.good);
    options.fill_color = IM_COL32(126, 231, 135, 36);
    ui::draw_line_graph("memory-history", state.memory_history, options);

    ImGui::Spacing();
    const ImVec4 memory_color = memory.used_percent() > 90.0 ? palette.critical
                                 : memory.used_percent() > 75.0 ? palette.warning
                                                                : palette.good;
    ui::draw_usage_bar("Использование RAM", static_cast<float>(memory.used_percent() / 100.0),
                       format_percent(memory.used_percent()).c_str(), memory_color);

    ImGui::Checkbox("Показывать swap", &show_swap_);
    ImGui::Checkbox("Показывать легенду", &show_legend_);
    ImGui::SliderFloat("Масштаб графика", &graph_scale_, 0.5f, 2.0f, "%.1fx");

    if (show_swap_) {
        const std::uint64_t swap_used = memory.swap_used_bytes;
        const std::uint64_t swap_total = memory.swap_total_bytes;
        const std::string swap_text = format_bytes(swap_used) + " / " + format_bytes(swap_total);
        ui::draw_usage_bar("Swap", static_cast<float>(memory.swap_used_percent() / 100.0),
                           swap_text.c_str(), palette.accent);
    }

    if (show_legend_) {
        ImGui::Spacing();
        ui::draw_key_value("Использовано", format_bytes(memory.used_bytes));
        ui::draw_key_value("Свободно", format_bytes(memory.available_bytes));
        ui::draw_key_value("Swap занят", format_percent(memory.swap_used_percent()));
    }
}

}  // namespace pulsedeck
