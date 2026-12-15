using IconPicker.Core.Icons;
using SkiaSharp;

namespace IconPicker.Core.Builder;

/// <summary>A finished built icon.</summary>
/// <param name="IconFile">The .ico file, with every size of <see cref="ImageIconConverter.IconSizes"/>.</param>
/// <param name="PreviewPng">The 256 px image as a PNG, for lists.</param>
public sealed record BuiltIcon(byte[] IconFile, byte[] PreviewPng);

/// <summary>Draws a glyph on its background shape, at every size of an .ico.</summary>
public static class IconComposer
{
    /// <summary>The rounded square's corner radius, as a share of its side: close to Windows' own app tiles.</summary>
    private const float CornerRadiusRatio = 0.22f;

    /// <summary>Shapes keep a thin margin, like Windows' own icons, so neighbouring icons don't touch.</summary>
    private const float ShapeMarginRatio = 0.04f;

    /// <summary>Where the glyph's center sits on the folder: the middle of its front panel.</summary>
    private const float FolderEmblemCenterRatio = 0.58f;

    /// <summary>How opaque a pixel must be to count as part of a glyph covering its shape, so faint shadows and edges don't.</summary>
    private const byte ContentAlphaThreshold = 16;

    /// <summary>The size a glyph covering its shape is first drawn at, to find where its visible part lies.</summary>
    private const int CoverProbeSize = 256;

    /// <summary>The largest a glyph covering its shape is drawn before being placed, which bounds memory when zooming far into a small glyph.</summary>
    private const int MaximumCoverRenderSize = 2048;

    /// <summary>The icon at size × size as premultiplied BGRA, or null when the glyph can't be drawn.</summary>
    public static async Task<byte[]?> ComposeAsync(IIconGlyph glyph, IconStyle style, int size)
    {
        if (style.IconColor is { } iconColor && glyph is VectorGlyph { CanRecolor: true } vectorGlyph)
        {
            glyph = vectorGlyph.WithColor(iconColor);
        }
        var shapeBounds = GetShapeBounds(size);
        CoverPlacement? cover = null;
        byte[]? glyphPixels = null;
        var glyphSize = Math.Max(1, (int)Math.Round(size * style.ClampedScale));
        if (style.FillsShape)
        {
            cover = await PlaceCoverAsync(glyph, shapeBounds, style).ConfigureAwait(false);
            if (cover is null)
            {
                return null;
            }
        }
        else
        {
            glyphPixels = await glyph.RenderAsync(glyphSize).ConfigureAwait(false);
            if (glyphPixels is null)
            {
                return null;
            }
        }
        var folderPixels = style.Shape == IconShape.Folder ? await RenderFolderAsync(size).ConfigureAwait(false) : null;

        using var bitmap = new SKBitmap(SkiaPixels.SquareInfo(size));
        using (var canvas = new SKCanvas(bitmap))
        {
            canvas.Clear(SKColors.Transparent);
            if (folderPixels is not null)
            {
                DrawPixels(canvas, folderPixels, size, 0, 0);
            }
            else if (style.UsesBackgroundColor)
            {
                DrawShape(canvas, style, shapeBounds);
            }
            if (cover is not null)
            {
                DrawCover(canvas, style.Shape, shapeBounds, cover);
            }
            else
            {
                var glyphX = (size - glyphSize) / 2;
                var glyphY = style.Shape == IconShape.Folder ? (int)Math.Round(size * FolderEmblemCenterRatio - glyphSize / 2.0) : (size - glyphSize) / 2;
                DrawPixels(canvas, glyphPixels!, glyphSize, glyphX, Math.Clamp(glyphY, 0, size - glyphSize));
            }
            if (style.HasOutline)
            {
                DrawOutline(canvas, style, shapeBounds, size);
            }
            canvas.Flush();
        }
        var pixels = new byte[size * size * 4];
        System.Runtime.InteropServices.Marshal.Copy(bitmap.GetPixels(), pixels, 0, pixels.Length);
        return pixels;
    }

    /// <summary>The shape's side as a share of the icon's at that size, the margin taken off: how a drag across a preview maps to a fill offset.</summary>
    public static double GetShapeSideShare(int size)
    {
        return GetShapeBounds(size).Width / size;
    }

    /// <summary>The proportions (width over height) of the glyph's visible part, as a glyph covering its shape measures them, or null when it can't be drawn.</summary>
    public static async Task<double?> MeasureContentAspectAsync(IIconGlyph glyph)
    {
        var probePixels = await glyph.RenderAsync(CoverProbeSize).ConfigureAwait(false);
        if (probePixels is null)
        {
            return null;
        }
        var bounds = FindContentBounds(probePixels, CoverProbeSize) ?? new SKRectI(0, 0, CoverProbeSize, CoverProbeSize);
        return bounds.Width / (double)bounds.Height;
    }

    /// <summary>
    /// The visible part of square premultiplied pixels (what is at least faintly opaque), or null when nothing is.
    /// A picture that isn't square, or an icon with empty margins, covers its shape by this part rather than by its whole square.
    /// </summary>
    internal static SKRectI? FindContentBounds(byte[] premultipliedPixels, int size)
    {
        int left = size, top = size, right = -1, bottom = -1;
        for (var y = 0; y < size; y++)
        {
            var rowOffset = y * size * 4;
            for (var x = 0; x < size; x++)
            {
                if (premultipliedPixels[rowOffset + (x * 4) + 3] >= ContentAlphaThreshold)
                {
                    left = Math.Min(left, x);
                    right = Math.Max(right, x);
                    top = Math.Min(top, y);
                    bottom = Math.Max(bottom, y);
                }
            }
        }
        return right < 0 ? null : new SKRectI(left, top, right + 1, bottom + 1);
    }

    /// <summary>The icon at every size, each drawn afresh so small sizes stay sharp, or null when the glyph can't be drawn.</summary>
    public static async Task<BuiltIcon?> BuildAsync(IIconGlyph glyph, IconStyle style, CancellationToken cancellationToken = default)
    {
        var images = new List<IcoImage>(ImageIconConverter.IconSizes.Count);
        byte[]? previewPng = null;
        foreach (var size in ImageIconConverter.IconSizes)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var pixels = await ComposeAsync(glyph, style, size).ConfigureAwait(false);
            if (pixels is null)
            {
                return null;
            }
            var png = SkiaPixels.EncodePng(pixels, size);
            images.Add(IcoImage.FromPng(size, png));
            previewPng ??= png;
        }
        return new BuiltIcon(IcoFileBuilder.Build(images), previewPng!);
    }

    /// <summary>The glyph drawn at <see cref="RenderSize"/>, and where that square goes on the icon so its visible part covers the shape.</summary>
    private sealed record CoverPlacement(byte[] Pixels, int RenderSize, SKRect Destination);

    /// <summary>Where a shape sits: the whole icon but a thin margin.</summary>
    private static SKRect GetShapeBounds(int size)
    {
        var margin = (float)Math.Round(size * ShapeMarginRatio);
        return new SKRect(margin, margin, size - margin, size - margin);
    }

    /// <summary>The shape's outline as a path, within <paramref name="bounds"/>; the rounded square's corners shrink by <paramref name="radiusInset"/> so an inset outline stays concentric.</summary>
    private static SKPath CreateShapePath(IconShape shape, SKRect bounds, float radiusInset = 0)
    {
        using var builder = new SKPathBuilder();
        switch (shape)
        {
            case IconShape.Rounded:
                var radius = Math.Max(0, ((bounds.Width + (radiusInset * 2)) * CornerRadiusRatio) - radiusInset);
                builder.AddRoundRect(bounds, radius, radius);
                break;
            case IconShape.Circle:
                builder.AddOval(bounds);
                break;
            default:
                builder.AddRect(bounds);
                break;
        }
        return builder.Detach();
    }

    private static void DrawShape(SKCanvas canvas, IconStyle style, SKRect bounds)
    {
        var color = SKColor.TryParse(style.BackgroundColor, out var parsedColor) ? parsedColor : SKColors.Gray;
        using var paint = new SKPaint { Color = color, IsAntialias = true, Style = SKPaintStyle.Fill };
        using var path = CreateShapePath(style.Shape, bounds);
        canvas.DrawPath(path, paint);
    }

    /// <summary>The outline, drawn inside the shape's edge so the icon's margin stays clear; at least a pixel thick so small sizes keep it.</summary>
    private static void DrawOutline(SKCanvas canvas, IconStyle style, SKRect bounds, int size)
    {
        var color = SKColor.TryParse(style.OutlineColor, out var parsedColor) ? parsedColor : SKColors.White;
        var strokeWidth = Math.Max(1f, (float)(size * style.ClampedOutlineThickness));
        var inset = strokeWidth / 2;
        var strokeBounds = new SKRect(bounds.Left + inset, bounds.Top + inset, bounds.Right - inset, bounds.Bottom - inset);
        using var paint = new SKPaint { Color = color, IsAntialias = true, Style = SKPaintStyle.Stroke, StrokeWidth = strokeWidth };
        using var path = CreateShapePath(style.Shape, strokeBounds, inset);
        canvas.DrawPath(path, paint);
    }

    /// <summary>
    /// Draws the glyph large enough that its visible part covers the shape (its shorter side across the shape's side, times the zoom), centered, then moved by the style's fill offset as far as it can go without leaving a gap.
    /// It is first drawn at a probe size to find that part, then again at the size it will be placed at, so it is barely resampled.
    /// </summary>
    private static async Task<CoverPlacement?> PlaceCoverAsync(IIconGlyph glyph, SKRect shapeBounds, IconStyle style)
    {
        var zoom = style.ClampedFillZoom;
        var probePixels = await glyph.RenderAsync(CoverProbeSize).ConfigureAwait(false);
        if (probePixels is null)
        {
            return null;
        }
        var coverSide = shapeBounds.Width * zoom;
        var probeBounds = FindContentBounds(probePixels, CoverProbeSize) ?? new SKRectI(0, 0, CoverProbeSize, CoverProbeSize);
        var visibleShare = Math.Min(probeBounds.Width, probeBounds.Height) / (double)CoverProbeSize;
        var renderSize = (int)Math.Clamp(Math.Ceiling(coverSide / visibleShare), 1, MaximumCoverRenderSize);
        var pixels = renderSize == CoverProbeSize ? probePixels : await glyph.RenderAsync(renderSize).ConfigureAwait(false);
        if (pixels is null)
        {
            return null;
        }
        var contentBounds = FindContentBounds(pixels, renderSize) ?? new SKRectI(0, 0, renderSize, renderSize);
        var scale = (float)(coverSide / Math.Min(contentBounds.Width, contentBounds.Height));
        var contentCenterX = (contentBounds.Left + contentBounds.Right) / 2f;
        var contentCenterY = (contentBounds.Top + contentBounds.Bottom) / 2f;
        var offset = style.WithClampedFillOffset(contentBounds.Width / (double)contentBounds.Height);
        var left = shapeBounds.MidX - (contentCenterX * scale) + (float)(offset.FillOffsetX * shapeBounds.Width);
        var top = shapeBounds.MidY - (contentCenterY * scale) + (float)(offset.FillOffsetY * shapeBounds.Height);
        return new CoverPlacement(pixels, renderSize, new SKRect(left, top, left + (renderSize * scale), top + (renderSize * scale)));
    }

    private static void DrawCover(SKCanvas canvas, IconShape shape, SKRect shapeBounds, CoverPlacement cover)
    {
        using var image = SKImage.FromPixelCopy(SkiaPixels.SquareInfo(cover.RenderSize), cover.Pixels, cover.RenderSize * 4);
        using var clip = CreateShapePath(shape, shapeBounds);
        canvas.Save();
        canvas.ClipPath(clip, SKClipOperation.Intersect, antialias: true);
        canvas.DrawImage(image, cover.Destination, new SKSamplingOptions(SKCubicResampler.Mitchell));
        canvas.Restore();
    }

    private static void DrawPixels(SKCanvas canvas, byte[] premultipliedPixels, int size, int x, int y)
    {
        using var image = SKImage.FromPixelCopy(SkiaPixels.SquareInfo(size), premultipliedPixels, size * 4);
        // Drawn at its own size, so no resampling happens.
        canvas.DrawImage(image, x, y, new SKSamplingOptions(SKFilterMode.Linear, SKMipmapMode.None));
    }

    /// <summary>Windows' folder icon filling size × size, from its own image of that size.</summary>
    private static async Task<byte[]?> RenderFolderAsync(int size)
    {
        using var bitmap = await IconPreviewRenderer.RenderStandardFolderIconAsync(size, IconFit.Fill).ConfigureAwait(false);
        return bitmap is null ? null : IconPreviewRenderer.ToSquarePixels(bitmap, size);
    }
}
