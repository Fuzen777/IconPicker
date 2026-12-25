namespace IconPicker.App.Services;

/// <summary>Stands in for the app's own class, which its settings read their folder from: only the folder named on the command line is ever opened.</summary>
internal static class DataLocation
{
    public static string Folder { get; set; } = "";
}
