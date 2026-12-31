# Settings {#settings}

## What it is {#what-it-is}

Settings holds the app defaults: web search, language, appearance, conversation behavior, model defaults, memory instructions, MCP access, and advanced values. The left list has one tab for each section and chooses that section. The main pane shows that section. The panel on the right gives usage help for that page and the control in view. Web search is the first page. Runtime and local model defaults now live on the [Local provider](storyloom://models/providers/local) in Models. Local network now lives on the [Local network provider](storyloom://help/models/network-provider).

## What it is not {#what-it-is-not}

Settings is not a single chat. A value here is the default. A chat can override conversation options for itself.

Advanced settings are not the place to start. They expose stored values, including column widths, for direct editing.

The help panel on the right of Settings is not an editable setting, and it is not the full Help screen. It gives short, plain usage help for the open page and its controls.

Settings is not Help. Help is its own screen on the far-left rail, under the Settings button. Help explains the app. It does not change values. The notices that used to sit on Settings are in Help, under Disclaimers.

## How to use {#how-to-use}

1. Open Settings in the top navigation bar and choose a section on the left.
2. Use Appearance to preview a theme, spacing, notification position and message size. You can also hide timestamps.
3. In Conversation, choose a response style and length. Edit the character targets for each style here.
4. Save changes at the top of the page. Open Models to configure an individual model.
5. The bell in the navigation bar previews notifications. Hover or focus a temporary notification to pause its timer. Dismiss errors with the close button.
9. Right-click a settings row that has a switch, a list, or a button, or right-click a notice, to use its actions from a menu. See Context menus.

## How to choose options {#how-to-choose}

When you are unsure about a setting, point at it and read its entry in the How to use this page panel before changing it.

### Web search {#web-search}

Web search lets the Setup chat look things up on the web. Each search sends the words being searched to the providers that are on.

Allow web search is the main switch and is on by default. Turn it off to stop all web search. Every provider then shows off and cannot be changed until you turn the switch back on. Turning it back on brings back the providers you had chosen.

You can turn on more than one provider at the same time. Each search then asks every provider that is on and combines the results, leaving out repeated links. If one provider fails, you still get the results from the others. If no provider is on, the Setup chat says so.

### DuckDuckGo {#duckduckgo-search}

DuckDuckGo is the default provider. It needs no key or account. The first search takes longer while the app sets up DuckDuckGo search on this computer. DuckDuckGo sometimes limits searches for a short time. When that happens, wait a few minutes and try again, or also turn on Brave Search.

### Brave Search {#brave-search}

Brave Search is another provider you can turn on. It is off by default, even when a key is saved. It needs a Brave Search key. The app does not invent a key. Paste your key into the field inside the Brave Search box, then turn on the Brave Search switch in that same box. Saving a key leaves the switch as it is. If Brave Search is the only provider on and the field is empty, search says the key is missing. Saving the field stores the key on this machine. The key is not shown in the chat.

### Context menus {#context-menus}

A context menu lists the actions an item already has, using short labels. You find it on chats and messages, profiles, model rows, gallery and Reference media, generated media, memory banks and memories, notifications, Local network computers and jobs, and settings rows that have a switch, a list, or a button.

A context menu does not add new actions, and a text field keeps the usual editing menu.

Right-click the item. With the keyboard, move focus to the item and press Shift+F10 or the Menu key. Use the arrow keys to move, Enter or Space to choose, and Escape to close. Screen readers hear the menu name and each action label. The menu follows the app language and the Ocean or Porcelain theme.

Choose the action you want. A grayed action is not available right now. On a settings row with a list, pick the value to use; a switch offers Turn on or Turn off. A short notice stays on screen while its menu is open.

### Language {#language}

Language sets the language of the interface and of Help. The menu lists each language in its own name: English (US) and Português (Brasil). It does not change the language you write your chats in, and [Speech language](storyloom://help/model-setups/audio-settings) can be set separately.

Follow the OS uses the language of this computer's interface when the app supports it. On a Mac, that includes a language chosen only for this app in System Settings > General > Language & Region. Any other computer language uses English. Choose a language yourself to keep the app in that language whatever the computer uses.

You can also set `language` in Advanced. The accepted values are `system`, `en-US`, and `pt-BR`. The short forms `en` and `pt` are saved as `en-US` and `pt-BR`. The interface switches as soon as you save.

If a Help page cannot be loaded in the chosen language, the app and its MCP controls show the English page for that topic.

The MCP controls `list_help`, `read_help`, and `find_link` use the app language. Give them a `language` argument, such as `en-US` or `pt-BR`, to get results in another language for that request.

Error messages from the app follow this language too. Messages from other computers on the local network are translated when they are shown. Values inside a message, such as file paths and model names, and text from outside services stay as they were sent. An error the app has no translation for is shown in its original wording. The command-line tool and external MCP connections report errors in English.

### Appearance {#appearance}

System follows the computer’s theme. Select Dark or Light to keep a fixed palette. Choose Spaced, Normal or Cozy to adjust spacing throughout the app. You can also change the language here.

The window opens the way you left it: maximized, full screen, or normal with the same size and position. The app saves that state whenever you change the window and again when you close it. The first time you open the app, the window opens in the middle of your screen at a size that leaves some space around it. After you resize it, the app remembers your new size. Press F11 to enter or leave full screen. On a Mac, you can also use the green window button. Dragging a splitter saves that column width the same way. You can also focus a splitter and use the left and right arrow keys, holding Shift for larger steps. In a narrow window the right column moves below the page, and in a very narrow window the columns stack and the rail moves to the top. Saving other settings keeps the remembered window and column sizes.

### One app window {#single-instance}

The desktop app runs once at a time. If the app is already open and you open it again, the running window comes to the front. This works when you open the installed app, its icon, or the app executable directly.

Opening the app again does not start a second copy and does not change the window. The window keeps its size, position, and maximized or full screen state, and you stay on the same screen. If the window is minimized, it comes back the way it was.

Launch the app the way you usually do. There is no setting to choose, because this behavior is always on. The `storyloom` command-line tool is separate and keeps working while the desktop app is open.

### Conversation {#conversation}

These options are the defaults for a chat: conversation style, scene descriptions, media sending, and art style. A chat can inherit them or override them in its own settings.

Art style describes the look of the images characters send. Media sending sets how often characters send images in chats. A chat can still override media sending, and a profile can have its own art style.

### Response types and length {#response-types}

This section chooses how chat replies are written and how long they should be. Choose a **Response type** and a **Response length**, then press **Save settings**. The choice applies to the next reply, including regenerated replies.

- **SMS style text** writes brief, direct messages like phone messages, without scene descriptions. The default targets for Short, Normal, Long, and Longest are 80, 160, 280, and 360 characters.
- **Long text style** writes a fuller reply with dialogue and a little scene detail. The default targets for Short, Normal, Long, and Longest are 400, 900, 1600, and 2200 characters.

You can edit the style text of each format and each of its four lengths. Enter a whole number from 1 to 10000 for each length. These values are stored in the app's database and remain after you restart the app.

The model receives the style text and the character target, which includes spaces. The target is approximate, and the model gets extra tokens so it can finish its sentence. These targets do not change summaries or memory extraction.

Choose SMS style text for quick exchanges and Long text style for scenes with more dialogue. The Conversation style option under Conversation changes the same default choice: Short messages uses SMS style text, and Long scene writing uses Long text style. If a chat or a persona has its own conversation style, that chat or persona uses the corresponding format with the length chosen here. Set the chat or persona to Inherit to use the response type chosen in this section.

### Runtime {#runtime}

These choices are on the [Local provider](storyloom://models/providers/runtime) in Models. Device chooses where local models run. Keep Auto unless you need to force CPU or GPU. Choose the runtime that should load local models. Each choice shows the backend that this computer will use, such as CUDA. A runtime this computer cannot use is left out of the list. Mock appears only while mock models are on. A saved runtime this computer cannot use stays selected and is marked as not supported. Keep the runtime you already use unless a model requires another one. Changing runtime does not download a model. llama.cpp and stable-diffusion.cpp run on macOS, Windows, and Linux. On a Mac with Apple silicon, MLX-LM runs text models, MLX-VLM runs MLX models that read images, MLX-Audio runs speech, and mflux is an optional image runtime. Some models need one specific runtime: GGUF audio models use llama.cpp, MLX audio models use MLX-Audio, and mflux models use mflux.

A button appears to the right of a runtime dropdown when that runner needs attention. Download installs a missing runner. Update replaces an installed runner with the newer version this app uses. The button is hidden when the installed runner is current. Press it and wait for the install to finish. This installs only the runner, not a model. The local MCP does the same with `install_runner`, and `list_runners` reports `update_available`.

### Model defaults {#model-defaults}

These values seed a new model setup: context length, temperature, top-p, top-k, and max tokens. They use the same controls and limits as the [model pages](storyloom://help/model-setups/temperature): temperature goes from 0 to 2, top-p from 0 to 1, and top-k from 0 to 200. Context length and max tokens also accept 0 here, which lets the app choose. The app chooses context length from this computer's usable memory and the model, as in [Recommended working context](storyloom://help/model-setups/recommended-context), and a model never uses more than its context limit. Drag a slider or type a number. Memory, speculative decoding, and draft model are on the [Local provider](storyloom://models/providers/local_defaults) in Models. Change one setup later on Models when that model needs different values. Summarization and memory extraction are switches on the setup, not on this page.

### Memory instructions {#memory-instructions}

These instructions tell the model how to write and clean memory. The default asks the model, after each reply, to keep lasting facts the user stated, one short present-tense line each. It must not copy the reply or an internal id, and it must not store a passing action, a scene beat, or a reply-like line. It uses the profile name and the user's name, and it does not call the character by the model name. If a lasting fact or the place changed, it writes the new fact and marks the earlier fact past. If a fact already exists, it updates that line. On cleanup, it merges duplicates, keeps lasting facts, keeps an earlier lasting fact as past, and drops passing actions, scene beats, and repeated reply lines.

Edit the instructions when this computer should remember differently. Save settings keeps the change. The instructions cannot be saved blank. The app still refuses a reply, a chat line, or an internal id even if the instructions are edited.

### Local model defaults {#local-defaults}

Models > Hardware shows the desktop reserve, the model memory ceiling and the maximum number of concurrent local jobs. The app keeps 10% of RAM available for other work, with a minimum reserve of 1 GiB and a maximum of 12 GiB. This reserve applies even with optional limits off. Available memory can lower the ceiling further. A second local job requires at least 8 cores and 24 GiB of RAM. Downloads check for 2 GiB of free space beyond the remaining download when the drive reports available space.

These values are on the [Local provider](storyloom://models/providers/local_defaults) in Models and are for this computer: memory limit, speculative decoding, draft model, Minimum AutoFit context length, oMLX prompt-cache disk budget, model loading guardrails, and a custom memory limit. Set them for the machine you are on. They do not replace the sampling values on a model setup.

Before generating an image, the app adds up the memory used by the loaded chat model, the image model, and every companion file, such as the text encoder and the VAE. When memory is short, it unloads the chat model first. The next chat message loads that model again.

The desktop app uses one queue for model work. Chat replies and image generation run first. Summaries, memory extraction, and other background work wait at low priority until the GPU is free. If you start a reply or an image while background work is running, the background work pauses or stops and continues later.

Before starting each job, the app checks whether the needed models fit in memory. If they do not, the job waits, and the app unloads an idle model or runs the jobs one at a time. A chat reply and an image can run together when both models fit. During text generation, the app briefly pauses the model at short intervals so the display and other applications remain responsive.

With automatic adaptation on, default image sizes and step counts follow the available memory and processor. Qwen Image uses at least 28 steps, and other standard image models use at least 20. Turbo models use fewer steps because they are trained for fast generation. Custom image settings are kept.

### Local network {#local-network}

Local network is a [provider](storyloom://help/models/network-provider) on the Providers screen in Models. It lets two copies of this app on the same local network run each other's models. Sharing is off by default. A computer announces itself and listens for connections only after you turn on Share models on the local network. The connection is encrypted and only allowed computers can use it.

Local network works only on the local network. It is not a cloud service and does not sync your library. Chats, profiles, memories, and models stay on the computer that owns them. Job prompts and job files go to the allowed computer while a job runs there. That computer discards the job inputs and outputs when the job ends. Only allow computers you trust.

1. On both computers, add Local network in Providers, select it, and turn on Share models on the local network. Give each computer a name and press the Save icon.
2. Under Computers found, press the plus icon beside the other computer. If it does not appear, type its address under Connect by address and press the plus icon there. The other computer shows its address under its name.
3. Both computers show the same six-digit code in the notice stack at the bottom left. Check that the codes match, then press the check icon on both computers. Press the X icon to reject. You confirm once for each computer.
4. The other computer's models now appear on model pages when you choose Local network as the provider, under that computer's name. You can pick any model installed on it for text, image recognition, image generation, audio, or embeddings.
5. To run a kind of work on the other computer, choose one of its models in [Models](storyloom://help/model-setups/models-by-computer). For speech to text, use the [Speech-to-text model](storyloom://help/model-setups/speech-to-text-model) on the Audio page.
6. To end access, press the trash icon beside an allowed computer. Either computer can revoke access.
7. Right-click a Local network row, computer, job, or pairing code, or focus it and press Shift+F10 or the Menu key, to choose the same actions from a context menu.

A job uses the settings from the computer that asks for it. The computer that runs it lowers values it cannot handle, such as a context length or image size that is too large. When you pick a model on another computer from a model list, a notice in the stack at the bottom left shows the job. Press the Stop icon on that notice to stop the job. An image you send to another computer joins the running image notice, which shows the job after the image status. Press the Stop image generation icon on that notice to stop it. If the computer of the chosen model is closed or busy, this computer runs the job and a short notice says so. Another remote model you run directly waits in a queue while its computer is busy and stops when that computer is closed. Press the refresh icon to check again which computers are open.

Use a model on another computer when that computer is faster or has a model this one lacks. Keep sharing off when you only use this computer.

### Discovery problems {#local-network-problems}

A notice in Local network explains why this computer cannot find other computers or cannot be found by them. It appears when discovery fails to start, when this computer cannot announce itself, or when it cannot listen for other computers. The notice includes the system error. It is not a sign that your library was exposed, and it does not turn sharing off.

On a Mac, a No route to host or permission error usually means macOS is blocking local network access. Open System Settings > Privacy & Security > Local Network and turn on Storyloom. If you started the app from another app, such as an editor, turn on that app instead. The notice goes away within a few seconds after access is allowed. If it stays, turn sharing off and on again.

Other discovery errors often come from another program using port 47650, a firewall, or a missing network connection. Close the other program, allow this app in the firewall, or connect to the local network, and the app tries again on its own. While discovery is failing, you can still try Connect by address.

### MCP access {#mcp-access}

The app's MCP controls read and change profiles, chats, memories, models, downloads, and settings. The Setup chat uses these controls. The Allow external tools on this computer switch decides whether other tools on this computer can use them too. It is off by default. While it is off, only this app's own models can use the controls, and the app does not listen for MCP connections.

MCP access is not a cloud service and is not Local network. The server listens only at 127.0.0.1, so other computers and the internet cannot connect to it. Cloud agents and hosted chats cannot reach this address.

1. Open Settings and choose MCP access.
2. Turn on Allow external tools on this computer and press Save settings. The server starts and shows the connection details.
3. Use the connection details to add the server to your tool. Keep this app open while the tool uses it.
4. Turn the switch off when you finish and press Save settings. The server stops.

A connected tool can see and change the same things the Setup chat can. Many external tools send what they read to their own provider. That tool's privacy terms apply to that data. Tools that download, delete, or change access answer with a request for confirmation first and only run when called again with `confirm` set to `true`. Read what your tool is about to do before agreeing. The Setup chat can also change this switch after you confirm.

Turn it on when you want an external assistant to set up or manage the app for you. Keep it off when you only use this app's own models. If the page says MCP access could not start, turn the switch off and on again.

### Connecting an external tool {#mcp-connection}

Connection details appear while MCP access is on. Each value has a Copy icon.

- Server address is the Streamable HTTP address of the server. Name the server `storyloom`. The address and token stay the same after you restart the app, unless another program is using that port.
- Authorization header carries the access token. Every request needs this header. Press the Replace access token icon beside it to create a new token. Tools that use the old token stop working until you update their setup.
- Setup for your tool shows a ready-made setup. For Claude Code, run the command in a terminal on this computer. For Codex, add the lines to `~/.codex/config.toml`. For Grok Build, add the entry to `~/.cursor/mcp.json`, or run `grok mcp add --transport http storyloom` in the Grok Build terminal with the server address and `--header` holding the header. For Other MCP client, use the JSON in a client that supports HTTP servers with custom headers. A client that only starts local commands, such as Claude Desktop, needs a bridge such as `mcp-remote`.

### Messages {#messages}

Short notices and errors appear at the bottom left of the window and disappear on their own. Each short notice has a Close icon. Press it to dismiss that notice. When another notice appears, the newest one stays at the bottom and the earlier notices move up. A model download shows a short [download notice](storyloom://help/downloads/download-notice) with View download, and its progress stays on Model files. A running job, such as image generation, stays in that same stack until the work finishes. [Local network](storyloom://help/settings/local-network) jobs and pairing codes use this stack too. A running notice has no Close icon. Image generation shows Preparing image, then Generating image with the current step when the model reports it. Press the Stop image generation icon on that running notice to end only the image process. When the image is ready, the running notice goes away and a short Image generated notice appears, then disappears. That finished notice can be closed with its Close icon. A confirmation still uses the app modal and waits for one of its actions. Each action shows its name beside its icon, and Cancel is focused first so Enter does not delete by accident. Delete profile, delete chat, delete setup, delete a model file, delete a bank, delete a memory, and delete a gallery photo all ask in this modal.

A refused image shows its reason in this stack and stays until you close it. The first-launch notice waits in its own modal until you acknowledge it.

### Safety {#image-safety-rules}

**Disallow minor characters** (`block_minor_profiles`) is on by default. It prevents saving or copying a profile under 18 and starting or continuing chats with that profile, including group chats. Existing chats remain readable. Turn it off for family stories with child characters. Ordinary narration is outside this check.

**Disallow images of minors** (`block_minor_images`) is also on by default. It checks image requests, including profile ages and recognized age terms in English and Portuguese. To create age-appropriate images using a child character profile, turn off both options. Sexual or intimate images involving minors remain prohibited in every configuration.

In Settings → Safety, clear each option you want to change, choose Save and confirm each change separately. Cancel stops the save. MCP can turn these protections on, but only the desktop interface can confirm turning them off. Each computer applies its own checks.

Age is optional. Enter a whole number of years, including 0 for an infant. If an older profile has an unclear age, edit it before using it again. A blank or ambiguous age cannot establish adulthood for an intimate image. The app considers the selected character and other chat participants it recognizes by name or handle in the image request. It cannot reliably identify everyone from a description.

The [image generation safeguards](storyloom://help/disclaimers/image-safety) are built into the app. They are not settings, so advanced JSON and the local MCP cannot edit or turn them off. Minor safety, non-consensual intimate content, sexual violence, and the reference photo refusal always stay on.

**Block uncertain classifications** (`block_uncertain`) is on by default in Settings → Safety. It applies only when a content guard is active. To allow uncertain results, clear the checkbox, choose Save and confirm. Cancel keeps blocking on. The local MCP can enable blocking but cannot disable it. Each computer applies its own setting.

Only an explicit uncertain or controversial verdict without a prohibited or unknown category can pass when blocking is off. Some models never return this verdict. Built-in rules and explicit refusals still apply. An unsafe result with no recognized category blocks generation. A malformed or contradictory reply is checked once more. If it is still invalid, generation stops. An online guard may receive the request twice.

The former keys `image_safety_enabled`, `image_safety_rules`, and `reference_photo_rule` were removed. If an older `settings.json` still has them, the app ignores them. The MCP rejects them as unknown settings.

The [language](storyloom://help/settings/language) you use picks the English or Brazilian Portuguese version of the check. A request for another language uses the shared checks. Every version applies the same refusals and recognizes both English and Portuguese terms.

`safety_notice_ack` is `true` once you acknowledged the first-launch notice. To also check requests in other languages, install a [content guard model](storyloom://help/model-setups/guard-settings). A content guard model that finds sexual content in a request that uses a photo that may show a real person refuses that request.

### External provider permissions {#provider-permissions}

When you select or save a model from an API provider or command-line tool, review the provider, purpose and data before allowing access. Choosing Cancel leaves access blocked. Local models need no permission. Paired computers use [local network settings](storyloom://help/settings/local-network).

Conversation includes assistant requests, chat history, profiles, memories and tool results. Image recognition sends images and text. Image generation can send prompts and reference photos. Audio sends text for speech. Embeddings send text for indexing and search. A hosted content guard receives image requests and relevant character descriptions.

Settings → Safety lists your grants. Revoke stops new requests immediately. It cannot recall data already sent. To grant access again or authorize an older setup, select the model or save its setup. A different provider, purpose or custom endpoint needs separate approval. MCP cannot grant permission, acknowledge the first-launch notice, or disable or replace the active guard.

### Advanced {#advanced}

Edit advanced values only when you know the key. Window size, window position, and column widths appear here. The window and the splitters write those values. Saving advanced settings keeps the remembered window and column layout. What each JSON value does opens, in Help, a reference for each value written in the app language.

The notice that a conversation may be stored when a model or provider runs outside this machine is in Help, under Disclaimers. Settings does not show that notice.

### Local logs {#local-logs}

Storyloom writes diagnostics for the desktop, command line, MCP tools, and background work in the `logs` folder of its data directory. Each line in `storyloom.jsonl` is a JSON record. With privacy enabled, records describe operations and their status without recording their contents.

`log_level` controls which events are recorded. `error` records failures. `warn` adds warnings such as a fallback to local processing. `info` adds routine operations, `debug` adds internal steps such as preparing model inputs, and `trace` adds frequent checks such as download progress polling. The privacy setting applies at every level. Increasing the level keeps private content hidden unless you explicitly disable log privacy.

Edit the logging keys in Advanced JSON and save. Set `log_disable_privacy` to `true` to record private diagnostic content. The files are plaintext and can contain entire conversations and assembled prompts. Handle them like your private story data. Credential-bearing operations and raw media are excluded from content capture. Records larger than 1 MiB keep their diagnostic metadata and omit the payload.

`log_max_mib` is shared between `storyloom.jsonl` and `storyloom.previous.jsonl`. Rotation replaces the previous file with the active one. A lower cap takes effect on the next write. Turning privacy back on or stopping logging affects new records. Existing files remain on disk until rotation or manual deletion.

### Image prompt templates {#image-prompt-templates}

Image prompt templates are the wording the app adds around an image request. They live in the `image_prompts` object of advanced JSON, and each one starts with the app's default wording. They cover scenes made from reference photos, art style, photograph style and negative prompts, the profile's written appearance, and chat scene images.

Templates are not safety rules. The [image safety rules](storyloom://help/settings/image-safety-rules) still check the final prompt that your templates produce, and the content guard model reads that full prompt.

To change a template, open Advanced in Settings, edit its value under `image_prompts`, and save. Keep the placeholders in braces, such as `{scene}` for the requested scene. To go back to a default, delete that key and save. The What each JSON value does link lists every key. The local MCP changes them with `save_settings`.

Keep the defaults unless an image model misunderstands the wording. Change one template at a time and compare the results. With the default reference templates, every reference photo is the same person, and the scene has exactly one person unless your prompt asks for more.

### Helper debugging {#helper-debug}

Helper debugging shows the hidden Setup helper in the Advanced area. It is off by default. Turn on the switch or set `helper_debug` to `true` in the JSON, then save. You can edit or reset the helper persona's name, description, tone, and limits, rename or clear the helper chat, and add, edit, or delete what the helper remembers. Deleting and resetting ask first. This panel does not move the helper onto Profiles or Memory, and turning it off hides the panel again without removing anything. Leave it off for normal use.
