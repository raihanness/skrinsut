# Using Skrinsut

## First capture

1. Open **Skrinsut.exe**. Drag across the frozen desktop, or press **Ctrl+A** for the entire desktop.
2. Drag the selection to move it. Drag an edge or corner to resize. The badge shows the output size in pixels.
3. Choose a tool and draw. For text, click inside the selection, type, then press **Enter**. Hover over toolbar buttons for shortcuts.
4. Press **Ctrl+C** to copy or **Ctrl+S** to choose a PNG filename. **Esc** exits the current edit or capture. Right-click anywhere on the overlay to cancel immediately.

Skrinsut stays in the notification area after a capture. Look for the white **S** between two capture corners, sometimes under the taskbar's hidden icons arrow. Left-click for another capture. Right-click to change your shortcut, start at sign-in or exit. Start at sign-in is off by default. Launch with `--tray` for a quiet start.

## Change the capture shortcut

Right-click the tray icon and choose **Change capture shortcut...**. Press a key like **F8** or a combination like **Ctrl+Shift+K**, then click **Save** or press **Enter**. Press **Esc** to cancel. To go back, click **Use Print Screen** and save.

![The shortcut recorder showing Ctrl, Shift and K before saving](shortcut.png)

This shortcut works across apps, so a letter by itself can interrupt typing. If Windows rejects the shortcut, your current one stays active. The other global shortcuts are independent.

## Color picker

Press **Ctrl+Alt+I** or choose **Pick a color** from the tray. During a capture press **I** or click the eyedropper. The picker reads full-brightness pixels, including the current edits. Move the mouse or use the arrow keys for one-pixel adjustments.

![Skrinsut color picker sampling a blue button](picker.png)

- **Tab** cycles through HEX, RGB, RGBA, HSL and HSV. Keys **1–5** choose a format directly. Screen pixels are already composited, so the RGBA alpha is always 1.
- **Click**, **Enter** or **Ctrl+C** copies the selected format. The standalone picker then closes. When editing, the sampled color also becomes your drawing color and the selection stays open. **Shift+click** applies the color without copying while editing.
- **Esc** returns to the capture or closes the standalone picker. **M** toggles a smaller magnifier with HEX while selecting or resizing.
- Open the round color button to see the drawing palette. **From selection** suggests up to six distinct colors sampled from the edited crop. Hover to see HEX, click to use a color or **Ctrl+click** to copy HEX.
- The tray menu offers the last six sampled colors as HEX. They stay in memory until you exit.

## Privacy tools

Press **B** to blur, **X** to pixelate or **D** for opaque black redaction. Drag a rectangle across the area you want to cover. Use **[** or **]** before drawing to change the strength of blur or pixelation. **Ctrl+Z** undoes an edit.

Use **solid redaction** for sensitive details. Blur and pixelation can leave information readable. Cover the full area with a little margin and check the result before sharing. Redactions take priority over other marks and are flattened into copied, saved and pinned images. The original capture remains in memory during editing so you can undo.

## Pin to screen

Press **Ctrl+P** or click the pin icon. The edited selection becomes an always-on-top window. You can have several pins open at once.

| Gesture | Action |
| --- | --- |
| Drag | Move the pin |
| Mouse wheel | Zoom the pin |
| Ctrl + wheel | Change opacity from 20% to 100% |
| 0 | Restore original size and full opacity |
| Right-click | Show copy, save, reset and close actions |
| Ctrl+C or Ctrl+S | Copy or save at the original resolution and opacity |
| Double-click or Esc | Close the pin |

Click a pin to focus it for keyboard controls. To dismiss all pins at once, right-click the tray icon and choose **Close all pins**. Pins are temporary and close when Skrinsut exits.

## Capture shortcuts

| Keys | Action |
| --- | --- |
| Print Screen (default) | Start a region capture |
| Shift + Print Screen | Select the whole virtual desktop |
| Alt + Print Screen | Select the foreground window's bounds on the frozen desktop |
| Ctrl+A | Select all displays while capturing |
| V or Space + drag | Move the crop over the frozen image |
| Arrow keys, Shift + arrow keys | Nudge the crop by 1 or 10 pixels |
| P, L, A, R | Pen, line, arrow, rectangle |
| H, T | Highlighter, text |
| Shift + drag | Constrain lines and arrows, draw a square or straighten a stroke |
| [ and ] | Change stroke width or text size before drawing |
| Shift+Enter | New line while typing |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Tab | Hide or show the toolbar and selection guides |
| Enter | Finish typing, or copy the selection when finished |
| Ctrl+C, Ctrl+S | Copy image, save PNG |
| Ctrl+D | Upload the selection to [your own server](../cloud/README.md) and copy the link |

If another app has taken your saved shortcut at startup, Skrinsut tries Print Screen, Ctrl+Shift+F12, Ctrl+Alt+S and Ctrl+Shift+4. The tray menu shows the active shortcut.

## Local data and limits

- The desktop image lives in memory during capture. Saving writes the selected PNG, and copying hands the image to the Windows clipboard. Uploading is explicit. The server stores uploaded images until they expire or you delete them.
- Annotations stay anchored to the desktop as you move or resize the crop. Dragging a fresh region outside the current selection starts a new edit.
- Active-window capture uses the visible screen pixels within the window rectangle. Other windows can obscure the contents. Protected content may be blank.
- The tray menu saves explicit shortcut changes under `HKCU\Software\Skrinsut`. Opting into startup adds a current-user Run entry. Disable it before moving or removing the executable.
- This is an unsigned development build. Treat the server settings file as a private upload credential.
