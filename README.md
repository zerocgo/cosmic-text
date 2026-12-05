### cosmic-text

[![CI](https://github.com/zerocgo/cosmic-text/actions/workflows/ci.yml/badge.svg)](https://github.com/zerocgo/cosmic-text/actions/workflows/ci.yml)
[![Go Reference](https://pkg.go.dev/badge/github.com/zerocgo/cosmic-text.svg)](https://pkg.go.dev/github.com/zerocgo/cosmic-text)

Zero-`cgo` Go bindings for [`cosmic-text`](https://github.com/pop-os/cosmic-text) powered by [`scarf`](https://github.com/ekesti/scarf).

Provides persistent shaped text buffers, multi-style rich-text spans, Unicode bidi, font fallback, line wrapping, hit-testing, single-glyph rasterization for GPU texture atlases (alpha masks & RGBA8 color emoji), and RGBA8 rendering with `CGO_ENABLED=0` across 64-bit `linux`, `darwin`, and `windows` (`amd64` and `arm64`).

#### Usage

```sh
go get github.com/zerocgo/cosmic-text
```

##### Persistent `TextBuffer` & Rich Text

```go
fs := cosmictext.NewFontSystem()
defer fs.Close()

// Or start empty and load embedded TTF/OTF/TTC font bytes:
// fs := cosmictext.FontSystemNewEmpty()
// fs.LoadFontBytes(fontBytes)

metrics := cosmictext.Metrics{FontSize: 20, LineHeight: 28}
buf := fs.NewBuffer(metrics)
defer buf.Close()

w, h := float32(320), float32(96)
align := cosmictext.AlignLeft
red := cosmictext.Color{R: 255, G: 80, B: 80, A: 255}
blue := cosmictext.Color{R: 80, G: 160, B: 255, A: 255}

buf.SetSize(fs, &w, &h)
buf.SetWrap(fs, cosmictext.WrapWord)
buf.SetRichText(
	fs,
	[]cosmictext.RichSpan{
		{Text: "Bold ", Attrs: cosmictext.Attrs{Weight: cosmictext.WeightBold, Style: cosmictext.StyleNormal}, Color: &red},
		{Text: "Italic", Attrs: cosmictext.Attrs{Weight: cosmictext.WeightNormal, Style: cosmictext.StyleItalic}, Color: &blue},
	},
	cosmictext.DefaultAttrs(),
	&align,
)

size := buf.Measure()
lines := buf.LayoutLines()
hit := buf.HitTest(24, 12)
_, _, _ = size, lines, hit

// Render into a premultiplied *image.RGBA (or RenderRgbaInto / RenderRgba):
white := cosmictext.Color{R: 255, G: 255, B: 255, A: 255}
img, err := buf.RenderImage(fs, 320, 96, white)
if err != nil {
	log.Fatal(err)
}
_ = img
```

##### GPU Texture Atlas Glyph Rasterization

For GPU renderers with a glyph atlas, fetch lightweight positioned glyph metadata via `buf.ShapedGlyphs(fs)` and rasterize only cache-miss glyphs via `fs.RasterizeGlyph(g.CacheKeyBits)` (or retrieve all positioned bitmaps in a single FFI call via `buf.RasterizeGlyphs(fs)`):

```go
for _, g := range buf.ShapedGlyphs(fs) {
	// Look up g.CacheKeyBits in your GPU atlas; on miss:
	bm := fs.RasterizeGlyph(g.CacheKeyBits)
	if bm == nil {
		continue // whitespace / empty glyph
	}
	// Draw quad at (g.PhysicalX + bm.Left, g.PhysicalY - bm.Top), size (bm.Width, bm.Height).
	// bm.Data is 1-byte alpha mask when !bm.IsColor, or 4-byte RGBA8 when bm.IsColor.
	_ = bm
}
```

One-shot convenience methods (`fs.Measure`, `fs.LayoutGlyphs`, `fs.RenderImage`, `fs.RenderRgba`, `fs.RenderRgbaInto`) are also available for quick rendering.

#### Benchmarks

Measured on Linux `amd64` (Ryzen 7 PRO 8840HS, Go 1.27.3 `CGO_ENABLED=0`, release `cdylib` with `lto = "fat"`, reproducible via `just bench`):

| Workload | Time/op | Go Heap Allocs |
| --- | ---: | ---: |
| Multi-line paragraph `Measure` (480 px wrap) | `162 µs` | `0 B` (`0 allocs`) |
| Persistent `TextBuffer` (`SetText` + `Shape` + `Measure`) | `157 µs` | `0 B` (`0 allocs`) |
| `TextBuffer.RenderRgbaInto` (512x256) | `135 µs` | `0 B` (`0 allocs`) |

### License

[MIT](LICENSE). Made by [Ray](https://github.com/so1ve) & [Ekesti Labs](https://github.com/ekesti) with ♥️
