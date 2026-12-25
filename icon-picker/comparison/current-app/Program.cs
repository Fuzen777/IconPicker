using System.Diagnostics;
using System.Globalization;
using System.Security.Cryptography;
using System.Text.Encodings.Web;
using System.Text.Json;
using System.Text.Json.Serialization;
using IconPicker.App.Services;
using IconPicker.Core.Applying;
using IconPicker.Core.Builder;
using IconPicker.Core.Candidates;
using IconPicker.Core.Detection;
using IconPicker.Core.Folders;
using IconPicker.Core.Icons;
using IconPicker.Core.Library;
using IconPicker.Core.Patching;
using IconPicker.Core.Recent;

// See ..\..\README.md. The Rust side is core\examples\compare.rs; both take the same arguments and write the same files.
var jsonOptions = new JsonSerializerOptions { Encoder = JavaScriptEncoder.UnsafeRelaxedJsonEscaping, Converters = { new JsonStringEnumConverter() } };
if (args is ["svg", var listPath, var sizeText, var outputPath])
{
    var size = int.Parse(sizeText, CultureInfo.InvariantCulture);
    using var pixelFile = File.Create(outputPath + ".rgba");
    using var resultFile = new StreamWriter(outputPath + ".tsv");
    foreach (var path in File.ReadLines(listPath))
    {
        var stopwatch = Stopwatch.StartNew();
        var svg = SvgFile.TryLoad(path);
        var rendering = svg is null ? null : SvgRenderer.Render(svg, size);
        var elapsed = stopwatch.Elapsed.TotalMilliseconds;
        var status = rendering is null ? "Refused" : rendering.Status.ToString();
        var colors = svg is null ? SvgColors.Unreadable : SvgRenderer.AnalyzeColors(svg);
        var pixels = rendering?.Pixels ?? new byte[size * size * 4];
        for (var offset = 0; offset < pixels.Length; offset += 4)
        {
            (pixels[offset], pixels[offset + 2]) = (pixels[offset + 2], pixels[offset]);
        }
        pixelFile.Write(pixels);
        resultFile.WriteLine(string.Create(CultureInfo.InvariantCulture, $"{status}\t{colors}\t{elapsed:F3}"));
    }
    return 0;
}
if (args is ["modules", var modulesPath, var hashesPath])
{
    using var hashFile = new StreamWriter(hashesPath);
    foreach (var path in File.ReadLines(modulesPath))
    {
        var count = ExeIconExtractor.CountIcons(path);
        hashFile.WriteLine($"{path}\t{count}");
        for (var index = 0; index < count; index++)
        {
            var icon = ExeIconExtractor.ExtractIconFile(path, index);
            hashFile.WriteLine(icon is null ? "none" : Convert.ToHexStringLower(SHA256.HashData(icon)));
        }
    }
    return 0;
}
if (args is ["folders", var foldersPath, var searchPath])
{
    using var foundFile = new StreamWriter(searchPath + ".txt");
    using var timeFile = new StreamWriter(searchPath + ".tsv");
    foreach (var line in File.ReadLines(foldersPath))
    {
        var isDeepAsked = line.StartsWith("deep:", StringComparison.Ordinal);
        var folder = new DirectoryInfo(isDeepAsked ? line[5..] : line);
        var stopwatch = Stopwatch.StartNew();
        var detection = ModeDetector.Detect(folder);
        var modeTime = stopwatch.Elapsed.TotalMilliseconds;
        stopwatch.Restart();
        var rows = isDeepAsked || detection.IsDeep ? BatchRowSource.GetDeepRows(folder, CancellationToken.None)
            : detection.Mode == FolderMode.Single ? [new BatchRowTarget(folder, [folder.Name])]
            : BatchRowSource.GetDirectRows(folder);
        var rowTime = stopwatch.Elapsed.TotalMilliseconds;
        foundFile.WriteLine($"# {line}\t{detection.Mode}{(detection.IsDeep ? " deep" : "")}");
        stopwatch.Restart();
        var found = new List<List<IconCandidate>>();
        foreach (var row in rows)
        {
            found.Add(await CandidateFinder.FindAsync(row.Folder, row.SearchNames, CancellationToken.None));
        }
        var searchTime = stopwatch.Elapsed.TotalMilliseconds;
        foreach (var (row, candidates) in rows.Zip(found))
        {
            foundFile.WriteLine($"## {row.Name}\t{row.Folder.FullName}\t{string.Join('|', row.SearchNames)}\t{row.Shortcut?.FullName}");
            foreach (var candidate in candidates)
            {
                var source = candidate.Source;
                foundFile.WriteLine($"{source.Kind}\t{source.FilePath}#{source.IconIndex}\t{candidate.RelativePath}\t{candidate.Depth}\t{candidate.FileSize}\t{candidate.Width}x{candidate.Height}\t{candidate.ProductName}\t{candidate.ShortcutPath}");
            }
        }
        timeFile.WriteLine(string.Create(CultureInfo.InvariantCulture, $"{line}\t{rows.Count}\t{modeTime:F1}\t{rowTime:F1}\t{searchTime:F1}"));
    }
    return 0;
}
if (args is ["rows", var librariesPath, var rowsPath])
{
    // As BatchRowViewModel starts a row, with "Include shortcuts" on.
    using var rowFile = new StreamWriter(rowsPath);
    foreach (var line in File.ReadLines(librariesPath))
    {
        var isDeep = line.StartsWith("deep:", StringComparison.Ordinal);
        var folder = new DirectoryInfo(isDeep ? line[5..] : line);
        rowFile.WriteLine($"# {line}");
        foreach (var row in isDeep ? BatchRowSource.GetDeepRows(folder, CancellationToken.None) : BatchRowSource.GetDirectRows(folder))
        {
            var state = FolderIconState.Read(row.Folder, row.Shortcut?.FullName);
            var prediction = (await CandidateFinder.FindAsync(row.Folder, row.SearchNames, CancellationToken.None)).FirstOrDefault();
            var isTicked = state.NeedsIcon && prediction is not null;
            var breaks = prediction is not null && IconTargetResolver.LinksIntoVersionFolder(row.Folder, prediction.Source, IconTarget.Link);
            var title = row.Shortcut is null ? Path.GetRelativePath(folder.FullName, row.Folder.FullName) : row.Name;
            rowFile.WriteLine($"{title}\t{row.Folder.FullName}\t{state.Kind}\t{(state.NeedsIcon ? "true" : "false")}\t{prediction?.RelativePath}\t{(isTicked ? "true" : "false")}\t{(breaks ? "true" : "false")}");
        }
    }
    return 0;
}
if (args is ["icons", var sourcesPath, var iconsPath])
{
    Directory.CreateDirectory(iconsPath);
    foreach (var (index, path) in File.ReadLines(sourcesPath).Index())
    {
        try
        {
            var source = new IconSource(path, IconSource.GetKind(path) ?? throw new ArgumentException("The list holds a file that has no icon."));
            File.WriteAllBytes(Path.Combine(iconsPath, $"{index}.ico"), await IconTargetResolver.CreateIconFileAsync(source, CancellationToken.None));
        }
        catch (IconSourceException)
        {
            // A missing output file tells it was refused.
        }
    }
    return 0;
}
if (args is ["recipes", var recipesPath, var drawingsPath])
{
    using var pixelFile = File.Create(drawingsPath + ".rgba");
    using var resultFile = new StreamWriter(drawingsPath + ".tsv");
    foreach (var line in File.ReadLines(recipesPath))
    {
        var fields = line.Split('\t');
        var style = JsonSerializer.Deserialize<IconStyle>(fields[1], jsonOptions)!;
        var glyph = GlyphSource.FromFile(new IconSource(fields[0], IconSource.GetKind(fields[0])!.Value))!.Glyph;
        var stopwatch = Stopwatch.StartNew();
        var icons = new List<(int Size, byte[]? Pixels)>();
        foreach (var size in (int[])[256, 128, 64, 48, 32, 24, 16])
        {
            icons.Add((size, await IconComposer.ComposeAsync(glyph, style, size)));
        }
        var elapsed = stopwatch.Elapsed.TotalMilliseconds;
        foreach (var (size, drawn) in icons)
        {
            var pixels = drawn ?? new byte[size * size * 4];
            for (var offset = 0; offset < pixels.Length; offset += 4)
            {
                (pixels[offset], pixels[offset + 2]) = (pixels[offset + 2], pixels[offset]);
            }
            pixelFile.Write(pixels);
        }
        resultFile.WriteLine(string.Create(CultureInfo.InvariantCulture, $"{(icons.TrueForAll(icon => icon.Pixels is not null) ? "Drawn" : "None")}\t{elapsed:F3}"));
    }
    return 0;
}
if (args is ["data", var dataFolder, var describedPath])
{
    DataLocation.Folder = dataFolder;
    using var file = new StreamWriter(describedPath);
    string Hash(string path) => File.Exists(path) ? Convert.ToHexStringLower(SHA256.HashData(File.ReadAllBytes(path))) : "";
    void Describe(params object?[] facts) => file.WriteLine(JsonSerializer.Serialize(facts, jsonOptions));
    file.WriteLine(JsonSerializer.Serialize(new SettingsStore().Current, jsonOptions));
    var skipped = new List<string>();
    var icons = new MyIconsStore(Path.Combine(dataFolder, "My icons")).List(skipped);
    file.WriteLine(skipped.Count);
    foreach (var icon in icons)
    {
        Describe(icon.Id, icon.Recipe, Hash(icon.IconPath), Hash(icon.PreviewPath), Hash(icon.SourcePath), icon.LoadGlyphSource()!.Glyph.CanRecolor, MyIconsStore.ShowsOwnFolderIcon(icon.FolderPath));
    }
    var recentIcons = new RecentIconStore(Path.Combine(dataFolder, "Recent icons"));
    foreach (var icon in recentIcons.List())
    {
        Describe(icon, Hash(recentIcons.GetIconPath(icon)));
    }
    var patchedApps = new PatchedAppStore(Path.Combine(dataFolder, "Patched apps"));
    foreach (var app in patchedApps.List())
    {
        Describe(app, PatchedAppStore.GetState(app).ToString(), Hash(patchedApps.GetBackupPath(app)), Hash(patchedApps.GetOriginalIconPath(app)), Hash(patchedApps.GetIconPath(app)), Hash(patchedApps.GetFullCopyPath(app)));
    }
    return 0;
}
if (args is ["change", var changedFolder, var zipPath, var exePath])
{
    DataLocation.Folder = changedFolder;
    var settings = new SettingsStore();
    settings.Update(current =>
    {
        current.Theme = AppTheme.Dark;
        current.MyIconsListWidth += 60.5;
        current.RecentColors.Insert(0, "#12AB34");
    });
    settings.AddLibrary(Path.Combine(changedFolder, @"Büch er\"));

    var style = new IconStyle("#12AB34", IconShape.Circle, "#0078D4", 1.0, FillShape: true, FillZoom: 1.5, OutlineThickness: 0.05, FillOffsetX: 0.125);
    using var library = new FluentIconLibrary(zipPath);
    var source = GlyphSource.FromBuiltIn(library.Find("folder")!, BuiltInIconStyle.Filled, library.GetSvg("folder", BuiltInIconStyle.Filled)!)!;
    var icons = new MyIconsStore(Path.Combine(changedFolder, "My icons"));
    if (icons.List().FirstOrDefault() is { } first)
    {
        var ownSource = first.LoadGlyphSource()!;
        await icons.UpdateAsync(first, ownSource, style, "Mis à jour", (await IconComposer.BuildAsync(ownSource.Glyph, style))!);
    }
    var built = (await IconComposer.BuildAsync(source.Glyph, style))!;
    var saved = await icons.SaveAsync(source, style, "Saved", built);
    var copy = await icons.DuplicateAsync(saved, "Copy");
    await icons.RenameAsync(copy, "Renamed");
    await icons.MarkUsedAsync(saved);

    var candidate = new IconCandidate(new IconSource(saved.IconPath, IconSourceKind.IconFile), "Récent", 0, built.IconFile.Length, 256, 256);
    await new RecentIconStore(Path.Combine(changedFolder, "Recent icons")).AddAsync(candidate, CancellationToken.None);

    var patchedApps = new PatchedAppStore(Path.Combine(changedFolder, "Patched apps"));
    var outcome = await PatchAsync(patchedApps, exePath, built.IconFile, keepFullCopy: true);
    if (outcome != ExeIconResult.Applied)
    {
        Console.Error.WriteLine(outcome);
        return 1;
    }
    return 0;
}
if (args is ["exe", "patch", var patchFolder, var patchedExe, var newIcon, var keptPart])
{
    var store = new PatchedAppStore(Path.Combine(patchFolder, "Patched apps"));
    Console.WriteLine(await PatchAsync(store, patchedExe, File.ReadAllBytes(newIcon), keptPart == "copy"));
    return 0;
}
if (args is ["exe", ("restore" or "reapply") and var exeChange, var recordFolder, var recordedExe])
{
    // As ExeIconPatching does it, without the elevated retry.
    var store = new PatchedAppStore(Path.Combine(recordFolder, "Patched apps"));
    var app = store.Find(recordedExe) ?? throw new ArgumentException("Not patched.");
    if (exeChange == "reapply")
    {
        Console.WriteLine(await PatchAsync(store, app.ExePath, File.ReadAllBytes(store.GetIconPath(app)), keepFullCopy: false));
        return 0;
    }
    var operation = app.HasFullCopy && File.Exists(store.GetFullCopyPath(app))
        ? new ExeIconOperation(ExeIconOperationKind.RestoreCopy, app.ExePath, store.GetFullCopyPath(app))
        : new ExeIconOperation(ExeIconOperationKind.RestoreIcon, app.ExePath, store.GetBackupPath(app));
    var outcome = ExeIconPatcher.Run(operation).Result;
    if (outcome == ExeIconResult.Applied)
    {
        await store.ForgetAsync(app.Id);
    }
    Console.WriteLine(outcome);
    return 0;
}
if (args is ["apply", var iconFolder, var targetName, var iconFile])
{
    var source = new IconSource(iconFile, IconSource.GetKind(iconFile) ?? throw new ArgumentException("That file has no icon."));
    var target = targetName == "link" ? IconTarget.Link : IconTarget.Copy;
    var outcomes = await IconApplyService.ApplyAsync([new IconChange(iconFolder, IconChangeKind.Set, source)], target);
    Console.WriteLine(outcomes[0].Result);
    return 0;
}
if (args is ["remove", var plainFolder])
{
    var outcomes = await IconApplyService.ApplyAsync([new IconChange(plainFolder, IconChangeKind.Remove)], IconTarget.Copy);
    Console.WriteLine(outcomes[0].Result);
    return 0;
}
Console.Error.WriteLine("Usage: svg <list> <size> <output> | modules <list> <output> | folders <list> <output> | rows <list> <output> | icons <list> <output> | recipes <list> <output> | data <folder> <output> | change <folder> <zip> <exe> | exe patch <data folder> <exe> <ico> <copy or icon> | exe <restore or reapply> <data folder> <exe> | apply <folder> <copy or link> <file> | remove <folder>");
return 1;

static async Task<ExeIconResult> PatchAsync(PatchedAppStore store, string exePath, byte[] iconFile, bool keepFullCopy)
{
    PatchDraft draft;
    try
    {
        draft = await store.PrepareAsync(exePath, iconFile, keepFullCopy);
    }
    catch (PatchPreparationException exception)
    {
        return exception.Result;
    }
    var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, draft.ExePath, draft.IconPath)).Result;
    if (outcome == ExeIconResult.Applied)
    {
        await store.CommitAsync(draft);
    }
    else
    {
        await store.DiscardAsync(draft);
    }
    return outcome;
}
