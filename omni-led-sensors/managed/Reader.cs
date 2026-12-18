using System.Runtime.InteropServices;
using LibreHardwareMonitor.Hardware;

namespace CpuTemp;

public static class Reader
{
    private static Computer? computer;
    private static IHardware? cpu;

    [UnmanagedCallersOnly]
    public static float Read()
    {
        try
        {
            if (computer is null)
            {
                computer = new Computer { IsCpuEnabled = true };
                computer.Open();
                cpu = Array.Find(computer.Hardware.ToArray(), hardware => hardware.HardwareType == HardwareType.Cpu);
            }

            if (cpu is null)
                return float.NaN;

            cpu.Update();
            return SelectTemperature(cpu.Sensors.Where(sensor => sensor.SensorType == SensorType.Temperature));
        }
        catch (Exception)
        {
            try { computer?.Close(); }
            catch (Exception) { }
            computer = null;
            cpu = null;
            // Distinguish reader exceptions from unavailable samples at the native boundary.
            return float.NegativeInfinity;
        }
    }

    private static float SelectTemperature(IEnumerable<ISensor> temperatureSensors)
    {
        float? fallback = null;
        float highest = float.NegativeInfinity;
        foreach (ISensor sensor in temperatureSensors)
        {
            if (sensor.Value is not float value || value is not (> 0 and <= 125))
                continue;

            if (sensor.Name is "Core (Tctl/Tdie)" or "CPU Package")
                return value;
            if (sensor.Name == "Core (Tdie)")
                fallback = value;

            // Intel reports thermal headroom as a temperature sensor.
            if (!sensor.Name.EndsWith("Distance to TjMax", StringComparison.Ordinal))
                highest = float.MaxNumber(highest, value);
        }
        return fallback ?? highest;
    }
}
