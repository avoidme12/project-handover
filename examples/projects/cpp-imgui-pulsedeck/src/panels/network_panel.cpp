#include "pulsedeck/panels/network_panel.hpp"

#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/ui/widgets.hpp"
#include "pulsedeck/util/format.hpp"

#include <imgui.h>

namespace pulsedeck {

const char* NetworkPanel::title() const {
    return "Сеть";
}

const char* NetworkPanel::subtitle() const {
    return "Входящий и исходящий трафик";
}

void NetworkPanel::draw(AppState& state) {
    const NetworkSnapshot& network = state.last_snapshot.network;
    const ui::Palette& palette = ui::dark_palette();
    const double divisor = use_bits_per_second_ ? 125.0 : 1024.0;
    const char* unit = use_bits_per_second_ ? "Кбит/с" : "КиБ/с";

    ImGui::TextColored(palette.accent, "%s", title());
    ImGui::SameLine();
    ImGui::TextDisabled("%s", subtitle());
    ImGui::Separator();

    ImGui::Columns(2, "net-tiles", false);
    ui::draw_metric_tile("Приём",
                         format::rate(network.total_rx_bytes_per_sec),
                         "суммарно по интерфейсам", palette.good);
    ImGui::NextColumn();
    ui::draw_metric_tile("Передача",
                         format::rate(network.total_tx_bytes_per_sec),
                         "суммарно по интерфейсам", palette.warning);
    ImGui::Columns(1);

    ImGui::Spacing();
    ui::GraphOptions rx_options;
    rx_options.height = graph_height_;
    rx_options.auto_scale = true;
    rx_options.show_average = false;
    rx_options.line_color = ui::to_u32(palette.good);
    rx_options.fill_color = IM_COL32(126, 231, 135, 34);
    ui::draw_line_graph("net-rx-history", state.network_rx_history, rx_options);

    ui::GraphOptions tx_options = rx_options;
    tx_options.line_color = ui::to_u32(palette.warning);
    tx_options.fill_color = IM_COL32(227, 179, 65, 34);
    ui::draw_line_graph("net-tx-history", state.network_tx_history, tx_options);

    ImGui::SliderFloat("Высота графика", &graph_height_, 60.0f, 220.0f, "%.0f px");
    ImGui::Checkbox("Показывать loopback", &show_loopback_);
    ImGui::SameLine();
    ImGui::Checkbox("Биты в секунду", &use_bits_per_second_);

    if (network.interfaces.empty()) {
        ui::draw_warning_box("Сеть недоступна", "Не удалось прочитать /proc/net/dev.");
        return;
    }

    if (ImGui::BeginTable("net-table", 5, ImGuiTableFlags_Borders | ImGuiTableFlags_RowBg)) {
        ImGui::TableSetupColumn("Интерфейс");
        ImGui::TableSetupColumn("Приём");
        ImGui::TableSetupColumn("Передача");
        ImGui::TableSetupColumn("Всего принято");
        ImGui::TableSetupColumn("Всего передано");
        ImGui::TableHeadersRow();
        for (const NetworkInterfaceSnapshot& item : network.interfaces) {
            if (!show_loopback_ && item.name == "lo") {
                continue;
            }
            ImGui::TableNextRow();
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(item.name.c_str());
            ImGui::TableNextColumn();
            ImGui::Text("%.1f %s", item.rx_bytes_per_sec / divisor, unit);
            ImGui::TableNextColumn();
            ImGui::Text("%.1f %s", item.tx_bytes_per_sec / divisor, unit);
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(format::bytes(item.rx_bytes).c_str());
            ImGui::TableNextColumn();
            ImGui::TextUnformatted(format::bytes(item.tx_bytes).c_str());
        }
        ImGui::EndTable();
    }
}

}  // namespace pulsedeck
