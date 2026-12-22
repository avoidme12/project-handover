#include "pulsedeck/app.hpp"
#include "pulsedeck/util/format.hpp"

#include <cstdlib>
#include <iostream>
#include <string>

int main(int argc, char** argv) {
    int width = 1280;
    int height = 800;
    std::string title = "PulseDeck";

    for (int index = 1; index < argc; ++index) {
        const std::string arg = argv[index];
        if (arg == "--version") {
            std::cout << "PulseDeck 0.1.0 (" << pulsedeck::platform_name() << ")\n";
            return 0;
        }
        if (arg == "--help") {
            std::cout << "PulseDeck — нативный системный монитор\n"
                      << "Использование: PulseDeck [--width N] [--height N] [--title TEXT]\n";
            return 0;
        }
        if (arg == "--width" && index + 1 < argc) {
            width = std::atoi(argv[++index]);
        } else if (arg == "--height" && index + 1 < argc) {
            height = std::atoi(argv[++index]);
        } else if (arg == "--title" && index + 1 < argc) {
            title = argv[++index];
        }
    }

    pulsedeck::App app;
    if (!app.initialize(width, height, title)) {
        std::cerr << "Ошибка запуска: " << app.state().status_message << "\n";
        return 1;
    }
    const int code = app.run();
    app.shutdown();
    return code;
}
