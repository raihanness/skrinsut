# Using Skrinsut

## First capture

1. Open **Skrinsut.exe**. Drag across the frozen desktop, or press **Ctrl+A** for the entire desktop.
2. Drag the selection to move it. Drag an edge or corner to resize. The badge shows the output size in pixels.
3. Choose a tool and draw. For text, click inside the selection, type, then press **Enter**. Hover over toolbar buttons for shortcuts.
4. Press **Ctrl+C** to copy or **Ctrl+S** to choose a filename and image format. **Esc** exits the current edit or capture. Right-click away from Upload to cancel immediately.

Skrinsut stays in the notification area after a capture. Look for the white **S** between two capture corners, sometimes under the taskbar's hidden icons arrow. Left-click for another capture. Right-click to open **Settings** or exit. **General → Start Skrinsut at sign-in** is off by default. Launch with `--tray` for a quiet start.

## Precise and timed captures

- **Exact size** — Click the pencil on the size badge or press **F2**. Type a width, press **Tab** or **X**, then type the height. **Enter** applies the change and **Esc** cancels it. The crop moves inward if necessary to fit the desktop. This changes the selected area without scaling the image.
- **Repeat last region** — Press **Ctrl+Print Screen** or choose **Repeat last region** in the tray. Skrinsut takes a fresh screenshot and opens the same region for review, even with quick capture enabled. Annotations and redactions start empty. Skrinsut remembers the coordinates for the session after you copy, save, pin or start uploading a region. It can also use a saved selection if enabled. Without a matching region, drag a new one.
- **Delayed capture** — Right-click the tray icon, choose **Delayed capture** and pick 3, 5 or 10 seconds. Open the menu or tooltip you want before the screen freezes. To stop the timer, choose **Cancel delayed capture** in the tray or start another capture.

## Annotating a capture

The toolbar groups **Shapes** (rectangle, ellipse and line) and **Privacy** (redact, blur and pixelate). Click the arrow beside either icon to see tool names and shortcuts. The color menu includes stroke width.

![The Shapes menu with its keyboard shortcuts](shapes.png)

Press **N** and click to number each step. Drag before releasing to adjust a marker's position. Use the wheel to size the next one. Undo removes the last step and reuses its number. Press **E** and drag to draw an ellipse, or hold **Shift** for a circle.

**Ctrl+Shift+S** saves the selection in your configured folder and copies it to the clipboard. If the clipboard is busy, the file is already saved. Press **Ctrl+C** to retry copying.

## Edit a mark

Press **V** and click directly on the stroke, text or masked region. A blue outline shows the selected mark. Drag it or nudge with the arrow keys. Hold **Shift** for ten-pixel steps. Drag a corner to resize a shape or stroke. Use the wheel to change stroke width, marker size or text size. The palette changes the selected mark’s color.

**Enter** reopens selected text for editing. **Delete** removes a mark. **Esc** deselects it. **Ctrl+Z** and **Ctrl+Y** also work on moves, resizes and deletions. Hold **Space** while dragging to move the crop instead. Review privacy masks after any edit.

## Quick capture

In **Settings → Capture**, choose what happens after you drag a new region. **Edit first** is the default. **Copy immediately** sends it to your clipboard. **Save immediately** writes a file without a dialog. Hold **Ctrl** as you release to edit a single capture first. Moving or resizing the crop keeps the editor open.

![Quick capture and pointer preferences](settings-capture.png)

You can include the pointer, restore your last selection when the desktop bounds match, or remember your drawing tool, colors and stroke width. With the Move tool active, double-click inside the selection to copy.

**Settings → Output** controls the save folder, timestamp format and image format. Quick saves go to `Pictures\Skrinsut` by default. If the name is taken, Skrinsut adds a number. PNG and WebP are lossless. JPEG quality ranges from 70% to 100%. Uploads and recovery copies use PNG.

![Folder, format and filename preferences](settings-output.png)

## Change the global shortcuts

Right-click the tray icon and choose **Settings → Hotkeys**. Click the shortcut beside the action you want to change. Press a key like **F8** or a combination like **Ctrl+Shift+K**, then click **Save** or press **Enter**. Click **OK** in Settings to apply it. Press **Esc** to cancel. To go back, click **Use default** and save.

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

Press **C** in the picker to hold a reference color. Move over another pixel to compare the contrast ratio and WCAG AA or AAA level for normal text. Press **C** again to clear. **F** toggles a saved favorite. Copy favorites from the tray. The limit is 12 per profile.

Open the color menu on the toolbar to export the current crop’s suggested palette with **Copy CSS** or **Copy JSON**.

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

## Upload to a server

Right-click the tray icon and open **Settings → Cloud**. Click **Import file** for a `.skrinsut` file from a trusted gallery owner or choose **Add server** and enter the server address and upload key. The name is optional. Click **Save** and then **OK** to select the new server for future uploads.

![A server profile with a masked upload key](server.png)

![Cloud settings for switching servers and setting link expiry](settings-cloud.png)

- Select an **Upload server** and click **OK** to switch. **Open gallery** in the tray visits that server in your browser. Gallery management requires the owner key.
- **Link expiry** applies to new uploads on that profile. Choose an hour, a day, a week, 30 days or indefinitely.
- **Edit** and **Remove** apply to the selected profile on this PC. Removing the active server leaves uploads off until you select another. This keeps your existing uploads and server keys intact.

Hover over Upload to check the destination. Right-click it to choose a server for this upload only. **Ask for a password before each upload** applies to every server and requires Skrinsut Cloud 0.6 or later. Canceling the prompt returns you to the editor.

Press **Ctrl+D** with an area selected. The upload window shows the destination, then the URL and whether it was copied. **Copy link** copies it again and **Open** visits the shared image. By default, the window closes after five seconds away from the pointer. Closing it during upload leaves the transfer running. Enable thumbnails in **Settings → General** if you want to see a preview on success.

![An upload error with Retry and Save locally](failed.png)

If the request times out, check the gallery first to avoid a duplicate. **Retry** uses the original destination, key and expiry even if you switched servers. **Save locally** writes the edited PNG. Closing the error window discards the pending copy.

Under **Settings → General**, turn off automatic link copying to keep your clipboard intact. You can still use **Copy last share link** in the tray. Uncheck **Close the upload window after 5 seconds** to keep the result visible. Turn off **Show upload notifications** to hide the window altogether. Skrinsut still offers to save the PNG if an upload fails.

The tray keeps up to ten successful upload URLs in memory under **Copy recent link**. Pick one to copy it. **Clear history**, changing the active server and quitting Skrinsut clear the list. Clearing a link here leaves the uploaded image on the server.

## Capture shortcuts

| Keys | Action |
| --- | --- |
| Print Screen (default) | Start a region capture |
| Ctrl + Print Screen | Repeat the last region in the editor |
| Shift + Print Screen | Select the whole virtual desktop |
| Alt + Print Screen | Select the foreground window's bounds on the frozen desktop |
| W | Before drawing, hover over a visible window and click to snap to its bounds. Press W again to return to manual selection. |
| Ctrl+A | Select all displays while capturing |
| V or Space + drag | Move the crop over the frozen image |
| Arrow keys, Shift + arrow keys | Nudge the crop by 1 or 10 pixels |
| F2 | Edit selection dimensions in pixels |
| P, L, A, R | Pen, line, arrow, rectangle |
| E, N | Ellipse, numbered marker |
| H, T | Highlighter, text |
| Shift + drag | Constrain lines and arrows, draw a square or straighten a stroke |
| Mouse wheel or [ and ] | Change stroke width or text size before drawing |
| Shift+Enter | New line while typing |
| Ctrl+Z, Ctrl+Y | Undo, redo |
| Tab | Hide or show the toolbar and selection guides |
| Enter | Finish typing, or copy the selection when finished |
| Ctrl+C, Ctrl+S | Copy image, save a file |
| Ctrl+Shift+S | Copy and quick save |
| Ctrl+D | Upload the selection to [your own server](../cloud/README.md) and copy the link |

If another app has taken your saved shortcut at startup, Skrinsut tries Print Screen, Ctrl+Shift+F12, Ctrl+Alt+S and Ctrl+Shift+4. The tray menu shows the active shortcut.

## Local data and limits

- The desktop image lives in memory during capture. Saving writes the selected image, and copying hands the image to the Windows clipboard. Uploading is explicit. The server stores uploaded images until they expire or you delete them.
- Annotations stay anchored to the desktop as you move or resize the crop. Dragging a fresh region outside the current selection starts a new edit.
- Active-window capture uses the visible screen pixels within the window rectangle. Other windows can obscure the contents. Protected content may be blank.
- Skrinsut saves shortcut and upload preferences under `HKCU\Software\Skrinsut`. Opting into startup adds a current-user Run entry. Disable it before moving or removing the executable.
- Profiles and upload keys are stored in plain text in `%LOCALAPPDATA%\Skrinsut\cloud.ini`. The previous single-server file loads as your first profile. Once you save a change, older versions cannot read the new format.
- For a separate portable profile, quit the tray app and run `Skrinsut.exe --portable` or put an empty `Skrinsut.portable` file beside it. `SkrinsutData` holds preferences, server credentials and the default `Captures` folder. Sign-in startup is unavailable in portable mode.
- This is an unsigned development build. Treat the server settings file as a private upload credential.
