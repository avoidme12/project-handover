#include "pulsedeck/panels/process_panel.hpp"

#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/ui/widgets.hpp"
#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <cstring>
#include <imgui.h>

namespace pulsedeck {

const char* ProcessPanel::title() const {
    return "Процессы";
}

const char* ProcessPanel::subtitle() const {
    return "Активные процессы, память и потоки";
}

void ProcessPanel::draw(AppState& state) {
    const ui::Palette& palette = ui::dark_palette();
    std::vector<ProcessInfo> processes = state.last_snapshot.processes;

    ImGui::TextColored(palette.accent, "%s", title());
    ImGui::SameLine();
    ImGui::TextDisabled("%s", subtitle());
    ImGui::Separator();

    ImGui::SetNextItemWidth(220.0f);
    char filter_buffer[128];
    std::strncpy(filter_buffer, state.filter_text.c_str(), sizeof(filter_buffer) - 1);
    filter_buffer[sizeof(filter_buffer) - 1] = '\0';
    if (ImGui::InputText("Фильтр", filter_buffer, sizeof(filter_buffer))) {
        state.filter_text = filter_buffer;
    }
    ImGui::SameLine();
    ImGui::Checkbox("Только активные", &only_active_);
    ImGui::SameLine();
    ImGui::Checkbox("Автопрокрутка", &auto_scroll_);
    ImGui::SliderFloat("CPU не ниже, %", &min_cpu_percent_, 0.0f, 100.0f, "%.1f");

    const std::string filter = format::lower(format::trim(state.filter_text));
    processes.erase(
        std::remove_if(processes.begin(), processes.end(),
                       [&](const ProcessInfo& process) {
                           if (only_active_ && process.cpu_percent <= 0.0) {
                               return true;
                           }
                           if (process.cpu_percent < static_cast<double>(min_cpu_percent_)) {
                               return true;
                           }
                           if (!filter.empty() && format::lower(process.name).find(filter) == std::string::npos) {
                               return true;
                           }
                           return false;
                       }),
        processes.end());

    switch (sort_column_) {
        case 0:
            std::sort(processes.begin(), processes.end(), [&](const ProcessInfo& a, const ProcessInfo& b) {
                return sort_descending_ ? a.pid > b.pid : a.pid < b.pid;
            });
            break;
        case 1:
            std::sort(processes.begin(), processes.end(), [&](const ProcessInfo& a, const ProcessInfo& b) {
                return sort_descending_ ? a.name > b.name : a.name < b.name;
            });
            break;
        case 2:
            std::sort(processes.begin(), processes.end(), [&](const ProcessInfo& a, const ProcessInfo& b) {
                return sort_descending_ ? a.memory_bytes > b.memory_bytes : a.memory_bytes < b.memory_bytes;
            });
            break;
        default:
            std::sort(processes.begin(), processes.end(), [&](const ProcessInfo& a, const ProcessInfo& b) {
                return sort_descending_ ? a.cpu_percent > b.cpu_percent : a.cpu_percent < b.cpu_percent;
            });
            break;
    }

    if (processes.empty()) {
        ui::draw_empty_hint("Процессы не найдены. Измените фильтр или порог CPU.");
        return;
    }

    const ImGuiTableFlags flags = ImGuiTableFlags_Borders | ImGuiTableFlags_RowBg |
                                  ImGuiTableFlags_ScrollY | ImGuiTableFlags_Sortable |
                                  ImGuiTableFlags_Resizable;
    if (ImGui::BeginTable("process-table", 6, flags, ImVec2(0.0f, 380.0f))) {
        ImGui::TableSetupScrollFreeze(0, 1);
        ImGui::TableSetupColumn("PID", ImGuiTableColumnFlags_WidthFixed, 70.0f);
        ImGui::TableSetupColumn("Имя", ImGuiTableColumnFlags_WidthStretch);
        ImGui::TableSetupColumn("CPU %", ImGuiTableColumnFlags_WidthFixed, 80.0f);
        ImGui::TableSetupColumn("Память", ImGuiTableColumnFlags_WidthFixed, 100.0f);
        ImGui::TableSetupColumn("Потоки", ImGuiTableColumnFlags_WidthFixed, 70.0f);
        ImGui::TableSetupColumn("Состояние", ImGuiTableColumnFlags_WidthFixed, 90.0f);
        ImGui::TableHeadersRow();

        if (ImGuiTableSortSpecs* specs = ImGui::TableGetSortSpecs()) {
            if (specs->SpecsDirty && specs->SpecsCount > 0) {
                sort_column_ = specs->Specs[0].ColumnIndex;
                sort_descending_ = specs->Specs[0].SortDirection == ImGuiSortDirection_Descending;
                specs->SpecsDirty = false;
            }
        }

        for (const ProcessInfo& process : processes) {
            ImGui::TableNextRow();
            ImGui::TableNextColumn();
            ImGui::Text("%d", process.pid);
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(format::shorten(process.name, 32).c_str());
            ImGui::TableNextColumn();
            const ImVec4 cpu_color = process.cpu_percent > 50.0 ? palette.critical
                                      : process.cpu_percent > 10.0 ? palette.warning
                                                                  : palette.text;
            ImGui::TextColored(cpu_color, "%.1f", process.cpu_percent);
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(format::bytes(process.memory_bytes).c_str());
            ImGui::TableNextColumn();
            ImGui::Text("%u", process.threads);
            ImGui::TableNextColumn();
            ImGui::Text("%c", process.state);
            if (auto_scroll_ && ImGui::IsWindowHovered()) {
                ImGui::SetScrollHereY(1.0f);
            }
        }
        ImGui::EndTable();
    }
}

}  // namespace pulsedeck
