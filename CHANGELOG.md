# Changelog

What changed in Mozaic and how to try it, newest first. This file is generated from What's new (`app/src/renderer/features.ts`) by `bun scripts/changelog.ts`; edit that list, not this file.

## 2026-12-16

- **Sticky notes you can put anywhere on the canvas**: Right-click the canvas and pick New panel, then Sticky note, for a small yellow note where you clicked. Its ⋮ menu has a Color row of circles to turn it green, blue, and more. Each note is a Markdown file in ~/Notes/Stickies that saves as you type, and Return starts the next bullet, number, or checkbox. Notepad in the same menu opens one panel for your notes file.
- **What comes with Mozaic is called Built in**: In Extensions, an extension that comes with Mozaic says Built in under its name and in its list group, your changed one says Your copy of the built-in web, and when Mozaic moves on its page says The built-in web has an update. A copy's row says where its PR is: PR open, Changes asked, PR approved, PR merged or PR closed.
- **Installed and Store are two tabs at the top of Extensions**: Extensions now opens with two tabs, Installed with its count and Store, like Tune-ups' Friction and Ideas. The Show menu stays under Installed for its own filters, and no longer lists Store or Installed.
- **See a new extension before it is built**: Ask your agent for a new extension. After its questions it opens the extension in its real places on stand-in data: its panel on the canvas, its app in the rail, its lines in the Inbox, each marked Prototype. Comment with threads as on anything else, and press Build it in the Prototype bar when it feels right, or Drop it. Both close every place.
- **A panel that asks nothing looks like a plain panel**: A sketch with no picks, choices, or options drops the tinted bar and the Live dot and sends no picks, so it looks like any other panel; one that asks you something keeps them.
- **A button in a panel your agent drew asks before it runs something**: The first press of a button that runs a command, or calls another extension, in a panel your agent drew asks in a card right under it: This panel wants to run it, with Run once, Always allow this button, and Cancel. Always allow is remembered for that button. Panels you keep yourself never ask.
- **A new terminal opens at your terminal size**: Command T and New agent terminal now open the terminal at the width, height and fit you set for terminals in Settings, under Canvas, and at a size you kept for it, still where you are looking, instead of at the size for apps.
- **Tune-ups' Applied section folds**: Open Tune-ups: the Applied heading has a caret that folds the tune-ups you accepted away, or opens them again. It starts open, and Mozaic remembers how you left it.
- **Tune-ups puts the changes that would save the most time first**: Open Tune-ups: each friction tune-up now says how much time it would save, such as About 20 min a week, seen 9 times over 5 days, worked out by Tune-ups from the moments and counts behind it rather than guessed, and the lists put the biggest first. A review looks at up to 10 candidates and keeps the 6 that would save the most.
- **Tune-ups suggests rules you could retire, once a month**: Open Tune-ups: on the first Friday of each month (or in the six days after, once you've been away), its review also looks at your global rules, the ones loaded into every session. A rule that no review saw come into play for 60 days gets a card to Remove it, or to Merge lines; it only ever removes or merges, never adds. Undo keeps the removed lines in Tune-ups' own folder and puts each back where it was for 30 days, even if the file has changed since.
- **Tune-ups says whether a change you accepted helped**: Open Tune-ups: 30 days after you accept a rule, memory or setting, the daily review gives it a verdict on its card, one of Helped, Hurt, No effect seen or Can't tell, with a line saying why. Helped, Hurt and No effect seen need your own words to back them, so with nothing to go on it says Can't tell. A verdict of Hurt, or two in a row with no effect seen, lets a later review propose revising or removing it. Commands Claude runs in your terminals no longer count toward automations, so they stay about your own habits.
- **A failed row action or form button shows its error right under it**: When a button on a listing row, such as one in the Inbox, or a form's button fails, the error now sits right under that row or form instead of at the bottom of the panel, with Try again, and stays until you close it or the same action works.
- **A row that can't unfold and a terminal that can't start show the same error**: A listing row that can't open its details shows the compact error under it, with Try again, instead of a grey line. A terminal that fails to start, or an extension that stops, shows the same error in the terminal where the log line used to be, with a close button in place of Dismiss.
- **An error also waits in the Inbox until you close it or the action works**: When an error shows, the Inbox also gets a line for it, with the plain line as its title and the first line of the raw message under it. The line goes when you close the error or when the same action works, so an error you scrolled away from is still there to find.
- **An error says what went wrong in plain words first**: The bold line of an error now says it in plain words, such as Couldn't make the workspace or The terminal extension stopped, and the raw message waits under Details. When Mozaic has no better words, it names the button you pressed, as Make PR didn't work.
- **Errors show as a box you can close, with a way to fix them**: When something fails, such as a button that did not work, you now see a tinted box with a ✕ and a bold line, and the raw message folded under Details. It stays until you close it or the same action works. A failed button's box sits right under that button. Copy takes the message and where it happened, Ask your agent to fix it sends it to your agent, and Try again runs the action again.
- **Your agent checks the stores before it builds an extension or a setting**: Ask your agent for a new extension or setting. It now looks through the installed extensions and every store for one that already does the job, using the list at the end of `mozaic guide`. If an installed one does, it changes that one. If one in a store does, it tells you and offers to add it with `mozaic ext add`, instead of building another.
- **Edit a diagram by hand**: Click a shape in a diagram on the canvas: a bar above it offers Outline, Label, and Delete, and a dot appears on each side. Drag from a dot onto another shape to draw an arrow, or onto empty space to add a new shape with an arrow to it. Double-click a shape or an arrow's words to type them, and press Delete to remove what is selected. Your agent sees every change the next time it reads the diagram.
- **Tune-ups offers only the Claudes that are open**: When you accept a task tune-up, the Claude in choice lists only terminals that are still open. A terminal you closed drops off the list, and comes back if a shell starts in it again. A terminal you move to another workspace stays on the list. With none open, the card shows a plain Accept.
- **Move a group to its own workspace**: Right-click a group on the canvas and choose Move to New Workspace. Its panels move to a new workspace named after the group, in the group's color and laid out the same, and Mozaic switches to it. Terminals and Claudes keep running. If a step fails, nothing moves and Mozaic says why.
- **An Inbox item whose panel you closed reopens it in its own workspace**: Click an Inbox item, such as a sketch waiting on your picks, after you closed its panel: Mozaic switches to the workspace it came from, then opens the sketch there beside the terminal that made it. If that workspace is gone too, it opens where you are, as before.
- **Clicking an Inbox item goes to the panel it came from**: When an Inbox item has a panel open in another workspace, such as a sketch waiting on your picks, clicking it now switches to that workspace and brings the panel to the front, instead of showing it where you are. An item whose panel is closed does what it did before.
- **Send to agent sends the diagram shape or arrow you right-clicked**: Right-click a shape or an arrow in a diagram on the canvas, then choose Send to…, Copy as context, or any other Agent action: what goes to your agent is that shape, with its label, its id, and what it connects to, or that arrow, with the two shapes it joins. Right-click the diagram's name or empty space and the whole diagram goes, as before.
- **A card you drag follows the pointer at any zoom**: Drag a card on a board, such as one on the queue board, while the canvas is zoomed out, say to 70%. The card now stays under the pointer, held where you grabbed it, and drops where it shows. Before, it trailed behind by the zoom.
- **Listing rows can unfold**: An extension can give a listing row an unfold: a request that answers blocks. The row gets a caret that shows those blocks under it, such as a pull request's health or an agent's last summary, and asks again when the listing is redrawn. Open rows are remembered by the row's key.
- **Folded blocks and sections stay as you left them**: A command block, a Claude turn, a chapter, or a sketch's section you opened or folded stays that way when you switch workspace or tab, when a new window is swapped in, and after you restart Mozaic. Each panel remembers its own.
- **Panels keep their scroll after a restart, and deep in long lists**: A panel you scrolled down comes back at the same place after you quit and open Mozaic again, not only after a new window is swapped in. A long list or a long terminal history loads as many pages as it needs to reach the place, instead of stopping short of it.
- **A new terminal opens where you are looking**: ⌘T puts the new terminal right beside the panel you are on, if you can see that panel, and otherwise in the middle of the part of the canvas on screen, moved to the nearest clear spot. Zoom stays as it is. New Panel… places its panel the same way.
- **A sketch's Inbox line goes when you focus the sketch**: When a sketch asks you questions, its questions-waiting line in the Inbox now goes by itself once you click the sketch or open it from the Inbox. It does not come back while you answer; Claude showing the sketch again with questions brings it back. A comment thread's Inbox line already clears when you open the thread.
- **Choose how a panel opened from another one opens**: In Settings, Opening panels has a row for files, go to definition, find references, sketches Claude shows, and web links: replace, beside, or peek. Hold ⌘ while you click to open it the other way: beside when the choice is not beside, replacing when it is. For go to definition, ⌘-click still goes to the definition and ⌘⌥-click opens it the other way. Peek floats a card over the panel you asked from: Esc closes it, and Open as panel turns it into a panel beside. A file that replaced the one in a panel has ‹ Back and Forward › buttons in that panel, on ⌘[ and ⌘].
- **See when someone asks for changes on your PR, and have your agent answer**: When a reviewer asks for changes on the PR for a copy of a built-in extension, its row in Extensions says Changes asked, the PR step in Your change turns amber with how many comments, and the Inbox gets one line with Open Your change. Ask your agent to answer them reads the comments, changes your copy, runs the tests, and adds the update to the same PR. It replies to nobody.
- **Your agent drafts a reply to each comment, and you post it**: In Your change, each comment on your PR shows as a card with the reviewer, the file and line, and what they said. When you ask your agent to answer the comments, it also drafts a reply to each. The draft sits in a box under the comment that you can change, with Post and Skip under it; a comment with no draft says so and has Write a reply…. Nothing is posted to GitHub until you press Post, and your agent can't post.

## 2026-12-15

- **Edit a review's comment before you post it**: In a review sketch, pick Post as a comment and click the comment: it becomes a box with the words in it, ready to change. Click away to keep your words, or press Escape to put back what was there. Send my picks gives your agent your wording marked (edited), so it posts exactly that.
- **Every picture has a Show full size button**: Each picture in a sketch or panel now has a Show full size button in its corner, not only the ones in options cards. It helps most with a tall picture cut to the panel's height. Clicking the picture still opens it whole.
- **Sending to Claude starts one when there is none**: Send to…, Ask about on a selection, and a sketch's Ask Claude or Send my picks no longer stop when no terminal is open: Mozaic opens a terminal beside the panel you sent from, starts Claude there, and gives it your text. Settings → Your agent → When there's no terminal for Claude chooses whether to start one or say so, and whether the terminal goes beside the panel, as a tab in its group, in an idle terminal, or under everything.
- **The focus ring shows only while you tab**: Click in the prompt or on a button: no ring. Press Tab or Shift+Tab and the ring shows on each control you reach; click, or start typing in a field, and it goes away.
- **A PR that was closed asks once what to do with your copy**: When the PR for a copy of a built-in extension is closed without merging, the Inbox gets one line, such as Your web PR was closed, with Keep your copy and Go back to the built-in web. Keep your copy leaves it running and doesn't ask again for that PR.

## 2026-12-14

- **Claude can ask without waiting for you**: Ask your agent to ask you a question while its helpers work: the card in the terminal and the Inbox row appear, Claude carries on, and your pick reaches it as a message. Skip on the card or the Inbox row tells it you skipped. Settings → Your agent → Questions chooses whether a pick waits for Claude's turn to end or steers it now. Needs Mozaic tools on.
- **A Claude that stopped by itself pauses, and carries on by itself**: When the network drops or a usage limit is reached, the Claude's session bar says Paused with the reason and Resume, and the Inbox gets one line that clears itself. It carries on when the network is back or the limit resets; a pause you made waits for you. After agent restarts, the Inbox line says it is carrying on, with Resume to do it now.
- **Pause all agents, then Resume all agents**: Press ⌘P and type Pause all agents, or open the Agent menu: every Claude and helper in every workspace finishes its running tool call, then stops. Resume all agents carries each paused one on where it left off.
- **Pause a Claude and resume it where it left off**: While a Claude works, press Pause beside Stop on its session bar. The tool call or command that is running finishes, then it and its helpers stop before the next step, the bar says Paused, then why after a comma, with Resume, and the Inbox gets one line with Resume too. Resume tells the same conversation to carry on where it left off.
- **A very long command output opens on its last 100 lines**: Click Show the output on a command that printed thousands of lines: it draws the last 100, with a Show more button above them that adds 100 earlier lines as you scroll up.
- **An extension's activity and log open on the latest 100 rows**: Extensions → an extension's Activity or Log shows the newest 100 and a Show more button at the top that adds 100 earlier ones as you scroll up.
- **A long board column opens with its first 100 cards**: A board column with hundreds of cards shows the first 100 and adds 100 more as you scroll down it, with a Show more button at its end.
- **A long list opens with its first 100 rows**: Open a listing with hundreds of rows, such as a long Inbox or a big list in an app: it shows the first 100 at once and adds the next 100 as you scroll toward the end, so the window stays quick.
- **Reduce motion stops every animation in the window**: Turn on Reduce motion in System Settings → Accessibility → Display and panels, menus, and indicators change at once instead of moving, and searches jump to a match instead of scrolling to it.
- **Stronger borders and muted text when macOS asks for more contrast**: Turn on Increase contrast in System Settings → Accessibility → Display and the window draws borders, separators, and muted text stronger. Settings → Appearance → Higher contrast can keep it on or off whatever macOS says.
- **Tabbing through the window shows where you are**: Press Tab and a 2 px accent ring appears just outside the button, row, tab, or field that has the keyboard. Clicking with the mouse doesn't draw it.
- **File icons show wherever a file does**: The icons you see in Files now also start a file panel's title, its tab, its row in the List, and the file links and paths in Claude's answers and other Markdown, with a plain page for types Mozaic has no icon for.
- **@ shows what's missing when your agent can't start**: If Claude Code isn't installed or signed in, typing @ and pressing Return shows Your agent can't start yet with the setup list and a fix button for each missing thing, in place of the field.
- **Your first @ message says when your agent can't start**: When Claude Code is missing, the first message you send after Mozaic starts now shows Your agent can't start yet with the setup list, where before it was taken with no reply and only the second message showed it. If your agent is ready, the first message runs as usual. While the message waits, the field shows Getting your agent ready….
- **Nothing to show looks the same**: Type something no menu item matches, or open a diagram with nothing drawn: both show the same empty block as other panels. Welcome's example prompt now asks for your GitHub pull requests.
- **Tune-ups says what it reviews**: Open Welcome (Help › Welcome): under Check your setup, a card says what Tune-ups reviews, how often, and what it runs on. Keep it on or Turn it off; it's shown once, and Settings turns Tune-ups back on.
- **Check your setup in Welcome**: Open Welcome (Help › Welcome): the first step lists whether Claude Code, node, and npm are ready and gh is signed in. For anything missing, a button opens a new terminal with the fix typed in; press Return to run it.
- **Report an Issue… in Help**: Open Help and choose Report an Issue… to see GitHub's new-issue page in your browser. The window also stops shrinking at 720 × 480, so its panels stop overlapping.
- **A broken panel no longer blanks the window**: If a panel or a block fails while drawing, only it changes: a card says which panel stopped and shows the error, with Try again, Ask your agent to fix it, and Copy details.
- **Your agent learns where selected text came from**: Select text in a terminal command's output, one of your agent's answers, or a sketch and use Send to agent or Prompt…: the text now starts with a line naming its source, such as the command or the question above it. The prompt box looks the same.
- **Tune-ups suggests ideas for your setup**: Open Tune-ups and press the Ideas tab beside Friction: once a week, after every model has a verdict, it suggests a setting to change or something for your agent to build, from what you have installed and how much you use it. Each idea is a card with an Idea badge and its numbers under Evidence, and Not yet and Deny… as on any tune-up; the tab says when it last looked and when it looks next. Turn it off with Tune-ups' ideas-check setting.
- **Tune-ups can read what's new from Anthropic and research**: Open Settings and search for Read what's new, and switch it on: once a week Tune-ups reads Anthropic's pages, a few paper sites, and any you add under Sites it may read, through a Claude that sees only the pages. Open Tune-ups and look at What's new from Anthropic and research, where each finding is one row with its link, the site and dates, and a takeaway, with the practice folded under it; a Research-based card suggests a rule or a memory from one and shows the text it would add.
- **Tune-ups shows what you use, and what you don't**: Open Tune-ups and look under Which model each thing runs on: What you use, and what you don't lists each extension with its tools, panels, and commands, and your skills, saying how many days you and Claude used each in the last 30 and marking what went unused. Press Keep… on an unused row to say why it stays, and each week a drop suggestion arrives as a normal card for your agent to act on.
- **Tune-ups checks which model each thing runs on**: Open Tune-ups and look under the open tune-ups: Which model each thing runs on lists your sessions, each kind of helper, and Tune-ups' own reviews with the model and effort they ran on, marks a helper that asked for no model, and each week suggests a change as a normal card.

## 2026-12-13

- **Inbox answers sit in one column under the whole title**: Open the Inbox: an approval, a question, or a problem now shows its whole title, with each button on its own line under it and Dismiss last.
- **A tune-up's Accept with comments… reads Comment…**: Open Tune-ups in the rail: a proposal's choices read Accept, Comment…, Deny…, and the more menu, two lines in the narrowest rail. Comment… still lets you say what should change before Claude rewrites it.

## 2026-12-12

- **Sketch notes keep themselves**: In a sketch that asks questions, type in the Note field under a question. It saves a moment after you stop, with nothing to press, and what's there goes with Send my picks.
- **A command Claude ran in another terminal says so**: When Claude runs a command in one of your other terminals, that command's block carries a purple from Claude chip. Click it to open the terminal Claude ran it from.
- **A command Claude runs shows as running, with its time**: When Claude runs a command with its own Bash tool and it takes more than 5 seconds, its step in the turn turns blue and says running with the seconds counting up, then ✓ or ✕ when it ends. Quick commands go straight to their result.
- **A command can name its menu**: Ask your agent to put a command of your extension in the menu bar: a command's `menu` can be file, view, go, agent, or help, and it is listed at the end of that menu under From your extensions.
- **Rows of buttons keep their own width**: Open Tune-ups in the rail: Accept, Comment…, Deny…, and the more menu take two lines instead of four, and one line when the panel is wider. Other rows of buttons, such as New workspace and From a template, stop stretching too. Autumn picked it from the Tune-ups small fixes sketch.
- **Tune-ups put Undo on the line with its date**: Open Tune-ups after you Accept one: Undo sits at the end of a line reading Undo until the date, and the why shows commands as code. Autumn picked it from the Tune-ups small fixes sketch.
- **New workspace is a filled button**: Open the Workspaces panel: New workspace is now the filled button, so it is the one main thing to press. Autumn picked it from the workspace and canvas picks.
- **Tune-ups show their numbers and choices in a row**: Open Tune-ups on the rail: each card says why in plain words, with how many runs, how many days, and how far apart in a row of numbers, and Accept sits filled beside the quieter choices. After you Accept, Undo says until when, and hover it for the full words.
- **A file preview for Files and one for each Claude**: Click a file in Files, or let Claude open one: each source keeps one preview, marked Preview, and the next from that source replaces it. Press Keep (or choose it in the panel's ⋮ menu), double-click its title, or type in it to keep it.
- **A sketch's samples stand apart from the sketch**: Open a sketch that asks one question at a time. The picked option's picture sits in a card headed with the option's name and a Sample tag, and pressing a button in it says it's only a sample.
- **Next takes the pick that's showing**: In a sketch that asks one question at a time, press Next on a question you didn't click. The option showing counts as your answer, the question's chip gets a ✓, and the review says "passed with Next" beside it.
- **The menu bar holds what Mozaic can do**: Open the menus at the top of the screen: Go has Find Anything… (⌘P) and your workspaces by name, View has the sidebars, the sidebar apps, and Theme, File opens a workspace or a recent sketch, Agent asks your agent, and Help has the guides.
- **A terminal's command outputs follow its text size**: Press ⌘+ or ⌘− with a terminal focused and its command outputs grow or shrink with the rest of its text. The size is kept for that terminal.
- **A panel's text size stays after you quit, and can be every panel's**: ⌘+ and ⌘− on a panel are kept for it now. Right-click its title, pick Text size, then Use N% for every file (or terminal, sketch…) to make that the size for all of that kind.
- **Text size in one place for the window and one for each kind**: Settings → Appearance → Text size makes the window's text 80% to 150% of its usual size. Settings → New panel sizes has a Text size for each kind of panel too, and ⌘+ and ⌘− on a panel still adjust that panel alone.
- **A file, page, or sketch reopens at the size you gave it**: Resize a file, a web page, or a sketch, close it, and open it again: it comes back at that size, even after you quit Mozaic. Mozaic keeps the last 200.
- **The New panel menu has no Send to**: New panel lists New and Open, then anything else under More; Send to isn't in it, and stays in the command palette, Claude's menu, and the Agent menu.
- **Welcome asks your first settings**: Welcome's steps now ask the setting they explain: your first project, a theme, the terminal's font and size, and your agent, and Make your own has a ready prompt to send to your agent.

## 2026-12-11

- **Claude names the panels it opens**: A panel Claude opens now gets a title for the task, and a chip above the prompt says it opened. Settings → Agent has both settings.
- **Plan, usage, Stop, and cost read more clearly**: Click the step on Claude's line for a numbered plan; the Claude usage button shows bars and one caption; Stop is red; hover the context pie for the session's cost.
- **Answer and Send to are the main button**: When Claude asks a question, Answer is the filled button with the send arrow and Skip is quiet. Right-click anything, choose Agent ▸ Send to…: To shows how many Claudes it can reach, Send to <name> is the main button, and with none it offers a new terminal.
- **The Inbox is grouped by what it needs from you**: Waiting on you comes first, then Failed, then For you to know. Approvals have small buttons on one line, Allow once filled, and Clear notices at the top clears what is only for you to know, leaving what still needs an answer.
- **Size a panel from its menu**: Right-click a panel's title, pick Size, then Narrow, Wide, Tall, or Fit to content. Use this size for new files (or terminals, web pages…) keeps the panel's size as what new ones of its kind open at.
- **Click a picked answer again to clear it**: When Claude asks a question with one choice, click the answer you picked again, or press Space on it, to pick nothing.
- **Explain tool calls starts off the top rail**: Settings → Agent → Tool calls still has Explain tool calls; right-click a rail and choose Rail buttons… to put the button back.
- **Code in full color, brackets by depth, and links that ask**: Until you choose otherwise, code in answers is colored in full, brackets take a color for each level of nesting, and a web link you click asks whether to open in Mozaic or your browser. Settings → Appearance and Links you click change each; anything you already set stays.
- **Workspaces say what is in them, and ask for a name at once**: In the Workspaces sidebar, New workspace asks for a name straight away and From a template lists your templates beside it. Each workspace's row has a second line with its folder, or how many folders, and how many panels.
- **The offer to group panels reads as a question**: When Mozaic offers to group a terminal with the files it opened, the question is body text, what a group does is a caption under it, Group is the main button, and Not now is quiet.
- **The New panel menu is grouped**: New panel lists what it makes under New, what it opens under Open, and what it sends under Send, with ⌘T and ⌘O beside Terminal and A file…, and Files instead of New Files.
- **Drag a rail's buttons into order in Settings**: Settings → Workspaces and layout shows each rail as a section with how many buttons it holds and its line as a caption, and you drag a row to reorder it, as on the rails.
- **Click a row in the Inbox to open what it's about**: Each row in the Inbox opens its terminal, sketch, thread, the Tune-ups page, or Claude usage when you click it, and its second line says where it is and when it came.
- **Click an options card's picture to pick it**: In a sketch's options, a click anywhere on a card, its picture too, picks it. Use the Show full size button in the picture's corner to see it whole.
- **⌘+ and ⌘− zoom a web page**: With a web page focused, ⌘+ and ⌘− make its text bigger or smaller and ⌘0 puts it back. The size is remembered for that site, and the rest of Mozaic stays as it was.
- **Pictures draw at the size they appeared**: A Retina screenshot in a panel now draws at the size it looked on your screen, and a tall one stops at the panel's height. Click a picture to see it whole.
- **Panels snap to their neighbors as you move and resize**: Drag a panel or its edge near another panel's edge, or until it matches another's width or height, and it snaps into line with a guide. Hold ⌘ while you drag to place it freely.
- **Each kind of panel opens at its own size**: Settings → Canvas → New panel sizes has a row for terminals, files, sketches, web pages, Claude's panels, and apps: Fit to content up to a most, or Fixed. Open a row to change its width and height.
- **An empty panel can offer a new terminal**: When Send to… finds no other Claude, its card has a New terminal button that opens one, as ⌘T does.
- **Settings is in the Mozaic menu, ⌘,**: Open the Mozaic menu at the top left of the screen and choose Settings…, or press ⌘, anywhere. Shortcuts in Settings lets you change the key.
- **Your extension's panels get the design check**: Ask your agent to save the blocks a panel of your extension draws as a fixture, `fixtures/<name>.blocks.json`: `mozaic lint` then names what reads badly in them, such as a second main button, and a build shows the same notes as warnings.
- **New block fields no longer break your extension**: Build a block in Rust with the fields you set and ..Default::default(), as Row { label, ..Default::default() } does, and a field Mozaic adds later never stops it building. The templates and the extension guide do it already.
- **Menu entries and more build with ..Default::default()**: An enum or variant in a wit file marks its default case with a /// @default line, and Mozaic marks tone (idle) and does (heading), so Entry { label, does, ..Default::default() } builds in Rust like the other blocks.
- **Extension forms can use a stepper, a switch, a path field, and a combobox**: Ask your agent for a form that takes a number in a stepper, an on-or-off switch, a file or folder with Choose…, or a choice you can type past: a form's fields can be number, toggle, path, and combo, the same controls Settings uses.
- **Your agent sees the sketch it drew**: Ask your agent to draw a sketch and check how it looks: it can take pictures of its panel at the panel's width and at a sidebar's, and fix what wraps badly. The narrow picture comes from a window you never see, so your panel doesn't move.
- **Your agent keeps one main button on a page**: When your agent draws a sketch with two filled buttons, including a button it asked to be primary, the design check names the second so it can make that one quieter.

## 2026-12-10

- **Extensions and sketches choose how a button looks**: Ask your agent for a sketch with a quiet or a danger button, one with an icon, a menu showing its shortcuts, or a muted caption under a picture: actions take an emphasis and an icon, menu entries a shortcut, and caption is a block.
- **See each block drawn before you write it**: Open Extensions and pick Blocks and components ›, under the list or at the end of any extension's For extension authors page: a tab for each of Mozaic's components shows it drawn, then the blocks that draw it.
- **Choices as cards**: When your agent asks you to pick between designs, each choice can be a card with a picture, what it is, and what's for and against it, side by side, with the one it recommends marked. Click a card to pick it.
- **Excerpts, stats, and groups**: Your agent's sketches and extensions' panels can show a file's lines as an excerpt you click to open at that line, a row of numbers that read at a glance, numbered checklists, and blocks grouped side by side that stack when the panel is narrow.
- **Paths in Settings remember what you used**: Open Settings and search for note scratches: Notes offers the files you set lately as you type or press ↓, and a folder setting such as Build them's Checkout also offers the folders your workspaces hold; Choose… still opens the picker.
- **Type a model or pick one**: Open Settings and search for review runs on: Tune-ups' Model lists opus, sonnet, and haiku as you type, and keeps a full model name you type that isn't one of them.
- **Try again when a page can't draw**: A panel or rail app that couldn't draw its page says so in a card with what went wrong, Try again, Ask your agent to fix it, which puts it in Claude's field for you to send, and Copy details. Lists with nothing in them say so in the middle, with what to do next.
- **Grey rows while a panel loads**: A panel, a rail app, or Settings that takes a moment to load shows pulsing grey rows and what it's loading, in place of a Loading… line; one that loads quickly shows nothing until it's ready.
- **Pick Terminal's font from your fonts**: Open Settings and search for terminal text: Font lists the fonts on this Mac, monospace ones first, each named beside a sample in its face, with a filter to type in. Containers' Folders adds one with Add a folder… instead of typing its path.
- **Numbers in Settings have − and +**: Open Settings and search for font size: − and + step it, ↑ and ↓ do too, and what you type is held between 8 and 32. Idle minutes, Recent days, New panel size, and the other whole numbers work the same, each with its unit.
- **Say what a narrow panel may leave out**: Ask your agent to mark a sketch's sections and cards with a priority: fold starts a section closed, or shows only a card's header, in a panel narrower than 360 points, and drop leaves it out there, so what matters most stays in view in a sidebar.
- **Graphs and boards in a narrow panel**: Open Extensions → How they fit together in a sidebar: a graph too wide for the room wraps its rows instead of shrinking, with arrows routed around the boxes they pass. A board in a narrow panel shows one column at a time; scroll sideways for the next.
- **Tables turn into cards in a narrow panel**: Dock a sketch with a table of files in a sidebar: each row becomes a card with the file as its title, so names no longer break mid-word. Tables and code too wide for their panel scroll inside themselves and fade at the edge that has more.
- **Panels fit where they are**: Dock a panel in a sidebar, or make it narrow on the canvas, and it lays itself out for the room it has: actions after the first fold under ⋯, short facts read as one line, and spacing tightens. From 600 points wide it looks as before.

## 2026-12-09

- **Let new panels fit their content**: Settings → Canvas → New panel size: choose Fit to content and a new panel opens only as big as it needs, up to the width and height beside it, so a short file opens short and a long one scrolls. Fixed keeps every panel the same size.
- **Go to definition keeps a file's excerpt or whole-file view**: Go to definition no longer resets a panel you set to an excerpt or the whole file. A definition in view moves there in place, and one outside an excerpt opens in a new panel beside.
- **⌘P opens over the Inbox, and Escape closes one thing at a time**: Open the Inbox, then press ⌘P: the palette is on top. Escape closes the top one first, then the next, and focus goes back to where you were.
- **A web page is cut around a panel or menu over it**: Drag a panel across the edge of a web page, or open a menu over one: the page is cut around it and shows again as soon as it moves away.
- **Drag a folder from Files onto your workspace**: Drag a folder row from Files onto the canvas or a workspace tab: a panel opens with just that folder's tree, where you drop it. Drag a file row to open its panel the same way.
- **Choose where links you click open**: Settings → Appearance → Opening links → Links you click: Open in browser, as before, Open in Mozaic, a web panel beside the one you clicked in, or Ask, a small menu at the link.
- **Diagrams show what was added, changed, or removed**: Ask Claude to mark a diagram's boxes and arrows as added, changed, or removed. They show in green, blue, and red, with a key under the graph; Settings → Appearance → Graph changes outlines them with a +, ~, or − instead.
- **Diagrams in sketches take shapes, arrow labels, and arrowheads**: Ask Claude for a diagram and name what each box is: a cylinder for something stored, a rhombus for a decision, and so on through Mermaid's fourteen flowchart shapes. Words sit on the arrows in small chips, and an arrow can have a head at one end, both, or neither.

## 2026-12-08

- **Resize a panel from any edge**: On the canvas, drag any edge or corner of a panel, just outside its border, to resize it; the opposite side stays put. Dragging its header still moves it.
- **Snap a panel to half the view**: Click a panel and press ⌃⌘ and an arrow: ← and → fit it to the left or right half of what's in view, ↑ and ↓ to the top or bottom half. ⌘O opens ⌘P with / typed, to find a file by name.
- **⌘P opens files by name**: Press ⌘P and type / and part of a file's name, such as /authts. Files from this workspace's folders show with the ones you opened lately first; Return opens one in the free space nearest the middle of your view, or brings it forward if it is open.

## 2026-12-07

- **Skills are grouped by plugin, and each group folds**: Type / in Claude's field: every plugin is its own group with its count. Click a heading, or press the left and right arrows, to fold or open it; Option-click folds or opens all. Mozaic remembers which are folded, and typing a search opens the groups that match.
- **A sketch keeps what it opens beside it**: Click files or links in a sketch, such as a PR tour: each opens as its own panel to the sketch's right, in the order you clicked, grouped with the sketch, and the canvas pans to it without changing your zoom.
- **Hide actions you don't use**: Settings → Appearance → Selection → Hidden actions: add an action's name, such as Copy as context, and it leaves every right-click menu, ⋯ menu, and selection bar.
- **Reveal a file in Files**: Right-click a file, open a file panel's ⋯ menu, or press ⌘P and choose Reveal in Files: Files opens, shows the file in its folders, and takes keyboard focus there.
- **Brackets colored by depth**: Settings → Appearance → Bracket colors → By depth gives each level of nesting in code its own color, in answers, sketches, diffs, and the editor, from your theme's colors.
- **TOML, YAML, and more languages get VS Code's colors**: Open a .toml, .yaml, .cshtml, .svelte, .bicep, or Makefile, or ask Claude for a toml or yaml block: they color with VS Code's grammars in your theme's colors, as do about forty languages CodeMirror doesn't know.
- **The editor colors like answers do**: Open a file in C#, shell, or another language: the editor now uses the same VS Code grammars and your theme's colors as answers and sketches, and typing in a large file stays instant.
- **Code is colored the way VS Code does it**: Ask Claude for code in C#, shell, Kotlin, or an Angular template, or open a diff: answers, sketches, diffs, and shell sessions now color with VS Code's own grammars in your theme's colors, and more of the code gets a color. It matches VS Code without its language servers' extra colors.
- **Diffs color the code in them**: A diff in an answer or a sketch whose language is known, such as a code block marked diff typescript, now colors its code on lines tinted like a file's changes. Settings → Appearance → Code colors → Full also reaches sketches.
- **A skill's long answer opens as a panel**: Run a skill whose answer runs past 40 lines: it opens beside the terminal as a page, and the turn keeps its first line. Settings → Agent → Long skill answers → In the turn keeps it in the terminal.
- **Type / in Claude's field to pick a skill**: Type @ then /: a menu lists your skills, the project's, plugins', and Claude Code's, narrowing as you type. ⇥ or ↩ puts the skill in the field with what it takes greyed after it.
- **Zoom one panel's text**: Click a panel and press ⌘+ or ⌘−: only that panel's text changes size, and ⌘0 sets it back. With no panel focused they zoom the window as before.
- **Panels remember where you were**: Scroll a terminal, a file, or a page, then open another panel as a tab, dock it, or let the window reload: each comes back where you left it, and a file keeps its cursor.
- **A file panel shows when it's on another branch**: Open a file Claude changed in a worktree: its title says ⎇ and the branch, such as ⎇ tune, when that isn't the branch of the terminal it opened from.
- **A path in Claude's answer finds its file**: Click a bare file name, a path from a subfolder, or a path in a worktree Claude worked in: it opens that copy. Several matches ask in a menu; Settings → Opening files can open the nearest or all. Nothing found says where it looked.
- **A web page keeps its place**: A web panel stays on the same page and scroll when you open another panel as a tab, dock it, or switch workspaces, and returns there after the window reloads itself.
- **Excerpts open when Claude's answer ends**: When Claude's answer names places like src/lib.rs:42 in code marks, each opens beside its terminal as an excerpt. The next answer, or a click in Files, replaces them; edit one or double-click its title to keep it.
- **Code Claude points at opens as an excerpt**: Click a path:line in Claude's message and its file opens folded to the function the line is in. Click a bar to show 20 more lines, ⌥-click for all, or press Whole file.

## 2026-12-05

- **Sidebar tabs only when there are several**: A sidebar with one app shows its title as before, and the tabs appear once a second app opens. A docked panel's Put back is now a small icon that shows when you point at its title or tab.
- **Filters are a dropdown**: Open Extensions: the chips are now one Show button above the search, such as Show: All 15, and Store is its last choice. Settings has Filter style to bring the chips back.
- **Extensions have icons and colors**: Open Extensions: each built-in extension now shows its own icon in its own color, in the list and on its page, instead of two letters.
- **Sidebars show one app at a time**: Each sidebar has a tab for every app open in it, so you switch instead of scrolling. ⌥-click a tab or rail button to split the sidebar, press the rail button of the app showing to hide it, and use ⌘B or ⌥⌘B to hide the left or right sidebar and ⌥⌘1 to ⌥⌘9 for the rail buttons. Settings has Sidebar layout for folding or the old stack.
- **Sketches ask one question at a time**: A sketch with options to pick is a prototype: it asks one question at a time under a row of questions, with Back, Next, and a review before Send my picks. Settings has a switch to see every question at once.
- **Send my picks, then Send and close**: Once you send a prototype's picks, it says what was sent and what your agent did with it; change a pick and Send N changes sends just that. Send and close sends and closes the sketch.
- **Drag a panel's title into a sidebar**: Drag a canvas panel by its title over the left or right sidebar or rail and let go: it docks there, before the rail button you let go over. Over the top rail it just moves.
- **Hide a What's new entry**: Point at an entry here and click × to hide it; Show hidden at the bottom brings them back.
- **Rail and Open as on a rail button**: Right-click a rail button: Rail moves it to another rail or hides it, and Open as opens it as a sidebar, panel, dialog, or popover right now and remembers the choice.
- **A friendlier What's new**: What's new now groups what you can try under Today, This week, and Earlier, one line each; Ask your agent puts the prompt in your terminal.
- **Update waiting in a pill**: When an update waits, the title bar says Update waiting in an amber-tinted pill, readable in every theme.
- **Words in the title bar**: The buttons at the right end of the title bar now say what they are: Find, Explain tool calls, Claude usage, and Inbox. In a narrow window the words drop out and the icons stay.
- **Marks on the List's rows**: The Overview's List now marks each panel the way its tab does: a dot while it works, amber while it waits on you, and ✕ when its last command failed. A ● after the name means unsaved edits.
- **Long command output in one line**: A command that prints more than 20 lines opens as one line, such as 301 lines · the last: done. Choose Show the output to open all of it; Copy output and your agent still get every line.
- **Your agent, named where it works**: Where an agent is running, Mozaic names it, and where it explains or starts one it says your agent: Change it with your agent… starts one in the extension's own workspace, and a command's menu says Ask your agent: when no agent has said its name.

## 2026-12-04

- **Notes on your picks, and Send my picks**: In a sketch your agent drew, choose Add a note… under a pick; Send my picks at the bottom sends every pick and note back.
- **Settings in nine tabs**: Settings is now nine tabs, each with its presets row first and its settings under Customize.
- **Make a sidebar wider**: Drag a sidebar's inner edge to make it wider or narrower; double-click it to put it back.
- **Your agent can do what you can**: Ask your agent to dock a panel in a sidebar and put it back, or to open Welcome; its Mozaic tool calls now read in plain words.
- **A first launch you can start from**: A new Mozaic shows your terminal and Welcome side by side: use it, change it, and make your own, each with an Open it.
- **Daemon updates land by themselves**: A merge that changes the daemon restarts it once no Claude is mid-work, or when you click Deploy now; terminals keep running.
- **The window restarts itself**: After a build that changes the window's main process, Mozaic restarts once you pause for ten seconds, and opens where you left it.
- **The window reloads itself**: After a new build of the window, Mozaic refreshes once you pause for ten seconds, keeping your unsaved edits and what you were typing.
- **Bars, headings with folds, and empty states**: Click your Claude usage on the top rail to see each limit as a bar; empty Inbox and Files, and folds under headings, look new too.
- **Choices as segments**: Settings options that have a few choices sit side by side as segments, and buttons on a page share one row.
- **A quieter look**: Groups are soft fills instead of outlined boxes, buttons are filled, and dim text is readable in every theme.
- **New panel in one place**: Right-click the canvas or press ⇧⌘N for New panel: your last three kinds first, then every kind A to Z.

## 2026-11-24

- **Dock a panel in a sidebar**: Drag a terminal tab onto the left or right rail, or pick Dock in ▸ Left sidebar from its ⋮: it stays beside you in every workspace.
- **The mouse's back button**: Open an extension's page in Extensions and press your mouse's back button: it goes back to the list. On a web page in a panel, back and forward go through its history.

## 2026-11-23

- **A Welcome guide**: A new Mozaic opens a Welcome panel beside its first terminal: things to try, each with an Open it button. ⌘P → Show Welcome opens it again.
- **One way to ask before closing**: Closing a panel with something running, a workspace, or an edited file asks in one alert with buttons named for what they do.
- **Shortcuts you choose**: Settings → Shortcuts lists every menu command with its keys: click one and press new keys; Reset goes back.
- **Settings by what's in each tab**: Settings' tabs say what they hold, like Appearance and layout or Notifications, with the theme picked from a menu.
- **Name a panel**: A panel's ⋮ menu → Rename… names it wherever it shows; Use its own name goes back.
- **Presets say when they're in use**: In Settings, a preset whose values are all in effect reads in use, and the ▾ beside one of yours renames it or moves it to the Trash.
- **Mac shortcuts for workspaces, tabs, and panels**: ⌘N makes a workspace, ⌘T a terminal, ⌘1 to ⌘9 open a workspace, and ⌃Tab moves between panels; the menu bar lists them all.
- **Menus, trees, and dialogs from the keyboard**: Every menu, the Files tree, dialogs, and the Inbox work from the keyboard, and Escape in a sidebar goes back to your panel.
- **Ask or run from ⌘P**: Press ⌘P and type a question or a command: Ask your agent and Run in a shell are the last two rows. The pencil beside ⌘P is gone.
- **An empty prompt says what @ and ? do**: Click into a terminal with an empty prompt: faint text says @ asks Claude and ? searches your commands and prompts.
- **Panels with one name are numbered**: Two terminals in one folder read home and home 2 in headers, tabs, the list, and the palette.
- **⌘W closes what's in front**: ⌘W closes the open dialog or sheet, else your tab, else your panel, asking first when something's running or unsaved.
- **Unsaved edits show**: A dot beside a file's name says it isn't saved, ⌘S says Saved, and closing it asks to save.

## 2026-11-19

- **Find in a file or a terminal**: Press ⌘F in a file or a terminal's stream: matches are marked, Return or ⌘G goes to the next, and Escape closes it.

## 2026-11-16

- **What's new comes from each extension, with Open it**: Each entry here names the extension that added it; an extension lists its own as [[feature]] tables in its mozaic.toml.

## 2026-11-13

- **Your own extensions**: Run mozaic ext link <extension folder> from the Mozaic checkout: it builds the folder and Mozaic loads it; ext unlink takes it out.
- **Build one extension**: In the checkout, mozaic build extensions/git --into target/extensions/git rebuilds just git in seconds and the app reloads it.
- **Extensions give Claude tools**: Ask your agent which branch is this? Claude can use the git extension's tools, and any extension can offer its own.
- **Claude can see Mozaic**: Run a command that fails and ask your agent why: Claude reads its output, lists your panels, opens files, and checks git.

## 2026-11-12

- **Even more settings**: In Settings, Agent → Announce after, Attention, Terminal's Option as Meta, and Canvas's new panel size are new.
- **Repeat and Prompts in the palette**: Press ⌘P with a terminal in front: Repeat runs one of its recent commands again, and Prompts asks Claude one of your recent questions again.
- **What's new**: Click the sparkle on the right rail for this list; Mark all seen clears the dots.
- **More settings**: Open Settings (⌘,) and look under Terminal for font size and cursor, File for line wrapping, and Agent for tool calls.
- **One Settings screen**: Press ⌘, for every extension's settings, with a tab per extension, a description under each, and search.
- **Command palette**: Press ⌘P to jump to a workspace or panel, ask your agent, run a command in a shell, show a sidebar app, or run an action.
- **Shells survive restarts**: Shells keep running when Mozaic or its daemon restarts; a command cut off by a reboot offers Re-run.
