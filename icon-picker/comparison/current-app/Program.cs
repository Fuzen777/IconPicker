using System.Diagnostics;
using System.Globalization;
using System.Security.Cryptography;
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
Console.Error.WriteLine("Usage: svg <list> <size> <output> | modules <list> <output>");
return 1;
