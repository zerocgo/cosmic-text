### cosmic-text

[![CI](https://github.com/zerocgo/cosmic-text/actions/workflows/ci.yml/badge.svg)](https://github.com/zerocgo/cosmic-text/actions/workflows/ci.yml)
[![Go Reference](https://pkg.go.dev/badge/github.com/zerocgo/cosmic-text.svg)](https://pkg.go.dev/github.com/zerocgo/cosmic-text)

Zero-`cgo` Go bindings for [`cosmic-text`](https://github.com/pop-os/cosmic-text) powered by [`scarf`](https://github.com/ekesti/scarf).

Provides multi-line rich-text shaping, Unicode bidi, font fallback, line wrapping, glyph positioning, and RGBA8 rasterization with `CGO_ENABLED=0` across 64-bit `linux`, `darwin`, and `windows` (`amd64` and `arm64`).

#### Usage

```sh
go get github.com/zerocgo/cosmic-text
```

```go
fs := cosmictext.NewFontSystem()
defer fs.Close()

// Or start empty and load embedded TTF/OTF/TTC font bytes:
// fs := cosmictext.FontSystemNewEmpty()
// fs.LoadFontBytes(fontBytes)

metrics := cosmictext.Metrics{FontSize: 24, LineHeight: 32}
attrs := cosmictext.DefaultAttrs()
white := cosmictext.Color{R: 255, G: 255, B: 255, A: 255}

img, err := fs.RenderImage(
	"Hello cosmic-text!",
	metrics,
	320,
	64,
	cosmictext.WrapWord{},
	cosmictext.AlignLeft{},
	white,
	attrs,
)
if err != nil {
	log.Fatal(err)
}
```

For zero-copy GPU texture uploads, call `fs.RenderRgba(...)` to receive a `*runtime.OwnedBytes` view backed by Rust memory, or `fs.RenderRgbaInto(..., dst)` to alpha-blend directly into a caller-allocated RGBA8 buffer. Use `fs.Measure(...)` and `fs.LayoutGlyphs(...)` for text metrics and shaped glyph positions.

### License

[MIT](LICENSE). Made by [Ray](https://github.com/so1ve) & [Ekesti Labs](https://github.com/ekesti) with ♥️
