using System.ComponentModel;
using System.Diagnostics;
using IconPicker.Core.Applying;
using IconPicker.Core.Launch;
using IconPicker.Core.Patching;

namespace IconPicker.App.Services;

/// <summary>
/// Retries the changes Windows refused in a short-lived elevated copy of the app (one UAC prompt). The window itself never runs elevated, since Windows blocks drag and drop from Explorer into elevated windows.
/// </summary>
internal sealed class ElevatedRetry
{
    /// <summary>The elevated copy's outcomes, or null when admin rights weren't granted.</summary>
    public Task<IReadOnlyList<IconChangeOutcome>?> RunAsync(IReadOnlyList<IconChange> changes, IconTarget target)
    {
        return RunJobAsync(
            LaunchArguments.ElevatedJobSwitch,
            jobPath => ElevatedApplyJob.WriteJobAsync(jobPath, new ApplyJob(target, changes)),
            async jobPath => (await ElevatedApplyJob.ReadResultAsync(jobPath))?.Outcomes,
            ElevatedApplyJob.GetResultPath);
    }

    /// <summary>The elevated copy's outcome for an exe, or null when admin rights weren't granted.</summary>
    public Task<ExeIconOutcome?> RunAsync(ExeIconOperation operation)
    {
        return RunJobAsync(LaunchArguments.ElevatedPatchJobSwitch, jobPath => ElevatedPatchJob.WriteJobAsync(jobPath, operation), ElevatedPatchJob.ReadResultAsync, ElevatedPatchJob.GetResultPath);
    }

    private static async Task<TResult?> RunJobAsync<TResult>(string jobSwitch, Func<string, Task> writeJob, Func<string, Task<TResult?>> readResult, Func<string, string> getResultPath)
        where TResult : class
    {
        var jobsFolder = Path.Combine(SettingsStore.DataFolder, "jobs");
        Directory.CreateDirectory(jobsFolder);
        var jobPath = Path.Combine(jobsFolder, Guid.NewGuid().ToString("N") + ".json");
        await writeJob(jobPath);
        try
        {
            var startInfo = new ProcessStartInfo(Environment.ProcessPath!)
            {
                UseShellExecute = true,
                Verb = "runas",
                Arguments = $"{jobSwitch} \"{jobPath}\"",
            };
            using var process = Process.Start(startInfo);
            if (process is null)
            {
                return null;
            }
            await process.WaitForExitAsync();
            return await readResult(jobPath);
        }
        catch (Win32Exception)
        {
            // The UAC prompt was declined.
            return null;
        }
        finally
        {
            File.Delete(jobPath);
            File.Delete(getResultPath(jobPath));
        }
    }
}
