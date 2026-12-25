using System.Diagnostics;
using System.Globalization;
using System.Security.Cryptography;
using IconPicker.Core.Applying;
using IconPicker.Core.Candidates;
using IconPicker.Core.Detection;
using IconPicker.Core.Icons;

// See ..\..\README.md. The Rust side is core\examples\compare.rs; both take the same arguments and write the same files.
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
Console.Error.WriteLine("Usage: svg <list> <size> <output> | modules <list> <output> | folders <list> <output> | icons <list> <output>");
return 1;
