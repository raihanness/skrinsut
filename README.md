# <img src="cloud/web/mark.svg" width="32" alt=""> Skrinsut

A small screenshot tool for Windows. Press **Print Screen**, drag over what you want, then press **Ctrl+C** to copy it or **Ctrl+S** to save it. Capture and editing work offline.

[Download for Windows x64](https://github.com/raihanness/skrinsut/releases) · [All shortcuts](docs/shortcuts.md) · [Host your own gallery](cloud/README.md)

![An edited capture with numbered markers, an ellipse and the compact toolbar](docs/preview.png)

## Getting started

Extract the Windows ZIP and run **Skrinsut.exe**. The app is a single executable with Geist built in. There's no installer, account or separate runtime to set up.

After your first capture, look for the **S** in the system tray. Click it to capture again. Right-click and choose **Settings** to change your preferences. If another app already uses Print Screen, the tray menu shows which shortcut is active.

![General settings for startup and uploads](docs/settings.png)

| Settings | What you can change |
| --- | --- |
| General | Start at sign-in, sounds, copy and save notifications, automatic link copying and upload previews |
| Capture | Quick copy or save, include the pointer, remember your selection or drawing tools, double-click to copy |
| Hotkeys | Change shortcuts for region, desktop, active window, color picker or repeat region |
| Output | Save folder, filename pattern, PNG, JPEG with adjustable quality or lossless WebP |
| Appearance | Dark, light or Windows theme, accent color, overlay darkness and toolbar animation |
| Cloud | Server profiles, link expiry and a password prompt before uploading |
| About | Compare your version with the latest GitHub release |

Click **OK** to apply changes across all tabs, or **Cancel** to discard them.

In **About**, click **Check for updates** to see the latest version next to yours. If a newer build is available, **View release** opens it on GitHub. Skrinsut only checks when you click and never downloads or installs an update automatically.

## Capture and edit

| What you want to do | How |
| --- | --- |
| Select an area | Press **Print Screen** and drag. Pull an edge to resize. |
| Repeat the last region | **Ctrl+Print Screen** takes a fresh capture and opens it for review. |
| Capture a menu or tooltip | Right-click the tray icon and choose **Delayed capture** for 3, 5 or 10 seconds. |
| Set an exact size | Click the size badge or press **F2**. Type the width, press **Tab**, enter the height and press **Enter**. |
| Snap to a window | Press **W** before drawing, hover over a window and click. Only visible pixels are captured. |
| Edit an annotation | With **V**, click a mark. Drag to move it, pull a corner to resize, or press **Delete**. Use **Enter** to edit selected text. |
| Capture all displays or the active window | **Shift+Print Screen** or **Alt+Print Screen** |
| Point something out | Press **N** for numbered markers. Open **Shapes** for rectangles, ellipses and lines. Hold **Shift** while drawing an ellipse to make a circle. |
| Annotate | Use the pen, arrow, highlighter or text tool. The color menu also controls stroke width. |
| Copy and save together | **Ctrl+Shift+S** copies the edited selection and saves it using your Output settings. |
| Hide private details | Open **Privacy** or press **D** and drag a solid black box over them. **B** blurs and **X** pixelates. |
| Undo or redo | **Ctrl+Z** or **Ctrl+Y** |
| Keep a reference on screen | **Ctrl+P** pins the crop above other windows. Drag to move, scroll to zoom or double-click to close. |
| Cancel | Press **Esc** or right-click away from the Upload button. |

**Want to skip the editor?** In **Settings → Capture**, choose **Copy immediately** or **Save immediately**. Drag a new region and release to finish. Hold **Ctrl** as you release when you want to edit first. By default, the editor stays open. With the Move tool active, double-click inside the crop to copy it. Scroll to adjust stroke width.

Use solid redaction for secrets. Blur and pixelation can leave text readable. Check the crop before you share it.

## Pick a color

Press **Ctrl+Alt+I** anywhere, or **I** during a capture. Move with the mouse or nudge one pixel at a time with the arrow keys. **Tab** switches between HEX, RGB, RGBA, HSL and HSV. Click to copy.

![The magnifier and five color formats](docs/picker.png)

While editing, the picked color becomes your drawing color. Open the color button to see a palette from your selection. Choose **Copy CSS** or **Copy JSON** to export the palette. In the picker, press **C** to set a contrast reference and **F** to save or remove a favorite. The tray keeps the last six colors until you quit and up to 12 favorites across launches.

## Share a screenshot

Sharing is optional. You need a Skrinsut Cloud server address and an upload key from that server. You can [run your own](cloud/README.md) or use an invitation from someone you trust.

1. Right-click the tray icon and open **Settings → Cloud**.
2. Choose **Import file** for a `.skrinsut` file, or **Add server** to enter the address and upload key. Check the address, give it a name, then click **Save** and **OK**.
3. Capture an area and press **Ctrl+D**. Only the edited selection uploads. By default, Skrinsut copies the share link when the upload succeeds.

![The upload window showing the share link and Copy link and Open buttons](docs/uploaded.png)

The window stays open while you hover. If you miss it, choose **Copy last share link** in the tray. **Copy recent link** keeps the last ten links in memory until you clear them, switch the active server or quit. If an upload fails, you can retry or save the PNG locally.

**Using two servers?** Add each one once, then choose the **Upload server** in **Settings → Cloud** and click **OK** to switch. Each server remembers its own **Link expiry**. Hover over Upload to check the destination, or right-click it to pick a server for just that screenshot.

For sensitive captures, enable **Ask for a password before each upload**. The link is protected from the moment it’s created. Send the password separately. This requires Skrinsut Cloud 0.6 or later. Older servers reject protected uploads. Cloud uploads always use PNG, regardless of your local save format.

## Your gallery

![A self-hosted gallery with search, filters and screenshot previews](docs/gallery.png)

- Star favorites, group screenshots into collections, or use **Select** to download a ZIP, change expiration or delete several at once.
- **Activity** shows storage and 30 days of uploads and views. **Markdown** copies an embed or a link for a protected screenshot.
- For a one-time link, enable it in the gallery before sharing. The first visitor to click **Reveal screenshot** uses the link. The owner keeps the original. [Read how it works](cloud/README.md#one-time-links).
- See how often each shared screenshot loads and the total across your gallery. Only the owner sees view counts.
- Add [Cloudflare Turnstile](cloud/README.md#optional-cloudflare-turnstile) before owner sign-in or sign out all browsers from **Upload keys**.
- Search by title, filter by uploader, or find links with passwords or expiry dates. You can also paste or drag images into the gallery.
- Anyone with an unprotected link can see that image. Open **Edit** to set a password or change when the link expires. Hover over a shared image and click to copy a pixel's HEX value.
- The **owner key** opens the gallery and its management tools. [Individual upload keys](cloud/README.md#invite-someone-to-upload) let others upload and share without browsing your gallery. Set storage limits, pause access or revoke a key whenever you need to.

## Where settings live

Normally, Windows keeps your preferences in your user profile. Server addresses and upload keys live in `%LOCALAPPDATA%\Skrinsut\cloud.ini`. Turn off **Start Skrinsut at sign-in** before moving the EXE.

**Taking Skrinsut with you?** Exit the tray app first. Put the EXE in a writable folder and create an empty `Skrinsut.portable` file beside it, or launch `Skrinsut.exe --portable`. This starts a separate profile in `SkrinsutData` beside the EXE. Add your servers there once. Startup at sign-in is disabled in this mode.

Upload keys are stored in plain text. Keep `cloud.ini`, downloaded settings and your portable data folder private.

## Versions

Desktop and Cloud release separately. Look for `v` tags for the Windows app and `cloud-v` tags for the server. Desktop 0.8 works with Cloud 0.6.1. The new gallery tools require Cloud 0.7.

## Build

On Windows, install stable Rust with the MSVC toolchain and the Visual Studio C++ build tools. Run `.\build.ps1 -Check` in PowerShell. The build writes `dist\Skrinsut.exe`. The [cloud setup guide](cloud/README.md) covers Docker and Node.js.

[MIT license](LICENSE) · [Third-party notices](THIRD-PARTY-NOTICES.txt) · [Geist](https://github.com/vercel/geist-font)
