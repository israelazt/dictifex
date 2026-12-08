<#
.SYNOPSIS
  Probe 0.2 of Luminifex's DICTIFEX_PLAN.md: what `dictifex process` costs.

.DESCRIPTION
  Makes three fake takes of Luminifex in %TEMP% (1, 10 and 60 minutes), each with a
  stereo 16-bit 48 kHz audio-mic.wav of synthetic voice over noise, runs
  `dictifex process` three times on each and prints the median time and the largest
  peak working set. It deletes the folders it made.

  Needs a release build: cargo build --release -p dictifex
#>
$ErrorActionPreference = 'Stop'
$exe = Join-Path $PSScriptRoot '..\target\release\dictifex.exe'
if (-not (Test-Path $exe)) { throw 'Build it first: cargo build --release -p dictifex' }
$exe = (Resolve-Path $exe).Path

Add-Type -TypeDefinition @'
using System;
using System.IO;
public static class FakeTake {
    // 1 s of quiet noise first (what the cleaning learns from), then tones that come and go.
    public static void Write(string path, int seconds) {
        const int rate = 48000;
        long data = (long)seconds * rate * 4;
        using (var w = new BinaryWriter(new BufferedStream(File.Create(path), 1 << 20))) {
            w.Write("RIFF".ToCharArray()); w.Write((uint)(36 + data)); w.Write("WAVE".ToCharArray());
            w.Write("fmt ".ToCharArray()); w.Write(16); w.Write((short)1); w.Write((short)2);
            w.Write(rate); w.Write(rate * 4); w.Write((short)4); w.Write((short)16);
            w.Write("data".ToCharArray()); w.Write((uint)data);
            var random = new Random(7);
            for (long i = 0; i < (long)seconds * rate; i++) {
                double t = (double)i / rate;
                double v = (random.NextDouble() - 0.5) * 0.006;
                if (i > rate && (t % 3.0) < 2.0)
                    v += 0.2 * Math.Sin(2 * Math.PI * 180 * t) * (0.6 + 0.4 * Math.Sin(2 * Math.PI * 4 * t))
                       + 0.08 * Math.Sin(2 * Math.PI * 720 * t);
                short s = (short)(v * 32767);
                w.Write(s); w.Write(s);
            }
        }
    }
}
'@

$root = Join-Path $env:TEMP "dictifex-measure-$PID"
New-Item -ItemType Directory -Force $root | Out-Null
try {
    foreach ($minutes in 1, 10, 60) {
        $take = Join-Path $root "take-$minutes"
        New-Item -ItemType Directory -Force $take | Out-Null
        [FakeTake]::Write((Join-Path $take 'audio-mic.wav'), $minutes * 60)
        $times = @(); $peak = 0L
        foreach ($run in 1..3) {
            Remove-Item (Join-Path $take 'audio-mic-limpio.wav') -ErrorAction SilentlyContinue
            $info = New-Object System.Diagnostics.ProcessStartInfo $exe, "process `"$take`""
            $info.UseShellExecute = $false
            $info.RedirectStandardOutput = $true
            $watch = [System.Diagnostics.Stopwatch]::StartNew()
            $p = [System.Diagnostics.Process]::Start($info)
            # The peak is read while it runs: an exited process no longer says it.
            while (-not $p.HasExited) {
                $p.Refresh()
                try { if ($p.PeakWorkingSet64 -gt $peak) { $peak = $p.PeakWorkingSet64 } } catch {}
                Start-Sleep -Milliseconds 20
            }
            $watch.Stop()
            if ($p.ExitCode -ne 0) { throw "dictifex failed: $($p.StandardOutput.ReadToEnd())" }
            $times += $watch.Elapsed.TotalSeconds
        }
        $median = ($times | Sort-Object)[1]
        '{0,2} min: median {1:N2} s, peak working set {2:N0} MB' -f $minutes, $median, ($peak / 1MB)
    }
}
finally {
    # Only what this script made.
    Remove-Item -Recurse -Force $root
}
