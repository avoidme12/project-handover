#pragma once

#include "pulsedeck/metrics.hpp"
#include "pulsedeck/sampler.hpp"

#include <chrono>
#include <memory>
#include <string>
#include <vector>

struct GLFWwindow;

namespace pulsedeck {

class Panel;

enum class AppTheme {
    Dark,
    Light,
};

struct AppState {
    GLFWwindow* window = nullptr;
    MetricStore* store = nullptr;
    SamplerConfig config;
    AppTheme theme = AppTheme::Dark;
    bool show_demo_window = false;
    bool show_metrics_window = true;
    bool show_about_window = false;
    bool auto_refresh = true;
    bool compact_mode = false;
    bool paused = false;
    int selected_panel = 0;
    int refresh_interval_ms = 1000;
    int window_width = 1280;
    int window_height = 800;
    float sidebar_width = 240.0f;
    std::string status_message = "Готово";
    std::string filter_text;
    SystemSnapshot last_snapshot;
    std::vector<double> cpu_history;
    std::vector<double> memory_history;
    std::vector<double> network_rx_history;
    std::vector<double> network_tx_history;
    std::chrono::steady_clock::time_point started_at = std::chrono::steady_clock::now();
    std::chrono::steady_clock::time_point last_frame_at = std::chrono::steady_clock::now();
    double frames_per_second = 0.0;
};

class App {
public:
    App();
    ~App();

    bool initialize(int width, int height, const std::string& title);
    int run();
    void shutdown();
    AppState& state();
    const AppState& state() const;

private:
    void handle_shortcuts();
    void refresh_from_store();
    void draw_frame();
    void draw_top_bar();
    void draw_sidebar();
    void draw_panels();
    void draw_status_bar();
    void apply_theme();
    bool should_close() const;

    AppState state_;
    std::unique_ptr<Sampler> sampler_;
    std::vector<std::unique_ptr<Panel>> panels_;
    double fps_accumulator_ = 0.0;
    int fps_frames_ = 0;
};

}  // namespace pulsedeck
