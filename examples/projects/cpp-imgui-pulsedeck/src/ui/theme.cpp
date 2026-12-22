#include "pulsedeck/ui/theme.hpp"

namespace pulsedeck::ui {

namespace {

ImVec4 rgba(float r, float g, float b, float a = 1.0f) {
    return ImVec4(r / 255.0f, g / 255.0f, b / 255.0f, a);
}

}  // namespace

Palette dark_palette() {
    Palette palette;
    palette.background = rgba(10, 12, 16);
    palette.panel = rgba(18, 22, 30);
    palette.panel_alt = rgba(26, 31, 42);
    palette.border = rgba(48, 56, 74);
    palette.text = rgba(238, 242, 250);
    palette.muted = rgba(143, 155, 180);
    palette.accent = rgba(126, 170, 255);
    palette.good = rgba(126, 231, 135);
    palette.warning = rgba(227, 179, 65);
    palette.critical = rgba(255, 123, 114);
    return palette;
}

Palette light_palette() {
    Palette palette;
    palette.background = rgba(246, 248, 252);
    palette.panel = rgba(255, 255, 255);
    palette.panel_alt = rgba(236, 240, 248);
    palette.border = rgba(203, 211, 227);
    palette.text = rgba(26, 32, 44);
    palette.muted = rgba(98, 110, 132);
    palette.accent = rgba(45, 108, 223);
    palette.good = rgba(32, 145, 86);
    palette.warning = rgba(176, 118, 0);
    palette.critical = rgba(200, 52, 52);
    return palette;
}

void apply_palette(const Palette& palette) {
    ImGuiStyle& style = ImGui::GetStyle();
    style.WindowRounding = 4.0f;
    style.FrameRounding = 4.0f;
    style.GrabRounding = 4.0f;
    style.ScrollbarRounding = 4.0f;
    style.WindowBorderSize = 1.0f;
    style.FrameBorderSize = 1.0f;
    style.WindowPadding = ImVec2(12.0f, 12.0f);
    style.FramePadding = ImVec2(8.0f, 5.0f);
    style.ItemSpacing = ImVec2(8.0f, 7.0f);

    ImVec4* colors = style.Colors;
    colors[ImGuiCol_Text] = palette.text;
    colors[ImGuiCol_TextDisabled] = palette.muted;
    colors[ImGuiCol_WindowBg] = palette.background;
    colors[ImGuiCol_ChildBg] = palette.panel;
    colors[ImGuiCol_PopupBg] = palette.panel;
    colors[ImGuiCol_Border] = palette.border;
    colors[ImGuiCol_FrameBg] = palette.panel_alt;
    colors[ImGuiCol_FrameBgHovered] = palette.border;
    colors[ImGuiCol_FrameBgActive] = palette.panel_alt;
    colors[ImGuiCol_TitleBg] = palette.panel;
    colors[ImGuiCol_TitleBgActive] = palette.panel_alt;
    colors[ImGuiCol_Button] = palette.panel_alt;
    colors[ImGuiCol_ButtonHovered] = palette.border;
    colors[ImGuiCol_ButtonActive] = palette.accent;
    colors[ImGuiCol_Header] = palette.panel_alt;
    colors[ImGuiCol_HeaderHovered] = palette.border;
    colors[ImGuiCol_HeaderActive] = palette.accent;
    colors[ImGuiCol_CheckMark] = palette.accent;
    colors[ImGuiCol_SliderGrab] = palette.accent;
    colors[ImGuiCol_Separator] = palette.border;
    colors[ImGuiCol_PlotLines] = palette.accent;
    colors[ImGuiCol_PlotLinesHovered] = palette.text;
    colors[ImGuiCol_PlotHistogram] = palette.accent;
    colors[ImGuiCol_PlotHistogramHovered] = palette.text;
    colors[ImGuiCol_TableHeaderBg] = palette.panel_alt;
    colors[ImGuiCol_TableBorderStrong] = palette.border;
    colors[ImGuiCol_TableBorderLight] = palette.border;
    colors[ImGuiCol_TableRowBgAlt] = palette.panel_alt;
}

void apply_dark_theme() {
    apply_palette(dark_palette());
}

void apply_light_theme() {
    apply_palette(light_palette());
}

ImU32 to_u32(const ImVec4& color) {
    return ImGui::ColorConvertFloat4ToU32(color);
}

const char* theme_name(bool dark) {
    return dark ? "Тёмная" : "Светлая";
}

void draw_section_badge(const char* text, const ImVec4& color) {
    const ImVec2 padding(8.0f, 2.0f);
    const ImVec2 size = ImGui::CalcTextSize(text);
    const ImVec2 start = ImGui::GetCursorScreenPos();
    ImDrawList* draw = ImGui::GetWindowDrawList();
    draw->AddRectFilled(start, ImVec2(start.x + size.x + padding.x * 2.0f, start.y + size.y + padding.y * 2.0f),
                        to_u32(ImVec4(color.x, color.y, color.z, 0.16f)), 4.0f);
    ImGui::SetCursorScreenPos(ImVec2(start.x + padding.x, start.y + padding.y));
    ImGui::TextColored(color, "%s", text);
    ImGui::SetCursorScreenPos(ImVec2(start.x, start.y + size.y + padding.y * 2.0f + 4.0f));
}

}  // namespace pulsedeck::ui
