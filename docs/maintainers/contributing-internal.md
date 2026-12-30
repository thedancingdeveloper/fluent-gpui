# Maintainer workflow (internal)

This is the maintainers' manual for the fork, for people and agent sessions.
The public contributor guide is [CONTRIBUTING.md](../../CONTRIBUTING.md).
It says how changes land, how the vendored Zed code is kept, how the monthly
upstream pull runs, which checks a land must pass, and how releases are cut.
For using fluent-gpui from an app, see [README.md](../../README.md). For how a
worker session completes one work item, see `AGENTS.md`.

Supported platforms are **Windows and Linux**. macOS is out of scope (§9).

> **Status (3.x re-fork).** Some of what this document describes is not
> built yet. Each such item is marked **Not yet built**, with the work item
> that adds it. Until then, follow the rule by hand.

---

## 1. How changes land (graft)

This repository lands through graft, under the workspace rules
`graft-only.md` and `delivery-process.md` ("Landing"). Nothing in this
repository is exempt from graft. Endpoint, line, mirror and token scopes are
in [graft.md](graft.md).

### Workers

1. `g clone fluent-gpui <dir> --line backlog-1`, then `g sync`.
2. Make one small change, in one area, for one work item.
3. Run the land checks for the crates you touched (§5).
4. `g commit -m "<message>" --meta agent.work_item=WI-<n>`, `g sync`
   (exit 3 means conflicts: resolve, re-check, commit), and `g stack squash`
   if you made more than one draft.
5. `g land`. Exit 4 (contended): run it again. Exit 7 (unavailable): retry
   up to three times, then report blocked. Exit 6 (not authorised): stop and
   report blocked.
6. Post a hand-off comment on the work item and stop.

Workers do not create git branches, push, open pull requests or poll CI.

### Oversight

- All landed work on `backlog-1` goes into **one** batch PR:
  `graft-mirror pr-batch backlog-1 --base main`. One open batch at a time.
- Cut a batch when at least 6 lands are waiting, or 60 minutes after the
  previous batch merged, whichever comes first. A merge alone is not a
  trigger.
- A batch is sealed once auto-merge is on; later lands wait for the next
  batch.
- Review the batch as a whole (§10). Blockers go back to the worker: close
  the batch, the worker fixes and lands, and the fix rides the next batch.
- Merge with `land-pr --method rebase`, so each land is one commit on
  `main`, with its `Graft-Session` trailer.
- A release blocker or production fix may go in a batch of its own; say so
  in the PR body.

---

## 2. Layering rules

- Only `fluent-*` crates and the vendored tree (`vendor/zed`) may depend on
  `gpui`. Examples and tests use `fluent-*` too, as apps do. `fluent-core`
  re-exports what they need.
- **Enforced in CI** by the `layering` job: `scripts/check-layering.py`
  (manifests via `cargo metadata`, plus `gpui::` / `gpui_*::` paths in any
  `.rs` file) and `deny.toml` `[bans]` (`gpui` with `wrappers`). The six
  examples are a recorded baseline that may shrink, never grow; they still
  import `gpui` until the `fluent-core` re-export lands.
- Vendored code changes only through the patch process (§3).

---

## 3. Vendored upstream

### Layout

| Item | What it is |
|---|---|
| `vendor/zed/crates/*` | GPUI and its dependencies filtered from [zed-industries/gpui](https://github.com/zed-industries/gpui). |
| graft line `zed-vendor` | Pristine copy of that closure. Only the vendor script's output lands on it. |
| line `backlog-1` / `main` | `zed-vendor` merged in (`g line merge zed-vendor --into backlog-1`), plus the patch series and the `fluent-*` crates. |
| `vendor/zed/UPSTREAM.md` | Zed commit, date and crate list of the current snapshot. |
| `vendor/zed/PATCHES.md` | Every local patch: name, Cargo feature, upstream files it touches, upstream PR if any. |

The vendor script is `scripts/vendor-zed.py <rev> --gpui <gpui-checkout>`
(`--dry-run` lists the closure). It vendors Windows and Linux only: the
`gpui_macos`, `gpui_apple` and `gpui_web` crates are left out.
The first snapshot is in `vendor/zed` (its zed commit is in `vendor/zed/UPSTREAM.md`),
and the `zed-vendor` line was created from it (WI-1347). The old GPUI copy in
`crates/gpui` is gone. Don't hand-copy Zed code
into the repository.

`zed-vendor` is a graft line, not a git branch, and not a work line: it
is written only by the vendor script, during an upstream pull, and is never
edited by hand.

### Patches

- A patch is an additive module behind a Cargo feature where possible
  (`video-surface`, `backdrop-blur`, `svg-font-warmup` if upstream has not
  fixed it). Where a hook into a hot path (`scene.rs`, renderers, shaders)
  can't be avoided, it is one commented call site.
- Accessibility completions (disabled state, scroll clipping in the tree,
  live regions, OS text scale and reduced motion) are part of the base, not
  a feature.
- Not in the patch set: a general custom-shader API, a web platform,
  anything Metal-only.
- No patch budget (operator, 2026-11-01): any number of upstream files may
  be patched, but every patched file is listed in `PATCHES.md`.
- No hand edits under `vendor/zed` outside the files `PATCHES.md` lists.
  `g diff` of `vendor/zed` between the `zed-vendor` tip and `backlog-1` must touch only those files.
  Reviewers run it on any batch that touches `vendor/zed` (it becomes a CI
  check with WI-1441 / WI-2725).
- A new patch: add the module and feature, its example and test, and its
  `PATCHES.md` line, in the same land.

---

## 4. Monthly upstream pull

Create a dedicated backlog item named `Upstream pull YYYY-MM`. Record the
owner, previous SHA, proposed SHA, commit count, elapsed time, conflicts,
resolutions and validation evidence. Keep the pull separate from features.

Start with the source and commit in `vendor/zed/UPSTREAM.md`. Run
`python3 scripts/vendor-zed.py <rev> --gpui <gpui-checkout> --dry-run`
and compare the closure. Generate both pristine snapshots with distinct
empty `--out` directories outside the working copy. Preserve the working
line's patch list and compare its changes with the old pristine snapshot.

1. **Refresh `zed-vendor`** at a new `zed-industries/gpui` main commit with
   `scripts/vendor-zed.py <rev> --gpui <gpui-checkout>`. Record the commit, date and crate list in
   `vendor/zed/UPSTREAM.md`.
2. **Merge `zed-vendor` into `backlog-1`** (`g line merge zed-vendor --into backlog-1`) **and re-apply the patch series**, patch
   by patch. A patch that no longer applies cleanly is rewritten, never
   force-merged. Update `PATCHES.md`.
3. **Build on Windows and Linux.** Compare the passing and ignored tests
   before and after the update. Run the workspace gates in §5. Launch
   `cargo run --locked -p gallery -- --page media` on DirectX, X11 and
   Wayland. Check the gradient and terminal text before and after resizing.
   Record the adapter, backend and screenshots. Cross-compilation alone
   cannot test the Windows shaders.
4. **Licences.** `cargo deny check licenses bans` (the CI `deny` job) with the
   `deny.toml` allow-list (Apache-2.0, MIT, BSD, ISC, Zlib, Unicode and other
   permissive licences) and **no GPL, LGPL or AGPL exception**. MPL-2.0 is not
   allowed globally; per-crate exceptions cover only `cbindgen`, `dwrote` and
   `option-ext`, which the gpui tree forces; the operator accepted these on
   2026-10-31. Then bump
   `[package.metadata.estate-gpui] zed-rev` in every `crates/fluent-*/Cargo.toml`
   to the new commit; the CI `zed-rev` job (`scripts/check-zed-rev.sh`) fails
   if it differs from `vendor/zed/UPSTREAM.md`. Spot-check
   `cargo tree -e normal` for any licence outside the list. A contaminated
   pull fails; it is not recorded as debt. Record the Zed commit and the
   result in `CHANGELOG.md`.
5. **API change notes**: public renames, trait changes, dependency bumps
   (Taffy and similar), in `CHANGELOG.md`.
6. **Accessibility smoke test.** Compare the gallery's AccessKit roles
   and names with the previous tag. Record differences on the pull item.
7. **Delivery.** Record the merged batch PR and CI results. Follow §7 for
   approved releases and notify consuming projects of API changes.
   A rehearsal stops before tagging.

Between pulls, an upstream bug fix may be cherry-picked as its own patch
release. Two missed pulls in a row, or a pull that takes more than two
weeks, trigger the operator's review of the whole plan.

The pull lands through graft like any change (§1), in a batch of its own.

The December 2026 rehearsal compared `293585266351` with `d5a7fa7a2247`
(365 commits, 15 crates). The Windows event handler moved to
`window/events.rs`. Match renamed files before replaying the patches.
The generated snapshot alone excludes local video and accessibility changes.

---

## 5. Checks a land must pass

| Check | Command |
|---|---|
| Format | `cargo fmt --all --check` |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| Tests | `cargo test --workspace` |
| Licences and advisories | `cargo deny check licenses bans` (CI job `deny`) |
| Layering | `python3 scripts/check-layering.py` (CI job `layering`); `scripts/check-zed-rev.sh` (CI job `zed-rev`) |
| Visuals | screenshot baselines (`scripts/screenshots.sh`) for any change to `fluent-*` rendering |

Where they run:

- **Workers** run the subset for the crates they touched
  (`-p <crate>` instead of `--workspace`), with `CARGO_BUILD_JOBS` capped on
  shared hosts.
- **CI** checks Windows GNU targets with Clippy on Linux and runs Linux
  tests on pull requests. Merge groups, main and manual runs also run native
  Windows tests. The required `ci` summary includes `test`, `windows-cross`,
  `examples-and-docs`, `layering`, `deny` and `zed-rev`.
- **Merge queue only:** the `Screenshots (Xvfb)` workflow
  (`.github/workflows/screenshots.yml`) runs on `merge_group` and
  `workflow_dispatch`, never on pull requests. It is not required and `ci`
  does not need it (see below).
- **GPU runtime validation** (WI-1438, WI-1439) is manual, on the approved
  hosts (desktop-tlk1gff for DirectX 11), and recorded on the work item.

### Headless screenshots in the merge queue (WI-3263)

`.github/workflows/screenshots.yml` installs the `test` job's GUI libraries
plus `xvfb`, `imagemagick` and `mesa-vulkan-drivers` (lavapipe), runs the
in-process `gallery` and `screenshots` tests, then
`scripts/screenshots-xvfb.sh`: one Xvfb server, the `screenshots` binary per
component and theme (names read from `ALL_COMPONENTS` in
`scripts/screenshots.sh`), a 1000x600 grab of the window. The PNGs are uploaded
as the `screenshots-xvfb` artifact (14 days), so baselines can be regenerated
without a GPU host.

- Runs on `merge_group` and `workflow_dispatch` only; not on pull requests, not
  a required check, and not in the `ci` aggregator's `needs`.
- **Non-blocking until proven stable:** the job is `continue-on-error: true`.
  If the software Vulkan driver cannot start, the "Check for a software Vulkan
  adapter" step fails with a warning and the merge queue is unaffected. Fix or
  quarantine it the same day; drop `continue-on-error` after a sustained green
  run.
- By hand: `cargo build -p screenshots -p gallery && scripts/screenshots-xvfb.sh --out DIR`
  (`--only NAME` for one component without the gallery, `--dark`, `--light`,
  `--no-focus`, `--no-gallery`). Needs `xvfb`, `xdotool`, `imagemagick` and a
  Vulkan driver.
- **Artifact layout** (WI-4838): `dark/` and `light/` (resting, 1000x600),
  `focus/dark/` and `focus/light/` (same component after a real Tab key),
  `gallery/<page>-<theme>.png` (whole gallery at 1280x800, one per SettingsNav
  page, plus `hero-dark.png` / `hero-light.png` for the default page), and
  `report.txt`.
- **Focus captures.** After the first-frame sentinel the script focuses the
  window itself (`xdotool windowfocus`; Xvfb has no window manager, so nothing
  else would) and checks `getwindowfocus`, then sends `xdotool key Tab` and
  captures. If focus cannot be established the component is reported as
  `n/a (window focus not established ...)` rather than capturing an unfocused
  frame. Components with a Tab stop are listed in the `STOPS` table in the
  script (value = Tab presses captured; later stops are `<component>-2.png`).
- **Ring-visible report.** `compare -metric AE -fuzz 5%` between the resting and
  focus capture; fewer than 30 differing pixels (`RING_NONE_MAX`) is
  `NOT visible`, anything else `visible` (a ring on a small control such as the
  checkbox changes only 100-140 px). Components whose harness instance has
  nothing focusable (chip, card, title-bar) say `n/a (no tab stop: reason)`.
  The comparison lives in `scripts/focus-ring-lib.sh`, tested by
  `scripts/test-focus-ring.sh`. One `focus ring:` line per component and
  theme goes to `report.txt` and, as a table, to `$GITHUB_STEP_SUMMARY`. A
  missing ring is reported, never a failure. This is the Linux counterpart of
  the Windows finding in WI-4836: a ring here with real key events points at
  Windows input/focus, none points at the library.
- **Gallery options** used by the script (defaults unchanged): `--page <id>`
  or `GALLERY_PAGE`, `--theme dark|light`, `--size WxH`, `--ready-file <path>`;
  `gallery --list-pages` prints the page ids.
- **Run it and fetch the result:** Actions > "Screenshots (Xvfb)" > Run
  workflow (or `gh workflow run screenshots.yml`), then
  `gh run download <id> -n screenshots-xvfb`.
- **README refresh:** `scripts/refresh-readme-screenshots.sh <run-id>` downloads the artifact and copies
  `dark/`, `light/`, `gallery/` and the README's focus images into `screenshots/` and `docs/images/`.
- Output is not compared with the checked-in `screenshots/` baselines:
  Xvfb/lavapipe rendering differs from the GNOME/GPU captures.

### Headless screenshots on Linux (spike, WI-2913)

Answer: probably yes, but not yet proven here. Verified by reading, not by a run.

- `VisualTestContext` and `VisualTestPlatform` are not the path. The platform
  file says "macOS-only for now" and wraps a real window platform, so it needs a
  display.
- The path that exists is `HeadlessAppContext` plus
  `gpui_platform::current_headless_renderer()`, which returns
  `gpui_wgpu::WgpuHeadlessRenderer` on Linux and Windows. It renders to an
  offscreen texture and reads it back (`window.render_to_image()`,
  `HeadlessAppContext::capture_screenshot`). No window, compositor or X/Wayland
  is involved. Needs `gpui` and `gpui_platform` with `test-support`
  (`fluent-test-utils` already enables the gpui one).
- It picks any wgpu adapter, software ones included, and needs RGBA8 or BGRA8
  render + copy-src support. So CI needs a software Vulkan driver
  (`mesa-vulkan-drivers`, lavapipe) on the runner.
- The vendored crates are excluded from the workspace, so
  `cargo test -p gpui_wgpu` cannot run their `headless_renderer_*` tests.
  A fluent-side test is the way to exercise it.
- The dev host used for the spike has no Vulkan ICD and no `/dev/dri`, so no
  pixels were captured.

Follow-ups: (1) a `fluent-test-utils` helper that builds a `HeadlessAppContext`
with `CosmicTextSystem` and the headless renderer, with a smoke test that
renders a quad; (2) install lavapipe in the CI Linux job and run (1);
(3) only if (1) and (2) pass, move baselines off `scripts/screenshots.sh`.
Until then screenshots stay display-only.

### Toolchain

The Rust toolchain is pinned in `rust-toolchain.toml` (channel, plus
`rustfmt` and `clippy`). Everyone and CI use that version. Changing it is a
land of its own, which bumps the file and fixes any new lints in the same
change; it is not mixed with feature work.

---

## 6. Accessibility gate

Every control has:

- a role, a name and its actions in the AccessKit tree;
- visible focus;
- a keyboard path for every action;
- status changes announced (live regions).

Before a release tag, the gallery passes an NVDA run on Windows and an Orca
run on Linux. Findings are recorded on the release work item.

---

## 7. Versioning and releases

- Releases are git tags on `main` of the form
  `v<major>.<minor>.<patch>+zed.<short-sha>` (first: `v3.0.0+zed.<sha>`,
  WI-2727), where `<short-sha>` is the Zed commit in `UPSTREAM.md`.
- **Git tags only.** Nothing is published to crates.io.
- Each `fluent-*` crate records the Zed commit in
  `[package.metadata.estate-gpui] zed-rev = "<sha>"`.
- No version bumps in feature lands. Versions and `zed-rev` move in the
  release land.
- `CHANGELOG.md`: one line per land under `## Unreleased`, so lands in the
  same batch don't conflict. The release land turns `Unreleased` into the
  version heading.
- The release land carries `CHANGELOG.md`, the version bumps and the
  accessibility findings; after it merges, the tag is cut on that commit.
  The release build is dry-run before a tag is first cut.

---

## 8. Upstream etiquette and attribution

- Bug fixes may be offered to Zed under its CLA by a human author who
  understands the change, with LLM assistance disclosed.
- Renderer features (video surfaces, backdrop blur) are not offered. Zed
  closed its custom-shader PR as out of scope.
- Keep Zed's `LICENSE-APACHE` and NOTICE in `vendor/zed` and in every
  release artefact (Apache-2.0 §4).

---

## 9. Platform scope

- **Supported:** Windows (DirectX 11, UI Automation) and Linux (wgpu, X11
  and Wayland, AT-SPI).
- **Out of scope:** macOS: no validation, no artefacts, no Metal-only work.
  A best-effort, non-blocking `cargo check` for macOS may run. Web and wasm
  are out of scope too.

---

## 10. Review and who decides

Batch review (by oversight):

- **Opus** if any land touches `vendor/zed`, licences or `deny.toml`, CI
  workflows, or security.
- **Sonnet, low effort** otherwise.
- Formatting-only and docs-only batches skip review.

Needs the **operator**:

- changing the pull cadence;
- changing platform scope;
- any licence exception (there are none, and the default answer is no);
- distribution changes (for example publishing to crates.io).

**Oversight** decides everything else: batch timing, review routing,
worker assignment, cherry-picks between pulls.
