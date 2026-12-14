# Windows CPU temperature plugin prototype

The C++ DLL implements the OmniLED C plugin entry point. It loads a .NET 8 sensor reader that uses
LibreHardwareMonitor 0.9.6. The reader samples an AMD Ryzen 7 5800X3D every two seconds and prefers
`Core (Tctl/Tdie)`, with `Core (Tdie)` as a fallback.

## Build on Windows x64

Install the .NET 8 x64 SDK and Visual Studio 2022 Build Tools with **Desktop development with C++**
and a Windows SDK. Run these commands from this plugin directory:

```powershell
dotnet publish managed/CpuTempReader.csproj -c Release --no-self-contained -o dist -p:RestoreLockedMode=true
.\build-native.cmd
```

The native DLL is `dist/cpu_temp.dll`. Keep its managed companion, runtime configuration, and dependencies in the same
directory. The target machine requires the .NET 8 x64 runtime and PawnIO. On the tested machine, PawnIO granted sensor
access when OmniLED ran as administrator.

## Try it with OmniLED

Copy the contents of `dist` into `OmniLED/plugins/cpu_temp` next to the user configuration directory, then append this
registration to `plugins.lua` and restart OmniLED:

```lua
load_plugin {
    path = PLATFORM.ConfigDir .. '/../plugins/cpu_temp/cpu_temp.dll',
    args = {},
}
```

In a layout, use `CPU_TEMP and CPU_TEMP.Celsius` and include `CPU_TEMP` in its `run_on` list. The value is a number
in degrees Celsius or `nil` when unavailable. The existing `SYSTEM` data remains available for utilization and
other metrics.
