#include "pulsedeck/panels/disk_panel.hpp"

#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/ui/widgets.hpp"
#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <imgui.h>

namespace pulsedeck {

const char* DiskPanel::title() const {
    return "Диски";
}

const char* DiskPanel::subtitle() const {
    return "Операции чтения и записи по устройствам";
}

void DiskPanel::draw(AppState& state) {
    const DiskSnapshot& disk = state.last_snapshot.disk;
    const ui::Palette& palette = ui::dark_palette();

    ImGui::TextColored(palette.accent, "%s", title());
    ImGui::SameLine();
    ImGui::TextDisabled("%s", subtitle());
    ImGui::Separator();

    ImGui::Columns(3, "disk-tiles", false);
    ui::draw_metric_tile("Чтение", format::rate(disk.total_read_bytes_per_sec),
                         "суммарно по устройствам", palette.accent);
    ImGui::NextColumn();
    ui::draw_metric_tile("Запись", format::rate(disk.total_write_bytes_per_sec),
                         "суммарно по устройствам", palette.warning);
    ImGui::NextColumn();
    ui::draw_metric_tile("Устройств", std::to_string(disk.devices.size()),
                         "активных в системе", palette.muted);
    ImGui::Columns(1);

    ImGui::Spacing();
    ImGui::Checkbox("Сортировать по активности", &sort_by_activity_);
    ImGui::SameLine();
    ui::draw_icon_toggle("Скрыть простаивающие", &hide_idle_,
                         "Скрывает устройства со скоростью ниже порога");
    ImGui::SliderFloat("Порог, байт/с", &activity_threshold_, 0.0f, 100000.0f, "%.0f");

    std::vector<DiskDeviceSnapshot> devices = disk.devices;
    if (sort_by_activity_) {
        std::sort(devices.begin(), devices.end(),
                  [](const DiskDeviceSnapshot& left, const DiskDeviceSnapshot& right) {
                      return left.read_bytes_per_sec + left.write_bytes_per_sec >
                             right.read_bytes_per_sec + right.write_bytes_per_sec;
                  });
    }

    if (devices.empty()) {
        ui::draw_warning_box("Нет данных", "Файл /proc/diskstats недоступен или не содержит устройств.");
        return;
    }

    if (ImGui::BeginTable("disk-table", 4,
                          ImGuiTableFlags_Borders | ImGuiTableFlags_RowBg |
                              ImGuiTableFlags_SizingStretchProp)) {
        ImGui::TableSetupColumn("Устройство");
        ImGui::TableSetupColumn("Чтение");
        ImGui::TableSetupColumn("Запись");
        ImGui::TableSetupColumn("Операций");
        ImGui::TableHeadersRow();

        for (const DiskDeviceSnapshot& device : devices) {
            const double activity = device.read_bytes_per_sec + device.write_bytes_per_sec;
            if (hide_idle_ && activity < static_cast<double>(activity_threshold_)) {
                continue;
            }
            ImGui::TableNextRow();
            ImGui::TableNextColumn();
            const bool selected = selected_device_ >= 0 && devices[selected_device_].name == device.name;
            if (ImGui::Selectable(device.name.c_str(), selected, ImGuiSelectableFlags_SpanAllColumns)) {
                for (std::size_t index = 0; index < devices.size(); ++index) {
                    if (devices[index].name == device.name) {
                        selected_device_ = static_cast<int>(index);
                        break;
                    }
                }
            }
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(format::rate(device.read_bytes_per_sec).c_str());
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(format::rate(device.write_bytes_per_sec).c_str());
            ImGui::TableNextColumn();
            ImGui::Text("%llu / %llu",
                        static_cast<unsigned long long>(device.reads),
                        static_cast<unsigned long long>(device.writes));
        }
        ImGui::EndTable();
    }

    if (selected_device_ >= 0 && static_cast<std::size_t>(selected_device_) < devices.size()) {
        const DiskDeviceSnapshot& device = devices[selected_device_];
        ImGui::Spacing();
        ImGui::TextColored(palette.accent, "Устройство %s", device.name.c_str());
        ui::draw_key_value("Секторов прочитано", format::number_with_spaces(device.read_sectors));
        ui::draw_key_value("Секторов записано", format::number_with_spaces(device.write_sectors));
    }
}

}  // namespace pulsedeck
