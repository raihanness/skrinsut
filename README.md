# <img src="cloud/web/mark.svg" width="32" alt=""> Skrinsut

A small screenshot tool for Windows. Press **Print Screen**, drag over what you want, then hit **Ctrl+C** to copy or **Ctrl+S** to save a PNG.

[Download Skrinsut for Windows x64](https://github.com/raihanness/skrinsut/releases) · [Keyboard shortcuts](docs/shortcuts.md)

![A screenshot with a highlighted line, a red arrow and the Skrinsut toolbar](docs/preview.png)

Extract the ZIP and run `Skrinsut.exe`. It stays in the system tray. To use a different key, right-click the tray icon, choose **Change capture shortcut...**, press your shortcut and click **Save**.

## While capturing

- **I** picks a color from the screen. Use the arrow keys to move one pixel at a time.
- **D** covers sensitive text with a solid black rectangle.
- **Ctrl+P** pins the selection above other windows. Double-click the pin to close it.

## Sharing

Skrinsut works offline. If you [run your own server](cloud/README.md), **Ctrl+D** uploads the edited selection and copies a link. Anyone with the link can view the image unless you set a password.

Want to let a friend upload? Open **Upload keys** in your gallery and [make them a settings file](cloud/README.md#invite-someone-to-upload). You can set a storage limit and turn off their access later.

## Build

On Windows, install stable Rust with the MSVC toolchain and the Visual Studio C++ build tools. Run `.\build.ps1 -Check` in PowerShell. The executable is written to `dist\Skrinsut.exe`.

[MIT license](LICENSE)
