# Project status and known gaps

Last updated: 2026-12-30

---

## Vendored GPUI Baseline

GPUI is vendored at `vendor/zed` (standalone GPUI commit `d5a7fa7a2247`). The `gpui` crate is consumed through the vendored closure. Named local patches are listed in `vendor/zed/PATCHES.md` and upstream state in `vendor/zed/UPSTREAM.md`.

Supported platforms are Windows and Linux only. macOS is out of scope.

- Linux renderer: `gpui_renderer_wgpu`.
- Windows renderer: `gpui_renderer_d3d11` (DirectX).

---

## VideoFrame Backend Support

Status: **gallery video verified on both backends** (WI-1348 Linux, WI-1434 Windows). The patches are `video-frames` and `video-frames-directx` in `vendor/zed/PATCHES.md`.

The API in the vendored `gpui`:

- `Window::alloc_video_texture(width, height) -> VideoTextureId`
- `Window::upload_video_frame(id, pixels) -> Result<()>`
- `Window::paint_video_frame(bounds, corner_radii, id, filter)`
- `Window::free_video_texture(id)`

The data contract is tightly packed RGBA8 matching the allocation size. Ids are never reused, so a freed id stays stale and is rejected. `upload_video_frame` rejects a zero or over-8192 dimension, and the wgpu renderer skips a frame shorter than `w*h*4`. `fluent-primitives` wraps this as `VideoSurface`.

### Current Support Matrix

| Platform/backend | Status | Notes |
|------------------|--------|-------|
| Linux / wgpu | X11 and Wayland software rendering | The media gradient remained visible after an X11 resize. Hardware Vulkan remains unverified. |
| Windows / DirectX 11 | Radeon RX 7800 XT | Native HLSL build, video display, resize and restore passed. |
| GPUI test platform | Recorder | Tests verify texture lifecycle calls without measuring GPU memory. |

### Validation Example

Run `cargo run --locked -p gallery -- --page media`. Confirm that the gradient
and terminal text are visible, then resize and restore the window. See the
[Linux](linux-runtime-validation.md) and [Windows](windows-runtime-validation.md)
records for the tested environments.

### Remaining VideoFrame Work

1. Run the media gallery on Linux with a hardware Vulkan adapter.
2. Validate invalid frame sizes and stale ids under runtime renderer conditions.
3. Validate alpha/opacity behaviour against normal image/sprite compositing.
4. Validate repeated allocate/upload/free/reallocate cycles for GPU resource leaks.
5. Validate device-loss recreation on Windows after real device reset conditions.

---

## Backdrop Blur Backend Support

The standalone GPUI migration removed the local backdrop-blur and element-scale
patches. The old blur placeholder binding and its invalidation path no longer
exist. The current resize smoke test covers ordinary quads and video.

## Vendor Maintenance

Outstanding maintenance tasks:

1. Keep the vendored tree and `vendor/zed/PATCHES.md` in step: each local patch is listed with its files.
2. Keep `vendor/zed/UPSTREAM.md` in sync with the script output when the vendored Zed rev changes.
3. Decide whether each local patch should be upstreamed, kept local, or removed after a future GPUI release.
4. Re-run workspace and targeted GPUI checks before publishing FluentGUI crates that rely on fork behaviour.
