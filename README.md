# BlindFB

A vibe-coded, screen-reader-friendly Facebook and Messenger client for Windows, macOS, and Linux, built for reading, posting and chatting without the web site.

[![Join SerrebiProjects on Telegram](https://img.shields.io/badge/Telegram-SerrebiProjects-2CA5E0?style=for-the-badge&logo=telegram&logoColor=white)](https://t.me/SerrebiProjects)
[![License: MIT](https://img.shields.io/badge/License-MIT-green?style=for-the-badge)](LICENSE)

**Questions, bugs, or release news?** Join the [SerrebiProjects Telegram group](https://t.me/SerrebiProjects), the fastest place to get help.

More serrebi projects: [projects.serrebiradio.com](https://projects.serrebiradio.com)

BlindFB is a front end for the [`fb` command-line tool](https://github.com/hieu-lee/facebook-cli), which drives a dedicated browser profile that stays logged in to your Facebook account. BlindFB runs `fb` for everything and presents its output in a keyboard-first window built on [wxDragon](https://github.com/trypsynth/wxDragon): native lists, menus and dialogs, the real platform widgets your screen reader already knows.

## Features

- News feed with refresh-ahead scrolling, and Feeds (most recent) on Ctrl+7, with each post's full text expanded in its row.
- A post reader on Enter: the full post, its comments and replies, and a comment box; the context menu replies to, likes and copies the exact comment.
- React with like, love, care, haha, wow, sad and angry, comment, and share through Facebook's own share dialog, which tells you the audience first and takes optional text.
- Reels on Ctrl+8, in a cached list you can browse by caption; Enter plays, Escape returns to the same reel.
- Videos and reels play in the reader, with Play/Pause, Stop, seek and a volume slider, and every control reachable with Tab. A video shared from another site — a YouTube, Vimeo, Twitch or TikTok clip in a group post — plays there too; the player fetches that page itself and your Facebook session is never sent to it.
  Windows uses automatically installed mpv and its bundled codecs. Native NVDA controls keep the video surface out of Tab order.
- View photo full screen: a post's photos are in its links. Pick one and press View photo full screen (Alt+W in the reader), or use the View photo full screen submenu, and BlindFB fetches Facebook's full-size copy and shows it alone on screen for Be My Eyes, your screen reader's picture description or OCR. Right and Left arrows (or Page Down and Page Up) move through every photo of that post or album, going round from the last to the first. Escape closes it, Ctrl+C copies the picture, Ctrl+S saves it. Nothing is downloaded until you ask, so reading posts stays fast.
- File, Open Facebook link (Ctrl+O) opens a post, video or reel URL directly.
- The final Load more list item (Enter, or Ctrl+L) appends the next posts, reels, results or chats and selects the first new item. News Feed and Most Recent first ask for three posts, fill to ten in the background, and ask for ten more when you are within five rows of the end. This keeps read-ahead bounded because Facebook keeps just the last 10 to 25 posts of its feed page, and Not interested needs a post still there. Other sections and searches open with ten items, or five for My posts and reels. Load more requests ten more, or five reels. Facebook may return fewer.
- External links come first, shared source links follow, and the current Facebook post stays last. Links have a context submenu and receive focus first in the reader.
- Facebook post menu (Post menu, or the context menu) shows Facebook's own menu for a post and every step it opens: Interested and Not interested, Save, notifications, Snooze, Hide, Report and its follow-up screens, using Facebook's own wording in your language. Interested and Not interested exist only on a post's card in the News feed, so they show for the posts Facebook still keeps there; other posts get the post's own menu.
- A shared post's row reads your words, then the original post.
- Login requests: Enter on a "Someone's trying to log in" notification shows the device, place and time, and Facebook's own two answers (Yes, it's me or No, it's not me; No is selected first).
- Notifications open their posts in the reader, including group post/comment links. Other destinations open on Facebook in your browser. Photo links follow their parent post when available.
- Press Ctrl+D in a post list, the post reader, or the full-screen photo viewer to request an image description with your OpenRouter key. In the reader's links list, Ctrl+D describes the selected photo. Elsewhere in the reader, it describes the photo you opened or the post's attachments.
- With automatic image descriptions enabled in Settings, the reader adds descriptions to the post text and links as they become available.
- Friends list with search: open a profile, read its posts, or jump into a Messenger chat. **Unfriend** in the context menu removes a friend after you confirm.
- Groups you belong to, with their posts read and answered the same way as the feed.
- Your own profile posts, and deleting your own posts.
- Saved posts: the posts you saved on Facebook, read, opened, reacted to and commented on like the feed's.
- Post to your profile with an audience (public, friends, only me), or choose Groups and select one of your joined groups. Photos and videos work with either destination.
- Create a new group with File, New group: name, Public or Private privacy (Private groups can be Visible or Hidden), and an explicit Create. Nothing is invited automatically.
- Invite friends to a joined group from the Groups list: enter each friend's full name on its own line; names must match exactly or no invitations are sent.
- Browse a group's photos in its window: every Media photo, newest first, each opening in the reader.
- Manage groups you run: **Manage group** (Groups list context menu, or the group window's **Manage group** button) reads Facebook's own admin screens in BlindFB's hidden browser: members and their roles, member requests, pending posts, potential spam, scheduled posts, member-reported content, moderation alerts, the activity log, rules, Admin Assist and every group setting. Each screen lists its buttons, switches and text fields, plus **Go to** entries for the group's other admin sections; type text into a field, then pick Save. **Manage member** in a group member's context menu opens that member's own actions: make or remove admin or moderator, remove, mute or block. Facebook asks its own confirmation before anyone is removed, and every label is Facebook's own, in your Facebook language.
- Pages: the Pages list shows the Pages you manage and the Pages you follow, and opens a Page's posts, profile, a message to the Page, Follow and Unfollow, its link and the web page. **Manage Page access** opens the people with access to a Page you manage, in Meta Business Suite, with each person's own actions (such as removing their access) as your access allows.
- Search people, pages, groups, posts and events from one dialog with a filter combo box.
- Marketplace: browse the listings feed (Enter opens a listing in your browser, Message seller from the context menu) and sell with photos or video.
- Messenger: browse chats (including unread only), read conversations, send text and file attachments, unsend your last message, and unlock end-to-end encrypted chats with your Messenger PIN, which is never stored. Select a voice message and press Enter to play it. Incoming voice messages play in the open chat. Use **Record voice message**, **Stop recording**, and **Send voice message** to send your own clip, or **Discard recording** to cancel.
- Voice and video calls from the chat window: **Voice call** or **Video call** rings the conversation, and **Hang up** ends it. While a chat window is open, an incoming call is announced and **Answer call** or **Decline call** handles it. The call runs in BlindFB's own hidden browser, using your default microphone, speakers and (for video) camera. The status line reads Messenger's own call words, such as who is being called. Closing the chat window hangs up. **Voice call** and **Video call** are also in the context menu of people, chats, post authors, commenters and group members: they open that person's chat window and ring at once. **Chat with this person** in the same menus opens that chat window without calling.
- OCR an image file with the OCR engine built into your operating system.
- F1 lists the keyboard commands; Ctrl+1 to Ctrl+9 switch views, F5 refreshes, Ctrl+N writes a post, Ctrl+/ searches everything (posts, people, friends, photos, videos, pages, places, groups, events, Marketplace).
- Alt+Ctrl+F hides BlindFB to the system tray and brings it back. File > Show/hide hotkey changes the shortcut (or turns it off); the new one applies right away.
- In the post reader, Ctrl+C copies the selected comment, Ctrl+Shift+C copies the post and all comments, and Ctrl+Enter opens the first link in the comment. The feed also offers Group's posts on group posts.
- File > Keyboard shortcuts changes, removes or adds a shortcut for any menu command and for the post reader's comment keys. Pick Ctrl, Alt and Shift and a key from a list; BlindFB warns before taking a shortcut another command uses. Changes apply right away and are saved in `shortcuts.txt` in BlindFB's data folder.
- The video volume is remembered between videos and launches, and Help > Language offers French, Russian, Estonian, Dutch and Turkish, all fully translated.
- BlindFB checks for updates on its own once a day and offers the new release when one is available; File, Check for updates does the same on demand. Either way it downloads the new release, verifies its minisign signature, installs it and restarts. A download whose signature does not verify is never installed. Releases come from Forgejo; when Forgejo cannot be reached, the update and the backend download come from the GitHub mirror instead.

Some things the `fb` backend cannot do are linked out instead of faked: adding or removing friends opens the person's real profile. Photo albums open in your browser. A few feed rows (often ads and suggestions) never expose a link to Facebook's own scripts; BlindFB marks those "(no link)" and cannot open them.

## Download and install

Grab the latest build from the [Releases page](https://git.serrebiradio.com/serrebi/BlindFB/releases) (mirror: [GitHub](https://github.com/serrebidev/BlindFB/releases)).
For a version-by-version history, see the [changelog](CHANGELOG.md).

1. Download the file for your system. Windows: `BlindFB-Setup.exe` installs BlindFB for your account only, without an administrator prompt, to `%LOCALAPPDATA%\Programs\BlindFB`, with a Start menu shortcut and an entry in Installed apps; `BlindFB.zip` is the portable copy. Linux: `BlindFB.tar.gz`. macOS: `BlindFB-arm64.dmg`. Each has a `.minisig` beside it.
2. Run the installer, or extract or open the archive, and start BlindFB. Uninstalling removes the program only; your sign-in and settings stay in `%LOCALAPPDATA%\BlindFB`. There is nothing else to install: on first run BlindFB downloads the matching `fb` backend release, verifies its SHA-256 checksum, and keeps it in its own app-data folder.
3. Sign in: BlindFB asks which browser to copy your Facebook session from, with your default browser marked. Pick the browser you are signed in to Facebook in, or sign in directly in the separate browser window BlindFB offers.

### macOS: "BlindFB is damaged and can't be opened"

The macOS build is not signed with an Apple Developer ID yet, so a downloaded copy carries only an ad-hoc signature. macOS quarantines apps downloaded from the internet, and a quarantined ad-hoc app is refused with "BlindFB is damaged and can't be opened. You should move it to the Bin." The app is not actually damaged. To let it run:

1. Open the `.dmg` and drag BlindFB into your Applications folder.
2. Open Terminal and run: `xattr -dr com.apple.quarantine /Applications/BlindFB.app`
3. Open BlindFB from Applications as normal. You only need to do this once per download; updates installed from inside BlindFB are not quarantined.

The managed backend is [serrebi/facebook-cli `v0.1.5-blindfb.123`](https://git.serrebiradio.com/serrebi/facebook-cli/releases/tag/v0.1.5-blindfb.123): upstream 0.1.5 plus the BlindFB work that is in review upstream, including reading dated messages again — Messenger labels anything older than today with its full date, and the sender/text split dropped every one of them, which made chat history read as blank lines ([#22](https://github.com/hieu-lee/facebook-cli/pull/22)) — the Messenger history restore that finds the real restore prompt — a single PIN field that submits itself when the PIN is complete ([#20](https://github.com/hieu-lee/facebook-cli/pull/20), on top of the staged restore in [#15](https://github.com/hieu-lee/facebook-cli/pull/15) and the link and long-banner entries in [#18](https://github.com/hieu-lee/facebook-cli/pull/18)), and never declines the restore when a read meets the prompt, instead waiting out Facebook's verification while keeping the page alive ([#21](https://github.com/hieu-lee/facebook-cli/pull/21)), message reply/reactions with idle-tab freezing ([#16](https://github.com/hieu-lee/facebook-cli/pull/16)), full search (every filter type), group join/leave with membership-question answers, and Marketplace browsing and selling; reactions are verified on the post before they are reported (the picker is the toolbar that appears after the hover, not any toolbar on the page), message reactions and replies can name an older duplicate of a message instead of always the newest, and group member lists read every profile link shape Facebook uses. Verified badges read as just "Verified". Backend, Install or update backend reinstalls it at any time. BlindFB also finds an `fb` you installed yourself; the `BLINDFB_FB` environment variable overrides every other location.

### Antivirus false positives

BlindFB is not code-signed yet, and one of its documented features is copying your Facebook session from your own browser with your permission. Some antivirus products flag that combination heuristically — ESET NOD32 has reported the Windows build as `Win64/HackTool.Agent.XJ`, which is a false positive. Every release asset is signed with minisign: verify the `.minisig` beside the archive before running it, and only download from this repository's Releases page. If your antivirus flags BlindFB, add an exclusion for the folder you extracted it to and consider reporting the file as a false positive to your vendor, which is how heuristic detections get removed.

## Requirements

- A browser you are signed in to Facebook in: Google Chrome, Chromium, Brave or Microsoft Edge, including their Beta, Dev, Canary and Nightly channels, each with its own data folder. Firefox can supply a session, but one of the Chromium browsers is still needed as the engine. Backend, Install a browser installs a browser from its vendor.
- On Windows, cookie import reads the chosen browser's cookie store locally. Close that browser first if its database is locked. Current Edge and Brave encrypt their cookies so only the browser itself can read them; when the cookie import cannot read a browser's store, BlindFB imports through that browser instead — tick "Allow remote debugging" if it asks. Signing in directly in BlindFB's browser window always works.
- Linux builds run on Ubuntu 22.04 or newer, Debian 13 and Fedora 45 (glibc 2.34 or newer). On first launch the Linux launcher installs the GTK and GStreamer packages the app needs, through apt on Ubuntu and Debian and dnf on Fedora; on other distributions it starts BlindFB and names the packages to install if videos do not play. Keep `blindfb` and `blindfb-bin` together.
- Facebook is read live, so a section's first load takes several seconds. After that, sections are cached and prefetched, and switching is instant.

## Privacy policy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

BlindFB has no telemetry, analytics or accounts of its own. It talks to Facebook through the `fb` backend and the browser profile you sign in with, under Meta's own policies, and checks this repository's Forgejo releases (or the GitHub mirror when Forgejo is unreachable) for app updates. Your Facebook cookies are read locally from the browser you pick; they are never passed on a command line, written to logs, or sent anywhere except to Facebook itself by the backend's browser. Your Messenger PIN is typed into the backend and never stored.

## Building

```sh
cargo build --release -p blindfb
cargo xtask package   # dist/BlindFB.zip + dist/BlindFB-Setup.exe (Windows, the installer
                      # needs Inno Setup 6 or 7), dist/BlindFB.tar.gz (Linux),
                      # dist/BlindFB-<arch>.dmg (macOS), each with its .minisig
```

Linux build dependencies for wxWidgets are the usual GTK set (see `.github/workflows/ci.yml`). GitHub Actions builds signed packages for all three systems on `v*` tags and publishes when all expected assets arrive. Full process for this PC, including Forgejo releases while GitHub is suspended: [docs/local-build.md](docs/local-build.md).

## Alerts

View > Voice alerts and View > Sound alerts tell you about new notifications and unread chats while BlindFB is open. Both start off. When one is on, BlindFB checks Facebook every two minutes. Voice alerts read the notification or message aloud with your system's voice, separately from your screen reader. Sound alerts play a short chime. Nothing that was already there when you turned alerts on is read out. On Linux they use `spd-say` and `canberra-gtk-play` when installed.

View > Voice alert when a list loads and View > Sound alert when a list loads do the same for lists: when a list you opened finishes loading, the voice one says its name and how many items it has, and the sound one chimes, so you do not have to check the status bar. Turn on either one, or both; both start off and each choice is remembered. Background reads, like sections warming up at launch, never announce.

## Debug logging

BlindFB writes a `startup.log` in its app-data folder as the window opens, recording each startup step. If the app ever runs without showing a window, the last line of that log names the step it reached.

To report something that did not work, check Help > Debug logging, repeat what failed, then use Help > Save debug report and send the developer that file. The report holds BlindFB's version, your system, what BlindFB ran, how long it took and the errors it got, plus Facebook links you opened or reacted to. It does not hold your post text, messages, file names or PIN. Debug logging stays on until you uncheck it.

## Contributing

Pull requests are welcome. If BlindFB has been useful to you, open a PR with a fix or feature and I'll review it.

## License

BlindFB is under the [MIT license](LICENSE) — use it, change it, redistribute it, or package it for a distro repository, no permission needed.

BlindFB is an unofficial client and is not affiliated with Meta.

## Community and support

Report bugs and request features in [Issues](https://github.com/serrebidev/BlindFB/issues), or from BlindFB with Help, Report an issue on GitHub: type a title and description, and your browser opens the issue filled in with your BlindFB version, ready to Create. For questions, feedback, and release news, join the [SerrebiProjects Telegram group](https://t.me/SerrebiProjects).

## Credits

See [CREDITS.md](CREDITS.md) for where the ideas behind this project came from, and the third-party projects it builds on.

## Verifying your download

BlindFB is not code-signed yet, so Windows may warn that the installer is unsigned. Every file on the Releases page is still signed, with minisign, and you can check that the file you downloaded is exactly the file that was published, unmodified:

1. Download the installer and the signature file that sits beside it: for the Windows installer that is `BlindFB-Setup.exe` and `BlindFB-Setup.exe.minisig`. Keep both in the same folder. The same applies to the other downloads: each `.zip`, `.tar.gz` and `.dmg` has its own `.minisig` beside it.
2. Get minisign itself. On Windows, download the Windows build (minisign-win64) from the [minisign releases page](https://github.com/jedisct1/minisign/releases) and extract it. On macOS, `brew install minisign`; on Linux, install the `minisign` package.
3. Run minisign against the installer with BlindFB's public key:

   `minisign -Vm BlindFB-Setup.exe -P RWTvmQTgjdgG+LmJfPE1tkot5OPZbCc7inPBSg+QYIdwbv0BlHPIqL7H`

4. A genuine file reports `Signature and comment signature verified`. If the file was changed in any way after it was signed, verification fails and you should delete the file and download it again from this repository's Releases page.

The public key (ID `F806D88DE00499EF`) is the same one printed here and shipped inside the app, and it does not change between releases. A `SHA256SUMS` file is published with each release as a second check. Updates installed through File, Check for updates are verified with this signature automatically before they install; a file whose signature does not match is never installed.
