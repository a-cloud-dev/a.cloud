# Editor workspace UI

Use one suite editor shell for a document, grid, presentation, PDF or canvas editor.
A plugin supplies the editor-specific commands, stage, inspector and file actions;
it does not define a parallel app shell, theme or set of controls.

- Use the suite `TopBar` and `BarEnd` for Back, file identity, status and actions.
  File operations and permissions belong to the owning editor screen.
- Use `EditorWorkspace` and `EditorWorkArea` for the toolbar/stage/status stack
  and optional leading/trailing panels. The stage must be shrinkable on both
  axes. Panels may scroll internally and become sheets when space is limited.
- Use `EditorToolBar` and `EditorStatusBar` for shared height, gutters, surfaces
  and accessible landmark names. Compose native Buttons, ToolbarButtons and
  SegmentedControls; an editor supplies the contents, order and enabled state.
- Use `LayersTree` and `PropertyPanel` for canvas editors rather than duplicating
  layer row, indentation and inspector field layout. Canvas gestures can use
  `CanvasViewport`; paginated Office uses `PageViewport` through the same shell.
- Keep the render/command adapter independent from layout. A WASM worker does
  not import React or pick UI colors. Layout does not read Drive internals or
  persistence protocol messages. Typed actions and snapshots provide the seam.

## Visual acceptance

Compare one new editor with an existing Office editor at the same viewport and
theme. Check common toolbar and status height, left/right insets, every field
inside its pane, and remaining stage width while the panes are resized. At
phone width, open each sheet, close with the keyboard, return focus to the
trigger, and ensure the stage never causes page-level horizontal overflow.
Try the actual file and a real supported edit in the browser: screenshots of
an empty shell are not a substitute for testing the editor.
