<!--
Sync Impact Report
==================
Version change: 1.0.0 → 1.0.1
Bump rationale: PATCH. Resolves an internal conflict between Principle I (temp files in
the OS temp directory) and Principle IV (atomic rename into place), which cannot both hold
when the destination is on a different volume. Clarifies where the single final-stage
staging file may live and how it is cleaned up. No principle was added, removed, or
redefined. Everything that complied with 1.0.0 still complies.

Modified principles:
  - I. Local-First Privacy & Security: the temporary-file rule now permits a hidden,
    owner-only staging file in the destination folder for the atomic final write, and
    requires leftover staging files to be cleaned up on exit and at the next launch.
  - IV. Never Destroy User Data: cross-reference to the Principle I staging-file rule.
Added sections: none
Removed sections: none

Prior report (1.0.0): initial ratification of principles I–VIII, Technology & Platform
Constraints, and Development Workflow & Quality Gates.

Dependent artifacts:
  - specs/001-image-conversion-mvp/plan.md: the Complexity Tracking row for "temp file in the
    destination folder" is now compliant and can be removed (analysis finding C1).
  - specs/001-image-conversion-mvp/tasks.md: still needs exit-time cleanup and a way for the
    startup sweep to find leftover files (analysis finding I1).
  - Templates: not modified. They read the constitution at runtime.

Deferred TODOs: none
-->

# Largsform Constitution

Largsform is a cross-platform desktop media converter (images, documents, audio, video)
built with Rust and Tauri, installable on macOS, Ubuntu, and Windows.

## Core Principles

### I. Local-First Privacy & Security

- All conversions MUST run entirely on the user's machine. User files and their contents
  MUST NOT be uploaded, transmitted, or sent to any remote service.
- The app MUST NOT collect telemetry, analytics, or crash reports unless the user
  explicitly opts in; any opt-in data MUST exclude file contents, file names, and paths.
- Input files MUST be treated as untrusted: format detection MUST use content
  (magic bytes), not just the file extension. Parsers MUST fail with an error rather
  than panic or crash on malformed input.
- Tauri capabilities and permissions MUST follow least privilege: the frontend gets only
  the filesystem scopes and commands it needs, with a strict Content Security Policy and
  no remote content loaded into the webview.
- Temporary files MUST be created in the OS temp directory with restrictive permissions
  and MUST be removed when a conversion finishes, fails, or is cancelled.
- **Exception: final-stage staging file.** To allow the atomic write required by
  Principle IV, the single file holding a conversion's finished output MAY be created in
  the destination folder instead. It MUST be hidden (a dot-prefixed name unique to the app),
  readable and writable only by the current user, and deleted if the conversion fails or is
  cancelled. Staging files left behind by a crash or forced quit MUST be deleted when the
  app exits normally and at the next launch. All other intermediate data MUST stay in the
  OS temp directory.

Rationale: People convert private photos, contracts, and recordings. Keeping everything
local is the core product promise and removes a whole class of security risks.

### II. Cross-Platform Parity

- Every user-facing feature MUST work on macOS, Ubuntu (current LTS), and Windows
  (10/11) before release. A conversion that cannot be supported on one platform MUST
  be clearly marked as unavailable there in the UI, not left to fail silently.
- Release artifacts MUST be produced for all three platforms: `.dmg` (macOS),
  `.deb`/AppImage (Ubuntu), and `.msi`/NSIS installer (Windows).
- Code MUST use platform-neutral path handling (`std::path`, no hard-coded separators)
  and MUST NOT assume case-sensitive or case-insensitive filesystems.
- Platform-specific code MUST be isolated behind `cfg` attributes or a small
  platform module, never scattered through conversion logic.

Rationale: Cross-platform installability is a stated product requirement. Parity gaps
found late are expensive to fix.

### III. Pluggable Converter Architecture

- Each conversion capability MUST be implemented as a converter behind a common Rust
  trait (input formats, output formats, options, convert-with-progress) and registered
  in a central registry. The UI MUST discover supported conversions from the registry,
  not from hard-coded lists.
- Conversion logic MUST live in a Rust library crate that is independent of Tauri, so
  it can be unit-tested and exercised without the GUI. Tauri commands are thin adapters.
- External tools (e.g., FFmpeg, LibreOffice, libheif) MUST be wrapped behind the same
  trait, with their availability checked at runtime and reported clearly to the user.

Rationale: The format matrix (HEIC→PNG, DOCX→PDF, MP4→MP3, MP4→frames, …) will keep
growing. A uniform interface keeps each new format cheap to add and isolated from others.

### IV. Never Destroy User Data

- Source files MUST NEVER be modified, moved, or deleted by a conversion.
- Output MUST be written to a temporary file and atomically renamed into place only on
  success; a failed or cancelled conversion MUST NOT leave partial output behind. The
  staging file follows the Principle I exception.
- Existing files MUST NOT be overwritten silently. The default is a non-colliding name
  (e.g., `photo (1).png`); overwriting requires an explicit user choice.
- Every failure MUST produce an actionable, human-readable error (what failed, which
  file, and what the user can do), with technical detail available but not leading.

Rationale: A converter that loses or corrupts a user's file destroys trust immediately.

### V. Pragmatic Testing

- Converter logic, format detection, option validation, and output-naming rules MUST
  have Rust unit tests.
- Each supported conversion pair MUST have at least one fixture-based integration test
  that converts a small sample file and validates the output (decodes, correct format,
  expected dimensions/duration/page count as applicable).
- Bug fixes MUST include a regression test when the bug is reproducible in a test.
- Test-first (TDD) is encouraged but NOT required. UI tests are required only for
  critical flows: selecting files, choosing a target format, converting, and
  handling errors.

Rationale: Tests focus on the conversion core, where regressions corrupt user data,
while avoiding heavy process overhead on a small project.

### VI. Performance & Responsiveness

- Conversions MUST run off the UI thread (async tasks or worker threads). The UI MUST
  stay responsive and MUST show progress for any operation expected to exceed 1 second.
- Every conversion MUST be cancellable, and cancellation MUST clean up per Principle IV.
- Large media MUST be processed by streaming or chunking where the underlying format
  allows; memory use MUST NOT scale with full file size for audio/video.
- Batch conversions MUST use bounded parallelism (default ≤ number of CPU cores).
- Budgets (measured on release builds, mid-range hardware):
  - Cold start to interactive window: < 2 s.
  - Idle memory footprint: < 150 MB.
  - Single image conversion (≤ 12 MP): < 1 s.
  - Installer size SHOULD stay < 100 MB per platform excluding optional bundled engines;
    any larger engine MUST be justified in the plan.

Rationale: Media conversion is CPU- and memory-heavy. Explicit budgets keep the app
feeling native rather than sluggish.

### VII. Accessibility (WCAG 2.1 AA)

- The webview UI MUST meet WCAG 2.1 Level AA: sufficient color contrast, visible focus
  indicators, semantic markup, and labeled controls.
- Every action MUST be operable by keyboard alone. Drag-and-drop MUST always have a
  keyboard- and screen-reader-accessible alternative (a native file picker).
- Progress, completion, and errors MUST be announced to assistive technology
  (e.g., ARIA live regions), not conveyed by color or animation alone.
- The UI MUST respect OS-level preferences for reduced motion and light/dark theme.

Rationale: A utility app should be usable by everyone. Accessibility built in from the
start costs far less than retrofitting it.

### VIII. Simplicity / YAGNI

- Build the smallest thing that delivers the requested conversion. No speculative
  formats, options, plugin systems beyond Principle III, or configuration surfaces.
- Prefer well-maintained pure-Rust crates over bundling external binaries. Add an
  external engine only when no adequate crate exists, and document why in the plan.
- New dependencies, abstractions, or services MUST be justified in the plan's
  Complexity Tracking section.

Rationale: Every dependency increases installer size, license obligations, and
cross-platform risk.

## Technology & Platform Constraints

- **Core**: Rust (stable toolchain, edition 2021 or newer). **Shell**: Tauri 2.x.
- **Frontend**: TypeScript in the Tauri webview. The UI framework is chosen in the first
  feature plan and then used consistently.
- **Targets**: macOS (Apple Silicon and Intel), Ubuntu LTS (x86_64), Windows 10/11
  (x86_64).
- **Third-party engines and licensing**: Any bundled or sidecar binary (FFmpeg,
  LibreOffice, etc.) MUST have its license reviewed for compatibility before adoption
  (e.g., LGPL vs. GPL builds and patent-encumbered codecs). Sidecars MUST be pinned to a
  specific version and verified by checksum during the build.
- **Offline operation**: The app MUST be fully functional with no network connection.
  Any network use (e.g., an update check) MUST be optional and disclosed to the user.
- **Updates and signing**: Release builds SHOULD be code-signed/notarized where the
  platform supports it. Auto-update, if added, MUST verify signatures.

## Development Workflow & Quality Gates

- **Spec-driven flow**: Features go through `/speckit-specify` → `/speckit-plan` →
  `/speckit-tasks` → `/speckit-implement`. Each plan MUST pass a Constitution Check
  against Principles I–VIII before design and again after design.
- **Required checks before merge**:
  - `cargo fmt --check` and `cargo clippy -- -D warnings` pass.
  - `cargo test` passes, including converter fixture tests (Principle V).
  - Frontend lint, type-check, and tests pass.
  - CI builds and tests on macOS, Ubuntu, and Windows (Principle II).
- **Commits**: Small, focused commits with descriptive messages. Conventional Commits
  (`feat:`, `fix:`, `docs:`, …) are preferred.
- **Releases**: Semantic versioning for the app. Every release includes installers for
  all three platforms and release notes listing newly supported conversions.

## Governance

- This constitution supersedes other project practices. Where guidance conflicts, the
  constitution wins until it is amended.
- **Amendments**: Proposed via `/speckit-constitution`, with a Sync Impact Report
  documenting what changed and why. Amendments take effect when committed to `main`.
- **Versioning policy** (for this document):
  - MAJOR: removing or redefining a principle in a backward-incompatible way.
  - MINOR: adding a principle or section, or materially expanding guidance.
  - PATCH: clarifications, wording, and typo fixes with no semantic change.
- **Compliance**: Every plan's Constitution Check and every review MUST verify adherence.
  Deviations MUST be recorded in the plan's Complexity Tracking section with a
  justification and the simpler alternative that was rejected.
- **Review cadence**: Revisit the constitution when a principle is repeatedly waived or
  when platform targets change.

**Version**: 1.0.1 | **Ratified**: 2026-12-03 | **Last Amended**: 2026-12-03
