#include "pulsedeck/ui/widgets.hpp"

#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/util/format.hpp"

#include <algorithm>
#include <cstdio>
#include <cmath>
#include <numeric>

namespace pulsedeck::ui {

void draw_line_graph(const char* id, const std::vector<double>& values, const GraphOptions& options) {
    if (values.empty()) {
        draw_empty_hint("Нет данных для графика");
        return;
    }
    double max_value = options.max_scale;
    double min_value = options.min_scale;
    if (options.auto_scale) {
        max_value = *std::max_element(values.begin(), values.end());
        min_value = *std::min_element(values.begin(), values.end());
        if (max_value - min_value < 1.0) {
            max_value = min_value + 1.0;
        }
    }
    const float span = static_cast<float>(std::max(1e-6, max_value - min_value));
    const ImVec2 available = ImGui::GetContentRegionAvail();
    const float width = std::max(120.0f, available.x);
    const float height = options.height;
    const ImVec2 origin = ImGui::GetCursorScreenPos();
    ImDrawList* draw = ImGui::GetWindowDrawList();

    draw->AddRectFilled(origin, ImVec2(origin.x + width, origin.y + height),
                        to_u32(dark_palette().panel_alt), 6.0f);
    draw->AddRect(origin, ImVec2(origin.x + width, origin.y + height),
                  to_u32(dark_palette().border), 6.0f);

    std::vector<ImVec2> points;
    points.reserve(values.size());
    const std::size_t count = values.size();
    for (std::size_t i = 0; i < count; ++i) {
        const float x = origin.x + width * static_cast<float>(i) /
                                      static_cast<float>(std::max<std::size_t>(1, count - 1));
        const float normalized = static_cast<float>((values[i] - min_value) / span);
        const float y = origin.y + height - std::clamp(normalized, 0.0f, 1.0f) * height;
        points.emplace_back(x, y);
    }
    if (points.size() >= 2) {
        draw->AddPolyline(points.data(), static_cast<int>(points.size()), options.line_color,
                          ImDrawFlags_None, 2.0f);
        std::vector<ImVec2> filled = points;
        filled.emplace_back(origin.x + width, origin.y + height);
        filled.emplace_back(origin.x, origin.y + height);
        draw->AddConvexPolyFilled(filled.data(), static_cast<int>(filled.size()), options.fill_color);
    }
    if (options.show_average) {
        const double average = std::accumulate(values.begin(), values.end(), 0.0) /
                               static_cast<double>(values.size());
        char label[64];
        std::snprintf(label, sizeof(label), "avg %.1f", average);
        draw->AddText(ImVec2(origin.x + 8.0f, origin.y + 6.0f), IM_COL32(200, 210, 230, 200), label);
    }
    ImGui::Dummy(ImVec2(width, height));
}

void draw_metric_tile(const char* label, const std::string& value, const std::string& hint, const ImVec4& accent) {
    ImGui::BeginGroup();
    ImGui::TextColored(accent, "%s", label);
    ImGui::PushStyleColor(ImGuiCol_Text, dark_palette().text);
    ImGui::TextUnformatted(value.c_str());
    ImGui::PopStyleColor();
    if (!hint.empty()) {
        ImGui::TextDisabled("%s", hint.c_str());
    }
    ImGui::EndGroup();
}

void draw_usage_bar(const char* label, float fraction, const char* overlay, const ImVec4& color) {
    fraction = std::clamp(fraction, 0.0f, 1.0f);
    ImGui::TextUnformatted(label);
    ImGui::PushStyleColor(ImGuiCol_PlotHistogram, color);
    ImGui::ProgressBar(fraction, ImVec2(-1.0f, 14.0f), overlay);
    ImGui::PopStyleColor();
}

void draw_key_value(const char* key, const std::string& value) {
    ImGui::TextDisabled("%s", key);
    ImGui::SameLine(170.0f);
    ImGui::TextUnformatted(value.c_str());
}

void draw_toolbar_separator() {
    ImGui::SameLine();
    ImGui::TextDisabled("|");
    ImGui::SameLine();
}

bool draw_icon_toggle(const char* label, bool* value, const char* tooltip) {
    const bool changed = ImGui::Checkbox(label, value);
    if (ImGui::IsItemHovered() && tooltip != nullptr) {
        ImGui::SetTooltip("%s", tooltip);
    }
    return changed;
}

void draw_empty_hint(const char* text) {
    ImGui::TextDisabled("%s", text);
    ImGui::Dummy(ImVec2(0.0f, 24.0f));
}

void draw_warning_box(const char* title, const std::string& message) {
    ImGui::PushStyleColor(ImGuiCol_ChildBg, ImVec4(0.40f, 0.28f, 0.08f, 0.45f));
    ImGui::BeginChild(title, ImVec2(0.0f, 0.0f), true);
    ImGui::TextColored(dark_palette().warning, "%s", title);
    ImGui::TextWrapped("%s", message.c_str());
    ImGui::EndChild();
    ImGui::PopStyleColor();
}

void draw_badge(const char* text, const ImVec4& color) {
    draw_section_badge(text, color);
}

void draw_sparkline(const char* id, const std::vector<double>& values, const ImVec2& size) {
    GraphOptions options;
    options.height = size.y;
    options.auto_scale = true;
    options.show_average = false;
    draw_line_graph(id, values, options);
}

std::string footer_text(std::chrono::steady_clock::time_point started_at) {
    const auto now = std::chrono::steady_clock::now();
    const auto seconds = std::chrono::duration_cast<std::chrono::seconds>(now - started_at).count();
    return "Сессия: " + format::duration(static_cast<std::uint64_t>(std::max<std::int64_t>(0, seconds)));
}

}  // namespace pulsedeck::ui
