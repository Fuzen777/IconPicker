using System.Diagnostics;
using IconPicker.Core.Icons;
using IconPicker.Core.Patching;

namespace IconPicker.Core.Tests;

[TestClass]
public sealed class ExeIconPatcherTests
{
    [TestMethod]
    public async Task Patch_ReplacesTheMainIcon()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("App\\app.exe");
        var iconCountBefore = ExeIconExtractor.CountIcons(exe.FullName);
        var newIcon = await CreateIconFileAsync(testFolder);

        var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, newIcon.FullName));

        Assert.AreEqual(ExeIconResult.Applied, outcome.Result, outcome.FailureMessage);
        var patchedIcon = ExeIconExtractor.ExtractIconFile(exe.FullName, 0);
        Assert.IsNotNull(patchedIcon);
        CollectionAssert.AreEqual(IcoFileBuilder.ReadImageSizes(File.ReadAllBytes(newIcon.FullName))!.ToList(), IcoFileBuilder.ReadImageSizes(patchedIcon)!.ToList());
        CollectionAssert.AreEqual(IcoFileBuilder.ReadImages(File.ReadAllBytes(newIcon.FullName))!.Select(image => image.Data.Length).ToList(), IcoFileBuilder.ReadImages(patchedIcon)!.Select(image => image.Data.Length).ToList());
        Assert.AreEqual(iconCountBefore, ExeIconExtractor.CountIcons(exe.FullName));
        Assert.IsFalse(File.Exists(exe.FullName + ".iconpicker.tmp"));
    }

    [TestMethod]
    public async Task Patch_SignedExe_TakesTheSignatureOff()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        if (!ExeIconPatcher.Inspect(exe.FullName).IsSigned)
        {
            Assert.Inconclusive("The test executable isn't signed.");
        }
        var newIcon = await CreateIconFileAsync(testFolder);

        ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, newIcon.FullName));

        Assert.IsFalse(ExeIconPatcher.Inspect(exe.FullName).IsSigned);
        Assert.IsFalse(ExeIconPatcher.Inspect(exe.FullName).HasAppendedData);
    }

    [TestMethod]
    public async Task RestoreIcon_PutsTheOriginalIconBack()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var originalIcon = ExeIconExtractor.ExtractIconFile(exe.FullName, 0);
        var backupPath = Path.Combine(testFolder.Root.FullName, "original-icon.json");
        ExeIconPatcher.WriteBackup(backupPath, ExeIconPatcher.ReadMainIcon(exe.FullName)!);
        var newIcon = await CreateIconFileAsync(testFolder);
        ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, newIcon.FullName));
        CollectionAssert.AreNotEqual(originalIcon, ExeIconExtractor.ExtractIconFile(exe.FullName, 0));

        var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.RestoreIcon, exe.FullName, backupPath));

        Assert.AreEqual(ExeIconResult.Applied, outcome.Result, outcome.FailureMessage);
        CollectionAssert.AreEqual(originalIcon, ExeIconExtractor.ExtractIconFile(exe.FullName, 0));
    }

    [TestMethod]
    public async Task RestoreIcon_AfterTwoPatches_PutsTheOriginalIconBack()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var originalIcon = ExeIconExtractor.ExtractIconFile(exe.FullName, 0);
        var backupPath = Path.Combine(testFolder.Root.FullName, "original-icon.json");
        ExeIconPatcher.WriteBackup(backupPath, ExeIconPatcher.ReadMainIcon(exe.FullName)!);
        var firstIcon = await CreateIconFileAsync(testFolder, "first.ico", red: 255);
        var secondIcon = await CreateIconFileAsync(testFolder, "second.ico", red: 0);
        ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, firstIcon.FullName));
        ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, secondIcon.FullName));

        ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.RestoreIcon, exe.FullName, backupPath));

        CollectionAssert.AreEqual(originalIcon, ExeIconExtractor.ExtractIconFile(exe.FullName, 0));
    }

    [TestMethod]
    public async Task RestoreCopy_PutsTheExactFileBack()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var copyPath = Path.Combine(testFolder.Root.FullName, "original.exe");
        File.Copy(exe.FullName, copyPath);
        var newIcon = await CreateIconFileAsync(testFolder);
        ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, newIcon.FullName));

        var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.RestoreCopy, exe.FullName, copyPath));

        Assert.AreEqual(ExeIconResult.Applied, outcome.Result, outcome.FailureMessage);
        CollectionAssert.AreEqual(File.ReadAllBytes(copyPath), File.ReadAllBytes(exe.FullName));
    }

    [TestMethod]
    public async Task ExeWithAppendedData_IsRefused()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var payload = new byte[200 * 1024];
        new Random(1).NextBytes(payload);
        using (var file = new FileStream(exe.FullName, FileMode.Append))
        {
            file.Write(payload);
        }
        var bytesBefore = File.ReadAllBytes(exe.FullName);
        var newIcon = await CreateIconFileAsync(testFolder);

        var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, newIcon.FullName));

        Assert.IsTrue(ExeIconPatcher.Inspect(exe.FullName).HasAppendedData);
        Assert.AreEqual(ExeIconResult.AppendedData, outcome.Result);
        CollectionAssert.AreEqual(bytesBefore, File.ReadAllBytes(exe.FullName));
    }

    [TestMethod]
    public void Inspect_PlainExe_CanBePatched()
    {
        var inspection = ExeIconPatcher.Inspect(TestFolder.IconExePath);

        Assert.IsTrue(inspection.HasIcon);
        Assert.IsFalse(inspection.HasAppendedData);
        Assert.IsTrue(inspection.CanPatch);
        Assert.IsGreaterThan(0L, inspection.Size);
    }

    [TestMethod]
    public async Task RunningExe_IsLeftAlone()
    {
        using var testFolder = new TestFolder();
        var pingPath = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.System), "PING.EXE");
        if (!File.Exists(pingPath))
        {
            Assert.Inconclusive("No small system executable to run.");
        }
        var exe = testFolder.CreateFile("ping.exe", File.ReadAllBytes(pingPath));
        var newIcon = await CreateIconFileAsync(testFolder);
        using var process = Process.Start(new ProcessStartInfo(exe.FullName, "-n 30 127.0.0.1") { CreateNoWindow = true, UseShellExecute = false })!;
        try
        {
            Assert.IsTrue(ExeIconPatcher.IsRunning(exe.FullName));
            var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, newIcon.FullName));
            Assert.AreEqual(ExeIconResult.Running, outcome.Result);
        }
        finally
        {
            process.Kill();
            await process.WaitForExitAsync();
        }
        Assert.IsFalse(ExeIconPatcher.IsRunning(exe.FullName));
    }

    [TestMethod]
    public void MissingExe_IsReported()
    {
        using var testFolder = new TestFolder();
        var input = testFolder.CreateTextFile("icon.ico", "x");

        var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, Path.Combine(testFolder.Root.FullName, "gone.exe"), input.FullName));

        Assert.AreEqual(ExeIconResult.Missing, outcome.Result);
    }

    [TestMethod]
    public void Backup_ToIconFile_MatchesTheExtractedIcon()
    {
        var backup = ExeIconPatcher.ReadMainIcon(TestFolder.IconExePath);

        Assert.IsNotNull(backup);
        CollectionAssert.AreEqual(ExeIconExtractor.ExtractIconFile(TestFolder.IconExePath, 0), backup.ToIconFile());
    }

    private static async Task<FileInfo> CreateIconFileAsync(TestFolder testFolder, string fileName = "new.ico", byte red = 255)
    {
        var images = new List<IcoImage>();
        foreach (var size in (int[])[16, 32, 48, 256])
        {
            images.Add(IcoImage.FromPng(size, await TestImages.CreatePngAsync(size, size, red: red, green: 128)));
        }
        return testFolder.CreateFile(fileName, IcoFileBuilder.Build(images));
    }
}
