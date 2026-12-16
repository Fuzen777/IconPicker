using System.Text.Json;
using System.Text.Json.Serialization;

namespace IconPicker.Core.Patching;

/// <summary>Hands an exe change Windows refused (an exe in Program Files) to a short-lived elevated copy of the app, through a file, as <see cref="Applying.ElevatedApplyJob"/> does for folders.</summary>
public static class ElevatedPatchJob
{
    public static string GetResultPath(string jobPath)
    {
        return jobPath + ".result.json";
    }

    public static async Task WriteJobAsync(string jobPath, ExeIconOperation operation)
    {
        await File.WriteAllBytesAsync(jobPath, JsonSerializer.SerializeToUtf8Bytes(operation, ElevatedPatchJsonContext.Default.ExeIconOperation)).ConfigureAwait(false);
    }

    /// <summary>The elevated copy's outcome, or null when it didn't write one (it was refused admin rights or failed to start).</summary>
    public static async Task<ExeIconOutcome?> ReadResultAsync(string jobPath)
    {
        var resultPath = GetResultPath(jobPath);
        if (!File.Exists(resultPath))
        {
            return null;
        }
        return JsonSerializer.Deserialize(await File.ReadAllBytesAsync(resultPath).ConfigureAwait(false), ElevatedPatchJsonContext.Default.ExeIconOutcome);
    }

    /// <summary>Runs in the elevated copy: changes one existing .exe from a file the app saved, and writes the outcome next to the job.</summary>
    public static async Task<int> RunAsync(string jobPath)
    {
        var operation = JsonSerializer.Deserialize(await File.ReadAllBytesAsync(jobPath).ConfigureAwait(false), ElevatedPatchJsonContext.Default.ExeIconOperation);
        if (operation is null)
        {
            return 1;
        }
        var outcome = IsValid(operation) ? ExeIconPatcher.Run(operation) : new ExeIconOutcome(ExeIconResult.Failed, "Not an existing .exe file.");
        await File.WriteAllBytesAsync(GetResultPath(jobPath), JsonSerializer.SerializeToUtf8Bytes(outcome, ElevatedPatchJsonContext.Default.ExeIconOutcome)).ConfigureAwait(false);
        return 0;
    }

    internal static bool IsValid(ExeIconOperation operation)
    {
        return Path.IsPathFullyQualified(operation.ExePath)
            && string.Equals(Path.GetExtension(operation.ExePath), ".exe", StringComparison.OrdinalIgnoreCase)
            && File.Exists(operation.ExePath)
            && Path.IsPathFullyQualified(operation.InputPath)
            && File.Exists(operation.InputPath);
    }
}

[JsonSerializable(typeof(ExeIconOperation))]
[JsonSerializable(typeof(ExeIconOutcome))]
internal sealed partial class ElevatedPatchJsonContext : JsonSerializerContext;
