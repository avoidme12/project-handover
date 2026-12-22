#pragma once

#include <imgui.h>

namespace pulsedeck::ui {

struct Palette {
    ImVec4 background;
    ImVec4 panel;
    ImVec4 panel_alt;
    ImVec4 border;
    ImVec4 text;
    ImVec4 muted;
    ImVec4 accent;
    ImVec4 good;
    ImVec4 warning;
    ImVec4 critical;
};

Palette dark_palette();
Palette light_palette();
void apply_palette(const Palette& palette);
void apply_dark_theme();
void apply_light_theme();
ImU32 to_u32(const ImVec4& color);
const char* theme_name(bool dark);
void draw_section_badge(const char* text, const ImVec4& color);

}  // namespace pulsedeck::ui
