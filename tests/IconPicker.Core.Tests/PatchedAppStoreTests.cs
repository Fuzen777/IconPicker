using IconPicker.Core.Icons;
using IconPicker.Core.Launch;
using IconPicker.Core.Patching;

namespace IconPicker.Core.Tests;

[TestClass]
public sealed class PatchedAppStoreTests
{
    [TestMethod]
    public async Task PatchAndCommit_SavesTheOriginalAndListsTheExe()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("App\\app.exe");
        var originalIcon = ExeIconExtractor.ExtractIconFile(exe.FullName, 0);
        var store = new PatchedAppStore(Path.Combine(testFolder.Root.FullName, "Patched apps"));

        var app = await PatchAsync(store, exe.FullName, keepFullCopy: false);

        Assert.AreEqual(exe.FullName, app.ExePath);
        Assert.IsFalse(app.HasFullCopy);
        Assert.IsFalse(File.Exists(store.GetFullCopyPath(app)));
        CollectionAssert.AreEqual(originalIcon, File.ReadAllBytes(store.GetOriginalIconPath(app)));
        Assert.IsTrue(File.Exists(store.GetIconPath(app)));
        Assert.AreEqual(PatchedAppState.Patched, PatchedAppStore.GetState(app));
        Assert.HasCount(1, store.List());
    }

    [TestMethod]
    public async Task SecondPatch_KeepsTheFirstOriginal()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var originalIcon = ExeIconExtractor.ExtractIconFile(exe.FullName, 0);
        var store = new PatchedAppStore(Path.Combine(testFolder.Root.FullName, "Patched apps"));
        var first = await PatchAsync(store, exe.FullName, keepFullCopy: true);

        var second = await PatchAsync(store, exe.FullName, keepFullCopy: false, red: 0);

        Assert.AreEqual(first.Id, second.Id);
        Assert.IsTrue(second.HasFullCopy);
        CollectionAssert.AreEqual(originalIcon, File.ReadAllBytes(store.GetOriginalIconPath(second)));
        Assert.HasCount(1, store.List());
    }

    [TestMethod]
    public async Task ExeReplacedByAnUpdate_IsChanged_AndPatchingAgainSavesTheNewOriginal()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var store = new PatchedAppStore(Path.Combine(testFolder.Root.FullName, "Patched apps"));
        var first = await PatchAsync(store, exe.FullName, keepFullCopy: true);
        File.Copy(TestFolder.IconExePath, exe.FullName, overwrite: true);
        File.SetLastWriteTimeUtc(exe.FullName, DateTime.UtcNow.AddMinutes(1));

        Assert.AreEqual(PatchedAppState.Changed, PatchedAppStore.GetState(first));
        var second = await PatchAsync(store, exe.FullName, keepFullCopy: false);

        Assert.IsFalse(second.HasFullCopy);
        Assert.IsFalse(File.Exists(store.GetFullCopyPath(second)));
        CollectionAssert.AreEqual(ExeIconExtractor.ExtractIconFile(TestFolder.IconExePath, 0), File.ReadAllBytes(store.GetOriginalIconPath(second)));
    }

    [TestMethod]
    public async Task Discard_FirstPatch_LeavesNothing()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var store = new PatchedAppStore(Path.Combine(testFolder.Root.FullName, "Patched apps"));
        var draft = await store.PrepareAsync(exe.FullName, await CreateIconFileAsync(), keepFullCopy: true);

        await store.DiscardAsync(draft);

        Assert.IsEmpty(store.List());
        Assert.IsFalse(Directory.Exists(store.GetFolder(draft.Id)));
    }

    [TestMethod]
    public async Task Forget_DeletesTheSavedFiles()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var store = new PatchedAppStore(Path.Combine(testFolder.Root.FullName, "Patched apps"));
        var app = await PatchAsync(store, exe.FullName, keepFullCopy: true);

        await store.ForgetAsync(app.Id);

        Assert.IsEmpty(store.List());
        Assert.IsFalse(Directory.Exists(store.GetFolder(app.Id)));
    }

    [TestMethod]
    public async Task MissingExe_IsMissing()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var store = new PatchedAppStore(Path.Combine(testFolder.Root.FullName, "Patched apps"));
        var app = await PatchAsync(store, exe.FullName, keepFullCopy: false);

        exe.Delete();

        Assert.AreEqual(PatchedAppState.Missing, PatchedAppStore.GetState(app));
    }

    [TestMethod]
    public void AntiCheat_IsFoundTwoFoldersDown()
    {
        using var testFolder = new TestFolder();
        testFolder.CreateFolder("Game\\Binaries\\EasyAntiCheat");
        testFolder.CreateTextFile("Other\\readme.txt", "");

        Assert.AreEqual("Easy Anti-Cheat", AntiCheatDetector.Detect(new DirectoryInfo(Path.Combine(testFolder.Root.FullName, "Game"))));
        Assert.IsNull(AntiCheatDetector.Detect(new DirectoryInfo(Path.Combine(testFolder.Root.FullName, "Other"))));
    }

    [TestMethod]
    public void ElevatedPatchSwitch_IsRead()
    {
        var arguments = LaunchArguments.Parse("IconPicker.exe --patch-elevated \"C:\\Data\\jobs\\a.json\"");

        Assert.AreEqual("C:\\Data\\jobs\\a.json", arguments.ElevatedPatchJobPath);
        Assert.IsNull(arguments.FolderPath);
        Assert.IsNull(arguments.ElevatedJobPath);
    }

    [TestMethod]
    public void ElevatedPatchJob_OnlyTakesExistingExes()
    {
        using var testFolder = new TestFolder();
        var exe = testFolder.CreateIconExe("app.exe");
        var input = testFolder.CreateTextFile("icon.ico", "x");
        var notAnExe = testFolder.CreateTextFile("notes.txt", "x");

        Assert.IsTrue(ElevatedPatchJob.IsValid(new ExeIconOperation(ExeIconOperationKind.Patch, exe.FullName, input.FullName)));
        Assert.IsFalse(ElevatedPatchJob.IsValid(new ExeIconOperation(ExeIconOperationKind.Patch, notAnExe.FullName, input.FullName)));
        Assert.IsFalse(ElevatedPatchJob.IsValid(new ExeIconOperation(ExeIconOperationKind.Patch, "app.exe", input.FullName)));
    }

    private static async Task<PatchedApp> PatchAsync(PatchedAppStore store, string exePath, bool keepFullCopy, byte red = 255)
    {
        var draft = await store.PrepareAsync(exePath, await CreateIconFileAsync(red), keepFullCopy);
        var outcome = ExeIconPatcher.Run(new ExeIconOperation(ExeIconOperationKind.Patch, exePath, draft.IconPath));
        Assert.AreEqual(ExeIconResult.Applied, outcome.Result, outcome.FailureMessage);
        return await store.CommitAsync(draft);
    }

    private static async Task<byte[]> CreateIconFileAsync(byte red = 255)
    {
        var images = new List<IcoImage>();
        foreach (var size in (int[])[16, 32, 256])
        {
            images.Add(IcoImage.FromPng(size, await TestImages.CreatePngAsync(size, size, red: red)));
        }
        return IcoFileBuilder.Build(images);
    }
}
