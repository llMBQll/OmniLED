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
                cpu = Array.Find(computer.Hardware.ToArray(), hardware =>
                    hardware.HardwareType == HardwareType.Cpu &&
                    hardware.Name.Contains("Ryzen 7 5800X3D", StringComparison.OrdinalIgnoreCase));
            }

            cpu?.Update();
            if (cpu is null)
                return float.NaN;

            float fallback = float.NaN;
            foreach (ISensor sensor in cpu.Sensors)
            {
                if (sensor.SensorType != SensorType.Temperature ||
                    sensor.Value is not float value || !float.IsFinite(value) ||
                    value <= 0 || value > 125)
                    continue;

                if (sensor.Name == "Core (Tctl/Tdie)")
                    return value;
                if (sensor.Name == "Core (Tdie)")
                    fallback = value;
            }
            return fallback;
        }
        catch (Exception)
        {
            try { computer?.Close(); }
            catch (Exception) { }
            computer = null;
            cpu = null;
            return float.NaN;
        }
    }
}
