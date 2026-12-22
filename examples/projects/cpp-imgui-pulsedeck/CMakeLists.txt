cmake_minimum_required(VERSION 3.20)
project(PulseDeck LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

include(FetchContent)

FetchContent_Declare(
  glfw
  GIT_REPOSITORY https://github.com/glfw/glfw.git
  GIT_TAG master
)

FetchContent_Declare(
  imgui
  GIT_REPOSITORY https://github.com/ocornut/imgui.git
  GIT_TAG docking
)

FetchContent_MakeAvailable(glfw imgui)

find_package(OpenGL REQUIRED)
find_package(Threads REQUIRED)

add_library(imgui_backend STATIC
  ${imgui_SOURCE_DIR}/imgui.cpp
  ${imgui_SOURCE_DIR}/imgui_draw.cpp
  ${imgui_SOURCE_DIR}/imgui_tables.cpp
  ${imgui_SOURCE_DIR}/imgui_widgets.cpp
  ${imgui_SOURCE_DIR}/backends/imgui_impl_glfw.cpp
  ${imgui_SOURCE_DIR}/backends/imgui_impl_opengl3.cpp
)
target_include_directories(imgui_backend PUBLIC
  ${imgui_SOURCE_DIR}
  ${imgui_SOURCE_DIR}/backends
)
target_link_libraries(imgui_backend PUBLIC glfw OpenGL::GL)

add_library(pulsedeck_core STATIC
  src/metrics.cpp
  src/sampler.cpp
  src/platform/platform.cpp
  src/platform/linux_platform.cpp
  src/platform/windows_platform.cpp
  src/util/format.cpp
  src/util/ring_buffer.cpp
  src/util/timer.cpp
)
target_include_directories(pulsedeck_core PUBLIC include)
target_link_libraries(pulsedeck_core PUBLIC Threads::Threads)

add_executable(PulseDeck
  src/main.cpp
  src/app.cpp
  src/panels/cpu_panel.cpp
  src/panels/memory_panel.cpp
  src/panels/disk_panel.cpp
  src/panels/network_panel.cpp
  src/panels/process_panel.cpp
  src/ui/theme.cpp
  src/ui/widgets.cpp
)
target_link_libraries(PulseDeck PRIVATE pulsedeck_core imgui_backend)

enable_testing()

add_executable(pulsedeck_tests
  tests/test_metrics.cpp
  tests/test_sampler.cpp
  tests/test_ring_buffer.cpp
  tests/test_format.cpp
)
target_link_libraries(pulsedeck_tests PRIVATE pulsedeck_core)
add_test(NAME pulsedeck_tests COMMAND pulsedeck_tests)
