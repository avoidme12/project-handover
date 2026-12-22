param(
    [string]$BuildDir = "build"
)
cmake -S . -B $BuildDir -A x64
cmake --build $BuildDir --config Release
