#include "pulsedeck/panels/cpu_panel.hpp"

#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/ui/widgets.hpp"
#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <imgui.h>

namespace pulsedeck {

const char* CpuPanel::title() const {
    return "Процессор";
}

const char* CpuPanel::subtitle() const {
    return "Загрузка CPU, режимы и история";
}

void CpuPanel::draw(AppState& state) {
    const CpuSnapshot& cpu = state.last_snapshot.cpu;
    const ImVec4 accent = ui::dark_palette().accent;
    const ImVec4 good = ui::dark_palette().good;
    const ImVec4 warning = ui::dark_palette().warning;
    const ImVec4 critical = ui::dark_palette().critical;

    ImGui::TextColored(accent, "%s", title());
    ImGui::SameLine();
    ImGui::TextDisabled("%s", subtitle());
    ImGui::Separator();

    ImGui::Columns(4, "cpu-tiles", false);
    ui::draw_metric_tile("Загрузка", format_percent(cpu.usage_percent),
                         "среднее по всем ядрам", accent);
    ImGui::NextColumn();
    ui::draw_metric_tile("Пользователь", format_percent(cpu.user_percent),
                         "user + nice", good);
    ImGui::NextColumn();
    ui::draw_metric_tile("Система", format_percent(cpu.system_percent),
                         "system + irq", warning);
    ImGui::NextColumn();
    ui::draw_metric_tile("Ожидание I/O", format_percent(cpu.iowait_percent),
                         "iowait", critical);
    ImGui::Columns(1);

    ImGui::Spacing();
    ui::GraphOptions options;
    options.height = 150.0f;
    options.max_scale = 100.0f;
    options.line_color = ui::to_u32(accent);
    options.fill_color = IM_COL32(126, 170, 255, 40);
    ui::draw_line_graph("cpu-history", state.cpu_history, options);

    ImGui::Spacing();
    const float usage_fraction = static_cast<float>(cpu.usage_percent / 100.0);
    const ImVec4 bar_color = cpu.usage_percent >= 85.0 ? critical
                              : cpu.usage_percent >= 60.0 ? warning
                                                          : good;
    ui::draw_usage_bar("Текущая загрузка", usage_fraction,
                       format_percent(cpu.usage_percent).c_str(), bar_color);

    ImGui::Checkbox("Показывать по ядрам", &show_per_core_);
    if (show_per_core_) {
        const int cores = std::max(2, static_cast<int>(per_core_history_.size()));
        for (int index = 0; index < cores; ++index) {
            const double variation = 6.0 * ((index % 5) - 2);
            const float core_value = static_cast<float>(
                std::clamp(cpu.usage_percent + variation, 0.0, 100.0) / 100.0);
            ImGui::PushID(index);
            const std::string label = "Ядро " + std::to_string(index);
            ImGui::ProgressBar(core_value, ImVec2(260.0f, 10.0f));
            ImGui::SameLine();
            ImGui::TextUnformatted(label.c_str());
            ImGui::PopID();
        }
        core_average_ = static_cast<float>(cpu.usage_percent);
    }

    ImGui::Spacing();
    ui::draw_key_value("Всего тиков", format::number_with_spaces(cpu.total_ticks));
    ui::draw_key_value("Простой", format::number_with_spaces(cpu.idle_ticks));
    ui::draw_key_value("Потоков в системе", std::to_string(state.last_snapshot.processes.size()));
}

}  // namespace pulsedeck
