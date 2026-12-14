#define NETHOST_USE_AS_STATIC
#include <windows.h>
#include <bit>
#include <cmath>
#include <cstdint>
#include <cstring>
#include <filesystem>
#include <coreclr_delegates.h>
#include <hostfxr.h>
#include <nethost.h>
extern "C" {
#include "omni_led_api.h"
}

extern "C" IMAGE_DOS_HEADER __ImageBase;
using ReadTemperature = float(CORECLR_DELEGATE_CALLTYPE*)();

template<class Function>
static Function resolve(HMODULE module, const char* name)
{
    return std::bit_cast<Function>(GetProcAddress(module, name));
}

static ReadTemperature load_reader()
{
    wchar_t plugin_path[32768];
    const auto length = GetModuleFileNameW(reinterpret_cast<HMODULE>(&__ImageBase),
                                          plugin_path, ARRAYSIZE(plugin_path));
    if (length == 0 || length == ARRAYSIZE(plugin_path))
        return nullptr;

    const auto folder = std::filesystem::path(plugin_path).parent_path();
    const auto assembly = folder / L"CpuTempReader.dll";
    const auto config = folder / L"CpuTempReader.runtimeconfig.json";
    const get_hostfxr_parameters params{sizeof(params), assembly.c_str(), nullptr};
    wchar_t host_path[32768];
    size_t host_length = ARRAYSIZE(host_path);
    if (get_hostfxr_path(host_path, &host_length, &params) != 0)
        return nullptr;

    const auto host = LoadLibraryExW(host_path, nullptr,
        LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_DEFAULT_DIRS);
    if (!host)
        return nullptr;

    const auto initialize = resolve<hostfxr_initialize_for_runtime_config_fn>(
        host, "hostfxr_initialize_for_runtime_config");
    const auto get_delegate = resolve<hostfxr_get_runtime_delegate_fn>(
        host, "hostfxr_get_runtime_delegate");
    const auto close = resolve<hostfxr_close_fn>(host, "hostfxr_close");
    if (!initialize || !get_delegate || !close)
        return nullptr;

    hostfxr_handle context = nullptr;
    if (initialize(config.c_str(), nullptr, &context) < 0 || !context)
        return nullptr;

    void* loader_address = nullptr;
    const auto status = get_delegate(context, hdt_load_assembly_and_get_function_pointer,
                                     &loader_address);
    close(context);
    if (status < 0 || !loader_address)
        return nullptr;

    const auto load = std::bit_cast<load_assembly_and_get_function_pointer_fn>(loader_address);
    void* reader_address = nullptr;
    if (load(assembly.c_str(), L"CpuTemp.Reader, CpuTempReader", L"Read",
             UNMANAGEDCALLERSONLY_METHOD, nullptr, &reader_address) != 0)
        return nullptr;
    return std::bit_cast<ReadTemperature>(reader_address);
}

static void publish(OmniLedApi api, float temperature)
{
    // CBOR map: { "CPU_TEMP": { "Celsius": <float32 or null> } }.
    unsigned char event[]{0xa1, 0x68, 'C','P','U','_','T','E','M','P',
                          0xa1, 0x67, 'C','e','l','s','i','u','s',
                          0xf6, 0, 0, 0, 0};
    if (!std::isfinite(temperature) || temperature <= 0 || temperature > 125) {
        api.event(event, sizeof(event) - 4);
        return;
    }
    const auto bits = std::bit_cast<uint32_t>(temperature);
    event[sizeof(event) - 5] = 0xfa;
    for (unsigned index = 0; index < 4; ++index)
        event[sizeof(event) - 4 + index] = static_cast<unsigned char>(bits >> (24 - 8 * index));
    api.event(event, sizeof(event));
}

static void log_message(OmniLedApi api, LogLevel level, const char* message)
{
    if (api.log)
        api.log(level, "cpu_temp", sizeof("cpu_temp") - 1, message, std::strlen(message));
}

extern "C" int omni_led_run(OmniLedApi api, int, char**)
{
    if (!api.event)
        return MBQ_OMNI_LED_EXIT_ERROR;

    ReadTemperature read = nullptr;
    try {
        read = load_reader();
    } catch (...) {
        // Keep exceptions inside the C ABI.
    }
    if (!read) {
        publish(api, 0);
        log_message(api, LOG_LEVEL_ERROR, "Could not load CpuTempReader and its .NET 8 runtime");
        return MBQ_OMNI_LED_EXIT_ERROR;
    }

    bool first = true;
    bool available = false;
    for (;;) {
        const auto started = GetTickCount64();
        const float value = read();
        const bool valid = std::isfinite(value) && value > 0 && value <= 125;
        if (first || valid != available) {
            log_message(api, valid ? LOG_LEVEL_INFO : LOG_LEVEL_WARN,
                valid ? "Ryzen 7 5800X3D temperature available"
                      : "Ryzen 7 5800X3D temperature unavailable via LibreHardwareMonitor");
        }
        publish(api, value);
        first = false;
        available = valid;
        const auto elapsed = GetTickCount64() - started;
        Sleep(elapsed < 2000 ? static_cast<DWORD>(2000 - elapsed) : 1);
    }
}
