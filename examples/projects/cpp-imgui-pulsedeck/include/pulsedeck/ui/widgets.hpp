#pragma once

#include "pulsedeck/metrics.hpp"

#include <imgui.h>
#include <chrono>
#include <string>
#include <vector>

namespace pulsedeck::ui {

struct GraphOptions {
    float height = 80.0f;
    float min_scale = 0.0f;
    float max_scale = 100.0f;
    bool auto_scale = false;
    bool show_average = true;
    ImU32 line_color = IM_COL32(110, 168, 254, 255);
    ImU32 fill_color = IM_COL32(110, 168, 254, 48);
};

void draw_line_graph(const char* id, const std::vector<double>& values, const GraphOptions& options);
void draw_metric_tile(const char* label, const std::string& value, const std::string& hint, const ImVec4& accent);
void draw_usage_bar(const char* label, float fraction, const char* overlay, const ImVec4& color);
void draw_key_value(const char* key, const std::string& value);
void draw_toolbar_separator();
bool draw_icon_toggle(const char* label, bool* value, const char* tooltip);
void draw_empty_hint(const char* text);
void draw_warning_box(const char* title, const std::string& message);
void draw_badge(const char* text, const ImVec4& color);
void draw_sparkline(const char* id, const std::vector<double>& values, const ImVec2& size);
std::string footer_text(std::chrono::steady_clock::time_point started_at);

}  // namespace pulsedeck::ui
