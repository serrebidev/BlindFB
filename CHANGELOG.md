# Changelog

Readable release history for BlindFB. When adjacent releases were part of the
same fix stream, they are combined with a version range such as
`v0.3.1-v0.3.2`.

## v0.7.194 - 2026-12-30

Thanks to Georgiana Brummell for reporting these. Fixed:

- Posts open with their comments again. When you opened a post, often from a notification that someone had answered you, BlindFB could say "0 comments loaded" although there were comments, including the one you were told about. Facebook now draws the comments a few seconds after the post, and BlindFB looked only once, too early. It now waits for them.
- When Facebook sorts comments by "Most relevant", BlindFB switches to all comments. It now waits for that list to come back instead of reading it while it is empty. These posts can take 10 seconds or more to open, because Facebook is slow to refill the list.
- BlindFB now compares the list with Facebook's own comment count. It no longer says "More comments may be available" when you already have them all.
- Photo posts no longer fail to open with "Facebook has not expanded all text" because Facebook ignored the first press of See more. BlindFB presses it again.
- A comment that contains a link to another Facebook comment no longer stops the whole post from opening.
- Chats no longer stop loading with "no chat list" until you restart. BlindFB lets the Facebook pages it is not using sleep, and Messenger could wait for a sleeping page forever. They now stay awake while Messenger is in use.
- Archived chats open again. Facebook left the address BlindFB used blank.
- The Friends list now includes friends you share no mutual friends with. They were left out before.
- Searches for All, Posts and Videos find posts and videos again. Facebook changed how it shows them, so Videos found nothing and the others almost nothing. Adverts are now left out of the results.
- A search for photos now says at once that there are no results. Facebook no longer offers a photo search.
- Longer lists, such as Notifications, no longer stop early when Facebook is slow to load the next part.
- Comment works again from the post lists. It failed with "no comment box" after you wrote your comment and pressed OK, and nothing was sent. Facebook now draws the comment box several seconds after the post, and BlindFB looked for it only once, too early. It now waits for the box. Commenting from inside an open post was not affected.
- Share works again from the post lists. It failed with "This post has no unique Share button. Nothing was shared." for the same reason: Facebook draws the Share button several seconds after the post. BlindFB now waits for it.
- A post's options menu (Save post, Turn on notifications, Report and the rest) no longer comes up empty when BlindFB reads it from the post's own page. Facebook shows an empty "Loading..." window for about 3 seconds first, and BlindFB now waits for the real menu.
- BlindFB checks that your words are in the comment box before it sends them, and never puts them in a reply box or after text that is already there. Comments with emoji, links or a lot of text are now recognized as sent, instead of being reported as not confirmed. If a comment cannot be confirmed, the message says to check the post before you try again.
- "Comment sent." is now also spoken or chimed when your voice or sound alerts are on.
- The Pages list showed Facebook's suggestions, not your Pages. It now shows the Pages you manage, then the Pages you follow.
- Unfollow works on Pages. Facebook opens a settings window there instead of a menu, and BlindFB did not know it. The Page then leaves your list.
- Downloads of the backend and the video tools try again, up to two more times, when the server has a passing error such as "502".

New:

- Unfriend: in the context menu of the Friends list and of an open profile. BlindFB asks before it removes anyone.
- Backend v0.1.5-blindfb.138.
- Checked on live Facebook up to the last step. The release crew did not send a comment, share a post, remove a friend or unfollow a Page.

## v0.7.193 - 2026-12-30

- Linux tray updated for ksni 0.4 (PR #109, Dependabot): the tray activation and menu callbacks now take the XDG activation token ksni 0.4 passes and ignore it, so the Linux tray icon behaves exactly as before on the newer library. This also carries the dependency updates merged since v0.7.192 (zip 9.10.1, tar 0.4.47, ureq 3.6.1, minisign-verify 0.3.2, PRs #108, #110, #111, #112).
- Not tested live on a Linux desktop by the release crew; the identical ksni 0.4 tray adaptation shipped and passed CI in Accessible IPTV Client Rust v0.4.76, and this release is built by the full release workflow on all platforms.

## v0.7.192 - 2026-12-29

- Messenger attachments open from the chat window (thanks to joshknnd1982, issue #107): pressing Enter on a message carrying an attachment (a shared link, story, post, reel, video, photo or file) now opens it in your browser; before, Enter did nothing on those rows. Voice messages still play with Enter, exactly as before. Backend updated to 0.1.5-blindfb.136.
- Not tested live against a real Facebook account by the release crew; the new backend and app tests cover the open targets the backend reads and the chat window's activation.

## v0.7.191 - 2026-12-28

- News feed stalls fixed (thanks to shami546, issue #106): the backend waited a flat 3 seconds before nudging a stalled feed page, which left silent gaps of about 4 seconds; the first nudge now comes after 1 second and later nudges back off. The backend also prints each post as it is ready instead of waiting for the whole batch, and BlindFB shows the first post as soon as it loads, with the rest of the page following in the background as before. Backend updated to 0.1.5-blindfb.135.
- Not tested live against a real Facebook account by the release crew; the reporter's measurements and the new backend tests cover the stall and the streaming order.

## v0.7.190 - 2026-12-27

- Dependency update: minisign 0.11.0 (PR #99). Release signing stays Ed25519, so existing installs keep verifying updates exactly as before; no settings or behavior change.

## v0.7.189 - 2026-12-27

- Exiting BlindFB from the Windows system tray works again while an error dialog is open (thanks to Mustafa Elcicek, PR #103).
- Turkish screen reader output is improved, shared posts read better, and more controls are accessible (thanks to Mustafa Elcicek, PR #104).
- Showing cached lists and refreshing chats does less redundant work, and long text is normalized faster (thanks to Mustafa Elcicek, PR #105).
- Dependency updates: zip 9.10.0, sha2 0.11.3, ureq 3.6.0 (PRs #98, #100, #101).
- Not tested live on Windows by the release crew; the tray-exit and Turkish changes were tested by their author.

## v0.7.188 - 2026-12-26

- Turkish localization improved throughout (thanks to Mustafa Elcicek, PR #102), and translated Windows dialog buttons work again: the translated button labels are staged with the app so Windows dialogs show them in your language instead of falling back.
- A sign-in problem is now reported with the specific diagnostic Facebook gives, instead of a generic failure; unrelated errors still pass through unchanged.

## v0.7.187 - 2026-12-23

A second full audit of the app for bugs. Fixed:

- OCR an image now reads BMP, GIF, WebP and TIFF files. The file window offered them, but only PNG and JPEG worked. A Facebook photo in one of these formats also opens full screen.
- Full screen photo: when you close a photo and open another while the next one is still loading, the late photo no longer replaces the one you opened.
- Signing in with another account no longer shows picture descriptions, alerts or answers that belong to the account before it.
- Alerts: a chat is no longer announced again only because the person's activity changed, such as from "Active now" to "Active 5m ago". Two chats with the same name are told apart. A sound alert without speech plays sooner.
- Chats: date lines no longer offer Reply or React, and no longer make a reaction land on the wrong message. A voice message is no longer played again as new when Messenger redraws the chat.
- Unlocking encrypted chats from a section that is not about chats no longer reloads that section, and the PIN window can no longer open twice.
- Rows without a link say so, instead of opening a wrong page or sending a command that fails. React, Comment and Delete are unavailable on posts without a link.
- Going Back quickly, before the other list has loaded, keeps your place. Buttons match the new list at once when you change views.
- Lists: rows no longer repeat after Load more when only their details changed, such as a group member's activity, and reels no longer repeat under a different address. Different people without a link are no longer merged in Pokes and Birthdays.
- A new post in a group, or your answers to a group's membership questions, now refresh the lists they change.
- Selling on Marketplace: prices with spaces between thousands, such as 1 250,50, are understood. Unclear prices such as "1 2" are refused instead of being read as 12.
- A reel that took long to fail is no longer tried again at once.
- Downloaded videos always go to your own Downloads folder on Windows, also when another program has set a different home folder.
- The daily update check works again after the computer's clock was wrong.
- Posts and Marketplace listings can have videos larger than about 75 MB. These always failed before. WebM, MKV, AVI, M4V and HEIC files are no longer sent as if they were JPEG photos.
- Friend requests go only to the person whose profile you chose. On a profile without an Add friend button, the request could go to a suggested person further down the page.
- A message is refused when its target is a post, a photo or a group instead of a chat or a person. It could have gone to another chat.
- Deleting or archiving a chat presses the confirmation that is on screen. Facebook sometimes left an older, closed window in the page, and the chat stayed.
- A news feed that is still loading after a minute says so, instead of showing an empty list.
- Long lists of photos, videos, files, events, albums and reels are no longer lost when they take more than two and a half minutes.
- A page no longer freezes when Facebook asks "Leave site?" after a busy moment.
- The Windows installer also speaks Dutch and Turkish.
- The cookie library is updated to 0.18.4, which fixes a security problem.
- Backend v0.1.5-blindfb.134.

## v0.7.186 - 2026-12-22

A full audit of the app for bugs. Fixed:

- Chats: a message you were writing, and the files attached to it, no longer follow you into another person's chat in the main window. Each chat keeps its own draft. Load more puts older messages before the newer ones, a sent reply clears only the quote it used, and copying a shared link or post copies its words instead of Facebook's placeholder.
- Text that starts with a dash, such as "-5 degrees", can be posted, commented, sent and searched for.
- Lists: Back returns to the list you came from after a search or Unread chats. A new search starts at its first result. When Load more fails in a group or its categories, the row stays so you can try again, and posts no longer repeat after loading more. Saved, Events, Pages, Places, Pokes and Birthdays also have a Load more row.
- Refreshing a post's comments or Marketplace keeps the cursor on the same comment or listing, instead of moving it to the first comment or to another listing with the same title. "Load more" no longer stays on "loading…" when you refresh while it works.
- After you delete a post, join or create a group, or archive a chat, a list that was already loading no longer brings the old rows back. Joining a group while Groups is open shows it there.
- Unlocking encrypted chats from Unread chats keeps showing only unread chats, and the Attachments button no longer keeps the count from the account you signed out of.
- Status messages such as "Archiving…" or "Joining…" are no longer replaced at once by "Working…".
- Author profile, Author's posts and Message no longer look up a wrong name on rows that are not about a person, such as notifications and groups. BlindFB says there is no person or Page to open.
- After you sign in with another account, its older notifications and chats are no longer all announced as new. A background refresh that fails no longer interrupts you with an error.
- Opening a link inside a group post returns you to the group window when you close it, and posting from the group window reports the result there.
- Show/hide also restores a minimized window. A shortcut can no longer be reset to one the show/hide hotkey uses, and a shortcut that could not be saved no longer looks changed.
- Downloaded videos with long or non-English titles are saved and reported correctly. Signing in with cookies from recent Firefox versions reads their expiry dates correctly.
- Error messages about comment identity, participation questions, reels and group management are now translated into Dutch, Estonian, French, Russian and Turkish.
- Backend v0.1.5-blindfb.133.

## v0.7.185 - 2026-12-22

- Fixed slow or empty lists on Windows. This started in 0.7.184: once your chats had been read, other sections could wait 5 extra seconds for each step, so notifications took over 20 seconds and friends, groups or chats could come back empty.
- Notifications no longer start with a "See all" row. Facebook now also hides older notifications behind a button, which BlindFB presses for you, so the list is longer than the first few again.
- Unread notifications are marked as unread again. Facebook changed how it shows them, and BlindFB had been reading them all as read.
- Unlocking encrypted chats that are already open now says so, instead of reporting that the PIN screen could not be found.
- The birthday messages are now translated into Dutch, Estonian, French, Russian and Turkish.
- Backend v0.1.5-blindfb.133.

## v0.7.184 - 2026-12-22

- BlindFB no longer keeps the computer busy in the background. Facebook pages it had set aside were supposed to sleep, but kept running and redrawing 60 times a second, for up to 15 minutes after BlindFB was closed. That could make a screen reader feel slow in every program. They now really sleep.
- Arrowing through posts and notifications no longer loads a whole Facebook page for each row you pause on briefly. A post's links are read once you have stayed on it for a second.
- Backend v0.1.5-blindfb.132.

## v0.7.183 - 2026-12-21

- Fix the Linux tray icon so it can be opened from the keyboard (Enter and the context menu now work, as with Telegram and Discord).

## v0.7.182 - 2026-12-20

- Birthday notifications now open in BlindFB instead of the web browser (issue #95, reported by joshknnd1982). A new Birthdays view (View menu) lists friends with birthdays today and coming up, as Facebook's birthdays page presents them. Pressing Enter on a birthday that can be wished opens a wish dialog with an editable message prefilled "Happy birthday!"; sending posts the wish on the person's timeline from the birthdays page, and the wish is only reported as sent once it is seen on the page. A birthday that cannot be wished yet opens the person's posts instead.
- Backend v0.1.5-blindfb.131.

## v0.7.181 - 2026-12-20

- Fixed the recurring JAWS announcement Maarten Verbiest reported ("Messenger, press Shift and question mark for keyboard shortcuts") while BlindFB is minimized. The earlier fix only stopped the background browser from starting with a screen-reader accessibility tree; a running screen reader could still switch that tree on from the platform side, and the periodic background Messenger checks then announced the page's heading. The background browser now refuses that platform activation too, in both places that launch it: BlindFB itself, and the built-in Facebook backend, which this release updates to build 130. Background checking for new chats and notifications is unchanged, and the sign-in window still opens fully accessible.
- Backend v0.1.5-blindfb.130.

## v0.7.180 - 2026-12-19

- Fixed a false "the reaction did not land" error on a Turkish Facebook account. The Like had been applied: Turkish names the reaction first and puts the removal verb last ("Beğen ifadesini ... gönderisinden kaldır"), and neither the backend's verification nor the app's own reaction reading knew that word order, so a landed reaction read as a failure. Both now recognize the Turkish form, with the exact reported label as a regression test (#94).
- Backend v0.1.5-blindfb.129.

## v0.7.179 - 2026-12-19

- Fixed the Microsoft Store copy. The Facebook backend and the video player BlindFB downloads can now find their files, which Windows was hiding from them. Check for Updates opens the Store's updates page, because the Store installs its updates. Copies from the website are unchanged.

## v0.7.178 - 2026-12-19

- On 64-bit Windows, the Speech voice list now includes 32-bit SAPI5 voices (issue #93, reported by klavyecisavas). BlindFB looks in both the 64-bit and the 32-bit Windows speech views and merges the two lists, and spoken alerts are spoken through the view that actually has the selected voice, so a 32-bit voice such as GVZ Gül can be picked and is heard instead of the alert silently falling back to the system default voice.

## v0.7.177 - 2026-12-19

- Chat messages that are only a rich content attachment (a shared link, story, post, reel or video) now read what the attachment actually is, with its title and source, instead of only "One rich content attachment attached" (issue #92, reported by joshknnd1982). BlindFB automatically installs backend 127 on startup, which reads the attachment card's own text.

## v0.7.176 - 2026-12-17

- Fixed the startup error about `--reaction-state` and restored the news feed, profile posts, group posts and joined groups in all languages. BlindFB automatically installs backend 126 on startup.
- On Windows, background Messenger checks now use pages without browser windows to prevent repeated JAWS announcements while you work elsewhere. Visible sign-in still opens an accessible browser window.

## v0.7.175 - 2026-12-16

- Background Messenger checks no longer reach your screen reader (reported by Maarten Verbiest). The browser BlindFB runs behind the scenes now starts without a screen-reader accessibility tree, so when a background check refreshes the Messenger page, JAWS no longer keeps announcing the page's own heading ("Messenger, press Shift and question mark for keyboard shortcuts") while BlindFB is minimized. Background checking itself is unchanged and keeps working, and the sign-in window still opens fully accessible. The built-in Facebook backend is updated to build 124 with the same fix for the browser the backend launches itself.

## v0.7.174 - 2026-12-16

- Background loading no longer reaches your screen reader (reported by Maarten Verbiest). When a section refreshes itself or pages in behind the scenes, BlindFB now leaves the status line alone instead of reporting the load, and a chat refresh that changes nothing no longer rewrites the chat window's status. Foreground loads still report exactly as before. This is separate from the speech and sound notification settings: background activity stays quiet even with every notification option off.

## v0.7.173 - 2026-12-16

- BlindFB now speaks Turkish (issue #91). Help, Language offers Türkçe beside French, Russian, Estonian and Dutch, with the whole interface translated; image descriptions follow the choice too. The Speech settings added in v0.7.170 are now translated in every language.

## v0.7.172 - 2026-12-15

- Pressing Enter on "See all notifications" at the end of the notifications list no longer opens your web browser (issue #90). It now loads more notifications right in the list, the same as the list's Load more row. The Open on Facebook (web) menu item still opens the notifications page in your browser when you want it.

## v0.7.171 - 2026-12-14

- Facebook stories now open inside BlindFB instead of your web browser (issue #89). A story link in a post, a notification or a list opens in the reader like a feed post, showing who posted it, when, and any text over it. A photo story's picture opens full screen in the photo viewer, where Describe works; a video story plays in BlindFB's player.

## v0.7.170 - 2026-12-14

- Links in a post no longer throw you into your web browser when BlindFB can open them itself (issue #87). In the post reader, a Facebook post, group post, reel or video link now opens in the reader, a photo link opens in the photo viewer (where Describe works), and profile links still open the profile, as before. Only links BlindFB cannot open, and explicit Open in browser actions, go to the browser.
- BlindFB's speech is now yours to tune (issue #88). File, Settings gains a Speech section: pick any SAPI5 voice installed on the computer (or leave the system default), and set rate (-10 to 10), volume (0 to 100) and pitch (-10 to 10) for the voice alerts. The settings are saved on this computer and apply to every spoken alert. On macOS the voice and rate apply to `say`; on Linux the rate, pitch and volume apply to Speech Dispatcher.

## v0.7.169 - 2026-12-13

- BlindFB now checks for updates on its own, once a day at startup, and offers the new version when one is available; you no longer have to visit GitHub or Forgejo to find out (issue #86). The check stays silent when BlindFB is up to date or the server cannot be reached. File, Check for updates still checks on demand. Either way the download is verified with its minisign signature before it installs; a download that does not verify is never installed.

## v0.7.168 - 2026-12-11

- Manage the groups you run and the Pages you manage. **Manage group** (Groups list context menu, or the group window's new button) reads Facebook's own admin screens: members and roles, member requests, pending posts, potential spam, scheduled posts, reported content, moderation alerts, the activity log, rules, Admin Assist and group settings, each with its buttons, switches, text fields and links to the other sections. **Manage member** in a group member's context menu opens that member's actions: make or remove admin or moderator, remove, mute or block. **Manage Page access** in the Pages list opens the people with access to a Page in Meta Business Suite, with each person's actions as your access allows. The Pages list also gains Page profile, Message Page, Follow, Unfollow, Copy link and Open Page on Facebook.
- Unsend, Reply to a message and message reactions work again. Facebook changed how focus moves between messages, so BlindFB could not open a message's actions and reported "message cannot be focused". Backend 0.1.5-blindfb.123.

## v0.7.167 - 2026-12-08

- A long chat message no longer reports "not confirmed: the message did not show up as sent" after it was sent. A long message fills the whole width of its bubble, so the backend did not recognise it as yours and gave up waiting, and trying again sent it twice. Backend 0.1.5-blindfb.122.

## v0.7.166 - 2026-12-08

- Chat with this person joins the context menus of friends, profiles, search results, post authors (Chat with author), commenters (Chat with commenter) and group members. It opens the chat window with that person, the one with voice messages and calls, where Message shows the conversation in the main list.

## v0.7.165 - 2026-12-08

- Voice call and Video call are now in the context menus wherever a person is: chats (including an open conversation), friends, profiles, search results, post authors in your feeds and in a group's window, commenters, and group members. Each opens the chat window with that person and starts the call as soon as Messenger is ready, with focus on Hang up once it rings.

## v0.7.164 - 2026-12-08

- Voice and video calls in the chat window. **Voice call** and **Video call** start a Messenger call to the open conversation, and **Hang up** ends it. You no longer have to switch to Messenger in your browser. Calls use BlindFB's own hidden browser, your default microphone and speakers, and your camera for video. The status line follows the call: calling, connected, Messenger's own call words, and the end of the call.
- Incoming calls ring in an open chat window. BlindFB announces the caller, and **Answer call** or **Decline call** handles the call. With voice or sound alerts on, the call is also spoken or chimed. Incoming calls are only noticed while a chat window is open.
- Dutch (Nederlands) is now an interface language: Help > Language: Nederlands. Image descriptions are written in Dutch when Dutch is chosen.
- The French, Russian and Estonian translations are complete again, including the keyboard help text.

## v0.7.163 - 2026-12-07

- Posts loaded with Load more in a group's window get their image descriptions again. Since 0.7.162 only the first few posts of that window were described, so the photos of newly loaded posts were left out.

## v0.7.162 - 2026-12-07

- Automatic image descriptions stay close to where you are reading: the post under the cursor and the next 5. Before, every post the feed loaded ahead was described, paying for photos you might never reach. Ctrl+D still describes any post.

## v0.7.161 - 2026-12-07

- Reels and videos in your lists get an image description too. They have no photos, so BlindFB describes the video's cover frame and labels it "Video cover". Before, every reel was skipped as having no photo. A video with no cover is still skipped.

## v0.7.160 - 2026-12-07

- With debug logging on, the log now shows each photo description BlindFB asks for, both Ctrl+D and the automatic one for the post under the cursor, so a missing description can be traced.

## v0.7.159 - 2026-12-07

- The post selected when a list opens, or when BlindFB returns you to where you were, is now described first too. Before, only a post you arrowed to jumped the queue.

## v0.7.158 - 2026-12-07

- Automatic image descriptions keep up with your reading. The post the cursor rests on is described first, and each description appears as soon as it is ready instead of after the whole batch of newly loaded posts. Before, the background describer worked through the feed in order, a post every few seconds, so posts you had already arrowed to could still be waiting.

## v0.7.157 - 2026-12-07

- Remove from saved takes the post off the Saved posts list right away. Facebook keeps listing an unsaved item for a few seconds, so the list used to reload with the post still in it.

## v0.7.156 - 2026-12-07

- Saved posts can be removed from your saved items: in Saved posts, open the context menu on a post and choose Remove from saved. Facebook's own post menu only ever offers "Save post", even for a post that is already saved, so until now a saved post could not be taken back out from BlindFB.
- A saved group post shows as one row with its author and text. It used to split into two half rows, one without the author and one without the text.

## v0.7.155 - 2026-12-07

- Saved posts work again. Facebook changed the saved page so it no longer shows saved items the way the feed shows posts, and the Saved view silently came up empty even when you had saved posts. The backend now reads the saved page's own item list, so Saved posts lists your saved posts again — and saved rows carry their post links, so photo descriptions work there too.

## v0.7.154 - 2026-12-07

- On Windows, Full post and Details wrap text at word boundaries for arrow-key reading, including long Cyrillic posts.
- The post reader gives text and comments more room. Video controls appear when the post has a video.
- Opening Full post uses less Chromium CPU while waiting for Facebook’s comment sort menu.

## v0.7.153 - 2026-12-07

- Menus only offer actions the selected row can actually perform: sponsored and suggested rows no longer offer Share and Comment, date separators in chats no longer offer Reply and React, and Events, Pages and Places rows now have an Open command.
- Saved posts get the normal post context menu, and a post's menu no longer shows the previous post's links.
- The Chat menu's Open chat now opens the selected chat and does nothing outside chat lists; Open in Messenger opens the selected chat's own thread.
- Unsend is available in the standard chat window, and chat reactions and Copy message use the message's real text, not its rendered label.
- Successful actions clear stale rows instead of leaving them on screen, and dialog results such as reactions and friend requests are announced in the window that started them, not the main window behind it.
- The post reader no longer bypasses its loading and busy checks, and Copy all comments no longer copies the loading placeholder.
- Post menus report success only when Facebook confirms it, and group and Featured reaction menus keep your current reaction selected.
- Message authors and group members resolve to the right person, and a commenter's friend request is only sent with a verified profile, never a bare display name.
- Keyboard shortcuts: changing or disabling the tray hotkey retires the old accelerator; every command is listed and remappable, Open chat included; Reset to default cannot assign one key to two commands; your shortcuts win over the main list's fixed keys; and Help announces the shortcuts actually in force.
- In search results, a post's Copy link and Share use the post's real web address.
- Refreshing Unread chats keeps the unread filter.
- On Linux, Install a browser no longer offers an installer that always fails; it names the package to install with your package manager instead.

## v0.7.152 - 2026-12-06

- Sharing works when Facebook's interface is in a language BlindFB has no share-menu words for — Estonian included. The "where to share" window is now recognised by its shape when none of its rows match a known label, and its first row (the feed) opens the share editor as before. BlindFB still asks for confirmation before sharing.

## v0.7.151 - 2026-12-06

- Share follows Facebook's sharing menu and recognizes the editor when it replaces the post dialog. BlindFB still asks for confirmation before sharing.
- News Feed and Most Recent keep distinct posts with identical captions. Load more displays the full batch while image descriptions load.
- Settings opens with your saved model selected and loads the OpenRouter model list in the background.
- A failed browser-session import restores your previous Facebook sign-in.
- Messenger replies stay tied to the selected message when another message arrives with the same text.

## v0.7.150 - 2026-12-06

- Backend 0.1.5-blindfb.117: a shared post's source name stays in the author line when it heads no later message, instead of dropping out of the author line and leaving a stray paragraph.

## v0.7.149 - 2026-12-06

- Enter opens group and profile category rows and loads more results. Opening a profile category no longer freezes the app.
- The chat window blocks duplicate sends and keeps edits and attachments added while a message is sending.
- Messenger accepts messages that begin with a dash. Replies and reactions count matching messages the same way when their capitalization differs.
- PNG photos open and save as PNG. A late image description stays associated with the photo that requested it.
- The release workflow runs automated tests before packaging BlindFB.

## v0.7.148 - 2026-12-06

- The selected post's Links list loads preview destinations and attached videos and reels in the background.
- Post text and details wrap at word boundaries for line-by-line reading.
- OpenRouter photo descriptions follow BlindFB's interface language. Legible image text stays in its original language.
- Messenger says when it cannot find the PIN prompt and explains how to continue in plain language.

## v0.7.147 - 2026-12-06

- Post lists and the reader put the sharer's comment before the shared source's name and original caption.

## v0.7.146 - 2026-12-06

- The post reader automatically describes opened and attached photos when automatic descriptions are enabled, including photos in shared posts. Descriptions appear in the post text and Links list without moving keyboard focus.
- A shared photo's hidden title no longer pulls scrambled timestamp characters into the post caption.

## v0.7.145 - 2026-12-05

- Ctrl+D and the Describe photo command work directly in the post reader. A selected photo link or the photo you opened takes priority over the parent post, and the description opens over the reader.

## v0.7.144 - 2026-12-05

- Photo notifications can show automatic image descriptions in the notification row and details, with discovered photos in the links list.
- The post reader includes attached photos in its read-only text and gives their links clear labels, even when the post has no caption. It uses a cached OpenRouter description when available and Facebook's photo label otherwise.

## v0.7.143 - 2026-12-05

- Load more fetches five posts at a time in News Feed, Most Recent, profiles, and groups. Automatic descriptions still finish before their rows become selectable.
- New image descriptions start with what matters, then transcribe visible text before secondary visual details. Recognizable transcripts in older cached descriptions move forward without another OpenRouter request. Drafted alternative text also puts important image text near the start.

## v0.7.142 - 2026-12-05

- The post reader opens with the caption and comments already available after a short loading window. Use Load more comments to continue when Facebook still has comments or replies to fetch.

## v0.7.141 - 2026-12-05

- Opening a post sends its reader script to the backend in one call, removing dozens of process launches.
- When Facebook only exposes a photo's own menu, BlindFB looks for the parent post's menu to recover controls such as Snooze and Hide all.

## v0.7.140 - 2026-12-05

- News Feed and Most Recent now request three posts first and fill the rest of the first page in the background. Later read-ahead stays one page ahead and continues the existing scan.

## v0.7.139 - 2026-12-05

- Reuse OpenRouter descriptions across equivalent feed, profile, group, and saved-post links. The photo viewer shares the same cache.
- Show ready feed rows in order while later descriptions finish. Reopening profile and group post lists uses their cached rows, and switching sections gives the new view priority over unfinished background work.

## v0.7.138 - 2026-12-05

- With automatic descriptions enabled, each batch of posts includes its available image descriptions before the rows become selectable. You can keep reading the current rows while more posts are prepared.
- Photo discovery checks attachment links without loading comments. The group window also prepares descriptions before showing its post rows.

## v0.7.137 - 2026-12-05

- Settings shows when an OpenRouter key is saved. Leaving the key field blank keeps the saved key, and an incomplete replacement is rejected. Use the removal checkbox to clear it.

## v0.7.136 - 2026-12-05

- OpenRouter requests leave more room for the image description and retry an empty answer once. Ctrl+D can describe the selected post while automatic descriptions continue in the background.
- New media posts have separate edits for post text and each photo's alternative text. OpenRouter drafts photo descriptions when a key is configured. Review or change each draft before submitting.

## v0.7.135 - 2026-12-05

- Ctrl+D now works in post lists too, not only in the photo viewer: select a post and press Ctrl+D to describe its photos on demand — the description opens in the same reading dialog as in the viewer, and the row gains it as well. A post with no photo says so, and a failure says why, where before the key simply did nothing in a list. Automatic descriptions in lists are also hardier: a description that fails once (the backend still starting, a rate limit, a page that would not open) no longer silences that post for the rest of the session — it is tried again the next time the list is shown — and photo posts are described ahead of posts whose photos wait on the post being opened.

## v0.7.134 - 2026-12-05

- Post lists now describe their photos on their own. When you have an OpenRouter key saved, the news feed, Most Recent, your posts, profile and group posts, saved posts and search results describe each post's photos in the background, and the description is added to the post's row — "Image description: …", with several photos numbered in order — so it reads as you arrow through the list. Each photo is described only once: results are kept on your computer and reused across sessions, lists never wait for descriptions, and a failure never interrupts browsing. Turn it off under File, Settings, where the model picker now lists every model OpenRouter offers, newest first — the free models router is pinned at the top, and models that cannot take images are marked (text only).

## v0.7.133 - 2026-12-05

- Photos can now describe themselves. Open a photo and press Ctrl+D: BlindFB sends it to an AI model and reads back a detailed description, including a transcription of any text in the picture. It uses your own OpenRouter key — BlindFB does not include one. Add your key under File, Settings, where you can also pick the model; the cheapest, DeepSeek V4.1 Flash, describes a photo for about a twentieth of a cent, and Xiaomi's MiMo-V2.6-Pro is there if you prefer it. The key is stored only on your computer, and a photo is sent only when you press Ctrl+D.

## v0.7.132 - 2026-12-05

- Sending a message from a person's profile works again. A Facebook prompt sitting over the conversation (for example the notice that a chat is now secured) stopped the message box from ever being reached: the send failed with "Messenger dialog blocks input" or "no composer". The app now clears the prompts it can safely clear on its own — including the secured-chat notice — before typing. A prompt that needs your own answer, such as entering a PIN, is never answered for you, and if one ever blocks a send again the error says which prompt it is instead of a code to inspect.

## v0.7.131 - 2026-12-05

- Importing from Brave on Windows works again. The importer now waits for a Brave debugging endpoint that actually answers before reading cookies, and retries once if the browser was still starting. If Brave sealed its saved Facebook sign-in for a different installation of Brave, the error now says that in plain words — sign in to Facebook in Brave again and the import can read the fresh cookies — instead of showing raw error codes.

## v0.7.130 - 2026-12-03

- Load more works when you reach the end of the news feed. Arriving at the end starts fetching the next posts in the background, and pressing Enter on "Load more posts" while that was running did nothing you could hear, so it seemed broken. Enter now waits for those posts, and the row itself says "Load more posts: loading…" until they arrive, so a screen reader on the row hears it.
- Estonian, French and Russian are complete again: 57 messages added in recent releases had been left in English.

## v0.7.129 - 2026-12-03

- Linux screen readers no longer read BlindFB's hidden browser. With a screen reader running, the invisible Chrome that BlindFB drives in the background showed up as "about:blank - Google Chrome" and Facebook pages, and could pull the screen reader's focus away from BlindFB while it loaded. The hidden browser now stays off the accessibility bus; the visible sign-in window keeps its accessibility.
- BlindFB now runs on Fedora, not only Ubuntu and Debian. The Linux launcher used to stop with "This Linux download requires Ubuntu or Debian"; it now installs the media libraries through dnf on Fedora (tested on Fedora 45 and Debian 13), and on other distributions it starts BlindFB and says which packages videos need.
- Starting BlindFB through a link to its launcher (for example one in /usr/local/bin) now works. The launcher used to look for the app next to the link instead of next to itself.

## v0.7.128 - 2026-12-02

- Mac sign-in fixed for browsers like Brave. BlindFB used to read browser profile data before you had picked a browser, and when macOS blocked that read you got a raw system error. Browsers are now found from the apps themselves, your profile is only read after you choose one, and if macOS is still blocking access, the sign-in dialog says so in plain words: it names the browser and tells you to enable BlindFB under Full Disk Access in Privacy & Security settings, then quit and reopen BlindFB.

## v0.7.127 - 2026-12-02

- Sending a message to someone by name is faster. Looking up a person who is not in your recent chats used to scan your whole chat list twice in a row before checking your friends; it now reuses the scan it just did, so name lookups finish noticeably sooner, especially on slower computers.

## v0.7.126 - 2026-12-02

- Messenger unlock no longer mistakes chat text for a failed restore. If a message or chat preview happened to say something like "could not restore", unlock could declare the restore failed and stop it, quoting your own conversation back as the error. Restore failures are now only read from Facebook's own restore screens and alerts, so a restore in progress keeps running and only a real failure is reported.

## v0.7.125 - 2026-12-02

### Fixed

- Pokes got a review pass (backend 0.1.5-blindfb.107). Poking someone whose profile address is the numeric profile.php form could match a different person's row, because the number was thrown away before matching — the match now keeps it, so a poke can only land on the person listed. Poking also waits for the pokes page to finish drawing its rows, and keeps scrolling while it looks for the person, so someone far down the suggested list can be poked too (a dry check sees the same rows).

## v0.7.124 - 2026-12-01

### New

- Pokes (issue #39, backend 0.1.5-blindfb.106). The View menu gains a Pokes view listing everyone who has poked you — with Facebook's own words for each, like "poked you 8 times in a row! March 21" — over Facebook's suggested pokes. Press Enter on a person, or use the row's context menu, to poke them back (or poke a suggested friend); the list refreshes afterwards. Rows read "Name — poked you …" so the state is clear without opening anything.

## v0.7.123 - 2026-12-01

### Added
- Download videos and reels (issue #38). The post reader's video player now has Download video and Download audio only buttons next to Play video, enabled whenever the post or reel has a video. Downloads land in a BlindFB folder inside your Downloads folder, named after the video, so a saved video or a reel with music you like stays on your computer even if Facebook removes it. Audio only saves the sound track as its own file, with no video. Saved posts already had their own view (Saved posts, since v0.7.53) — open a saved video there and download it the same way.

## v0.7.122 - 2026-12-01

### Added
- Reactions for group category posts (issue #37). In a group's Categories window, post rows — Featured, Videos and Files — had no actions at all, so a post chosen there could not be reacted to. Those lists now carry the group window's post context menu (Applications or Shift+F10): Open, Share, Comment and the React submenu, with your current reaction checked. The list names say the menu is there.

## v0.7.121 - 2026-11-30

### Fixed
- The new group and profile categories (v0.7.120) got a review pass, and backend 0.1.5-blindfb.105 fixes what it found. A photo, video or album that scrolled back into view under a slightly different web address could be listed twice — the lists now recognise items by their ID, not their address. A group's Files tab only showed files whose names ended in a short extension, so README, module.c, design.sketch and Budget.numbers were silently missing — a file now counts by the details in its row, not its name. A caption or About text with line breaks could split one list row across two lines — rows now stay on one line. A short About section (Privacy: Public) was skipped entirely. Group photos show their description text instead of a blank column. And a profile whose web address carries extra parameters now opens its Photos, Albums and Reels tabs properly.

## v0.7.120 - 2026-11-30

### Added
- Group and profile categories (issue #36). Groups and profiles on Facebook show category tabs — Featured, Posts, Photos, Reels and more — and BlindFB now has them too, on backend 0.1.5-blindfb.104. In a group window, the new Categories button opens the group's other tabs: Featured posts, Videos, Files, Events and About, each as its own list. On a profile, the context menu's new Categories item opens a picker tying the tabs together: Posts, About and Friends open their views (a person's friends now have their own view), and Photos of you, Your photos, Albums and Reels load as lists that open in the reader. Desktop Facebook has no profile Videos tab (a profile's videos live under Reels), so the picker goes to Reels for video.

## v0.7.119 - 2026-11-29

### Fixed
- Chats, messages and Active contacts load in full again (issue #35, reported by Michal). Facebook changed where the chat list and the conversation scroll: the scrolling part now sits inside the list, not around it. BlindFB only looked for it around the list, found nothing, and never scrolled. So the Chats view stopped at the chats shown on first load (23 of 26 for Michal), and Load more or Load all messages never got past the first screen of a conversation (27 messages). The longer waits in v0.7.118 could not help, because nothing was ever asked to load. Archiving or deleting a chat far down the list could fail for the same reason. The backend (0.1.5-blindfb.103) now finds the inner scrolling part. Tested on a live account: the chat list went from 14 chats to 100, and a full conversation from 14 messages to all 170.
- Active contacts works on Czech and Slovak accounts. The Czech and Slovak activity wording added in v0.7.116 to v0.7.118 was a guess and never matched. Facebook writes "Právě aktivní" and "Aktivní před 5 min" in Czech, and "Teraz aktívne" and "Aktívny/-a pred 5 min" in Slovak. Because "Právě aktivní" was not recognised, it was also shown as the chat's name, and the real name moved into the preview. BlindFB now uses Facebook's own wording, read from Facebook in each language, so statuses show and Active contacts lists the people who are online. French ("En ligne", "En ligne il y a 3 j") is corrected the same way. English statuses older than a week ("Active 1w ago") now count too.

## v0.7.118 - 2026-11-29

### Fixed
- On a slower account the chat list, a conversation's history, and Active contacts could all come up short — the same slow-loading problem as the earlier fixes, in the places they did not reach (Michal's report: 23 unarchived chats shown instead of 26, a chat stopping at 27 messages even after Load all, and no active contacts). The backend (0.1.5-blindfb.102) now waits out a full 8 seconds of no growth — with nothing still loading — before calling a list or a conversation finished (was 3.5 seconds, and one path gave up after about 2.4 seconds even mid-fetch), and the chat scan's overall budget rises from 20 to 60 seconds so the longer waits fit. A Czech or Slovak chat last active an hour ago ("Aktivní před hodinou") now also counts as carrying a status.

## v0.7.117 - 2026-11-29

### Fixed
- On Czech and Slovak accounts, a chat whose title or preview merely starts with "Aktivní před …" (for example a group named "Aktivní před důchodem", or a preview like "Aktivní před obědem, potom už ne") was mistaken for an activity status: the text vanished from the list, and for a group the preview took the title's place, so the chat could no longer be found by name. The backend (0.1.5-blindfb.101) now counts "před"/"pred" as a status only with a real time expression after it — a number plus a time unit, or "chvílí"/"chvíľou". Real statuses ("Aktivní před 5 min", "Aktivní před chvílí", "Aktívne teraz") work as before.

## v0.7.116 - 2026-11-29

### Fixed
- Active contacts no longer comes up empty on a Czech or Slovak Facebook account. The backend only recognised the English and French wording of Facebook's activity line ("Active now", "Active 5m ago"), so on Michal's Czech account no chat ever carried a status and the Active contacts view filtered every chat out. Backend 0.1.5-blindfb.100 now recognises the Czech forms ("Aktivní teď", "Aktivní před 5 min", "Aktivní dnes", "Aktivní včera") and the Slovak ones alongside, so active contacts list with their status like they should. The Czech activity text also no longer leaks into the chat preview in the plain Chats list.
- This release also moves to backend 0.1.5-blindfb.100, which carries the backend 99 fixes: deleting a chat works on Czech Messenger (its menu names the item "Odstranit chat"), and reading a long conversation's history no longer stops at the first screenful when Messenger is slow to fetch the next part.
- Archiving or deleting a chat now refreshes the chat list right away, so the chat you just dealt with no longer sits in the list until you reload the view.

## v0.7.115 - 2026-11-28

### Fixed
- Facebook's own menu (Interested / Not interested, Save, Report, and the rest) now works on a reel's own page. A reel has no "Actions for this post" button — its menu is the "More options" button in the reel's action rail — and the backend only knew how to find a post in a dialog, a feed card or a photo panel, so every menu action on an opened reel failed with "Facebook showed no menu for this post." The backend (0.1.5-blindfb.98) now finds the current reel — the one snapped to the middle of the screen, never the next reel in the list — and walks its menu like any other post.

## v0.7.114 - 2026-11-28

Chats now show each contact's current status. Facebook already writes
an activity line on the chat rows — "Active now", "Active 5m ago" — and
BlindFB used to throw it away. The chat list now says it right after the
name, as in "Bea (Active now)", and the details pane carries a Status
line with the same text.

There is also a new Active contacts view in the View menu: only the
chats Facebook shows a status for, newest first — the people who are
online now or were active recently, each with their status in the list.
Chats open, archive and delete from there just like the inbox.

## v0.7.113 - 2026-11-28

The backend's own Chrome sign-in now follows the same steps as v0.7.112.
If Chrome is open, it asks you to close it, waits up to three minutes,
then restarts Chrome with remote debugging on. It no longer tries to
open Chrome's inspect page, which only gave a blank tab. Backend
0.1.5-blindfb.96.

## v0.7.112 - 2026-11-28

Signing in from Chrome works when Chrome is already open. To copy your
Facebook session, BlindFB needs Chrome's remote debugging. When Chrome
was already running, BlindFB tried to open Chrome's inspect page so you
could tick "Allow remote debugging". Current Chrome refuses chrome://
addresses passed in from another program, so you only got a blank New
Tab. BlindFB then waited four minutes for a checkbox you never saw. Some
people worked around it by starting Chrome by hand with a debugging
port. That is no longer needed. Now BlindFB tells you Chrome is open and
asks you to close it. Once every Chrome window is closed, BlindFB starts
Chrome again with remote debugging on and copies your session. Choose
Allow when Chrome asks. The same applies to Brave and Edge. BlindFB now
also notices a leftover debugging file from an earlier Chrome session
and no longer tries to connect through it. The notification alert
settings added in v0.7.109 are now translated into French, Russian and
Estonian.

## v0.7.111 - 2026-11-26

Chats load past the first page again (issue #32, reported by Michal).
The chat list scan decided it had reached the end of the list after
one short look at the bottom of what was loaded so far. Facebook
fetches the next page of chats once the bottom is reached, and when
that fetch takes more than a moment — a slow connection is enough —
the scan stopped at the first page it saw (14 chats for Michal) and
Load more could never get past it. The scan now waits at the bottom
until the list has stayed unchanged, with nothing still loading,
for a few seconds before calling it the end, so slower pages of
chats arrive and are read. Backend 0.1.5-blindfb.95.

## v0.7.110 - 2026-11-25

Archived chats, one more step (issue #31, reported by Michal). On his
account the archived view is the only chat list on the page, and its
list carries no "archived" name of its own — the name sits in the
pane's heading instead. The check that opens the archived view
accepted that list, but the scan that reads it insisted on a list
labelled archived, so viewing archived chats could only ever answer
"no chat list". The scan now reads the page's only list once the
archived view has been proven open, the same evidence the opening
check already settled on. The Polish name for the archived list is
recognised too, and if the view still cannot be read, the error names
the lists the page actually showed.

## v0.7.109 - 2026-11-25

Commenting on a post works again on pages where Facebook renders the
comment box twice. Facebook can draw the one composer in two places at
once (in the comments and as a sticky bar), and BlindFB read that as two
different boxes and refused with "No unique comment box on this post",
sending nothing. It now recognises the duplicates as the one composer —
and still refuses, as before, when two genuinely different boxes are
showing.

Archived chats take another step (issues #24, #27 and #30, reported by
Michal). Messenger can keep the inbox list mounted on the page while the
archived list mounts beside it, and every check then read the inbox list
forever — the archived rows could never be seen to replace it. The
backend now finds the archived list by its own name and reads that list
only. If it still fails on your account, the error now names what the
page actually showed, so a debug report carries the evidence.

The "Voice alert when notifications load" menu item works again: it
shared its command number with "Report an issue on GitHub", which made
the alert toggle unreachable.

## v0.7.108 - 2026-11-24

Archived chats no longer show the inbox by mistake (issue #30, reported by
Michal). The archived view's heading can flip long before Facebook swaps
the rows underneath it, and the old wait could accept the still-unchanged
inbox rows as the archived list. The backend now only trusts the archived
list once its rows have actually replaced the inbox rows, and refuses to
read the list at all if they never do.

Unlocking encrypted chats now reports a failed restore honestly (issue
#30). When Facebook answers "Messenger could not restore your history"
after the PIN is entered, BlindFB says the restore failed and suggests
restoring history in the Messenger app first, instead of leaving the PIN
looking wrong or the unlock looking successful.

## v0.7.107 - 2026-11-24

Notifications loading can now be announced. View gains "Voice alert when
notifications load" and "Sound alert when notifications load", both off
at first and remembered across restarts. With either on, landing on
Notifications — hovering over it in the Views list is enough — says
"Notifications loaded" with the number of notifications, or plays a
chime, even though the list usually comes straight from the prefetch
cache and never visibly loads (issue #29, reported by Michal).

## v0.7.106 - 2026-11-24

Every photo of a post is reachable now, not only the four Facebook shows in
the post. In the full-screen photo viewer, Right and Left arrows (or Page Down
and Page Up) load the next and previous photo of the same post or album at
full size, going round from the last to the first; the title says when you
are back at the photo you started from. The "+3" link that stands for hidden
photos opens one of them, and the arrows reach the rest.

Help, Report an issue on GitHub asks for a title and a description in BlindFB,
then opens GitHub's new issue page with both filled in and your BlindFB,
system and backend versions added. Sign in on GitHub and press Create.

## v0.7.105 - 2026-11-24

Photos can be viewed full screen. In the post reader, select a photo in Post
links and press View photo full screen (Alt+W), or use the View photo full
screen submenu from the post, a comment or a feed item. BlindFB fetches
Facebook's full-size copy (the feed only holds a small preview) and shows it
alone on a black screen, so Be My Eyes, NVDA's or JAWS's picture description
and OCR see the whole picture. The window title reads Facebook's own
description. Escape closes it, Ctrl+C copies the picture for pasting into an
AI app, and Ctrl+S saves it. Nothing loads until you ask, so reading posts is
as fast as before.

French, Russian and Estonian translations now cover the voice message, chat
archive, alert and video speed messages added in recent releases.

## v0.7.104 - 2026-11-23

Firefox session import can find a signed-in profile when the preferred
profile has no usable Facebook session. If several other profiles are
signed in, BlindFB asks you to sign in directly so you choose the account.

If Facebook rejects a copied browser session or sends it to a security
checkpoint, BlindFB reports that the import failed. It no longer retries with
another import or opens a separate sign-in window on its own. You can still
choose “Sign in in a new browser window” from Backend → Sign in when ready
(GitHub issue #45, reported by Michal).

## v0.7.102 - 2026-11-23

On Windows, BlindFB checks the default browser without opening a console
window. This keeps focus in BlindFB and prevents NVDA from repeating
“News feed, 1 of 13” when the check runs.

## v0.7.101 - 2026-11-23

Facebook sign-in works again for profiles the backend could not scrape.
Importing a browser session (and the direct sign-in window) verified the
import by reading the signed-in user's own profile page, and some profile
layouts never mount the tab list that read waited for — so sign-in failed
with "profile not found / not accessible" even though Facebook had
accepted the session, and fell back to a blank sign-in window. The
backend now reads those profiles, and BlindFB no longer treats the
profile warm-up as the sign-in verdict: a session Facebook accepted is
signed in (issue #28, reported by Michal).

## v0.7.100 - 2026-11-22

Archived chats now show the archived list. The archived view's heading
changed before its rows did, so the list could come back showing the
inbox chats instead; the backend now waits for the archived rows to
settle before reading them, and checks the view is still open after
reading (issue #27, reported by Michal).

## v0.7.99 - 2026-11-22

Chats loading can now be announced. View gains "Voice alert when chats
load" and "Sound alert when chats load", both off at first and remembered
across restarts. With either on, landing on Chats — hovering over it in
the Views list is enough — says "Chats loaded" with the number of chats,
or plays a chime, even though the list usually comes straight from the
cache and never visibly loads (issue #26, reported by Michal).

## v0.7.98 - 2026-11-23

Updated the Facebook backend, desktop and networking dependencies. Release packaging skips
building the graphical updater into the packaging tool and caches build
dependencies between runs. Forgejo uploads report a duration for each
file.

## v0.7.97 - 2026-11-22

Play Video in Full Post now uses the embedded Facebook video's own address.
BlindFB checks for a new yt-dlp nightly daily and keeps the existing helper
if a download fails. Windows playback uses mpv 0.42.0 and installs
Deno 2.9.8 on first use of a YouTube link.

## v0.7.96 - 2026-11-22

Group windows offer New post and Copy photo link. Load more posts stays
available after a short scan. Post readers list linked photos with other
post links and let you copy the selected link. Comments start with up to
30 entries. Use Load more comments to fetch the next batch.

## v0.7.95 - 2026-11-21

Archived Chats now waits for the Messenger inbox Settings menu to load.
This fixes a startup race that could still block the archived view
after the v0.7.93 fix (issue #24).

## v0.7.94 - 2026-11-21

Messenger voice messages play in BlindFB. Press Enter on a voice message
to hear it again. New incoming clips play in order while their chat is
open. Use Record voice message, Stop recording, and Send voice message
to send your own clip. Discard recording cancels the draft.

## v0.7.93 - 2026-11-21

Archived chats open again. Facebook retired the archived page the
backend used to visit directly — it now serves an error page with no
chat list, which is why the Archived chats view reported "no chat
list" even after v0.7.91. The backend now opens the archived view the
way the Facebook site itself does, from the inbox's settings menu,
and proves it arrived by the pane's own heading before reading the
list. Issue #24 stays open until Michal confirms on his machine.

## v0.7.92 - 2026-11-21

Group windows and video playback from a feedback report, on backend 86.
Group Posts, Members and Photos now open with a small first page
(10 posts, 50 members, 50 photos) and grow only on manual Load more;
the old background fill up to 500 members and 200 photos is gone, so
opening a photo-heavy group stays fast. The group Photos list is the
group's Media tab: Enter opens the photo's post with its caption and
comments, and rows show Facebook's own automatic descriptions. The
post reader gains a Video playback speed control (0.50x to 2.00x)
that applies live and to every video afterwards. File, OCR an image
was documented as what it is: it reads the text written inside a
picture file.

## v0.7.91 - 2026-11-21

Chat fixes from Michal's report in issue #24, on backend 86.
Archiving a chat failed with "ReferenceError: dismissRestore is not
defined" — the backend's archive, delete and group-members helpers
called two page helpers that were never in their scope, so archiving
and deleting a chat could never run; all three are fixed. Viewing
archived chats with nothing archived yet no longer reports
"no chat list": an empty archived view is an empty list.

## v0.7.90 - 2026-11-20

Chats can be deleted from inside BlindFB. The Chats list gains a
"Delete chat" action that permanently removes the selected
conversation; because deletion cannot be undone, BlindFB asks for
confirmation first, and the backend confirms once more in Facebook's
own dialog before proving the chat left the inbox. Fifth of Michal's
five chat asks from issue #20.

## v0.7.89 - 2026-11-20

Group chats show who is in them. A group chat window gains a Members
button that lists everyone in the chat, with admins marked; the list
comes from the thread's own details panel. The button stays disabled in
one-to-one chats, which have no member list. Fourth of Michal's five
chat asks from issue #20.

## v0.7.88 - 2026-11-20

Chats can be archived from inside BlindFB. The Chats list gains an
"Archive chat" action that moves the selected conversation to the
archived view; archiving asks for no confirmation because it is
reversible — the chat waits in the Archived chats view added in
v0.7.87. Third of Michal's five chat asks from issue #20.

## v0.7.87 - 2026-11-20

Archived chats have their own view. The View menu's new "Archived chats"
item lists the conversations you archived in Messenger, in the same list
shape as the inbox: Enter opens the chat, and Refresh and Load more stay
in the archived list. Second of Michal's five chat asks from issue #20.

## v0.7.86 - 2026-11-20

Chats can now load their whole history. A chat window opened on the most
recent 50 messages and Load more added 50 at a time, so reaching the start
of a long conversation took many presses. The new "Load all messages"
button in the chat window reads back to the very first message, and the
status line tells you when every message is loaded — or when Facebook
stopped loading before the start, so a partial history never pretends to
be complete. Thanks to Michal for the request. This is the first of his
five chat asks; viewing archived chats is next.
## v0.7.85 - 2026-11-19

Feeds (most recent) loads more posts much faster. Every Load more used to
reload Facebook's Most Recent page from the top and scroll past every post
already shown, so each batch took longer than the last: 40 posts took about
22 seconds, 90 posts nearly 50. Load more and the background read-ahead now
continue where the last batch stopped, so 40 posts take about 5 seconds.
"Posts by" a person continues the same way, as My posts and group posts
already did. Refresh (F5) still starts from the newest posts.

## v0.7.84 - 2026-11-19

Replying to a comment works again. Facebook renamed its reply boxes from
"Reply to <name>" to "Reply as <you>", and it still puts the person's name
in the box for you. BlindFB used to check that name against the box's
label, so every reply stopped with "The Facebook editor already contains a
draft." It now checks the name against the comment you are replying to.
Anything else already in the box still stops the send, so a real draft is
never overwritten.

Posts show their time again when Facebook scrambles it. Facebook has
started drawing a post's timestamp as single letters mixed with hidden
decoys; BlindFB now reads only the letters on screen, so the post says
"November 15 at 11:37 AM" instead of nothing.

A shared post now links to what it shares. The reader already named the
original author, but gave no way to reach them. Its links now include the
original author's profile and "Shared post by <author>", which opens the
original post.

## v0.7.83 - 2026-11-18

Posts with many comments now load all of them. Opening a busy post could
stop at the first batch of comments — 11 shown on a post with 94 — because
Facebook's post window loads the next comments when you scroll, and BlindFB
only pressed "View more comments" buttons, which that window does not have.
BlindFB now scrolls the comment pane as well, and keeps loading through
more batches before it calls a thread complete. Thanks to Michal for the
report.

Opening a post can now announce that it is ready. Two new settings beside
the list alerts — "Voice alert when a post loads" and "Sound alert when a
post loads" — say or chime "Post loaded" with the number of comments when
a post you opened finishes loading, so you do not have to keep checking
whether it has arrived; a load Facebook cut short says that too. Thanks
to Michal for asking.

## v0.7.81 - 2026-11-18

You can now post anonymously in Facebook groups that allow it. After you
choose a group for a new post, BlindFB asks whether to post with your name
or anonymously. Anonymous posts hide your name from group members, but group
admins, moderators and Facebook can still see who you are. BlindFB will not
publish the post unless Facebook has really switched it to anonymous, and an
anonymous post waiting for admin approval is reported as accepted.

Anonymous comments stay as Facebook offers them. BlindFB shows the choice
wherever Facebook's website offers it to your account. Where Facebook reserves
it for its phone app, BlindFB says so.

## v0.7.80 - 2026-11-18

Posting works again on Czech and Slovak Facebook. Writing a new post failed
with "composer did not open" and a dialog titled with your own name that held
only a Close button: BlindFB did not know the Czech or Slovak words Facebook
shows in the "What's on your mind" box, and it missed the composer card on
your profile page, so it clicked a profile header button instead. It now
recognizes the composer in Czech, Slovak and the other languages it already
knew for the Post button, on profile pages as well as the feed. Thanks to
Michal for the report.

## v0.7.79 - 2026-11-18

Reels and videos open again when Facebook is not set to English or French.
BlindFB looked for a reel's Comment button by name, so on Estonian, Russian
and other Facebook languages every reel failed with "The reel could not be
read". It now recognizes that button in any language, so the full caption,
the comments and Play video all come back. Video links that Facebook now
sends on to its reel viewer open too, in every language.

Estonian and Russian Facebook are also understood across the post reader:
sharing a post or reel, replying to comments, loading hidden replies,
translating, reacting to reels, and comments no longer end with stray words
such as "Vasta". A reader that failed to open no longer shows a second error
about a page it could not close. Thanks to Victor for the reports and debug
logs.

## v0.7.78 - 2026-11-17

Reactions work on Estonian Facebook. A reaction other than Like could land
on the post and still be reported as failed, because BlindFB did not
recognize Facebook's Estonian wording for a selected reaction. The same
gap could make Like report success without pressing anything on a post you
had not reacted to, and it is fixed too. Thanks to Victor for the report
and debug log.

When a group post offers no comment identity choice, the reader now says
why, using what Facebook itself reports for the post. A group can allow
anonymous comments while Facebook's website offers your account no choice
on that post, even though Facebook's phone app does.

## v0.7.77 - 2026-11-17

Anonymous and nickname commenting in groups can be chosen again. In groups
that allow it, Facebook puts a "Comment as, choose profile" button beside
the comment box, and that label is translated. BlindFB knew only a few
translations of it, so in other languages it reported that Facebook does
not offer identity switching for the post. The reader now finds the button
by the anonymous and nickname menu it opens, in every interface language,
and Change comment identity offers Facebook's choices. Facebook's own
"Switch to a different profile or Page" button is still never used: it
switches your whole account, not just the comment. Thanks to Victor for
reporting it.

The comment sort switch from v0.7.75 now works. Facebook's "All comments"
menu item carries a description line under its name, which the reader did
not expect, so posts stayed under "Most relevant". A busy post whose
comments Facebook does not finish loading now opens with the comments that
did load and says so, instead of failing to open. The Clear field button
is translated into French, Russian and Estonian.

## v0.7.75 - 2026-11-16

All comments on a post are shown now. Facebook opens a post's comments
under its "Most relevant" sort, which silently hides comments it ranks
low: a post counting 18 comments listed only 12, with no "View more
comments" button left to press for the rest. The post reader now switches
the sort to "All comments" first (in every interface language it knows,
including Czech and Slovak) when the sort control is there and
unambiguous, then loads the batches as before. A load-more button that
Facebook does not answer now reports that not all comments loaded instead
of handing back a shortened list as if it were complete. Thanks to Michal
for reporting it.

## v0.7.74 - 2026-11-16

Adding a friend works again on non-English Facebook. The backend's friend
button labels knew only English, Vietnamese and French, so on Michal's
Czech interface an existing friend's "Přátelé" button matched nothing and
choosing Add friend failed with "no Add friend button on this profile" —
for a person already in his friend list. The Add friend, Friends and
request-sent labels now cover every language the post composer knows,
including Czech and Slovak, the profile check waits for the header button
instead of racing it, and an unrecognized profile now names the buttons
it actually shows in the error (backend 0.1.5-blindfb.76). Thanks to
Michal for reporting it.

## v0.7.73 - 2026-11-16

A reel someone shared now names its creator in the news feed. A shared reel
read as just the sharer ("Brandon Bracey"), not "Brandon Bracey / Costas
Menegakis" as shared posts do. The home feed puts the reel's author in a
deeper heading than a shared post's, which the backend did not read; it now
does (backend 0.1.5-blindfb.74).

## v0.7.72 - 2026-11-16

Replying to a comment works again on Czech and Slovak Facebook. The Reply
button there reads Odpovědět / Odpovedať, which BlindFB did not recognise,
so every reply failed with "The selected comment has no unique Reply
action. Nothing was sent." Issue #30 taught those languages to the "View
replies" and "View more comments" buttons but not to the Reply action
itself; the Reply patterns and the comment action words now include them,
with tests. Thanks to Michal for reporting it.

Help, About is now a dialog with a button for each link: GitHub, Forgejo,
the projects site, the Telegram channel and the full credits. Tab reaches
each one and Enter or Space opens it; before, they were text in the About
box that no key could reach.

## v0.7.70 - 2026-11-16

The Search dialog gains a Clear field button next to Search and Cancel.
Pressing it empties the query box and returns focus to it.

A group audit found and fixed several group issues. Posting to a group
now reports its published receipt instead of "may have been published"
(the backend fix shipped as backend 73). Load more in a group window
continues the existing group scan instead of reloading from the start,
like My Posts.

## v0.7.69 - 2026-11-16

Reactions on Reels and video posts now find Facebook's reaction controls after
they receive focus, including the renamed control for changing an existing
reaction. Like works directly without opening the reaction picker, and an
expired reader can recover before setting the requested reaction again.

Load more in My posts continues the existing profile scan instead of loading
the profile from the beginning for every batch. Posts read beyond the requested
count are retained for the next batch. Refresh starts a fresh scan.

The Windows installer now reads the executable from the packaging build folder,
fixing the release failure after packaging builds moved to their own folder.

## v0.7.68 - 2026-11-15

The group window gains a Photos list: every photo in the group's Media
tab, newest first, with Enter opening it in the reader. Photos load in
the background behind posts and members, like the rest of the window,
and Load more fetches further ones. French, Russian, and Estonian
include the new controls.

## v0.7.67 - 2026-11-15

Choose Groups in the new-post Audience dialog to publish to one of your joined
groups. The native picker supports keyboard navigation, type-ahead, loading more
groups, and retrying a failed read. It loads independently of the main groups list.
Photos and videos use the same posting flow. Publication messages name the group
and explain when a post may be waiting for admin approval or needs checking before
you retry.

File, New group creates a Facebook group with a name plus Public or Private
privacy (Private can also be Visible or Hidden); creation is only confirmed by
landing on the new group's own page, and no invitations are sent automatically.
The Groups list context menu invites friends to a joined group by exact full
name, one per line; a name must match exactly one friend or no invitations are
sent. French, Russian, and Estonian include all of the new controls and messages.

## v0.7.66 - 2026-11-15

Copied text no longer vanishes when BlindFB closes. Every copy in
the app — a post, a comment, a link, a chat message — was written
to the clipboard in a way that left the text owned by BlindFB
itself, and Windows throws that away the moment the app exits, so
a copy was gone before it could be pasted anywhere. Copies now go
through one helper that hands the text to the system for good
before the copy is reported, the same fix already shipped in
BlindRSS and BlindRadio.

## v0.7.65 - 2026-11-15

Group post readers show the current comment identity and Facebook's restrictions.
Change comment identity opens accessible choices and nickname setup when Facebook
offers them. Changing identity keeps the comment draft and reply target. Sending
checks the displayed identity again and stops if Facebook changed it.

## v0.7.64 - 2026-11-15

Messages send again to people whose chat Facebook moved to end-to-end
encryption. Facebook keeps the old conversation read-only and puts a
Continue button where the message box was, so sending said "error: no
composer". BlindFB now presses Continue, which opens the secure chat with
the same person, and sends there.

Error dialogs no longer start with "error:", and BlindFB stops updating
its window behind an open error dialog until you close it.

Your reaction to a post stays shown after you like a comment in the
reader. Liking the comment re-read Facebook's page, which still showed the
post before your reaction, and that older state replaced it.

Posting works on Estonian Facebook accounts, and deleting a post there
too. A post with blank lines between paragraphs is no longer reported as
failed after it was published. If Facebook's post dialog stays open after
Post, the message now names what the dialog shows.
Backend v0.1.5-blindfb.68.

## v0.7.63 - 2026-11-15

Backend downloads now follow the version pinned by the app. Version 0.7.62
advertised backend .67 but downloaded .66, leaving its posting fixes uninstalled.

Estonian Facebook reaction labels are recognized independently of BlindFB's
interface language. Comment Like actions and selected post reactions now
recognize Meeldib and the other Estonian reaction names.

## v0.7.62 - 2026-11-15

Liking comments works on a Russian Facebook account, and on comments you
already reacted to. BlindFB knew only the English, French and Vietnamese
names of a comment's Like button, and none for a comment you had given
Love or another reaction ("Remove Love"), so it said "The selected comment
has no unique Like button". Any failed attempt also lost the post's page,
so the next one said "page expired; reopen explicitly". BlindFB now
reopens the page and never presses Like twice by mistake.

Hear your reaction to a comment. A comment you reacted to ends with
"Liked" (or "React: Love" and so on) in the comments list, and its
context menu says Like, Unlike or Remove your reaction. The React submenu
in the feed's, a group's and the reader's context menu names your current
reaction and checks it, like the React button already did.

Russian comments read cleanly: their time ("8 ч.") is recognised, and
Reply and Edited are no longer read as part of the comment's text. Replies
load on Russian pages too ("Посмотреть 2 ответа").

Posting holds on longer when Facebook is slow to answer. BlindFB now
listens for Facebook's answer from the moment it presses Post, waits up
to two and a half minutes for it, and if it still cannot confirm the
post it leaves Facebook's page open so the post can finish. Deleting a
post works on a Russian Facebook account.
Backend v0.1.5-blindfb.67.

## v0.7.61 - 2026-11-14

Posting again works for slow connections. After pressing Post, BlindFB
waited 15 seconds for Facebook to answer, then gave up: "Facebook may
have published your post, but BlindFB could not confirm it." That
aborted the post before Facebook finished: it never appeared in
My posts. BlindFB now waits a minute for the answer, and follows
Facebook's own resubmitted post instead of failing on it.
Backend v0.1.5-blindfb.66.

## v0.7.60 - 2026-11-14

Posting with an audience works on slow connections and in more
languages. Facebook loads the post window and the audience list the first
time you use them, and on a slow connection BlindFB stopped waiting too
soon: "composer did not open" or "audience option not found". It now waits
longer and clicks again once. Facebook's new audience list, where each
choice is wrapped twice, no longer counts one choice as two. If the list is
in a language BlindFB doesn't know, it picks Public, Friends or Only me by
position, then checks that Facebook shows that choice before posting.
Reactions work on a Russian Facebook account. The React button says
Liked or React: Love (and so on) when you have already reacted. Before,
BlindFB said "the reaction did not land" even though the reaction was set,
and removing a Like failed.
Backend v0.1.5-blindfb.65.

## v0.7.59 - 2026-11-14

Hear your current reaction without opening the reaction picker. The feed's
React button says Liked or React: Love, Care, Haha, Wow, Sad or Angry when
Facebook exposes that state. The full-post reader has the same button,
with your current reaction checked in its menu. Successful changes and
removals update the label immediately, including cached post lists.
Unknown states keep the neutral React label rather than guessing.
Creating a Public post works with Facebook's replacement audience dialog.
BlindFB ignores retained hidden audience panes and confirms the choice with
Done, never with the last button in the old composer.
Backend v0.1.5-blindfb.62.

## v0.7.58 - 2026-11-14

Follow people without a friend request. A profile's context menu (and a
commenter's) has Follow and Unfollow, like Facebook: their public posts
reach your feed, and no friend request is sent. It works whether Facebook
shows Follow as a button (public figures), in the profile's "…" menu, or
— for a friend — in the Friends button's menu. Already following, or not
following, is reported instead of pressing anything.

New posts are announced. With voice or sound alerts on, BlindFB says or
chimes that your post was published, instead of only writing it in the
status bar.

The Mac app opens. A downloaded copy said it "is damaged and can't be
opened": only its program was signed, not the app around it, so macOS
saw a broken signature. The whole app is now signed. BlindFB is still
not notarized by Apple, so the first time macOS asks: open System
Settings, Privacy & Security, and press Open Anyway (or run
`xattr -dr com.apple.quarantine /Applications/BlindFB.app` once).

The Facebook post menu is stricter about which post it works on: on a
post's own page it goes only by that post's own date link, re-checks it
during the press, and reports an error when Facebook opens no menu.
Backend v0.1.5-blindfb.59.

## v0.7.57 - 2026-11-14

The Facebook post menu, on a post's own page, works only on that post.
A post that moved or was removed can send its address to the author's
profile, and the menu then opened the first post there; now BlindFB
checks the page shows the post you chose and presses nothing otherwise.

Fixes from a code review of the backend:

- Selling on Marketplace no longer says "listed" when Facebook did not
  confirm the listing. If Publish was pressed but nothing confirmed it,
  BlindFB asks you to check Your listings before trying again.
- A message to a seller counts as sent only when a new copy appears and
  the message box empties, not because the same words are already in
  the chat.
- Joining a group whose questions are all choices now finds and answers
  them, and answers go to the questions in the order the form shows.
- People search with the friends filter waits for the filter to apply,
  and a post found by search is no longer labelled a photo.
- Unlocking encrypted chats has time for Facebook's full PIN check, and
  a restore still running in the background is not interrupted by the
  next thing BlindFB reads.

Backend v0.1.5-blindfb.57.

## v0.7.56 - 2026-11-14

The Facebook post menu can no longer open another post's menu. While
BlindFB pressed a feed post's "Actions for this post" button, Facebook
could reuse that card for a different post, and the rest of the press
went to the new one — so Save, Hide or Report could land on the wrong
post. Every step of the press now checks the card still shows the post
you chose, and stops if it does not. Backend v0.1.5-blindfb.56.

## v0.7.55 - 2026-11-14

Comments and reel captions no longer break lines in the middle of a word
or sentence. Facebook splits one line of text over several pieces — a
mention, a hashtag, a phrase it translated — and the reader started a new
line at each piece, so "without the waterfall" could read as "with",
"out the wat", "er", "fall". Lines now end where Facebook's own lines end.

Replies name the person they answer. A reply to a reply joins the thread
of the first comment, so the reader said it answered that comment's
author; it now uses the name the reply starts with. A link preview inside
a comment no longer repeats its title.

Sale posts show their price. The price, place and item title of a post
offering something for sale sit in a card under the photos, which the
reader skipped; they now follow the post text, like a shared link's title
does. A group you have not joined no longer adds "· Join" to its name.

"See more" is pressed in any Facebook language. It was only known in
English, French and Vietnamese, so posts, comments and reel captions in
other languages stayed cut short. A reel caption whose "See more" comes a
moment late is also waited for.

Translate, in the post reader (button, or the post's context menu), uses
Facebook's own translation for the post and every comment that offers it.
Press it again for the originals.

New posts, comments and Marketplace descriptions are written in a
multiline box. The old one-line box read a long post as one line and kept
only the first line of pasted text. Enter now starts a new line; Tab moves
to OK. OCR an image says what it is for when it asks for the picture, and
lists picture files first. Backend v0.1.5-blindfb.55.

## v0.7.54 - 2026-11-13

Group's posts has a keyboard shortcut entry. It was only in a post's
context menu before, so File, Keyboard shortcuts could not assign it a
key. It is now in the Post menu and in the shortcut settings, with no
shortcut by default — set your own there and it works right away.
Backend v0.1.5-blindfb.55.

## v0.7.53 - 2026-11-14

Saved posts are in the Views list, right after Places. The view reads
your saved posts like the feed's posts, so Enter opens the reader and
react, comment, share and the Facebook post menu work on them. Saving
and unsaving a post happens in the post's own Facebook menu, as before.

"Post not found" no longer freezes BlindFB. The reader, group and chat
windows are modal, and the results timer could pop an error box behind
the modal, parented to the main window, where nobody could reach it.
Those popups now open on the window that is already up, and the app stays
responsive while they are handled. Backend v0.1.5-blindfb.55.

## v0.7.52 - 2026-11-14

Long comments read in full. Facebook cuts long comments short behind
"See more", and the post reader pressed those buttons only before it
loaded more comments and replies, so comments that arrived with "View
more comments" or "View replies" stayed cut off. The reader now presses
"See more" again after loading them.

Photo posts open in the reader with their whole caption. A photo shared
on its own (a /photo/ link) has no post markers, so the reader said "The
post could not be read". It now reads the photo's side panel: the poster,
the full caption and the comments.

Facebook post menu is safer: it only works on posts, stops pressing as
soon as BlindFB stops waiting, and never opens the menu of a different
post when Facebook reuses a card. Backend v0.1.5-blindfb.54.

## v0.7.51 - 2026-11-13

Facebook's own post menu is in BlindFB. Post, Facebook post menu (also in
the context menu of feed and profile posts) shows what Facebook offers for
that post, in its own wording: Interested and Not interested, Save, turn on
notifications, Snooze, Hide all, Report and more. Whatever an item opens next
— More options, or each screen of a report — shows as the next list, until
Facebook is done. Interested and Not interested only exist on a post's card in
the live News feed, and Facebook keeps only the last 10 to 25 posts of that
page. So the News feed now reads the next 10 posts when you are within three
of the end, instead of 30 at once, and the posts you are reading keep those
two items. Other posts, and Feeds (most recent), get the post's own menu.

Login verification requests work. Enter on a "Someone's trying to log in"
notification reads the request — the device, place and time — and shows
Facebook's two answers. "No, it's not me" is selected first, as Facebook
advises when you are unsure. BlindFB presses the one you choose and tells you
what Facebook said.

Shared posts read in full in the feed and in posts lists: your words first,
then the original post. Facebook puts the two in separate blocks, and lists
read only the first. Backend v0.1.5-blindfb.53.

## v0.7.50 - 2026-11-13

Signing in from Microsoft Edge or Brave works on Windows again.
Current Edge and Brave encrypt their Facebook cookies app-bound
(v20), which only the browser itself can decrypt, so the Windows
cookie-file import could never read them — the same reason Chrome
already used a different path. When the cookie-file import cannot
produce a session, BlindFB now falls back to importing through the
browser's own debugging endpoint (tick "Allow remote debugging" if
the browser asks), and the sign-in dialog says so. That import now
moves the cookies over the browser's websocket itself: handing the
backend only a port made it rediscover the socket through an address
current Edge and Brave answer with 404. If both imports fail, the
error keeps both causes instead of only the last one. Verified live
on a machine signed in to Facebook in both browsers: Brave and Edge
imports, authenticated profile and feed reads, and the sessions
surviving a restart of BlindFB's dedicated browser.

## v0.7.49 - 2026-11-13

A shared post no longer reads as if you wrote it. In the News feed, Feeds,
your profile and other people's posts, a shared post now names the sharer and
then the original author, for example "Brandon Bracey / Tanya Warner". The
post reader names both as well. Facebook marks the original author's name
differently from the sharer's, so BlindFB had been reading only the sharer.

Sponsored posts are labelled again: the row says "Sponsored" right after the
advertiser's name. Facebook now draws the "Ad" label, and many post times, as
pictures of text, so BlindFB had stopped spotting ads, and those posts had no
time. Both are read again. Backend v0.1.5-blindfb.47.

## v0.7.48 - 2026-11-13

Comments with replies now load in full (issue #30, Michal's report).
The post reader pressed Facebook's "View replies" buttons only in
English, French and Vietnamese — the languages it knew — so on a Czech
or Slovak Facebook (Michal's) the buttons never matched and replies
stayed hidden, exactly like the audience picker before issue #20 taught
it those languages. The reader now knows the Czech and Slovak reply
buttons in every count form, and it also presses "View more comments"
(in every language it knows) so later top-level comments load too
instead of the list stopping at Facebook's first batch while the
post's comment count kept counting replies and later comments. No
backend changes.

## v0.7.47 - 2026-11-13

Feeds (most recent) loads new posts as fast as the News feed now. It
now reads ahead in the background after its first page, like the News
feed's read-ahead, instead of making every Load more re-scroll from the
top in the foreground — which got slower the further down the list you
went. No backend changes.

## v0.7.46 - 2026-11-13

Group membership questions now work from BlindFB. When a group's
participation review opens instead of posting your comment, its questions
appear in a native form: the group rules, exact answer choices, and text
boxes, with only one Submit. Cancelling keeps your comment draft, and a
failed submission reopens the form with your answers intact so you can fix
them — nothing is ever resent on its own. A post page that the backend
lost (restart or reconnect) now reopens the same post for reading instead
of failing. No backend changes.

## v0.7.45 - 2026-11-12

Windows installer: `BlindFB-Setup.exe` installs BlindFB for your account
only, with no administrator prompt, to
`%LOCALAPPDATA%\Programs\BlindFB`, adds a Start menu shortcut and an
entry in Installed apps, and offers to start BlindFB at the end.
Uninstalling removes the program and keeps your sign-in and settings.
`BlindFB.zip` stays as the portable copy. Notifications about several
posts at once open the whole list: Enter on "Maria Saieva shared 9 posts"
opens her posts, where each one opens with its comments like the News
feed, and "A group has 5 new posts" opens that group's posts. Facebook
links only one of the posts, so those notifications opened a single post
before. Links in comments and posts to other sites whose address
contains "hashtag" or "comment_id" are listed again. Backend
v0.1.5-blindfb.46: groups, events, pages and places keep details that
appear while scrolling, skip hidden links, keep names whole and no
longer list "View group" as a detail; removing a reaction works in
languages whose "Like is on" label starts with the Like word (German);
error messages about the post composer never include your draft; French
authors named like a weekday are no longer read as the time; a large
group member list on a slow page no longer times out and loses every
row.

## v0.7.44 - 2026-11-12

Post reader: the links list now holds a profile entry for each name in
the post's header, such as "Profile of The Sibling Groupchat" for the
page a group post was shared from, and the person who posted it. Enter
on one closes the reader and opens that profile in BlindFB, like View
profile on a comment; other links still open in the browser. Faster
reads with backend v0.1.5-blindfb.45: Facebook keeps a zero-size loading
indicator on pages that finished loading, and the backend took it as a
page still loading, so every list shorter than the number asked for
waited out its full time limit. Notifications took 27 seconds on every
read, including the background alert check every two minutes; they now
take about 3.5 seconds. Short friend, group and chat lists end sooner
too.

## v0.7.43 - 2026-11-12

Group window: group posts have a context menu (Applications, Shift+F10
or right-click) with the main list's post actions: open, share, comment,
react, author profile, author's posts, message author, copy text, copy
link and open on Facebook. Share, comment and react open the post over
the group window and act once it loads. The posts and members lists end
with a Load more row once a full batch has arrived (50 more posts or 500
more members per press). Type-ahead in lists: typing "brando" within a
second per letter moves to the first row starting with it, in the main
list, the group window's posts and members, and the post reader's
comments; Windows' own lists matched only the first letter. Groups load
like the News feed: they are read in the background at startup, and a
full first page reads ahead to 100 groups without Load more. Backend
v0.1.5-blindfb.44: members of a large group no longer stop near
476 (the scroll time grows with the number asked for).

## v0.7.42 - 2026-11-12

Group posts open again. Enter on a post in a group window waited about
a minute and then failed with "This item has no supported Facebook post
URL": the group window's background reads (50 posts, 500 members) held
the only job worker, and its post links were relative paths the reader
rejected. Group reads now run beside other work like section reads, the
links are made full addresses, and the post opens over the group window,
so closing it lands back on the same post. Comments read shorter: the
hidden full date ("Thursday, November 12, 2026 at 3:48 PM") no longer
starts every comment, and a reply reads "Bob to Ann: text — 2h" without
repeating Ann's name. Backend v0.1.5-blindfb.43: group post authors no
longer repeat with the Follow button ("Parker Hankins / Parker Hankins ·
Follow" is now "Parker Hankins").

## v0.7.41 - 2026-11-12

Fixes from the second feedback mail. Updating from the File menu no
longer reopens the old version: the hidden installer step could fail
silently (an app started from PowerShell 7 handed Windows PowerShell
the wrong Archive module, and a closed BlindFB could linger as a hidden
process that kept blindfb.exe locked), then relaunch the copy it had
not replaced. The installer now uses Windows PowerShell's own modules,
retries while the file is locked, ends leftover copies, and keeps the
download until it is unpacked; closing BlindFB now always ends the
process. Updates and the backend download fall back to the GitHub
mirror when Forgejo fails, which covers the HTTP 500 seen from Backend,
Install or update backend. New File > Keyboard shortcuts gives any menu
command a shortcut, or changes or removes one, and covers the post
reader's comment keys (copy, copy all, open link), so a shortcut taken
by a screen reader add-on can move. Russian and Estonian are now fully
translated, French covers the new strings. The show/hide hotkey no
longer floods the startup log when another program holds it. Install
this one by hand if the in-app update keeps reopening v0.7.40: that
copy still has the old installer step. No backend changes.

## v0.7.40 - 2026-11-12

Six requests from the feedback mail: Ctrl+C copies the selected
comment, Ctrl+Shift+C copies the post and all comments, and
Ctrl+Enter opens the first link in a comment (the Links list already
did this via Tab). The feed's item menu now offers Group's posts on a
group post, opening the group's own posts view instead of resolving
the author and failing. The video volume slider is remembered across
videos and launches. Sound alerts for new notifications and unread
chats were already shipped (View > Sound alerts). Help > Language
adds Russian and Estonian starter catalogs; untranslated strings fall
back to English, and `cargo xtask i18n` now refreshes every catalog
under `app/locale`. No backend changes, so no facebook-cli PR.

## v0.7.39 - 2026-11-12

The show/hide hotkey is now Alt+Ctrl+F and can be changed: File >
Show/hide hotkey offers presets (Ctrl+T, Alt+T, Ctrl+Alt+T,
Ctrl+Shift+T, Alt+F9) and Off, so it no longer fights Chrome for
Ctrl+T. The new shortcut applies right away.

## v0.7.38 - 2026-11-10

Sending a message no longer fails with "Messenger dialog blocks input" on
some chats (seen on group chats). Facebook keeps its closed Notifications
panel on the page as a hidden dialog, and the backend mistook it for a
prompt blocking the message box. Only a dialog that is actually showing
blocks sending now. Ships with backend v0.1.5-blindfb.42.

## v0.7.37 - 2026-11-08

Updates move to Forgejo. The in-app updater now checks Forgejo releases (via
the project's ship-shape fork, which makes the API base URL configurable),
and the managed facebook-cli backend downloads from Forgejo too. Install
this one manually: older builds read GitHub, which is suspended. No app
changes otherwise.

## v0.7.36 - 2026-11-08

BlindFB gets its own permanent signing key (public key F806D88DE00499EF),
replacing the temporary v0.7.35 key from the Forgejo move. Every product now
signs with its own key, and every secret and password lives in the owner's
key store, so a lost machine never breaks releases again. Install this one
manually: v0.7.35 verifies with the old key and cannot offer this update.
No app changes since v0.7.35.

## v0.7.35 - 2026-11-08

Update signing rekeyed. BlindFB's original minisign secret existed only as
a GitHub Actions secret and was lost with the GitHub account suspension, so
this release starts a new signing key (public key F69FBB62D15E51DB). Builds
of v0.7.34 and older cannot verify this or later releases - install this
one manually; updates work normally from here. Also carries the v0.7.34
fixes, which never shipped publicly: Reels and Places in Views (issues #28
and #29, reported by MichalSuchy). Backend v0.1.5-blindfb.41.

## v0.7.34 - 2026-11-08

Fixes Reels and Places in Views (issues #28 and #29, reported by
MichalSuchy). Backend v0.1.5-blindfb.41.

- Places no longer always comes back empty. The places page is a
  legacy city directory with no main landmark on it, and the backend
  waited for its list inside that landmark, so nothing could ever
  appear. Places now lists the directory's "Things to do in …" city
  pages, gathered from the whole page.
- Reels no longer comes back empty when Facebook itself is not in
  English, French or Vietnamese. The reel card was recognised by its
  English-style "Comment" button wording, so in any other language no
  card was ever found. The card is now also recognised by its shape:
  the video's container that holds the author's link and the action
  buttons, whatever language they are in.

## v0.7.33 - 2026-11-08

The Author profile's last row (issue #27, reported by MichalSuchy).
Backend unchanged, v0.1.5-blindfb.40.

- The last row of a profile read as a bare "actions" and pressing
  Enter on it did nothing. That row lists the actions Facebook shows
  on the profile; it now reads in full, as "Actions: …", and Enter on
  it opens the person's actions menu (posts, message, add friend,
  open on Facebook).
- Enter works on every profile row now: the name opens the person's
  posts, the address row opens the profile in your browser, and the
  information rows say they are information only instead of staying
  silent. A profile's context menu (Applications or Shift+F10) offers
  the same actions as a friend's: posts, message, add friend, and
  open on Facebook.

## v0.7.32 - 2026-11-08

Fixes the system tray from v0.7.31 (issue #26, reported by MichalSuchy).
Backend unchanged, v0.1.5-blindfb.40.

- Ctrl+T now restores as well as hides. It was only a menu shortcut, and a hidden window receives no menu shortcuts; on Windows it is now a system-wide hotkey, so the same Ctrl+T brings BlindFB back.
- Opening the tray icon's right-click menu no longer crashes BlindFB — the menu was being freed while the icon still pointed at it.
- Quitting BlindFB now removes its tray icon instead of leaving a ghost icon behind.

## v0.7.31 - 2026-11-07

Two requests from MichalSuchy (issues #25 and #26).
Backend v0.1.5-blindfb.40.

- Events, Pages and Places join the Views list (and the View menu).
  Events and Places open on Facebook in your browser; a Page opens
  its posts in BlindFB, like a profile. The backend learned three
  new commands — events, pages and places — that read each section's
  own page the way Groups already did.
- Hide BlindFB to the system tray and bring it back: Ctrl+T or
  File > Hide to system tray hides the window; double-click the
  tray icon, or use its Show / hide menu item, to toggle it back.
  The tray menu also has Exit.

## v0.7.30 - 2026-11-07

Search works the way it should (MichalSuchy's report, issue #24).
Backend v0.1.5-blindfb.39.

- Search results no longer read "(no link)". People, pages, groups,
  events and places were marked unopenable even though Enter opened
  them; the mark now appears only on a result that truly has nothing
  to open.
- Every search result's context menu can open it on Facebook in your
  browser, and people and pages gained a Posts item, so you can read
  someone's posts straight from the results. The backend now sends
  each result's own web address along, which is what makes this
  possible.
- Back from a search result restores the results list. Before, it
  landed on an empty list with no way back short of searching again.

## v0.7.29 - 2026-11-07

The translation engine moves to patois 0.3, the release its author
announced for other apps to adopt. Backend v0.1.5-blindfb.38,
unchanged.

- Your translations are untouched: the French catalog is the same
  file with the same words, now read by patois 0.3. The libraries
  that share the catalog moved with it (wx-utils 0.5 for the dialog
  helpers, ship-shape 0.6 for the update checker), so their text
  follows the same language setting as the rest of the app.
- Under the hood, translatable strings are now plain function calls
  instead of macros. That is the form standard gettext tools such as
  Poedit collect, which is how the next language gets added.

## v0.7.28 - 2026-11-07

Links inside comments, and release notes that say what changed.
Backend v0.1.5-blindfb.38.

- New: browse the links in a comment. In the post reader, selecting a
  comment that has links points the links list at that comment — its
  title says whose links they are — and the comment's context menu
  gains the same Links submenu as the post's. In the comments list
  view, a comment's links join the link list under its details.
  Facebook only shows a trimmed label for a link inside a comment, so
  the real address used to be lost; BlindFB now carries it, with
  Facebook's redirect unwrapped and tracking parameters stripped.
- Release notes are now the per-version sections of this changelog,
  the way BlindRadio ships them: Check for updates shows what actually
  changed instead of an empty page. The notes for v0.7.21 to v0.7.27
  have been filled in on GitHub too, and from now on a release whose
  section is not written does not publish.

## v0.7.27 - 2026-11-07

News feed cursor (issue #23): opening an author's posts or profile
from the feed and coming back with Escape landed on the first feed
item. Each list's cursor is now remembered when the list is left —
before its rows are cleared for the next list — so Back returns to
the item you were on. Backend v0.1.5-blindfb.37 (unchanged).

## v0.7.26 - 2026-11-06

Comments (issue #22): replies hidden behind Facebook's "View replies"
buttons now load automatically when a post opens, and each reply row
names the comment it answers. After you send a comment, the reader
lands on your new comment in the list so you hear it read back, and
commenting from the list views now says "Comment sent." and refreshes
an open comments view instead of a bare "Done". Backend
v0.1.5-blindfb.37 (unchanged).

## v0.7.25 - 2026-11-06

Opening a post in the reader, and sending a comment from it, failed on
Windows with "could not run fb.exe: The filename or extension is too
long" and your draft was kept. The reader's script had grown past
Windows' 32,767-character command-line limit, so the backend never
started. Long reader scripts are now sent to the page in pieces and
run whole. Backend v0.1.5-blindfb.37 (unchanged).

## v0.7.24 - 2026-11-06

Posting and the feed, fixed for non-English interfaces (issues #20 and
#21, thanks Michal). Backend v0.1.5-blindfb.37.

- Posting failed with "audience option not found" whenever Facebook was
  not in English, French or Vietnamese: the backend's audience picker
  only knew those languages. It now knows every language the Post
  button knows — Czech and Slovak first, then the rest.
- Sponsored and suggested feed rows that carry no link to open no
  longer appear in the feed list. They could not be opened, reacted to
  or commented on, so listing them only dead-ended on Enter.

## v0.7.23 - 2026-11-06

BlindFB in French (thanks math65). Backend v0.1.5-blindfb.35.

- New: the whole interface — menus, dialogs, lists and messages — in
  French, chosen from the same language setting as the other
  translations.
- The backend reads French Facebook pages: times, counts, the verified
  badge, presence and Marketplace, plus the long French reaction labels
  ("J'aime" and its selected form).

## v0.7.22 - 2026-11-06

No console window on Windows. The app is now linked as a Windows GUI
application, so launching it no longer opens a command prompt window
beside it — the same fix as the other apps. Backend v0.1.5-blindfb.34
(unchanged).

## v0.7.21 - 2026-11-05

List-loaded voice and sound alerts. Backend v0.1.5-blindfb.34 (unchanged).

- New: View > Voice alert when a list loads and View > Sound alert when a list loads (issue #17, thanks Michal). When a list you opened finishes loading, the voice alert says its name and how many items it has — for Load more, how many new items arrived and the new total — and the sound alert plays a short chime. Turn on either one, or both, separately from the notification alerts. Both start off, and each choice is remembered. Turning one on plays it once, so you know it works.
- Background reads never announce: sections warming up at launch, the News feed reading ahead, and a cached section refreshing itself all stay silent. Only a list you are waiting for announces.

## v0.7.20 - 2026-11-05

Voice and sound alerts, and Author's profile can no longer open the wrong person. Backend v0.1.5-blindfb.34.

- New: View > Voice alerts and View > Sound alerts (issue #11). While BlindFB is open, they tell you about new notifications and unread chats. Voice alerts read the notification or the message aloud with your system's voice, separately from your screen reader, and also show it in the status bar. Sound alerts play a short chime. Turn on either one, or both. Both start off, and each choice is remembered. Turning one on plays it once, so you know it works.
- When an alert is on, BlindFB checks Facebook every two minutes in the background, and never ahead of something you opened. Nothing that was already there when you turned alerts on is read out. When several things arrive at once, the first three are read, then how many more. A check that fails, for example while Messenger is locked, stays silent and tries again later.
- Author's profile and Author's posts could open the wrong person for a post whose author has no profile link. BlindFB took the first profile on the card, which could be someone named in the post or in a comment. Now only the post's header counts, and a post without an author link falls back to searching by name as before.
- Alerts on Windows, including speech, sound and the checks, were tested on this release. On macOS and Linux they use the system's `say` and `afplay`, or `spd-say` and `canberra-gtk-play`, which were not tested there.

## v0.7.19 - 2026-11-05

Comments and replies with emoji are confirmed and read properly. Backend v0.1.5-blindfb.31. This release also brings the fixes listed under v0.7.16 and v0.7.17, which were never published on their own because their backend builds failed.

- If you installed v0.7.18, please update. It was online for about two hours on November 5 and then withdrawn, because it asked for a backend version that had not been published, so the backend could not be downloaded. This release uses one that exists.

- A comment or reply could go through while BlindFB said "Submission was not confirmed in the selected thread" and kept your draft. Facebook draws most emoji as pictures, so the text BlindFB read back was missing them and did not match what you wrote. If you saw this error, check the post before sending again: your comment is probably already there.
- Confirmation now compares the words of your comment, so other changes Facebook makes don't cause the same error, such as turning :) into an emoji, shortening a link or cutting long text behind See more. It still waits until Facebook has accepted the comment, not just while it shows "Posting...".
- Comments in the post reader keep their emoji. Before, they were dropped, an emoji in a sentence split it across two lines, and a comment that was only an emoji looked empty.
- Tested by sending a real comment and a real reply with an emoji on live Facebook, then deleting them. Replying to someone else, where Facebook starts your reply with their name, was tested on live Facebook only up to the point of sending.

## v0.7.17 - 2026-11-04

Cursor position, author actions and post details in the News feed. Backend v0.1.5-blindfb.29.

- Coming back to a list (Back, or returning from a post's comments) put the cursor on the first item instead of the item you were on (issue #15). Each list now remembers its selected item and restores it when you return.
- Author's posts and Author's profile on a shared post in the News feed failed with "no person matches" (issue #14). The author line of a shared post names two people, and searching for the whole line matches nobody. The menu now acts on the poster, the first name. Posts whose author link the backend reads keep using that link directly, as since v0.7.16.
- The details pane's Time line could be empty (issue #16). The backend now falls back to the timestamp link's own text when neither of its other time sources reads. The counts line now names each number: "Reactions: 0, comments: 0, shares: 0" instead of a bare "0/0/0".

## v0.7.16 - 2026-11-04

Author's profile and Author's posts work on group posts in the News feed. Backend v0.1.5-blindfb.28.

- On a group post in the News feed, Author's profile failed with "profile not found / not accessible" and Author's posts failed with "page did not load" (issues #12 and #13). A group post's author line merges the group name into the author's name, so looking the person up by that name could not work.
- Feed posts now carry the author's own profile link, the same way comments already did. Author's profile, Author's posts, and Add friend use that link directly instead of searching by name, which also means a common name can no longer open the wrong person's profile or posts.

## v0.7.15 - 2026-11-04

Replying to a comment works again. Backend unchanged, v0.1.5-blindfb.27.

- Replying could fail with "No unique editor inside the selected comment thread. Nothing was sent." Facebook now draws the reply box beside the comment instead of inside it, and BlindFB only looked inside. It now uses the box Facebook focuses when you press Reply, and refuses it unless it belongs to the thread you selected.
- A top-level comment could fail with the same error when any reply box was open on the post, including one left open by a failed reply. BlindFB now tells the post's own comment box apart from reply boxes.
- When you reply to someone who has replies under their comment, or to a reply, Facebook starts your reply with that person's name. BlindFB used to treat the name as an unsent draft. It now keeps the name, as Facebook does, and types your words after it. Text you left in the box yourself is still never overwritten.
- A sent reply could be reported as unconfirmed when it landed under the thread's top comment, or when Facebook removed its reply box after sending. Both now count as sent.
- All of this was checked on live Facebook up to the point of sending, on posts with and without open threads. No comment was actually published in testing, so please report it if a reply goes through but BlindFB says it could not confirm it.

## v0.7.14 - 2026-11-04

Posts that were published no longer come back as errors. Backend v0.1.5-blindfb.27.

- A post could report "post may have been published, but no verified receipt: unique creation identity missing" and still publish. Facebook sometimes accepts a post and publishes it moments later, and the backend read that as a failure. It now waits up to a minute for the post to appear. If the post is still not there, BlindFB says Facebook accepted it and you do not need to post it again.
- A post containing an emoji could report the same kind of error, because Facebook draws most emoji as pictures and the check compared only the text. The check now counts them. Post text in the news feed and the post reader keeps its emoji for the same reason.
- If Facebook's first attempt to publish failed and Facebook retried by itself, the backend reported failure while the retry went through. It now waits for the retry.
- When BlindFB really cannot confirm a post, the message now says in plain words to check My posts before posting again, instead of naming a command-line tool.
- A successful post now says "Your post is published." instead of showing the backend's raw result line.

## v0.7.13 - 2026-11-03

Posting opens the real composer on more accounts, and a new debug report makes other problems easier to fix. Backend v0.1.5-blindfb.22.

- Posting could fail with "Post button not found; nothing was posted", depending on how your profile is laid out. On some layouts the backend can open the "Share a thought" note dialog instead of the post composer. It now finds the composer by its layout in any language and refuses any other dialog before typing. The fix was reproduced and tested with a stand-in page, not on an affected account, so please report it if the error continues.
- The Post button is found in any language, and a Next step before Post is followed. When a post can't continue, the error names the dialog, the page language and the visible buttons, never your text.
- Help has a new Debug logging checkbox and Save debug report. Check the box, repeat what failed, save the report and send the file to the developer. It holds BlindFB's version, your system, what BlindFB ran, how long it took and the errors it got, plus Facebook links you opened or reacted to. It does not hold your post text, messages, file names or PIN.

## v0.7.12 - 2026-11-03

Reaction verification understands Facebook's author-qualified button labels. Backend v0.1.5-blindfb.21.

- A successful Like could report "the reaction did not land" because Facebook now names both the reaction and the post's author in the button. Verification reads the reaction before the author's name, recognizes the neutral Like button, and keeps repeated Like and Remove reaction requests from toggling the state again. Removing a reaction succeeds only when the button returns to its neutral state. The exact reported RNC label has a regression test ([upstream PR #35](https://github.com/hieu-lee/facebook-cli/pull/35)).
- Posting refocuses the editor before typing and checks that the draft matches the requested text before publication. Publish controls work with both native buttons and role buttons. A timeout distinguishes an empty composer, a missing or ambiguous Post button, a disabled button, and a visible progress indicator instead of guessing that an upload is running. The original intermittent posting timeout was not reproduced; these changes improve text entry, prevent changed drafts from being posted, and make any remaining failure diagnosable.

## v0.7.9 - 2026-11-01

Reactions land on the item you picked, group members show up, and the group window loads at news-feed speed. Backend v0.1.5-blindfb.18.

- Reactions sometimes landed on the wrong thing, or nowhere, while BlindFB reported success. The reaction picker was chosen as the last toolbar on the page with enough buttons, so on busy post pages the click could go to the comment box's toolbar instead; and nothing checked the result. The picker is now the toolbar that appears after hovering the Like button, the wait polls instead of guessing a fixed delay, and the reaction is verified on the post before BlindFB says it landed — if it did not land, you get an honest error, not a false success. Removing a reaction is verified the same way.
- Reacting to a message or replying to one always acted on the newest message with that text, so an older "ok", "thanks" or a link sent twice could not be picked — the newest copy got the reaction instead. Both the chat window and the Chats view now name the exact message you selected, counting duplicates from the newest.
- Group members never appeared. Facebook links members in two shapes the backend did not recognise (a /people/ address, and an address inside the group's own path), and those members were silently dropped from the list. Both shapes now resolve, for every group.
- The group window loads like the news feed: the first 10 posts and 50 members appear as soon as they are ready, then the rest (50 posts, up to 500 members) fills in behind you without moving your place in either list. Before, the window waited for everything — the full member scroll included — before showing anything.
- The Linux download runs on current systems again. It was built on a runner so new that it refused to start on Debian 13 and Ubuntu 24.04 LTS (it demanded a newer system library than those ship). The Linux build is pinned to Ubuntu 22.04, whose binaries run on every current distribution.

## v0.7.8 - 2026-10-31

Smaller live reads reduce loading delays, and recommended reels work with Facebook's counted Comment buttons. Backend unchanged, v0.1.5-blindfb.16.

- Sections and searches open with 10 items; My posts opens with five. Reading several screens before showing the first one cost unnecessary scrolling. On this account, notifications fell from 6.26 seconds for 50 to 1.92 seconds for 10; My posts fell from 12.01 seconds for 20 to 3.75 seconds for five.
- Load more adds 10 items instead of 50. On this account, the next My posts batch took 8.55 seconds instead of about 33 seconds. Existing items retain their order and reading position.
- Reels loads five at a time instead of 20. A measured batch fell from about 22 seconds to eight seconds, including opening its page. Exact groups of reels from notifications retain all their known links.
- Background prefetch leaves a read slot free for the section you open. Opening a queued prefetch promotes that same request, without starting it twice. Superseded requests are checked again before they reach Facebook.
- Facebook now names some reel buttons “Comment, 6 comments” instead of “Comment.” Both the reels list and reader recognize those labels, which previously caused an empty list or a reader timeout.
- Marketplace listings gain Copy link and Share on Facebook in the context menu. An item's link now comes from the field that holds its target, not its label — Copy link on a listing previously read the title field and never found a link. Share on Facebook opens Facebook's share page in your browser with the listing address filled in; items whose target is only an internal reference have no link to copy or share.

## v0.7.7 - 2026-10-31

Two fixes: videos shared from other sites now play, and arrowing through the Views list no longer starts a read for every section it passes. Backend unchanged, v0.1.5-blindfb.16.

- A video shared from another site plays in the reader. A group post carrying a YouTube, Vimeo, Twitch or TikTok clip offered nothing: the reader only recognised Facebook video links, and the player refused any video that was not on facebook.com. The reader now offers the shared video as the post's video and lists its link with the others, and the player opens it. The player fetches that page itself with the yt-dlp it already keeps, so nothing about the video is resolved in the app — and your Facebook session is never handed to the other site. Sites the player accepts: YouTube, Vimeo, Dailymotion, Twitch, TikTok, Streamable and Rumble.
- Arrowing down the Views list reads the section you stop on. Each selection change used to start its read immediately, so arrowing from News feed to Chats started reads for Notifications, Friends and My posts as well, and Chats then waited behind them — one keypress could cost half a minute. A section is now read once the selection rests about half a second, so a run of arrow keys costs one read.

## v0.7.6 - 2026-10-31

A speed release. Nothing here changes what BlindFB reads; it asks Facebook smaller questions at better times. Backend unchanged, v0.1.5-blindfb.16.

- Launch no longer drags. The background warm-up used to read five sections at 100 items each right after the first posts appeared — Feeds (most recent) and My posts each scroll a long Facebook tail, so they held both read slots for a minute or more while Notifications, Friends and Chats waited behind them. It now warms the three sections a session actually starts with, at 50 items. Measured on this account: everything warm in 41 s instead of 171 s.
- First pages are half the size. The backend scrolls a live Facebook page per item it has to add, so a page of 100 costs several times a page of 50 — Friends took 7.5 s for 100 and 4.4 s for 50 on the same account. Every section now opens with 50 (My posts with 20; the news feed keeps its 10 and grows on demand).
- Load more on the news feed is instant. The backend keeps a 60-post read-ahead buffer of its own, so asking for 50 fits inside it; asking for 100 spilled past the buffer and had to scroll. After a minute of reading, Load more went from 15.4 s to under a tenth of a second.
- The feed's second page no longer blocks anything. It used to run as a normal read of 100 posts immediately after the first page — the whole load happened before anything else could use a slot. It is now a 30-post background read-ahead, which fills the list while you read the first posts.
- A section you open outranks the warm-up. The two read slots now go to whatever you last asked for: a background prefetch stands aside rather than taking the last free slot, so opening Chats never waits behind a warm-up that was already running.

## v0.7.5 - 2026-10-31

A bug-audit release: chat history reads again, and four smaller faults found in the same pass are gone. Backend v0.1.5-blindfb.16.

- Chat history reads again. Messenger labels any message older than today with its full date — "At September 5, 2026, 10:24 PM, You: ..." — and the backend split that label at the first comma, which is the date's own. Every dated message was thrown away, so a thread listed its dates and then blank `me:` lines with no sender and no text. That looked exactly like chats that could not be decrypted; they were decrypted, and their text is back ([#22](https://github.com/hieu-lee/facebook-cli/pull/22)).
- Unlock says why it found nothing. When no restore prompt exists, the backend no longer returns a wall of your chat list — names and message previews read back inside an error — and it now explains that a profile which once answered "Don't restore messages" keeps that answer, so Facebook will not offer the PIN prompt there again. Chats that profile already restored still read.
- A locked thread offers the unlock dialog. The backend reports a thread it could not open as "e2ee chat locked", which BlindFB did not recognise as a lock, so you got a dead-end error instead of the PIN prompt.
- Feed authors read once. Facebook emits an author's parts plus the assembled name, so a page called "Grok by SpaceXAI" read as "Yury. Ai and Grok by SpaceXAI / Yury. Ai and Grok by SpaceXAI".
- Notifications: one odd row no longer empties the list. A notification without a Facebook target keeps its text and reads "(no link)", and a row this build does not understand is skipped instead of failing the whole section.
- A reply quote stays in its chat. Replying in one conversation and opening another carried the quote over, so the next send quoted a message from the wrong thread.
- A chat window's status no longer counts its date headers as messages.

## v0.7.4 - 2026-10-31

The unlock fix, finished. Two deeper faults kept Messenger history locked even with the right prompt finder, both found by auditing the whole read/unlock path end to end:

- The backend no longer declines your restore for you. When a read or a send met the restore prompt, the old code cleared it by pressing "Don't restore messages" on Facebook's confirmation — telling Facebook to skip the restore on this device, so the PIN prompt Unlock waits for never came back. It now answers Cancel and simply reports the chat as locked until you unlock it. Declining a restore is your decision, never a side effect of reading your chats.
- Unlock waits for the restore to actually finish. "Verifying your PIN" can run for minutes; the old code called the sealed PIN field a success after a few seconds and parked the browser tab frozen — and a frozen page cannot finish restoring, so the prompt kept coming back. Unlock now waits until the prompt really clears (up to four minutes). If Facebook is still verifying at that point, BlindFB says so — "PIN accepted. Facebook is still restoring your chat history" — and leaves the tab running so the restore completes in the background. Backend v0.1.5-blindfb.15.

## v0.7.3 - 2026-10-31

Three fixes from hands-on testing, verified against a real account this time.

- Unlock works on the restore prompt Facebook actually shows: a single PIN field under the heading "Enter your PIN to restore your chats", with no dialog frame the old code could recognise and no Continue button — typing the full PIN is what submits it, and Facebook then shows "Verifying your PIN" while it restores in the background. Unlock now finds that prompt by its heading, types the PIN, and reads that verifying state as success instead of reporting failure. The secure-storage page the previous release walked is not a restore page at all (it redirects to an unrelated business page) and is no longer used. Backend v0.1.5-blindfb.14.
- Marketplace is a view now: the Views list gains Marketplace, showing the listings feed with price and place on each row. Enter opens a listing in your browser, and the context menu offers Message seller. Selling was already there; browsing was the missing half.
- Search is one dialog: the query box and the filter combo box (Everything, Posts, People, and the rest) sit in a single dialog, replacing the type-then-pick two-step.

## v0.7.2 - 2026-10-31

Three fixes from hands-on testing.

- Unlock reaches the restore on accounts where the chat list never offers it: once the first-run restore prompt is spent, the messages page has no restore entry at all, and Unlock walked that page in vain. Unlock now also goes to Facebook's secure-storage page, where the PIN restore lives permanently, and walks the PIN surface there. Backend v0.1.5-blindfb.13.
- Launch no longer pins the CPU: the first feed page, its Load more, and the background prefetch of every other section each ran as their own tab on a live Facebook page, all at the same moment. Backend reads now run at most two at a time.
- Signing in with Google Chrome works again: Chrome now encrypts its cookies so a cookie-file copy cannot always read them. Picking Google Chrome (or Chromium) in the sign-in dialog now uses the backend's guided sign-in, which copies the session from Chrome itself; the cookie import remains as a fallback, and an empty list now says "no items to show" in the status bar instead of leaving the list silently blank.

## v0.7.1 - 2026-10-31

Two fixes from hands-on testing, both in backend v0.1.5-blindfb.12.

- Verified accounts read properly: a post from a verified page or person read out the badge's whole tooltip ("Accounts with a verified badge have been authenticated and can be Meta Verified subscribers or notable persons or brands."). It now just says "Verified".
- Unlock finds more restore entries: the Messenger history restore walk only recognised a short-labelled button, so on pages where Facebook offers the restore as a link, or as a banner whose label is a whole sentence, Unlock reported the restore dialog missing while the entry was on screen. The walk now presses links and long banners too, and if the entry still cannot be found, the error shows the restore-related text Facebook is actually displaying.

## v0.7.0 - 2026-10-30

Search and Marketplace, end to end.

- Search covers everything Facebook can search: Ctrl+/ (File, Search Facebook) now offers Everything (the default), Posts, People, Friends, Photos, Videos, Pages, Places, Groups, Events and Marketplace. Friends narrows the people results with Facebook's own Friends filter. Every result row knows what it is: Enter opens a post in the comments view, a person or page in their profile, a group in the group window, a photo or video in the reader, and a Marketplace listing in your browser. Results read as "Name — info" instead of reading out an internal reference.
- Join groups from search results: the context menu on a group result has Join group. Public groups join at once; private groups send a request. If the group asks membership questions, BlindFB asks you each question and submits your answers — for a multiple-choice question, type the option's text.
- Leave groups from the Groups list: the context menu has Leave group, with a confirmation. The list refreshes without the group afterwards.
- Sell on Marketplace: File, Sell on Marketplace walks the listing form — title, price (0 means free), condition, category, description — and attaches the photos and videos you pick (up to 10). The details pane confirms with the new listing.
- Message a seller: on a Marketplace search result, the context menu's Message seller sends your message from the listing page.
- Posts take videos now: New post with media accepts photos and videos together, in any mix.
- Fixed: pressing Enter (or React, Comment, Share) on a search result used to report "no link" for every row — search results were looked up in the wrong column. Search results now open and act properly.
- Backend updated to facebook-cli 0.1.5-blindfb.11.

## v0.6.16 - 2026-10-30

A bug-audit release: every module was reviewed and the test suite extended; these are the fixes that came out of it.

- Chat windows: Load more no longer throws away your place. Loading older messages used to rebuild the list and land you on the newest message; now the message you were reading stays selected, and a refresh that changes nothing leaves the list untouched. Refresh and sending still land on the newest message, as they should.
- Chat windows: the Attach files dialog now opens over the chat window. Before, it belonged to the main window and could appear behind the chat, leaving the app looking hung.
- Load more on the chat, friends and group lists no longer drops people: entries whose row has no link were treated as duplicates of each other and silently removed as the list grew.
- Opening a second chat or group window while one is already open now says so in the status bar instead of doing nothing, and Enter on a group member with no profile link says why nothing happened.
- A commenter's profile link can no longer attach itself to the wrong comment in the comments view.
- README: an antivirus note explains the ESET NOD32 false positive (`Win64/HackTool.Agent.XJ`) — BlindFB is unsigned and copies your own browser session with your permission, which trips a heuristic — and how to verify a download with the minisign signature that ships beside every release.

## v0.6.15 - 2026-10-30

- Controls now follow what you are doing: buttons that do not apply to the current view or selection are disabled instead of sitting there live. Post actions (Open, React, Comment) only work in post lists, Delete only in My Posts, a person's Profile, Posts and Message only where a person is selected, and the message box with its Attach, Attachments and Send buttons only inside a chat.
- Messages have a proper context menu now: right-click a message in a chat — in the Chats view or in a chat window — for Reply and React (Like, Love, Care, Haha, Wow, Sad, Angry), alongside Copy. Reply quotes the message above the composer; choosing Cancel reply before sending clears the quote. Reacting and replying act on the newest message containing the text you picked, the same rule Unsend already used.
- Attachments you add to a message can be removed again: the new Attachments button beside the message box shows how many files are attached and lets you remove one or all of them, without leaving the chat. Before this, a file over Messenger's 25 MB limit failed not just its own send but every later message too, until the chat was closed and reopened — a failed send now also says the files are still attached and where to remove them.
- Pressing Enter on a post now lands on the post text itself, ready to read, instead of on the post's link list.
- Going back works: with a list focused, Backspace or Escape returns to the previous list — from a chat back to the chat list, from someone's posts back to where you were. Typing in the message box or any text field is unaffected.
- The Recent feed now says when each post was published: the time comes right after the author's name in the list, before the post text.
- Links in a post open in your default browser: pressing Enter on a link in the post's link list works now, and the Open link button no longer opens your Documents folder in File Explorer instead of the link.
- Less CPU, steadier screen reading: arrowing through a list no longer rebuilds the details pane and link list for every row you pass — only the row you stop on is built. In the backend, every parked background tab is now frozen while it waits (the feed tab already was), so idle Facebook tabs cost no CPU; a tab wakes the moment a command needs it.
- Backend updated to facebook-cli 0.1.5-blindfb.10.

## v0.6.14 - 2026-10-30

- Messenger unlock fixed for real accounts: on a real account Facebook's restore opens in stages — first an explanation, then a choice of how to restore — and the PIN box only appears after those. BlindFB's backend only recognised a dialog that already contained the PIN box, so unlocking failed with "PIN restore dialog not found" before the PIN was ever typed. The unlock now walks the stages (choosing the PIN method, never the reset path), opens the restore offer when it sits in the chat pane instead of a dialog, and finds the PIN field on full-page restore screens too. If Facebook changes the flow again, the error now names the dialogs and buttons actually on screen instead of just reporting the dialog missing. A correct PIN is also no longer failed by the words "try again" in the dialog's help text.
- Chats: pressing Enter on a chat or a group chat now opens that conversation in its own window, like groups. The window shows the messages (newest last), with Load more for older history, Refresh, and a composer — Enter or Send sends, and files can be attached. If Messenger is locked, the window says so and points at Chat, Unlock encrypted chats.
- Backend updated to facebook-cli 0.1.5-blindfb.9.

## v0.6.13 - 2026-10-30

Seven fixes contributed by Michał Dziwisz (PRs #1-#7), all in chats, groups, the reader and the player:

- Chats: a chat row with fewer fields than expected no longer crashes the window when the reader moves onto it.
- Chats: messaging a friend or commenter now opens their thread by its backend reference, not by display name, so two people with the same name can no longer open each other's thread.
- Chats: unlocking Messenger from the menu now reloads the chat list, instead of leaving the empty list on screen after a successful unlock.
- Groups: a member action on a row missing its profile link or name now says why and keeps the group window open, instead of closing it onto nothing.
- Reader: the reader's buttons no longer announce "and Play video" — the mnemonic marker is stripped from their accessible names.
- Reader: "Copy post text" is disabled until the post has loaded, so the "Loading post and comments..." placeholder can no longer land on the clipboard announced as a successful copy.
- Player: a rejected player command (for example stopping a video that just ended) no longer disables the seek controls or reports a failed playback while the video is still playing.

## v0.6.12 - 2026-10-30

- Messenger unlock fixed: entering your PIN in BlindFB now types it the way you would, digit by digit. On Messenger surfaces that give each digit its own box, the old single paste only ever landed the first digit, and surfaces waiting for a Continue or Restore tap never got one — the right PIN still left chats locked. If Facebook rejects the PIN, BlindFB now shows Facebook's own message instead of a generic failure.
- Less CPU: the feed read-ahead tab the backend keeps in the background is frozen while it waits at its limit instead of running at full speed the whole session. Refills start just as fast as before.
- Backend updated to facebook-cli 0.1.5-blindfb.8.

## v0.6.11 - 2026-10-29

- Chats fixed: pressing Enter on a chat now opens the thread itself instead of matching the words on screen, so the "ambiguous 'Active now'" error is gone. Group chats and rooms open the same way and are marked as group chats in the list.
- Groups: pressing Enter on a group opens a group window with the group's posts. Tab reaches the members list, which shows the whole list (capped at 500, and says so when capped). A member's context menu offers View profile, Message, Add friend and Open on Facebook; Enter on a post opens it in the main window.
- Comments: the context menu on a comment now offers the commenter's profile and Add friend right there, in the post window and in the main window, alongside Message commenter and Copy text.
- Backend updated to facebook-cli 0.1.5-blindfb.7.

## v0.6.10 - 2026-10-29

- Groups fixed: the list now comes from the backend's new `groups` command, which reads your joined-groups list and scrolls it in full. Before, Groups scraped the groups feed page, so it mixed in suggested groups, missed most groups you belong to, and often showed post text instead of group names. Group details now include the group's privacy and size line, and Load more works for groups. Backend updated to facebook-cli 0.1.5-blindfb.6.

## v0.6.9 - 2026-10-29

- Windows playback uses automatically installed mpv and bundled codecs, with native NVDA controls and no mediaCtrl Tab stop.
- Enter on the final Load more list item appends the next batch and selects the first new item. Feeds request 100 items; reels request 20.
- Group notifications resolve their post and comment links. Other notification destinations open directly on Facebook; photo links follow their original post when available.
- Reader links are available while loading and keep their selection on refresh. External links come first, source posts follow, and the current Facebook post stays last.
- Shared feed posts identify the original author. Captionless reels use the available video title.
- Stop main-window timers before destruction to prevent the native timer crash. Retry temporary Windows locks when replacing the backend.
- Verify Microsoft Edge session import with live profile/feed reads and persistence after browser restart.
- Build and sign all three platform packages through GitHub Actions before publishing.

## v0.6.3 - 2026-10-29

- Reels (Ctrl+8) gets a cached list: browse full captions with the arrow keys, Enter opens the player and playback starts at once, and Escape returns to the same reel.
- Reel notifications open their exact videos when Facebook supplies the IDs; otherwise the account's reels open and the fallback is explained.
- Posts show expanded text, including shared-post text, and the post's links and playback controls are reachable with Tab.
- Video and reel playback gains Play/Pause, Stop, seek and a volume slider; the playback tools install themselves when first needed.
- Fix the multiple-visible-post error on shared posts, and make the first feed load faster.
- The Linux launcher offers to install the GTK and GStreamer packages the app needs.

## v0.6.2 - 2026-10-29

- Help, Check for updates now downloads the new release, verifies its minisign signature, installs it and restarts; a signature that does not match is never installed.
- First release in the signed updater layout: copies of 0.6.1 or older must be replaced once by hand, and from 0.6.2 on updates happen in the app.

## v0.6.1 - 2026-10-28

- Reuse in-flight background section loads instead of starting duplicates, and reuse HTTP connections between backend calls.
- Validate long comment threads in linear time.
- Prevent duplicate message sends, and keep a completed send or an Unsend from clearing another chat's draft or changing the active view.
- Reset chat context and discard stale results when switching Facebook accounts.
- Mark rows that have no post link directly in the list.
- Read live Firefox cookies through SQLite, without temporary cookie database copies.
- Hide backend console windows on Windows, and open web links without shell interpretation.
- Upgrade ZIP handling to zip 9.1.3, resolving six reported dependency vulnerabilities, and support installer downloads larger than 10 MiB.

## v0.6.0 - 2026-10-28

- Share is the second item in post context menus, in the news feed, Feeds, profile and group posts, search results and notifications; it shows the audience and takes optional text.
- Load more (Ctrl+L) appends items without moving your selection or repeating rows, in feeds, post lists, search results, notifications, friends and chat lists.
- The managed backend moves to the pinned build with the hidden feed link and Messenger restore prompt fixes.

## v0.5.1 - 2026-10-28

- Instant section switching: sections are cached and prefetched in the background.

## v0.5.0 - 2026-10-28

- Post reader: Enter on a post opens it with its comments and replies and a comment box; the context menu replies to, likes and copies the exact comment.
- Feeds (most recent) view, context menus on every list item, and sharing through Facebook's own share dialog.

## v0.4.0 - 2026-10-28

- Sign in without Google Chrome: when Chrome or Chromium is unavailable, BlindFB starts a separate Brave or Edge profile and signs in there.
- On Windows, the Facebook session is imported from the browser you pick with rookie-cookies; cookie values never reach the command line or the logs.
- Sign-in errors are preserved, and a failed or cancelled setup no longer loads the feed.

## v0.3.2 - 2026-10-28

- Sign-in supports browser channels as their own entries: Brave Beta and Nightly, Chrome Beta, Dev and Canary, and Edge Beta and Dev, each with its own data folder.
- Only stable Chrome and Chromium use the backend's own login; every other browser signs in by importing from the exact install you picked.

## v0.3.1 - 2026-10-28

- Write a startup log as the window opens, and raise the window after showing it, to catch the Windows launch failure where the process ran with no window.

## v0.3.0 - 2026-10-28

- Sign in from Chrome, Brave, Edge or Firefox, with your default browser marked in the list.
- Backend, Install a browser installs a missing browser from its vendor.

## v0.2.0 - 2026-10-27

- The `fb` backend installs itself on first run: BlindFB downloads the matching facebook-cli release, verifies its SHA-256 checksum, and keeps it in its own app-data folder.
- Guided browser sign-in replaces manual backend setup.
- TLS is verified against the platform certificate store, not only the Mozilla roots.
- Features the backend cannot do (voice and video calls, adding friends, posting into a group) link out to the right page on the web.

## v0.1.0 - 2026-10-27

- First release: an accessible Facebook and Messenger client for Windows, macOS and Linux, written in Rust with native wxWidgets controls.
- News feed, notifications, friends, your own profile posts, search and groups, read live through the `fb` command-line backend in a keyboard-first window.
- Messenger chats: read conversations, send text and file attachments, unsend your last message, and unlock end-to-end encrypted chats with your Messenger PIN.
- Post to your profile with an audience and optional images; react to and comment on posts; delete your own posts.
- OCR an image file with the OCR engine built into your operating system.
