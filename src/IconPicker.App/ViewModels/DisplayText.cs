using System.Windows.Input;
using IconPicker.App.Services;
using IconPicker.Core.Applying;
using IconPicker.Core.Folders;
using IconPicker.Core.Patching;
using Microsoft.UI.Xaml.Controls;

namespace IconPicker.App.ViewModels;

/// <summary>Text shared by single and batch mode: folder names, icon states and the results of applying.</summary>
internal static class DisplayText
{
    /// <summary>A folder's own name, or the whole path for a drive.</summary>
    public static string FolderName(string folderPath)
    {
        var folderName = Path.GetFileName(Path.TrimEndingDirectorySeparator(folderPath));
        return string.IsNullOrEmpty(folderName) ? folderPath : folderName;
    }

    /// <summary>The name of what a change was for: a shortcut's name, or the folder's.</summary>
    public static string ChangeName(IconChange change)
    {
        return change.ShortcutPath is null ? FolderName(change.FolderPath) : Path.GetFileNameWithoutExtension(change.ShortcutPath);
    }

    public static string DescribeIconState(FolderIconState state, string folderPath)
    {
        if (state.IsBroken)
        {
            return Strings.Get("IconStateBroken");
        }
        if (state.IsMissingFromShortcut)
        {
            return Strings.Get("IconStateNotOnShortcut");
        }
        return state.Kind switch
        {
            FolderIconKind.Copied => Strings.Get("IconStateCopied"),
            FolderIconKind.Linked => Strings.Format("IconStateLinked", Path.GetRelativePath(folderPath, state.IconPath!)),
            FolderIconKind.External => Strings.Format("IconStateExternal", state.IconPath ?? state.IconSetting),
            _ => Strings.Get("IconStateNone"),
        };
    }

    public static string DescribeFailure(IconChangeOutcome outcome)
    {
        return outcome.Problem switch
        {
            IconSourceProblem.NoIcon => Strings.Get("ProblemNoIcon"),
            IconSourceProblem.InvalidIconFile => Strings.Get("ProblemInvalidIconFile"),
            IconSourceProblem.UnreadableImage => Strings.Get("ProblemUnreadableImage"),
            IconSourceProblem.UnreadableVector => Strings.Get("ProblemUnreadableVector"),
            _ => outcome.FailureMessage ?? "",
        };
    }

    /// <summary>
    /// Shows what applying did, as the script's summary did: how many icons were set or removed, each failure with its reason, and the folders Windows refused, with a retry as admin when it may help.
    /// </summary>
    public static void ShowOutcomes(StatusMessage status, IReadOnlyList<IconChangeOutcome> outcomes, ICommand retryAsAdminCommand, bool wasElevated)
    {
        var setCount = outcomes.Count(outcome => outcome.Result == IconChangeResult.Applied && outcome.Change.Kind == IconChangeKind.Set);
        var removedCount = outcomes.Count(outcome => outcome.Result == IconChangeResult.Applied && outcome.Change.Kind == IconChangeKind.Remove);
        var failed = outcomes.Where(outcome => outcome.Result == IconChangeResult.Failed).ToList();
        var refused = outcomes.Where(outcome => outcome.Result == IconChangeResult.Refused).ToList();

        var titleParts = new List<string>();
        if (setCount > 0)
        {
            titleParts.Add(Strings.Count(setCount, "OutcomeIconSet", "OutcomeIconsSet"));
        }
        if (removedCount > 0)
        {
            titleParts.Add(Strings.Count(removedCount, "OutcomeIconRemoved", "OutcomeIconsRemoved"));
        }
        if (failed.Count > 0)
        {
            titleParts.Add(Strings.Count(failed.Count, "OutcomeFolderFailed", "OutcomeFoldersFailed"));
        }
        if (refused.Count > 0)
        {
            titleParts.Add(Strings.Count(refused.Count, "OutcomeFolderRefused", "OutcomeFoldersRefused"));
        }
        if (titleParts.Count == 0)
        {
            titleParts.Add(Strings.Get("OutcomeNothingChanged"));
        }

        var messageLines = failed.Select(outcome => Strings.Format("FailureLine", ChangeName(outcome.Change), DescribeFailure(outcome))).ToList();
        if (refused.Count > 0)
        {
            messageLines.Add(Strings.Get(wasElevated ? "OutcomeRefusedEvenAsAdmin" : "OutcomeRefusedMessage"));
            messageLines.AddRange(refused.Select(outcome => ChangeName(outcome.Change)));
        }
        if (setCount + removedCount > 0)
        {
            messageLines.Add(Strings.Get("OutcomeExplorerHint"));
        }

        var severity = failed.Count > 0 ? InfoBarSeverity.Error : refused.Count > 0 ? InfoBarSeverity.Warning : InfoBarSeverity.Success;
        var canRetry = refused.Count > 0 && !wasElevated;
        status.Show(severity, string.Join(" · ", titleParts), string.Join(Environment.NewLine, messageLines), canRetry ? Strings.Get("RetryAsAdminButton") : null, canRetry ? retryAsAdminCommand : null);
    }

    /// <summary>A size in bytes as Explorer writes it: "245 MB", "1.2 GB".</summary>
    public static string FileSize(long bytes)
    {
        string[] units = ["B", "KB", "MB", "GB", "TB"];
        double size = bytes;
        var unitIndex = 0;
        while (size >= 1024 && unitIndex < units.Length - 1)
        {
            size /= 1024;
            unitIndex++;
        }
        var format = unitIndex == 0 || size >= 100 ? "0" : size >= 10 ? "0.#" : "0.##";
        return size.ToString(format, System.Globalization.CultureInfo.CurrentCulture) + " " + units[unitIndex];
    }

    /// <summary>
    /// Shows what patching or restoring an exe did. A change that went through offers Restart Explorer, since Windows' icon cache can keep showing the old icon.
    /// </summary>
    /// <param name="appliedTitleKey">The title when it went through.</param>
    public static void ShowExeOutcome(StatusMessage status, ExeIconOutcome outcome, string exePath, string appliedTitleKey, ICommand restartExplorerCommand)
    {
        var appName = Path.GetFileNameWithoutExtension(exePath);
        switch (outcome.Result)
        {
            case ExeIconResult.Applied:
                status.Show(InfoBarSeverity.Success, Strings.Format(appliedTitleKey, appName), Strings.Get("ExeOutcomeExplorerHint"), Strings.Get("RestartExplorerActionButton"), restartExplorerCommand);
                break;
            case ExeIconResult.Running:
                status.Show(InfoBarSeverity.Warning, Strings.Format("ExeOutcomeRunningTitle", appName), Strings.Get("ExeOutcomeRunningMessage"));
                break;
            case ExeIconResult.AdminDeclined:
                status.Show(InfoBarSeverity.Warning, Strings.Get("AdminNotGrantedTitle"), Strings.Get("ExeOutcomeAdminDeclinedMessage"));
                break;
            case ExeIconResult.Refused:
                status.Show(InfoBarSeverity.Error, Strings.Format("ExeOutcomeFailedTitle", appName), Strings.Get("ExeOutcomeRefusedMessage"));
                break;
            case ExeIconResult.NoIcon:
                status.Show(InfoBarSeverity.Error, Strings.Format("ExeOutcomeFailedTitle", appName), Strings.Get("ExeOutcomeNoIconMessage"));
                break;
            case ExeIconResult.AppendedData:
                status.Show(InfoBarSeverity.Error, Strings.Format("ExeOutcomeFailedTitle", appName), Strings.Get("ExeOutcomeAppendedDataMessage"));
                break;
            case ExeIconResult.Missing:
                status.Show(InfoBarSeverity.Error, Strings.Format("ExeOutcomeFailedTitle", appName), Strings.Get("ExeOutcomeMissingMessage"));
                break;
            default:
                status.Show(InfoBarSeverity.Error, Strings.Format("ExeOutcomeFailedTitle", appName), outcome.FailureMessage);
                break;
        }
    }
}
