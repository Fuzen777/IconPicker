using IconPicker.Core.Candidates;
using IconPicker.Core.Folders;
using IconPicker.Core.Icons;

namespace IconPicker.Core.Tests;

[TestClass]
public sealed class CandidateTests
{
    [TestMethod]
    [DataRow(@"C:\Games\Halda\Halda.exe", 0)]
    [DataRow(@"C:\Games\Halda\halda_launcher.exe", 1)]
    [DataRow(@"C:\Games\Halda\icon.png", 1)]
    [DataRow(@"C:\Games\Halda\GameLogo.png", 1)]
    [DataRow(@"C:\Games\Halda\Engine.exe", 2)]
    [DataRow(@"C:\Games\Halda\hd.exe", 2)]
    public void GetNameRank_ComparesNormalizedNames(string filePath, int expectedRank)
    {
        Assert.AreEqual(expectedRank, CandidateRanker.GetNameRank(filePath, ["Halda"]));
    }

    [TestMethod]
    public void GetNameRank_AnyOfTheFolderNamesCounts()
    {
        Assert.AreEqual(0, CandidateRanker.GetNameRank(@"C:\Tools\Release\Tools.exe", ["Release", "Tools"]));
    }

    // Cases modelled on how games and apps name their files: a trailing size doesn't count against an .ico or picture name, while digits that are only partly a size, and executable names, are compared as they are.
    [TestMethod]
    [DataRow(@"C:\Games\Steam\steamapps\common\kMapViewer\Libraries\Native\kMapViewer.bmp", "kMapViewer", 0)]
    [DataRow(@"C:\Games\Steam\steamapps\common\kMapViewer\Libraries\Native\kMapViewer256.bmp", "kMapViewer", 0)]
    [DataRow(@"C:\Games\Steam\steamapps\common\kMapViewer\Libraries\Native\kMapViewer16.bmp", "kMapViewer", 0)]
    [DataRow(@"D:\Apps\Cobalt Archive - AB Set\static\cobalt_128.ico", "Cobalt Archive - AB Set", 1)]
    [DataRow(@"C:\Program Files\BeamRunner\v2\BeamRunner64.exe", "BeamRunner", 1)]
    [DataRow(@"C:\Games\VORN\VORN 64\VORN64.exe", "VORN", 1)]
    [DataRow(@"C:\Games\VORN 64\VORN64.exe", "VORN 64", 0)]
    [DataRow(@"C:\Games\Steam\steamapps\common\Lighthouse 47\Lighthouse47_256.png", "Lighthouse 47", 0)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn@2x.png", "Cerulyn", 0)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn@1.5x.png", "Cerulyn", 0)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn_256x256.png", "Cerulyn", 0)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn 150px.png", "Cerulyn", 0)]
    [DataRow(@"C:\Games\Cerulyn\CerulynHD.png", "Cerulyn", 0)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn_large.png", "Cerulyn", 0)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn-1.16.png", "Cerulyn", 1)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn_016.png", "Cerulyn", 1)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn2016.png", "Cerulyn", 1)]
    [DataRow(@"C:\Games\Cerulyn\Cerulyn_1280x1024.jpg", "Cerulyn", 1)]
    [DataRow(@"C:\Program Files\QXRT Juggler\Assets\icon_256.png", "QXRT Juggler", 1)]
    [DataRow(@"C:\Users\Me\AppData\Local\Programs\jotbarn\resources\icons\256x256.png", "jotbarn", 2)]
    [DataRow(@"D:\Apps\SoundFox\Skins\Dark\Fox78.jpg", "SoundFox", 2)]
    public void GetNameRank_SizeMarkers(string filePath, string folderName, int expectedRank)
    {
        Assert.AreEqual(expectedRank, CandidateRanker.GetNameRank(filePath, [folderName]));
    }

    [TestMethod]
    [DataRow("kMapViewer256", "kMapViewer")]
    [DataRow("icon200", "icon")]
    [DataRow("icon_512x512@2x", "icon")]
    [DataRow("StoreLogo.scale-200", "StoreLogo")]
    [DataRow("150x150Logo.scale-100_contrast-white", "150x150Logo")]
    [DataRow("mvp16x16", "mvp")]
    [DataRow("icon_48", "icon")]
    [DataRow("Game 150px", "Game")]
    [DataRow("nolvra-file-icon@2x", "nolvra-file-icon")]
    [DataRow("MarkerHi@1.25x", "MarkerHi")]
    [DataRow("WinBlendLogoSmall", "WinBlendLogo")]
    [DataRow("Game-HD", "Game")]
    [DataRow("Item.Tool.Lamp.016", "Item.Tool.Lamp.016")]
    [DataRow("QX016", "QX016")]
    [DataRow("Cerulyn2016", "Cerulyn2016")]
    [DataRow("Game-1.16", "Game-1.16")]
    [DataRow("nebulette_1280x1024", "nebulette_1280x1024")]
    [DataRow("export128x64", "export128x64")]
    [DataRow("DotViewerMini", "DotViewerMini")]
    public void GetNameWithoutSizeMarker_RemovesOnlyAWholeTrailingSize(string fileName, string expectedName)
    {
        Assert.AreEqual(expectedName, CandidateRanker.GetNameWithoutSizeMarker(fileName));
    }

    [TestMethod]
    public void Rank_WidePictureWithASizeNumber_StaysBelowASquareIcon()
    {
        var wallpaper = new IconCandidate(new IconSource(@"C:\Games\Cerulyn\Cerulyn_1024.jpg", IconSourceKind.Image), "Cerulyn_1024.jpg", 0, 300_000, 1024, 576);
        var icon = new IconCandidate(new IconSource(@"C:\Games\Cerulyn\cerulyn_icon.png", IconSourceKind.Image), "cerulyn_icon.png", 0, 40_000, 256, 256);

        var ranked = CandidateRanker.Rank([wallpaper, icon], ["Cerulyn"]);

        Assert.AreSame(icon, ranked[0]);
    }

    [TestMethod]
    public async Task FindAsync_SizeVariantsOfOneIcon_LargestFirst()
    {
        // The layout reported in kMapViewer: the unsuffixed copy is 32 px, the middle size.
        using var testFolder = new TestFolder();
        var kMapViewer = testFolder.CreateFolder("kMapViewer");
        foreach (var (fileName, size) in new[] { ("kMapViewer.bmp", 32), ("kMapViewer16.bmp", 16), ("kMapViewer24.bmp", 24), ("kMapViewer48.bmp", 48), ("kMapViewer256.bmp", 256) })
        {
            testFolder.CreateFile(Path.Combine("kMapViewer", "Libraries", "Native", fileName), await TestImages.CreateBmpAsync(size, size));
        }

        var candidates = await CandidateFinder.FindAsync(kMapViewer, ["kMapViewer"], CancellationToken.None);

        CollectionAssert.AreEqual(
            new[] { "kMapViewer256.bmp", "kMapViewer48.bmp", "kMapViewer.bmp", "kMapViewer24.bmp", "kMapViewer16.bmp" },
            candidates.Select(candidate => Path.GetFileName(candidate.RelativePath)).ToArray());
    }

    [TestMethod]
    public void Rank_FollowsTheDocumentedOrder()
    {
        IconCandidate Candidate(string relativePath, IconSourceKind kind, int depth, long fileSize, int width, int height, int iconIndex = 0)
        {
            return new IconCandidate(new IconSource(Path.Combine(@"C:\Games\Halda", relativePath), kind, iconIndex), relativePath, depth, fileSize, width, height);
        }

        var candidates = new[]
        {
            Candidate("cover.png", IconSourceKind.Image, 0, 500_000, 600, 300),
            Candidate("square.png", IconSourceKind.Image, 0, 50_000, 128, 128),
            Candidate("big.png", IconSourceKind.Image, 0, 90_000, 512, 512),
            Candidate(@"Tools\Editor.exe", IconSourceKind.Module, 1, 9_000_000, 256, 256),
            Candidate("Engine.exe", IconSourceKind.Module, 0, 1_000, 256, 256),
            Candidate("Engine2.exe", IconSourceKind.Module, 0, 2_000, 256, 256),
            Candidate("logo.ico", IconSourceKind.IconFile, 0, 10_000, 256, 256),
            Candidate("Halda.exe", IconSourceKind.Module, 0, 1_000, 256, 256, iconIndex: 1),
            Candidate("Halda.exe", IconSourceKind.Module, 0, 1_000, 256, 256),
        };

        var ranked = CandidateRanker.Rank(candidates, ["Halda"]);

        CollectionAssert.AreEqual(
            new[] { "Halda.exe#0", "logo.ico#0", "Engine2.exe#0", "Engine.exe#0", @"Tools\Editor.exe#0", "Halda.exe#1", "big.png#0", "square.png#0", "cover.png#0" },
            ranked.Select(candidate => $"{candidate.RelativePath}#{candidate.Source.IconIndex}").ToArray());
    }

    [TestMethod]
    public void Rank_LowResolutionIcons_RankWithPictures()
    {
        var smallExe = Candidate(@"Game.exe", IconSourceKind.Module, 0, 5_000_000, 32, 32);
        var mediumExe = Candidate(@"Game.exe", IconSourceKind.Module, 0, 5_000_000, 48, 48);
        var largeIcon = Candidate(@"Game.ico", IconSourceKind.IconFile, 0, 100_000, 256, 256);
        var largePicture = Candidate(@"Game_256.png", IconSourceKind.Image, 0, 60_000, 256, 256);
        var widePicture = Candidate(@"cover.png", IconSourceKind.Image, 0, 300_000, 600, 300);

        Assert.AreSame(largePicture, CandidateRanker.Rank([smallExe, largePicture], ["Game"])[0]);
        Assert.AreSame(smallExe, CandidateRanker.Rank([smallExe, widePicture], ["Game"])[0]);
        Assert.AreSame(largeIcon, CandidateRanker.Rank([mediumExe, largeIcon], ["Game"])[0]);
    }

    [TestMethod]
    public void Rank_BlurryIcon_LosesToASharpEnoughPicture()
    {
        var blurryExe = Candidate(@"Game.exe", IconSourceKind.Module, 0, 5_000_000, 47, 47);
        var blurryIcon = Candidate(@"Game.ico", IconSourceKind.IconFile, 0, 5_000, 32, 32);
        var mediumPicture = Candidate(@"Game.png", IconSourceKind.Image, 0, 30_000, 128, 128);
        var smallPicture = Candidate(@"Game64.png", IconSourceKind.Image, 0, 9_000, 64, 64);
        var sharpEnoughExe = Candidate(@"Game.exe", IconSourceKind.Module, 0, 5_000_000, 48, 48);
        var largePicture = Candidate(@"Game_256.png", IconSourceKind.Image, 0, 60_000, 256, 256);

        Assert.AreSame(mediumPicture, CandidateRanker.Rank([blurryExe, mediumPicture], ["Game"])[0]);
        Assert.AreSame(mediumPicture, CandidateRanker.Rank([blurryIcon, mediumPicture], ["Game"])[0]);
        Assert.AreSame(smallPicture, CandidateRanker.Rank([blurryExe, smallPicture], ["Game"])[0]);
        // 48 px is the boundary: from there an executable stays above every picture.
        Assert.AreSame(sharpEnoughExe, CandidateRanker.Rank([largePicture, sharpEnoughExe], ["Game"])[0]);
    }

    [TestMethod]
    public void Rank_SharpSecondaryIcon_NeverBeatsItsOwnBlurryMainIcon()
    {
        // Project Moonleaf: the Unreal bootstrap exe's main icon is the 32 px game icon, its secondary icon the 256 px engine logo.
        var mainIcon = Candidate(@"Untitled_Cloud_Game.exe", IconSourceKind.Module, 0, 174_080, 32, 32);
        var engineLogo = Candidate(@"Untitled_Cloud_Game.exe", IconSourceKind.Module, 0, 174_080, 256, 256, iconIndex: 1);
        var shippingExe = Candidate(@"Untitled_Cloud_Game\Binaries\Win64\Untitled_Cloud_Game-Win64-Shipping.exe", IconSourceKind.Module, 3, 196_000_000, 32, 32);

        var ranked = CandidateRanker.Rank([engineLogo, shippingExe, mainIcon], ["Project Moonleaf"]);

        CollectionAssert.AreEqual(new[] { mainIcon, shippingExe, engineLogo }, ranked.ToArray());
    }

    [TestMethod]
    [DataRow("Mossworks-Plus", 1)]
    [DataRow("MOSSWORKS PLUS", 1)]
    [DataRow("Mossworks", 2)]
    [DataRow("Velmorra Crash Dump Utility", 2)]
    [DataRow(null, 2)]
    public void GetNameRank_ProductNameCountsOnlyWhenItIsTheFolderName(string? productName, int expectedRank)
    {
        Assert.AreEqual(expectedRank, CandidateRanker.GetNameRank(@"C:\Program Files\Mossworks-Plus\MossMan.exe", ["Mossworks-Plus"], productName: productName));
    }

    [TestMethod]
    public void Rank_MainAppByProductName_BeatsSharperHelpers()
    {
        // Mossworks-Plus: MossMan.exe (96 px) is the app; Start.exe and MiniDump.exe are helpers with 256 px icons.
        var start = Candidate(@"Start.exe", IconSourceKind.Module, 0, 368_552, 256, 256) with { ProductName = "Mossworks" };
        var miniDump = Candidate(@"MiniDump.exe", IconSourceKind.Module, 0, 111_016, 256, 256) with { ProductName = "Velmorra Crash Dump Utility" };
        var mossMan = Candidate(@"MossMan.exe", IconSourceKind.Module, 0, 4_498_856, 96, 96) with { ProductName = "Mossworks-Plus" };

        Assert.AreSame(mossMan, CandidateRanker.Rank([start, miniDump, mossMan], ["Mossworks-Plus"])[0]);
    }

    [TestMethod]
    public async Task FindAsync_ReadsTheExecutableProductName()
    {
        using var testFolder = new TestFolder();
        var folder = testFolder.CreateFolder("Tools");
        testFolder.CreateIconExe(@"Tools\host.exe");

        var candidates = await CandidateFinder.FindAsync(folder, ["Tools"], CancellationToken.None);

        Assert.AreEqual(System.Diagnostics.FileVersionInfo.GetVersionInfo(TestFolder.IconExePath).ProductName, candidates[0].ProductName);
    }

    [TestMethod]
    public void Rank_FirstReadableIcon_IsTheMainOne()
    {
        // Icon 0 was a placeholder and left out, so icon 1 is the executable's main icon, not a secondary one.
        var gameIcon = Candidate(@"Game.exe", IconSourceKind.Module, 0, 3_000_000, 256, 256, iconIndex: 1);
        var editor = Candidate(@"Tools\Editor.exe", IconSourceKind.Module, 1, 9_000_000, 256, 256);

        Assert.AreSame(gameIcon, CandidateRanker.Rank([editor, gameIcon], ["Game"])[0]);
    }

    [TestMethod]
    public void Rank_BestCopyNamedLikeTheFolder_WinsWhateverItsDepth()
    {
        // Pressbox ships a 48 px shellicons\pressbox.ico and a 256 px icons\default\Pressbox.ico.
        var shellIcon = Candidate(@"shellicons\pressbox.ico", IconSourceKind.IconFile, 1, 20_000, 48, 48);
        var defaultIcon = Candidate(@"icons\default\Pressbox.ico", IconSourceKind.IconFile, 2, 90_000, 256, 256);
        // Generic names keep "closer first": each mod of a game can ship its own icon.png.
        var gameIcon = Candidate(@"icon.png", IconSourceKind.Image, 0, 9_000, 128, 128);
        var modIcon = Candidate(@"Mods\Some Mod\icon.png", IconSourceKind.Image, 2, 50_000, 256, 256);

        Assert.AreSame(defaultIcon, CandidateRanker.Rank([shellIcon, defaultIcon], ["Pressbox"])[0]);
        Assert.AreSame(gameIcon, CandidateRanker.Rank([modIcon, gameIcon], ["Game"])[0]);
    }

    [TestMethod]
    public void Rank_EquallySharpExecutables_CloserFirst()
    {
        // Pale Fern ships the same exe at the root, in compat\ and in x64\; the deeper copies are larger files.
        var rootExe = Candidate(@"Pale Fern.exe", IconSourceKind.Module, 0, 3_000_000, 256, 256);
        var compatExe = Candidate(@"compat\Pale Fern.exe", IconSourceKind.Module, 1, 9_000_000, 256, 256);

        Assert.AreSame(rootExe, CandidateRanker.Rank([compatExe, rootExe], ["Pale Fern"])[0]);
    }

    [TestMethod]
    public void Rank_ExecutableNamedLikeTheFolder_BeatsTheDllNamedLikeIt()
    {
        // Corvane's corvane.dll sits in a version folder and is far larger than corvane.exe.
        var exe = Candidate(@"Application\corvane.exe", IconSourceKind.Module, 1, 3_000_000, 256, 256);
        var dll = Candidate(@"Application\1.2.3456.78\corvane.dll", IconSourceKind.Module, 2, 300_000_000, 256, 256);
        var sameDepthDll = Candidate(@"Application\corvane.dll", IconSourceKind.Module, 1, 300_000_000, 256, 256);

        Assert.AreSame(exe, CandidateRanker.Rank([dll, exe], ["Corvane"])[0]);
        Assert.AreSame(exe, CandidateRanker.Rank([sameDepthDll, exe], ["Corvane"])[0]);
    }

    [TestMethod]
    public void IsNearlySquare_AllowsFivePercent()
    {
        Assert.IsTrue(Candidate("a.png", IconSourceKind.Image, 0, 1, 100, 95).IsNearlySquare);
        Assert.IsFalse(Candidate("a.png", IconSourceKind.Image, 0, 1, 100, 94).IsNearlySquare);
    }

    [TestMethod]
    public void OrderByListingDetails_KeepsFilesNamedLikeTheFolderFirst()
    {
        // Before files are opened their resolution is unknown, so a deep picture or .dll named like the folder must not fall behind hundreds of unrelated icons.
        var files = new (string Path, IconSourceKind Kind, int Depth, long Size)[]
        {
            (@"C:\Pack\Toolbar\tool1.ico", IconSourceKind.IconFile, 1, 900),
            (@"C:\Pack\Toolbar\tool2.exe", IconSourceKind.Module, 1, 90_000),
            (@"C:\Pack\Art\Icons\Pack.png", IconSourceKind.Image, 2, 40_000),
            (@"C:\Pack\Bin\Pack.dll", IconSourceKind.Module, 1, 9_000_000),
        };

        var ordered = CandidateRanker.OrderByListingDetails(files, file => file.Path, file => file.Kind, file => file.Depth, file => file.Size, ["Pack"]).ToList();

        CollectionAssert.AreEqual(new[] { @"C:\Pack\Bin\Pack.dll", @"C:\Pack\Art\Icons\Pack.png" }, ordered.Take(2).Select(file => file.Path).ToArray());
    }

    [TestMethod]
    public void Rank_NearlySquarePicture_CountsAsSquare()
    {
        var nearlySquare = Candidate(@"Game.png", IconSourceKind.Image, 0, 200_000, 512, 511);
        var tiny = Candidate(@"Game16.png", IconSourceKind.Image, 0, 1_000, 16, 16);

        Assert.AreSame(nearlySquare, CandidateRanker.Rank([tiny, nearlySquare], ["Game"])[0]);
    }

    [TestMethod]
    public void Rank_SecondaryIcons_ComeAfterOtherMainIcons()
    {
        var mainIcon = Candidate(@"Halda.exe", IconSourceKind.Module, 0, 1_000, 256, 256);
        var documentIcon = Candidate(@"Halda.exe", IconSourceKind.Module, 0, 1_000, 256, 256, iconIndex: 1);
        var logo = Candidate(@"logo.ico", IconSourceKind.IconFile, 0, 10_000, 256, 256);
        var otherExe = Candidate(@"Tools\Editor.exe", IconSourceKind.Module, 1, 9_000, 256, 256);
        var picture = Candidate(@"Halda.png", IconSourceKind.Image, 0, 90_000, 512, 512);

        var ranked = CandidateRanker.Rank([documentIcon, otherExe, picture, logo, mainIcon], ["Halda"]);

        CollectionAssert.AreEqual(new[] { mainIcon, logo, otherExe, documentIcon, picture }, ranked.ToArray());
    }

    [TestMethod]
    [DataRow(@"C:\Games\Halda\app_icon.png", 1)]
    [DataRow(@"C:\Games\Halda\AppIcon.png", 1)]
    [DataRow(@"C:\Games\Halda\APPICON.ICO", 1)]
    [DataRow(@"C:\Games\Halda\Game_Icon@2x.png", 1)]
    [DataRow(@"C:\Games\Halda\HTMLIcon.png", 1)]
    [DataRow(@"C:\Games\Halda\lexicon.png", 2)]
    [DataRow(@"C:\Games\Halda\iconbg.png", 2)]
    [DataRow(@"C:\Games\Halda\IconSet.png", 2)]
    [DataRow(@"C:\Games\Halda\BuffIcon_01.png", 2)]
    [DataRow(@"C:\Games\Halda\ItemIcons.png", 2)]
    [DataRow(@"C:\Games\Halda\logo_white.png", 2)]
    [DataRow(@"C:\Games\Halda\logout.png", 2)]
    [DataRow(@"C:\Games\Halda\favicon.ico", 1)]
    [DataRow(@"C:\Program Files\Nolvra\resources\assets\icon\icon_512x512@2x.png", 1)]
    [DataRow(@"C:\Program Files\QXRT Juggler\Assets\StoreLogo.scale-200.png", 1)]
    [DataRow(@"C:\Program Files\QXRT Juggler\Assets\Square44x44Logo.targetsize-256.png", 1)]
    [DataRow(@"C:\Program Files\QXRT Juggler\Assets\Square44x44Logo.altform-unplated_targetsize-256.png", 1)]
    [DataRow(@"C:\Games\Halda\icon游戏.png", 2)]
    [DataRow(@"C:\Games\Halda\游戏icon.png", 1)]
    [DataRow(@"C:\Games\LakesandMeadow\WebAssets\logo_英文.webp", 2)]
    public void GetNameRank_GenericIconWordOnlyAsTheLastWord(string filePath, int expectedRank)
    {
        Assert.AreEqual(expectedRank, CandidateRanker.GetNameRank(filePath, ["Halda"]));
    }

    [TestMethod]
    public async Task FindAsync_DllNamedLikeTheFolder_IsSearched()
    {
        // Apps started through dotnet keep their icon in their main .dll (kMapViewer.dll); other libraries stay out.
        using var testFolder = new TestFolder();
        var game = testFolder.CreateFolder("Game");
        testFolder.CreateIconExe(@"Game\Game.dll");
        testFolder.CreateIconExe(@"Game\Other.dll");
        testFolder.CreateIconExe(@"Game\Game64.dll");
        // Names under 3 characters never count as named like the folder.
        var qt = testFolder.CreateFolder("Qt");
        testFolder.CreateIconExe(@"Qt\Qt.dll");

        var gameCandidates = await CandidateFinder.FindAsync(game, ["Game"], CancellationToken.None);
        var qtCandidates = await CandidateFinder.FindAsync(qt, ["Qt"], CancellationToken.None);

        CollectionAssert.AreEqual(new[] { "Game.dll" }, gameCandidates.Select(candidate => candidate.RelativePath).Distinct().ToArray());
        Assert.IsEmpty(qtCandidates);
    }

    private static IconCandidate Candidate(string relativePath, IconSourceKind kind, int depth, long fileSize, int width, int height, int iconIndex = 0)
    {
        return new IconCandidate(new IconSource(Path.Combine(@"C:\Games\Folder", relativePath), kind, iconIndex), relativePath, depth, fileSize, width, height);
    }

    [TestMethod]
    public async Task FindAsync_FindsAndRanksTheFolderCandidates()
    {
        using var testFolder = new TestFolder();
        var halda = testFolder.CreateFolder("Halda");
        testFolder.CreateIconExe(@"Halda\Halda.exe");
        testFolder.CreateIconExe(@"Halda\unins000.exe");
        testFolder.CreateIconExe(@"Halda\Tools\Editor.exe");
        testFolder.CreateFile(@"Halda\cover.png", await TestImages.CreatePngAsync(300, 150));
        testFolder.CreateFile(@"Halda\icon.png", await TestImages.CreatePngAsync(256, 256));
        testFolder.CreateFile(@"Halda\tiny.png", await TestImages.CreatePngAsync(8, 8));
        testFolder.CreateFile(@"Halda\logo.ico", ExeIconExtractor.ExtractIconFile(TestFolder.IconExePath, 0)!);
        testFolder.CreateFile(@"Halda\node_modules\skipped.png", await TestImages.CreatePngAsync(64, 64));
        testFolder.CreateTextFile(@"Halda\readme.txt", "not an icon");
        FolderIconWriter.SetIcon(halda, IconWritePlan.Copy(ExeIconExtractor.ExtractIconFile(TestFolder.IconExePath, 0)!));

        var candidates = await CandidateFinder.FindAsync(halda, ["Halda"], CancellationToken.None);

        CollectionAssert.AreEqual(
            new[] { "Halda.exe", "logo.ico", @"Tools\Editor.exe", "icon.png", "cover.png" },
            candidates.Select(candidate => candidate.RelativePath).Distinct().ToArray());
        var cover = candidates.Single(candidate => candidate.RelativePath == "cover.png");
        Assert.AreEqual((300, 150), (cover.Width, cover.Height));
        Assert.AreEqual(IconSourceKind.Image, cover.Source.Kind);
    }

    [TestMethod]
    public async Task InspectFileAsync_FileOutsideTheFolder_KeepsItsFullPath()
    {
        using var testFolder = new TestFolder();
        var halda = testFolder.CreateFolder("Halda");
        var icon = testFolder.CreateFile(@"Icons\halda.ico", ExeIconExtractor.ExtractIconFile(TestFolder.IconExePath, 0)!);

        var candidates = await CandidateFinder.InspectFileAsync(icon.FullName, halda);

        Assert.HasCount(1, candidates);
        Assert.AreEqual(icon.FullName, candidates[0].RelativePath);
    }

    [TestMethod]
    public async Task InspectFileAsync_Shortcut_OffersTheIconItShows()
    {
        using var testFolder = new TestFolder();
        var halda = testFolder.CreateFolder("Halda");
        var exe = testFolder.CreateIconExe(@"Elsewhere\Game.exe");
        var shortcut = testFolder.CreateShortcut(@"Desktop\Game.lnk", exe.FullName);

        var candidates = await CandidateFinder.InspectFileAsync(shortcut.FullName, halda);

        Assert.HasCount(1, candidates);
        Assert.AreEqual(exe.FullName, candidates[0].Source.FilePath);
        Assert.AreEqual(shortcut.FullName, candidates[0].ShortcutPath);
    }
}
