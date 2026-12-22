# System

System plugin provides information about the following system resources:

- CPU usage and temperature
- GPU usage and temperature
- memory usage

## Running

```shell
media [--interval <TIME_STRING>]
```

Media expects following arguments

- Optional:
  - `i`/`interval` - update interval  
    Default: `2sec`.
  - `t`/`temperature-unit` - temperature unit ("C" | "Celsius" | "F" | "Fahrenheit")  
    Default: `Celsius`

## Available information

This plugin uses [all-smi](https://github.com/lablup/all-smi) to read system information.

### Windows CPU temperature

The Windows installer registers **OmniLED Sensors** as a service. Opening its named pipe starts the service
on demand. It samples once per second and stops after the last client disconnects.

Install the [.NET 10 Runtime (x64)](https://dotnet.microsoft.com/download/dotnet/10.0) and
[PawnIO](https://pawnio.eu/) to enable hardware readings. The plugin falls back to `all-smi` if the service reading is
not available.

> [!TIP]
> To check out the OmniLED Sensors service error logs you can look in the Windows Event Viewer.
> In Event Viewer, open **Windows Logs > Application** and filter by source `OmniLedSensors`.

## System Events

System plugin sends the following event with the frequency set by interval option.

`SYSTEM`: table

- `Cpus`: \[CpuData\],
- `Gpus`: \[GpuData\],
- `Memory`: MemoryData | none,

CpuData

- `Name`: string,
- `Utilization`: float,
- `Temperature`: float | none,
- `PowerConsumption`: float | none,
- `Cores`: \[CoreData\],

CoreData

- `Id`: integer,
- `Utilization`: float,
- `Type`: string ("Super" | "Performance" | "Efficiency" | "Standard")

GpuData

- `Name`: string,
- `Utilization`: float,
- `Temperature`: float,
- `PowerConsumption`: float,
- `Frequency`: integer,
- `UsedMemory`: integer (value in bytes),
- `TotalMemory`: integer (value in bytes),

MemoryData

- `Used`: integer (value in bytes),
- `Total`: integer (value in bytes),
- `SwapUsed`: integer (value in bytes),
- `SwapTotal`: integer (value in bytes),
- `Utilization`: float,
