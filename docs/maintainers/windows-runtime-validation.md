# Windows runtime validation (WI-1439, WI-3178)

Host: `desktop-tlk1gff` (Windows, GPU, console session 1). Build: `main` 2b77306,
`cargo build --workspace --all-targets` passed. Each example was launched in the
interactive session through a one-off scheduled task (`/IT /RU`), then the task
was deleted. Nothing persistent was left behind.

| Example | Launches in session 1 | Alive after 10 s | Window title | Pixel check |
|---|---|---|---|---|
| hello_world | yes | yes | Hello FluentGUI | inconclusive |
| demo_app | yes | yes | FluentGUI Demo - Project Tracker | inconclusive |
| gallery | yes | yes | FluentGUI Gallery | inconclusive |
| video_frame (`vendor/zed/crates/gpui`) | yes | yes | (none) | inconclusive |

Over plain SSH the same binaries panic with `cannot open windows while headless`
(expected: no desktop in the SSH session).

## WI-3178 follow-up (2026-11-06)

The follow-up used the existing release binaries on `desktop-tlk1gff` in the
active RDP session (`query user`: `sprooty`, session 1, `Active`). No source or
system-setting changes were made, and no temporary scheduled task was left
behind.

| Check | Result | Evidence or limitation |
|---|---|---|
| `demo_app` minimise, restore, maximise | PASS | Existing interactive-session captures show the window absent, restored, and screen-filling while remaining non-blank. |
| `demo_app` move/resize | PASS | `SetWindowPos(120,120,900,650)` capture shows the moved and resized non-blank window. |
| `gallery` minimise, restore, maximise | PASS | Existing interactive-session captures show all three states and a valid custom title bar. |
| `gallery` move/resize | PASS | `SetWindowPos(120,120,900,650)` capture shows the moved and resized non-blank window. |
| Native title-bar controls after transforms | PASS | Restored and moved captures retain the custom title bar and window controls. |
| Pointer drag and Windows snap gesture | UNVERIFIED | The available automation used Win32 positioning, not a synthetic pointer gesture; no snap result is claimed. |
| Backdrop-blur unsupported-backend fallback | NOT RUN | The repository exposes no Windows environment variable, runtime flag, or test switch that disables backdrop blur. The source-level fallback remains documented below. |
| DirectX device-loss recreation | NOT RUN | The renderer contains recovery code, but the example has no fault-injection hook and no device reset was provoked. |
| Temporary task cleanup | PASS | Any prior follow-up task was removed; `schtasks` showed no `WI3178Chrome` task remaining. |

The host reported `AMD Radeon RX 7800 XT` with driver `32.0.32015.7029` and
status `OK`. The evidence confirms window-state handling only; it does not
substitute for pointer/snap interaction, unsupported-backend blur testing, or
device-loss injection.

## Not verified
- Screenshots: every capture (full screen `CopyFromScreen`, window-rect crop and
  `PrintWindow`) came back uniformly white, even with a correct window rect.
  The RDP console or DirectX flip-model presentation is likely not capturable
  this way, so rendered output is unconfirmed.
- Window chrome (move/resize/zoom/minimise), VideoFrame items 2 and 7, and the
  backdrop-blur fallback need a human at the console or a capture path that
  reads the swap chain (for example DXGI Desktop Duplication).

## Note
`cargo run -p gpui --example video_frame` does not resolve from the workspace
root; the example lives in `vendor/zed/crates/gpui` and builds from there.

## GPUI d5a7fa7a2247

On 2026-12-30 the WI-6800 candidate based on backlog-1 c1d34634dde62
ran on Windows with a Radeon RX 7800 XT and Rust 1.100.0 MSVC.
The locked gallery build used the Windows SDK 10.0.26100.0 FXC compiler
without precompiled shader overrides. All 18 shader entry points also
compiled with /O3. FXC warned about negative inputs to pow in the two
unchanged color conversion helpers.

The interactive console ran `gallery.exe --page media --size 1150x850`.
The video gradient and terminal text were visible in window captures at
1164×857, maximized at 3456×1408 and resized to 950×720. After minimize and
restore the PNG matched the original byte for byte. The temporary task was
removed. This exercises Fit-mode frame upload and paint. The recorder test
`gpu_backend_allocs_reallocs_and_frees` covers texture lifetime separately.
The run did not measure native GPU deallocation or force device loss.

`cargo test --locked --workspace --no-fail-fast` passed 585 tests with 7 ignored.
The passing test names matched the Linux run after normalizing paths and
documentation line numbers.

### Caption and recovery follow-up (2026-12-30)

The media gallery returned HTCLIENT (1) over the title strip before the
fix. With the Windows drag region enabled, WM_NCHITTEST at y=18 returned
HTCAPTION (2), HTMINBUTTON (8), HTMAXBUTTON (9) and HTCLOSE (20) from
left to right. The same sequence survived device recreation and resize.
Two WM_NCLBUTTONDBLCLK messages to the caption maximised and restored
the gallery, as checked by IsZoomed.

To repeat the caption check, run `cargo build --locked -p gallery` then
`./scripts/test-windows-caption.ps1` in an interactive Windows PowerShell
session with the default left-to-right layout. This checks native hit
regions and double-click handling. To verify the shell gestures separately
on a Snap-enabled Windows 11 desktop, hover over maximise until the layouts
appear, then drag the title strip to a screen edge and release. Confirm the
window occupies the previewed area and the media view still paints.
The automated run did not move the pointer or verify shell placement.

In a disposable D3D11 build, a one-shot marker set the gallery process's
`graphics.invalidate_devices` flag inside the device monitor after the
first capture. The normal recovery callback returned. The 1164×857
captures before and after recovery matched pixel for pixel except for
the top border row. Video and terminal text remained visible after resizing
to 950×720. This tests device recreation and repaint downstream of loss
detection. No physical GPU reset or driver removal was attempted. The
injection was removed before rebuilding and running the caption script.
