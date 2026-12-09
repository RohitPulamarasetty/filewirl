# Testing Filewirl 0.3.0

Thank you for helping. You do not need technical knowledge. It takes about
15 minutes. Filewirl works offline and sends nothing anywhere, so the only way
we learn how it went is the short form at the end.

## Install

1. Open <https://filewirl.vercel.app/download>. It suggests the right file for your computer.
2. Download and open it.
   - **Mac, easiest:** open Terminal and run `curl -fsSL https://filewirl.vercel.app/install.sh | sh`. It installs Filewirl into Applications and opens it, with no warning.
   - **Mac, from the DMG:** open the DMG and drag Filewirl into Applications. The first time, macOS says it cannot verify the app (the preview is not notarized yet). Choose **Done**, open **System Settings > Privacy & Security**, scroll to **Security** and choose **Open Anyway** next to Filewirl. If that button is missing, open Terminal and run `xattr -dr com.apple.quarantine /Applications/Filewirl.app`, then open it again.
   - **Windows:** run the installer. SmartScreen may warn about an unrecognised app. Choose **More info > Run anyway**.
   - **Linux:** AppImage: right-click the file, allow it to run as a program, then open it. DEB or RPM: open it with your software installer.
3. These previews are not yet signed with a paid certificate, so those warnings are expected. They are why this is a preview.

## Try this

1. Open Filewirl. Does the welcome screen make sense?
2. Drag two or three photos in. Convert them to another format and compress them. Check the result looks right and your originals are untouched.
3. Try a PDF: merge two, or split one. Try a sound file and a short WebM video.
4. Try a file with an accent or space in its name.
5. Open **Settings** and switch between light and dark.
6. Try **Wirl**: Mac, drag files while holding Shift (if you turned it on); Windows, right-click a file and choose Filewirl; Linux, use the file manager menu or the launcher's Quick actions. Pick **More tools** and check Studio opens with your files already loaded.
7. Close and reopen the app. Are your settings kept?
8. Uninstall it and check it goes away cleanly.

## Tell us

Use [Tester feedback](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=tester_feedback.yml) (a GitHub account is needed), or message Rohit directly. For a crash or wrong result use [Bug report](https://github.com/RohitPulamarasetty/filewirl/issues/new?template=bug_report.yml). Your version is under **About Filewirl**.

Please do not share private files. A screenshot with the private parts hidden is plenty.

## What has and has not been checked

| | Checked by automated tests | Needs a person |
| --- | --- | --- |
| Installing, processing, uninstalling | macOS, Windows, Linux (scripted, on clean machines in CI) | Your real computer, your files |
| Windows and Linux windows | Screenshots from CI show Studio and Wirl open | Everything you do inside them, drag and drop, file-manager menus |
| Wirl | Action rules, hand-off and keyboard use in a browser harness | The real wheel on Windows and Linux; Finder dragging on Mac |
| Notifications | Preferences saved | Seeing them appear on each system |
| In-app updates | Upgrade between packaged builds in CI | A real update from this release to the next |
