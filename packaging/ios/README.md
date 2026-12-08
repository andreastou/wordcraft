# WordCraft for iPhone and iPad

`apps/wordcraft-ios` runs the same editor as the desktop app in one full-screen window. The
`iOS app` workflow (`.github/workflows/ios.yml`) builds an **unsigned** `.ipa` on a GitHub macOS
runner; `package.sh` does the same on any Mac with Xcode.

## Get the .ipa

1. Open the repository's **Actions** tab, then the latest green **iOS app** run.
2. Under **Artifacts**, download `WordCraft-ios-unsigned-…` and unzip it to get `WordCraft-…-ios-unsigned.ipa`.

## Install it from Linux with a free Apple ID

An unsigned app has to be signed for your phone. With a free Apple ID the signature lasts 7 days
and you can have 3 sideloaded apps at once; with a paid developer account it lasts a year.

1. On the iPhone: **Settings › Privacy & Security › Developer Mode** on (the phone restarts).
   If the switch is missing, it appears after the first sideloaded install attempt.
2. On the PC: install [iloader](https://github.com/nab138/iloader) (Linux builds on its releases
   page; Fedora/Bazzite users can also use the COPR package). It needs `usbmuxd`, which talks to
   the phone over USB.
3. Plug the iPhone in with a cable, unlock it and tap **Trust** on the phone.
4. In iloader, sign in with your Apple ID, choose **Install other app / Import IPA**, and pick the
   `.ipa`. iloader signs it and installs it.
5. On the iPhone: **Settings › General › VPN & Device Management**, tap your Apple ID under
   Developer App and **Trust** it. WordCraft now opens from the home screen.

Every 7 days, install it again the same way (your documents stay). To refresh from the phone
itself, install SideStore with iloader once and add the `.ipa` to SideStore instead.

## Where documents go

Open and Save use WordCraft's own file chooser, which starts in the app's Documents folder. That
folder appears in the **Files** app under **On My iPhone › WordCraft**, so documents can be copied
in from iCloud Drive, mail or other apps, and shared from there.

## Using it

- Tap to click or place the cursor, swipe to scroll, press and hold then move to select text or
  drag, pinch with two fingers to zoom.
- The on-screen keyboard appears when you tap in the document.
- Documents open at page width; turn rulers on under View if you want them.

Not yet on iPhone: the system clipboard (copy and paste work inside WordCraft only), printing,
"Open in WordCraft" from other apps, and the agent and control-channel features.
