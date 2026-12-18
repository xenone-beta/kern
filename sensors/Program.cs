// Prints the CPU temperature (whole degrees) once per 1.5 s. Exits when Kern closes its end of stdin.
using LibreHardwareMonitor.Hardware;

var pc = new Computer { IsCpuEnabled = true };
pc.Open();

_ = Task.Run(() => { while (Console.In.Read() != -1) { } Environment.Exit(0); });

while (true)
{
    float? best = null;
    foreach (var hw in pc.Hardware)
    {
        if (hw.HardwareType != HardwareType.Cpu) continue;
        hw.Update();
        foreach (var s in hw.Sensors)
        {
            if (s.SensorType != SensorType.Temperature || s.Value is not float v) continue;
            var n = s.Name;
            if (n.Contains("Package") || n.Contains("Tctl") || n.Contains("Tdie") || n == "CPU Total")
            { best = v; break; }
            best ??= v;
        }
    }
    Console.WriteLine(best is float t ? ((int)Math.Round(t)).ToString() : "0");
    Console.Out.Flush();
    Thread.Sleep(1500);
}
