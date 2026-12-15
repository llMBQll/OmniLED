# Cpu Temp

Cpu Temp plugin provides CPU temperature information on Windows OS.

## Running

```shell
cpu-temp [--interval <TIME_STRING>] [--temperature-unit <UNIT>]
```

> [!IMPORTANT]
> This plugin requires .NET 10 runtime and [PawnIO kernel driver](https://pawnio.eu/) to be installed.
> OmniLED must be run as administrator to successfully read CPU temps.

> [!CAUTION]
> This plugin requires OmniLED to be run as administrator because it uses [PawnIO kernel driver](https://pawnio.eu/)
> to read the CPU temperatures.  
> This can be risky as it allows OmniLED to load any (potentially malicious) .dll via `config/plugins.lua` with
> full administrator rights.  
> Use at your own risk until a proper solution is available.

Plugin expects following arguments

- Optional:
  - `i`/`interval` - update interval  
    Default: `2sec`.
  - `t`/`temperature-unit` - temperature unit ("C" | "Celsius" | "F" | "Fahrenheit")  
    Default: `Celsius`

## Available information

This plugin uses [LibreHardwareMonitorLib](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor/tree/master/LibreHardwareMonitorLib) to read system
information.

## Cpu Temp Events

Cpu temp plugin sends the following event with the frequency set by interval option.

`CPU_TEMP`: table

- `temperature`: float | none,
