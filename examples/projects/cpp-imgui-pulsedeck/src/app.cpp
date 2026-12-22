#include "pulsedeck/app.hpp"

#include "pulsedeck/panel.hpp"
#include "pulsedeck/platform/platform.hpp"
#include "pulsedeck/ui/theme.hpp"
#include "pulsedeck/ui/widgets.hpp"
#include "pulsedeck/util/format.hpp"
#include "pulsedeck/util/timer.hpp"

#include <GLFW/glfw3.h>
#include <algorithm>
#include <imgui.h>
#include <imgui_impl_glfw.h>
#include <imgui_impl_opengl3.h>
#include <iostream>
#include <memory>
#include <utility>

namespace pulsedeck {

namespace {

template <typename T>
class PanelAdapter final : public Panel {
public:
    explicit PanelAdapter(PanelKind kind) : kind_(kind) {}

    PanelKind kind() const override {
        return kind_;
    }

    const char* title() const override {
        return inner_.title();
    }

    const char* subtitle() const override {
        return inner_.subtitle();
    }

    void draw(AppState& state) override {
        inner_.draw(state);
    }

private:
    PanelKind kind_;
    T inner_;
};

void glfw_error_callback(int code, const char* description) {
    std::cerr << "GLFW error " << code << ": " << description << "\n";
}

}  // namespace

std::unique_ptr<Panel> make_panel(PanelKind kind) {
    switch (kind) {
        case PanelKind::Cpu:
            return std::make_unique<PanelAdapter<CpuPanel>>(kind);
        case PanelKind::Memory:
            return std::make_unique<PanelAdapter<MemoryPanel>>(kind);
        case PanelKind::Disk:
            return std::make_unique<PanelAdapter<DiskPanel>>(kind);
        case PanelKind::Network:
            return std::make_unique<PanelAdapter<NetworkPanel>>(kind);
        case PanelKind::Processes:
            return std::make_unique<PanelAdapter<ProcessPanel>>(kind);
    }
    return nullptr;
}

App::App() {
    state_.cpu_history.reserve(state_.config.history_size);
    state_.memory_history.reserve(state_.config.history_size);
    state_.network_rx_history.reserve(state_.config.history_size);
    state_.network_tx_history.reserve(state_.config.history_size);
}

App::~App() {
    shutdown();
}

AppState& App::state() {
    return state_;
}

const AppState& App::state() const {
    return state_;
}

bool App::initialize(int width, int height, const std::string& title) {
    glfwSetErrorCallback(glfw_error_callback);
    if (glfwInit() == GLFW_FALSE) {
        state_.status_message = "Не удалось инициализировать GLFW";
        return false;
    }

    glfwWindowHint(GLFW_CONTEXT_VERSION_MAJOR, 3);
    glfwWindowHint(GLFW_CONTEXT_VERSION_MINOR, 3);
    glfwWindowHint(GLFW_OPENGL_PROFILE, GLFW_OPENGL_CORE_PROFILE);
#ifdef __APPLE__
    glfwWindowHint(GLFW_OPENGL_FORWARD_COMPAT, GLFW_TRUE);
#endif

    state_.window_width = width;
    state_.window_height = height;
    state_.window = glfwCreateWindow(width, height, title.c_str(), nullptr, nullptr);
    if (state_.window == nullptr) {
        glfwTerminate();
        state_.status_message = "Не удалось создать окно GLFW";
        return false;
    }
    glfwMakeContextCurrent(state_.window);
    glfwSwapInterval(1);

    IMGUI_CHECKVERSION();
    ImGui::CreateContext();
    ImGuiIO& io = ImGui::GetIO();
    io.ConfigFlags |= ImGuiConfigFlags_NavEnableKeyboard;
    io.ConfigFlags |= ImGuiConfigFlags_DockingEnable;
    io.IniFilename = nullptr;
    io.Fonts->AddFontDefault();

    ImGui_ImplGlfw_InitForOpenGL(state_.window, true);
    ImGui_ImplOpenGL3_Init("#version 330 core");

    ui::apply_dark_theme();
    state_.window_width = width;
    state_.window_height = height;

    panels_.clear();
    panels_.push_back(make_panel(PanelKind::Cpu));
    panels_.push_back(make_panel(PanelKind::Memory));
    panels_.push_back(make_panel(PanelKind::Disk));
    panels_.push_back(make_panel(PanelKind::Network));
    panels_.push_back(make_panel(PanelKind::Processes));

    std::unique_ptr<Platform> platform = create_platform();
    if (!platform) {
        state_.status_message = "Платформа не поддерживается: " + platform_name();
        return false;
    }
    platform->initialize();
    state_.last_snapshot = make_demo_snapshot(0);

    sampler_ = std::make_unique<Sampler>(std::move(platform), state_.config);
    state_.store = &sampler_->store();
    sampler_->start();
    state_.status_message = "Сэмплер запущен (" + platform_name() + ")";
    state_.started_at = std::chrono::steady_clock::now();
    state_.last_frame_at = state_.started_at;
    return true;
}

int App::run() {
    if (state_.window == nullptr) {
        return 1;
    }
    FpsCounter fps;
    while (!should_close()) {
        glfwPollEvents();

        ImGui_ImplOpenGL3_NewFrame();
        ImGui_ImplGlfw_NewFrame();
        ImGui::NewFrame();

        fps.tick();
        state_.frames_per_second = fps.fps();
        handle_shortcuts();
        if (state_.auto_refresh && !state_.paused) {
            refresh_from_store();
        }
        draw_frame();

        ImGui::Render();
        int display_width = 0;
        int display_height = 0;
        glfwGetFramebufferSize(state_.window, &display_width, &display_height);
        glViewport(0, 0, display_width, display_height);
        glClearColor(0.04f, 0.05f, 0.07f, 1.0f);
        glClear(GL_COLOR_BUFFER_BIT);
        ImGui_ImplOpenGL3_RenderDrawData(ImGui::GetDrawData());
        glfwSwapBuffers(state_.window);
    }
    return 0;
}

void App::shutdown() {
    if (sampler_) {
        sampler_->stop();
        sampler_.reset();
    }
    if (state_.window != nullptr) {
        ImGui_ImplOpenGL3_Shutdown();
        ImGui_ImplGlfw_Shutdown();
        ImGui::DestroyContext();
        glfwDestroyWindow(state_.window);
        state_.window = nullptr;
        glfwTerminate();
    }
}

bool App::should_close() const {
    return state_.window == nullptr || glfwWindowShouldClose(state_.window) != 0;
}

void App::apply_theme() {
    if (state_.theme == AppTheme::Dark) {
        ui::apply_dark_theme();
    } else {
        ui::apply_light_theme();
    }
}

void App::handle_shortcuts() {
    ImGuiIO& io = ImGui::GetIO();
    if (ImGui::IsKeyPressed(ImGuiKey_Space, false)) {
        state_.paused = !state_.paused;
        if (sampler_) {
            if (state_.paused) {
                sampler_->pause();
            } else {
                sampler_->resume();
            }
        }
        state_.status_message = state_.paused ? "Сбор метрик приостановлен" : "Сбор метрик возобновлён";
    }
    if (ImGui::IsKeyPressed(ImGuiKey_1, false)) {
        state_.selected_panel = 0;
    }
    if (ImGui::IsKeyPressed(ImGuiKey_2, false)) {
        state_.selected_panel = 1;
    }
    if (ImGui::IsKeyPressed(ImGuiKey_3, false)) {
        state_.selected_panel = 2;
    }
    if (ImGui::IsKeyPressed(ImGuiKey_4, false)) {
        state_.selected_panel = 3;
    }
    if (ImGui::IsKeyPressed(ImGuiKey_5, false)) {
        state_.selected_panel = 4;
    }
    if (ImGui::IsKeyPressed(ImGuiKey_R, false)) {
        state_.store->clear();
        state_.cpu_history.clear();
        state_.memory_history.clear();
        state_.status_message = "История метрик очищена";
    }
    if (io.KeyCtrl && ImGui::IsKeyPressed(ImGuiKey_Q, false)) {
        glfwSetWindowShouldClose(state_.window, GLFW_TRUE);
    }
}

void App::refresh_from_store() {
    if (state_.store == nullptr) {
        return;
    }
    SystemSnapshot latest;
    if (state_.store->latest(latest)) {
        state_.last_snapshot = latest;
    }
    state_.cpu_history = state_.store->cpu_history();
    state_.memory_history = state_.store->memory_history();
    state_.network_rx_history = state_.store->network_rx_history();
    state_.network_tx_history = state_.store->network_tx_history();
}

void App::draw_frame() {
    const ImGuiViewport* viewport = ImGui::GetMainViewport();
    ImGui::SetNextWindowPos(viewport->WorkPos);
    ImGui::SetNextWindowSize(viewport->WorkSize);
    const ImGuiWindowFlags flags = ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_NoMove |
                                   ImGuiWindowFlags_NoSavedSettings | ImGuiWindowFlags_NoBringToFrontOnFocus;
    ImGui::Begin("PulseDeckRoot", nullptr, flags);
    draw_top_bar();
    ImGui::Separator();
    draw_sidebar();
    ImGui::SameLine();
    ImGui::BeginChild("content", ImVec2(0.0f, -30.0f), false);
    draw_panels();
    ImGui::EndChild();
    draw_status_bar();
    ImGui::End();
}

void App::draw_top_bar() {
    const ui::Palette& palette = ui::dark_palette();
    ImGui::TextColored(palette.accent, "PulseDeck");
    ImGui::SameLine();
    ImGui::TextDisabled("системный монитор");
    ui::draw_toolbar_separator();
    if (ImGui::Button(state_.paused ? "Продолжить" : "Пауза")) {
        state_.paused = !state_.paused;
        if (sampler_) {
            state_.paused ? sampler_->pause() : sampler_->resume();
        }
    }
    ImGui::SameLine();
    if (ImGui::Button("Сбросить историю") && state_.store != nullptr) {
        state_.store->clear();
        state_.status_message = "История очищена";
    }
    ImGui::SameLine();
    ImGui::Checkbox("Автообновление", &state_.auto_refresh);
    ImGui::SameLine();
    const char* theme_label = state_.theme == AppTheme::Dark ? "Тёмная тема" : "Светлая тема";
    if (ImGui::Button(theme_label)) {
        state_.theme = state_.theme == AppTheme::Dark ? AppTheme::Light : AppTheme::Dark;
        apply_theme();
    }
    ImGui::SameLine();
    ImGui::Text("%.0f FPS", state_.frames_per_second);
}

void App::draw_sidebar() {
    ImGui::BeginChild("sidebar", ImVec2(state_.sidebar_width, 0.0f), true);
    ImGui::TextDisabled("ПАНЕЛИ");
    for (std::size_t index = 0; index < panels_.size(); ++index) {
        const bool selected = state_.selected_panel == static_cast<int>(index);
        ImGui::PushID(static_cast<int>(index));
        if (ImGui::Selectable(panels_[index]->title(), selected)) {
            state_.selected_panel = static_cast<int>(index);
        }
        if (ImGui::IsItemHovered()) {
            ImGui::SetTooltip("%s", panels_[index]->subtitle());
        }
        ImGui::PopID();
    }
    ImGui::Separator();
    ImGui::TextDisabled("ИНТЕРВАЛ");
    if (ImGui::SliderInt("##interval", &state_.refresh_interval_ms, 250, 5000, "%d мс")) {
        if (sampler_) {
            sampler_->set_interval_ms(state_.refresh_interval_ms);
        }
    }
    ImGui::Checkbox("Компактный режим", &state_.compact_mode);
    ImGui::Separator();
    ImGui::TextDisabled("СИСТЕМА");
    ImGui::TextWrapped("Хост: %s", state_.last_snapshot.hostname.empty()
                                      ? "неизвестно"
                                      : state_.last_snapshot.hostname.c_str());
    ImGui::TextWrapped("Платформа: %s", platform_name().c_str());
    ImGui::TextWrapped("Снимков: %d", state_.store ? static_cast<int>(state_.store->size()) : 0);
    ImGui::TextWrapped("Аптайм: %s", state_.last_snapshot.uptime_text.c_str());
    ImGui::EndChild();
}

void App::draw_panels() {
    if (panels_.empty()) {
        ui::draw_empty_hint("Нет доступных панелей");
        return;
    }
    const int index = std::clamp(state_.selected_panel, 0, static_cast<int>(panels_.size()) - 1);
    if (ImGui::BeginTabBar("panel-tabs")) {
        for (std::size_t i = 0; i < panels_.size(); ++i) {
            const bool open = state_.selected_panel == static_cast<int>(i);
            const ImGuiTabItemFlags tab_flags = open ? ImGuiTabItemFlags_SetSelected : ImGuiTabItemFlags_None;
            if (ImGui::BeginTabItem(panels_[i]->title(), nullptr, tab_flags)) {
                state_.selected_panel = static_cast<int>(i);
                panels_[i]->draw(state_);
                ImGui::EndTabItem();
            }
        }
        ImGui::EndTabBar();
    }
    (void)index;
}

void App::draw_status_bar() {
    ImGui::Separator();
    ImGui::TextDisabled("%s", state_.status_message.c_str());
    ImGui::SameLine();
    ImGui::TextDisabled("|");
    ImGui::SameLine();
    ImGui::TextDisabled("%s", ui::footer_text(state_.started_at).c_str());
    ImGui::SameLine();
    ImGui::TextDisabled("| seq=%llu", static_cast<unsigned long long>(state_.last_snapshot.sequence));
    ImGui::SameLine();
    ImGui::TextDisabled("Space — пауза, 1-5 — панели, R — сброс");
}

}  // namespace pulsedeck
