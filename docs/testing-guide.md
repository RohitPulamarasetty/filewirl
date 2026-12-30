# Testing Filewirl

You don't need to be technical, and it takes about 15 minutes. Filewirl collects nothing, so we only learn how it went if you tell us.

## Try this

1. Install it from [filewirl.app/download](https://filewirl.app/download). [Installation](installation.md) explains why your system asks for confirmation.
2. Drop in a few photos, then a folder, then a photo together with a PDF. Did each file reach a tool that opens it?
3. Pick a few photos. Convert them, then compress them. Are your originals untouched?
4. Merge two PDFs, or split one.
5. Try a sound file and a video from your phone.
6. Use a file with an accent or a space in its name.
7. Change some settings in a tool, open History, and come back. Are they still set?
8. Switch between light and dark in Settings.
9. Try Wirl. On Windows and Linux, hold Shift while you drag a file, and also try Quick actions with Filewirl in the file manager's menu. On a Mac, use the menu bar icon. Pick More tools and check that Studio opens with your files.
10. Close and reopen the app. Did it keep your theme and favourites, and forget the chosen files?
11. Uninstall it. Did it go away cleanly?

## Tell us

Use the [feedback form](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=tester_feedback.yml), or a [bug report](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=bug_report.yml) if something broke. Your version is under About Filewirl. Please don't attach private files; a screenshot with the private parts hidden is enough.

## What is tested already

| | How |
| --- | --- |
| Every tool and its settings | The engine runs on macOS, Windows and Linux in CI, and other libraries read the results |
| Damaged and very large files | Fuzzing and limit tests in CI |
| Installing, updating and removing | Windows, DEB, RPM and AppImage packages on CI machines |
| Studio's interface | Chromium, Firefox and WebKit at several window sizes, with accessibility checks |
| Studio's real window | Every tool and setting on macOS with Apple silicon, Windows and Linux (X11), by a script that presses the buttons |

## What needs people

- Everything in the window on a real Windows or Linux desktop, especially file manager menus, drag and drop and the tray
- An Intel Mac
- Wirl's drag gesture on macOS
- System notifications
- Screen readers
- Several monitors with different scaling
- Wayland
