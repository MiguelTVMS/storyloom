# Links {#links}

## What it is {#what-it-is}

An app link is an address for one part of the app, such as a screen, one setting, a profile, a profile section, a model, a model part, a chat, a gallery item, a memory bank, or a Help section. Opening a link goes to that part, puts the focus on it, and highlights it briefly.

Every app link starts with `storyloom://`. For example, [Theme](storyloom://settings/appearance/theme) opens the theme setting.

## What it is not {#what-it-is-not}

An app link only changes what the app shows. It does not change settings, save anything, download files, or delete anything.

App links work inside this app. They are not web addresses, and a web browser cannot open `storyloom://` on its own. Links to your profiles, chats, and gallery items use the ids saved on this computer, so they may not match on another computer.

## How to use {#how-to-use}

Click an app link in a chat reply or in Help to open it.

To type or paste a link, press Links on the far-left rail, or press Ctrl+L (⌘L on a Mac). The box shows the link to what is open now. Paste or type another link over it and press Enter or the arrow button. In this box `storyloom://` is optional, so `settings/appearance/theme` also works.

Pasting an app link anywhere in the app outside a text box also opens it.

The copy button in the Links box copies the link shown there. Right-click a chat, message, profile, gallery item, model, model part, download, memory bank, memory, setting, profile field, Help section, or a screen on the rail and choose Copy link to copy the link to that item.

If the target no longer exists, the app says so. If the target is hidden for now, such as the local network options while sharing is off, the app opens the nearest visible part and says that the target is not available.

### Links in the Setup chat {#setup-links}

The Setup chat can include app links in its replies. Ask it where something is, and click the link it gives you. The helper looks up the right link with its `find_link` tool. When the Setup chat is in its own window, the link opens in the main app window.

## How to choose {#how-to-choose}

Use the link to the most specific part you mean. A link to one setting opens its page and focuses that setting. A link to the page opens the page without choosing a setting.

### Link format {#link-format}

Each part after `storyloom://` narrows the target. Drop the parts at the end to open a broader place.

- `storyloom://chats`, `storyloom://profiles`, `storyloom://memory`, `storyloom://models`, `storyloom://settings`, `storyloom://help`: a screen.
- `storyloom://settings/<page>/<setting>`: a settings page or one setting. Setting names are the same names used in the advanced JSON, such as `temperature`.
- `storyloom://profiles/<profile-id>/<section>/<field>`: a profile, a section (identity, physical, personality, writing, gallery, options, summary), or one field. `storyloom://profiles/new` starts a new profile.
- `storyloom://gallery/<profile-id>/<item-id>`: one gallery item of a profile.
- `storyloom://chats/<chat-id>/<section>/<field>`: a chat, a section (settings, composer, character, history), or one chat setting. `storyloom://chats/<chat-id>/message/<message-id>` is one message. `storyloom://chats/new` starts a new chat.
- `storyloom://memory/<bank-id>/<section>/<item-id>`: a memory bank and its name, profile, facts, or summaries.
- `storyloom://models/<model-id>`: a model. Add `info`, `download`, `setup/<setting>`, `parts`, or `parts/<part>` for one of its parts.
- `storyloom://models/setups/<type>/<setting>`: the setup for conversation, image_recognition, image_generation, audio, or embedding.
- `storyloom://models/<providers|downloads|search|runners|hardware>/<item>`: a model tool and one item in it.
- `storyloom://help/<topic>/<section>`: a Help topic or one section.

Characters such as `/` and `:` inside an id are written as `%2F` and `%3A`. Copying a link from the app does this for you.

### Links in a browser and through MCP {#browser-and-mcp}

When the app interface runs in a browser, add `#/` and the link path to the address, as in `index.html#/settings/appearance/theme`, or use `?link=` followed by the link.

The local MCP also has a `find_link` tool. It lists app links that match a few words and shows the link format. Placeholders such as `PROFILE_ID` stand for ids saved in the app.
