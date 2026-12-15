using SkiaSharp;

namespace IconPicker.Core.Builder;

/// <summary>
/// Keeps a glyph's most recent renders, so redrawing it with only its place changed (a drag moving a glyph that covers its shape) doesn't draw or decode it again.
/// Safe to share between threads; the oldest render is dropped once it holds <see cref="Capacity"/>.
/// </summary>
public sealed class GlyphRenderCache
{
    public const int Capacity = 12;

    private readonly Lock _lock = new();
    private readonly LinkedList<(IIconGlyph Glyph, string? Color, int Size, RenderedGlyph Rendered)> _entries = new();

    /// <summary>Drops every render, as when the builder moves on to another glyph.</summary>
    public void Clear()
    {
        lock (_lock)
        {
            _entries.Clear();
        }
    }

    /// <summary>The render of <paramref name="glyph"/> in <paramref name="color"/> at <paramref name="size"/>, drawn by <paramref name="render"/> only when none is kept. A render that fails isn't kept.</summary>
    internal async Task<RenderedGlyph?> GetAsync(IIconGlyph glyph, string? color, int size, Func<Task<byte[]?>> render)
    {
        lock (_lock)
        {
            for (var node = _entries.First; node is not null; node = node.Next)
            {
                if (ReferenceEquals(node.Value.Glyph, glyph) && node.Value.Size == size && string.Equals(node.Value.Color, color, StringComparison.OrdinalIgnoreCase))
                {
                    _entries.Remove(node);
                    _entries.AddFirst(node);
                    return node.Value.Rendered;
                }
            }
        }
        if (await render().ConfigureAwait(false) is not { } pixels)
        {
            return null;
        }
        var rendered = new RenderedGlyph(pixels, size);
        lock (_lock)
        {
            _entries.AddFirst((glyph, color, size, rendered));
            while (_entries.Count > Capacity)
            {
                _entries.RemoveLast();
            }
        }
        return rendered;
    }

    /// <summary>The smallest kept render of <paramref name="glyph"/> in <paramref name="color"/> at least <paramref name="size"/> wide, or null when none is.</summary>
    internal RenderedGlyph? FindAtLeast(IIconGlyph glyph, string? color, int size)
    {
        lock (_lock)
        {
            RenderedGlyph? best = null;
            for (var node = _entries.First; node is not null; node = node.Next)
            {
                if (ReferenceEquals(node.Value.Glyph, glyph) && node.Value.Size >= size && string.Equals(node.Value.Color, color, StringComparison.OrdinalIgnoreCase) && (best is null || node.Value.Size < best.Size))
                {
                    best = node.Value.Rendered;
                }
            }
            return best;
        }
    }

    internal int Count
    {
        get
        {
            lock (_lock)
            {
                return _entries.Count;
            }
        }
    }
}

/// <summary>A glyph drawn in a size × size square, with its visible part found once, when first asked for.</summary>
internal sealed class RenderedGlyph(byte[] pixels, int size)
{
    private readonly Lazy<SKRectI?> _contentBounds = new(() => IconComposer.FindContentBounds(pixels, size));

    public byte[] Pixels { get; } = pixels;

    public int Size { get; } = size;

    /// <summary>Its visible part, or the whole square when nothing is visible.</summary>
    public SKRectI ContentBounds => _contentBounds.Value ?? new SKRectI(0, 0, Size, Size);
}
