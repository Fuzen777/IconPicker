using System.Text.Json.Serialization;
using IconPicker.Core.Library;

namespace IconPicker.Core.Builder;

/// <summary>What a built icon's glyph sits on.</summary>
public enum IconShape
{
    None,
    Square,
    Rounded,
    Circle,

    /// <summary>Windows' own folder, with the glyph on its front as an emblem. The background color doesn't apply.</summary>
    Folder,
}

/// <summary>How a built icon looks: its glyph's color, the shape behind it, how much of the shape the glyph fills, and the shape's outline.</summary>
/// <param name="IconColor">The color an SVG drawn in one color is recolored to (#RRGGBB), or null to keep its colors.</param>
/// <param name="Shape">The background shape.</param>
/// <param name="BackgroundColor">The shape's color (#RRGGBB); unused for <see cref="IconShape.None"/> and <see cref="IconShape.Folder"/>.</param>
/// <param name="IconScale">How much of the icon the glyph fills, from <see cref="MinimumScale"/> to <see cref="MaximumScale"/>.</param>
/// <param name="FillShape">Whether the glyph covers the shape instead, clipped to it (cropped, centered, keeping its proportions); only for a shape taking a background color.</param>
/// <param name="FillZoom">With <paramref name="FillShape"/>, how far the glyph is zoomed in: 1 just covers the shape, up to <see cref="MaximumFillZoom"/>.</param>
/// <param name="OutlineColor">The outline's color (#RRGGBB).</param>
/// <param name="FillOffsetX">With <paramref name="FillShape"/>, how far the glyph is moved right from the center (left when negative), as a share of the shape's side; kept within <see cref="GetFillPanLimits"/> so it always covers the shape.</param>
/// <param name="FillOffsetY">The same, downward.</param>
/// <param name="OutlineThickness">The outline's thickness as a share of the icon's side, up to <see cref="MaximumOutlineThickness"/>; 0 draws none. Only for a shape taking a background color.</param>
public sealed record IconStyle(
    string? IconColor,
    IconShape Shape,
    string BackgroundColor,
    double IconScale,
    bool FillShape = false,
    double FillZoom = IconStyle.MinimumFillZoom,
    string OutlineColor = IconStyle.DefaultOutlineColor,
    double OutlineThickness = 0,
    double FillOffsetX = 0,
    double FillOffsetY = 0)
{
    public const double MinimumScale = 0.4;
    public const double MaximumScale = 1.0;
    public const double MinimumFillZoom = 1.0;
    public const double MaximumFillZoom = 3.0;
    public const double MaximumOutlineThickness = 0.1;
    public const string DefaultOutlineColor = "#FFFFFF";

    public static IconStyle Default { get; } = new(null, IconShape.None, "#0078D4", DefaultScale(IconShape.None));

    /// <summary>The glyph fills the icon with no background, and sits well inside a shape or on the folder's front.</summary>
    public static double DefaultScale(IconShape shape)
    {
        return shape switch
        {
            IconShape.None => 1.0,
            IconShape.Folder => 0.55,
            _ => 0.6,
        };
    }

    /// <summary>Whether the background color is used.</summary>
    public bool UsesBackgroundColor => Shape is not (IconShape.None or IconShape.Folder);

    public double ClampedScale => Math.Clamp(double.IsFinite(IconScale) ? IconScale : 1.0, MinimumScale, MaximumScale);

    public double ClampedFillZoom => Math.Clamp(double.IsFinite(FillZoom) ? FillZoom : MinimumFillZoom, MinimumFillZoom, MaximumFillZoom);

    public double ClampedOutlineThickness => Math.Clamp(double.IsFinite(OutlineThickness) ? OutlineThickness : 0, 0, MaximumOutlineThickness);

    /// <summary>Whether the glyph covers the shape, clipped to it: asked for, and the shape takes a background color.</summary>
    public bool FillsShape => FillShape && UsesBackgroundColor;

    /// <summary>
    /// How far a glyph covering its shape can move each way from the center, as shares of the shape's side, before it would leave a gap.
    /// It depends on the zoom and on the proportions of the glyph's visible part (width over height): one that just covers the shape only moves along its longer side.
    /// </summary>
    public (double X, double Y) GetFillPanLimits(double contentAspect)
    {
        var aspect = double.IsFinite(contentAspect) && contentAspect > 0 ? contentAspect : 1;
        var zoom = ClampedFillZoom;
        var width = aspect >= 1 ? zoom * aspect : zoom;
        var height = aspect >= 1 ? zoom : zoom / aspect;
        return ((width - 1) / 2, (height - 1) / 2);
    }

    /// <summary>The style with its fill offset kept within <see cref="GetFillPanLimits"/>.</summary>
    public IconStyle WithClampedFillOffset(double contentAspect)
    {
        var (limitX, limitY) = GetFillPanLimits(contentAspect);
        return this with { FillOffsetX = ClampOffset(FillOffsetX, limitX), FillOffsetY = ClampOffset(FillOffsetY, limitY) };
    }

    /// <summary>
    /// The style zoomed to <paramref name="zoom"/> around a point, given from the shape's center as shares of its side: the part of the glyph under that point stays there, as far as it can without leaving a gap.
    /// </summary>
    /// <param name="contentAspect">The proportions of the glyph's visible part, to keep it covering the shape; null when not known yet, leaving the offset unclamped.</param>
    public IconStyle ZoomFillAt(double zoom, double pointX, double pointY, double? contentAspect)
    {
        var zoomed = this with { FillZoom = zoom };
        var ratio = zoomed.ClampedFillZoom / ClampedFillZoom;
        var moved = zoomed with
        {
            FillOffsetX = pointX - ((pointX - FillOffsetX) * ratio),
            FillOffsetY = pointY - ((pointY - FillOffsetY) * ratio),
        };
        return contentAspect is { } aspect ? moved.WithClampedFillOffset(aspect) : moved;
    }

    private static double ClampOffset(double offset, double limit)
    {
        return Math.Clamp(double.IsFinite(offset) ? offset : 0, -limit, limit);
    }

    /// <summary>Whether an outline is drawn: thicker than 0, and the shape takes a background color.</summary>
    public bool HasOutline => UsesBackgroundColor && ClampedOutlineThickness > 0;
}

/// <summary>A saved icon's recipe: its look, where its glyph came from, and when it was made and last used. Kept as recipe.json beside the source it was built from.</summary>
public sealed record IconRecipe
{
    public required string Name { get; init; }

    /// <summary>The source's file name in the saved icon's folder: source.svg, source.ico, source.png…</summary>
    public required string SourceFileName { get; init; }

    /// <summary>For a built-in icon, which one, so the builder can say so. Its SVG is the source file all the same.</summary>
    public string? BuiltInIconId { get; init; }

    public BuiltInIconStyle? BuiltInIconStyle { get; init; }

    public required IconStyle Style { get; init; }

    public DateTimeOffset Created { get; init; }

    public DateTimeOffset LastUsed { get; init; }
}

[JsonSourceGenerationOptions(WriteIndented = true, UseStringEnumConverter = true)]
[JsonSerializable(typeof(IconRecipe))]
internal sealed partial class IconRecipeJsonContext : JsonSerializerContext;
