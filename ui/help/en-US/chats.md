# Chats {#chats}

## What it is {#what-it-is}

Chats is the conversation workspace. The left pane lists chats. The middle pane shows the current conversation. The right pane holds chat settings, pinned lines, and history search.

A chat belongs to one user profile and one or more characters. Replies are written by the character model you chose. Settings > Response types and length chooses the style and the target number of characters for these replies. A reply is one turn from the character. The app keeps the transcript, the files you share, and the settings that apply only to this chat.

## What it is not {#what-it-is-not}

Chats is not the place to edit a character's identity, appearance, or photo set. Those live on Profiles.

Chats is not the place to create, rename, or edit memory banks. Facts and summaries live on Memory. A chat can still search its own history.

Chats is not the model catalog. Installing, downloading, or choosing the Conversation model happens on Models and in Settings. A character uses that Conversation model.

Chat settings are not global defaults. Changing them here affects this conversation only.

Deleting a chat is not the same as deleting its memories. The app asks whether memories written from that chat should also be deleted. Gallery photos stay with the profile gallery.

The chat list does not include the Setup chat. Open that chat with the Assistant icon on the far-left rail.

If a profile used by a chat is deleted, that chat stays in the list and can still be read. It is blocked and cannot be used anymore.

## How to use {#how-to-use}

1. Open Chats in the top bar.
2. Press the plus button. Choose your persona and one to three AI characters. In a group, type @ to choose who replies.
3. Type a message and press Enter or Send. Shift+Enter adds a line, and the message box grows as you type. If your keyboard is still composing a character, Enter finishes that character first. Just above the message bar, the chat shows Loading the model with the load percentage while the model loads, then Thinking when the model is ready and the reply has not started. Stop appears only while that reply is loading or generating. Then the character answers the latest message in the first person. Short messages get that reply too. The reply stays one turn from the character and stops if the model starts writing your lines, another speaker label, or the same line again. Roleplay text is a lighter purple italic. A scene span keeps its asterisks and is brighter than that line, closer to white on both bubbles in Ocean and darker on the character bubble in Porcelain. Text written as **bold** is stronger than the surrounding line.
4. Attach a document or a photo when the reply should use a file. Documents stay in the message. Photos are kept for the model when the model can read images.
5. Use Reply to continue from an earlier message, or the edit controls on a user or assistant line to rewrite that line and continue from there. The edit box has a check icon to save the new text and an X icon to leave the line as it was.
6. Pin a line when it should stay visible in the side pane.
7. Open a chat, then press the delete button at the top of that chat. The app modal asks. Choose Delete chat and memories, Delete chat and keep memories, or Cancel.
8. Open Details to inspect the character. Pin the panel to keep it beside the conversation.
9. The sidebar shows recent resource usage. On macOS and Linux, app CPU and RAM include subprocesses. GPU usage is system-wide. A dash means no reading is available.
10. Right-click a chat, a message, or its media to open a menu of the actions that item already has. See Context menus.

## How to choose options {#how-to-choose}

### Context menus {#context-menus}

A context menu gathers the actions a chat, a message, or a piece of chat media already has. It adds no new actions. Right-click the item, or focus it and press Shift+F10 or the Menu key. Move with the arrow keys, choose with Enter, and close with Escape. While you are editing a message, the text field keeps the usual editing menu.

On a chat in the list, choose Open, Rename to jump to the chat name, Chat settings, or Delete. On a message, choose Edit, Branch, Rollback, or Regenerate when those buttons are shown. On chat media, choose Open, or Accept image when the image still waits for approval. The media viewer offers its playback, zoom, and Close controls the same way.

### Reply status {#reply-status}

You can send another message, ask for a reply, or request a chat image while a generation is running. The Setup chat can also queue messages. Storyloom starts these requests and gallery batches in submission order, using the chat you submitted each request from. The notice at the bottom of the main window shows how many requests are waiting. Stop ends the active request. The next request can then start. Closing Storyloom clears the queue.

Loading the model appears while the character model is loading. The percentage rises while the model loads and reaches 100 when the model is ready. Thinking then appears while the reply has not started. The status hides when the reply text begins. If the file cannot load, loading stops and the chat shows the error. A PLE table is not a chat model, so a setup that points at one cannot answer. After a reply, the model stays in memory for five minutes, so the next reply does not load it again. While a local model is loaded, the circle above the machine icons on the far-left rail fills with that model memory. Hover the circle for the model memory and the available RAM. When the app closes, that loaded model and its helper processes stop. If the app crashes, the next start stops leftover processes from this app.

### Stop {#stop}

Stop appears only while a reply is loading or generating. Press it to end that reply. Stop stays hidden when the chat is idle.

### Setup chat {#helper-chat}

The Setup chat helps you configure the app. It is named Setup, or Configuração in Portuguese. It lives in its own floating panel, so it is not in the chat list and you can use it from any screen.

1. Open Assistant from the top bar. In Models, choose Assistant to use a separate model or inherit the conversation model.
2. Type a message and press Enter or the Send arrow. You can also use the microphone icon. The message bar works like the one in other chats: Shift+Enter adds a line and the box grows as you type.
3. Use the pin button to keep the assistant beside your workspace. Select the crossed pin to undock it.
4. Press the pencil icon in the top bar to rename the chat, then press Enter. Escape keeps the old name.
5. Use the icons under a message to edit it, roll back to it, or regenerate the reply. Editing uses the same box, check icon, and X icon as other chats.
6. Press the Open in its own window icon to move the chat into a separate window. You can drag that window anywhere on your screen, outside the app.
7. Press the Return to the app icon in that window, or the Assistant icon on the rail, to bring the chat back into the floating panel.
8. Close the panel with its Close assistant icon, Escape, or the Assistant icon. Close the separate window with its Close assistant icon or the window's own close button.

The floating panel and the separate window show the same conversation and are never open together. Opening one closes the other. Closing the separate window closes the Setup chat completely. Press the Assistant icon to open it again.

Keep the floating panel when you want quick help while you work in the app. Use the separate window when you want to see the whole app and the assistant side by side.

The Setup chat is not a roleplay chat. It has no character panel, chat settings, or image button. Its user and helper profiles stay hidden, so they do not appear on Profiles, in the new-chat pickers, or in the character panel. The helper keeps a private memory of what worked and what failed: models that ran or failed, missing model parts, changes it made, and choices you confirmed. That memory stays off the Memory screen and is used only by the helper. To see or change it, turn on Helper debugging in Settings > Advanced. It cannot be deleted, branched, or copied into a second Setup chat. Replies follow the app language. If no text model is installed, the chat says so and links to Conversation on Models. A download, install, or delete waits until you reply yes. The chat then says briefly whether that action finished. Web search uses the providers turned on in Settings > Web search. DuckDuckGo is on by default. If web search is off, search says so. The chat can read an https documentation page as text. Roleplay chats do not use these management tools.

Ask the helper to create or edit a profile, list the models you have, or show which models are missing parts. It can also change any setting, choose the model for conversation, image recognition, image generation, or memory embeddings, and manage model setups, memory banks, gallery photos, and downloads. It can list the app's [model options](storyloom://help/model-setups/model-options) and download and set up the one you ask for, such as a Comfortable, Balanced, or Most of this computer conversation model, or a Recommended, Small, or Extra-small model of another type. It can download or choose the missing parts of an image model and pause, stop, resume, or cancel a download. The helper talks to your conversation model through that model's chat template and tool calling, with at least 16,384 tokens of working context when the model supports it. For an incomplete image model, it checks the parts and lists the files it suggests, with their sizes, before you confirm. Changes it makes appear in the app after its reply. Its replies can include [app links](storyloom://help/links/setup-links) that open and highlight the part of the app it mentions.

### Speech to text {#speech-to-text}

The microphone icon next to the message box turns what you say into text. The same icon sits in the Setup chat. Press it, speak, and press it again to stop. The text is added to the input, so you can edit it before sending. Recording stops by itself after two minutes. Speech to text does not send the message for you and does not keep the recording. When other generation work is running, the transcription waits its turn.

The app uses your operating system's speech recognition when it has one, on macOS and Windows. Allow microphone and speech recognition access when the system asks. If no words are recognized, the app says so and keeps using the same engine. When the system has no speech recognition, or it fails, the app offers to download the local Cohere Transcribe 2.0 Nano model. On a Mac with Apple silicon it runs on MLX-Audio and is about 570 MB. On other computers it runs on llama.cpp and is about 470 MB. Windows speech recognition has no Portuguese, so Portuguese uses the local model there. The language follows the app language unless you change Speech language on the Audio page of Models. To choose the engine yourself, set `speech_engine` in Settings > Advanced to `auto`, `os`, or `local`. Leave `auto` unless you want to force one engine. When the local model starts downloading, a short [download notice](storyloom://help/downloads/download-notice) offers View download to follow it on Model files.

### Delete chat {#delete-chat}

The delete button sits at the top of the open chat. The app modal asks. Delete chat and memories removes the conversation and the memories written from it. Delete chat and keep memories removes the conversation and leaves those memories in the bank. Cancel leaves the chat as it is. Gallery photos stay with the profile gallery. Notices and other confirmations use the same modal.

### Chat settings {#chat-settings}

In chat settings, choose the conversation style, scene descriptions, and media sending for this chat. Leave a field on Inherit when this chat should follow Settings. Save conversation settings to keep the change. Each option is a row with its name on the left and its list on the right, the same layout as the profile Conversation tab. To rename the chat, type in Chat name and press Enter or the Rename icon beside it.

Short messages keep replies brief. Long scene writing lets the reply describe the scene. Scene descriptions on lets the reply include the scene. The character answers that scene in its own voice. Media sending controls how often a reply may include an image. Roleplay text stays a lighter purple italic in Ocean and in Porcelain. A scene span keeps its asterisks and is drawn brighter than that line. Text written as **bold** is drawn stronger than the surrounding words.

Images in a chat go through the [image generation safeguards](storyloom://help/disclaimers/image-safety). If an image is refused, a notice says why and no image is made.

Summarization and memory extraction follow the character's model setup. Turn those switches on or off on the setup. The reply uses the lasting facts that match the message when the character has a memory bank. A reply, a question already in the chat, a passing action, or a scene beat is not attached again as a memory for the next reply. A lasting fact stays available after the chat moves on. When the message asks what used to be true, the reply also receives the earlier fact, marked Past. If a needed detail is missing from memory, the chat can recover it from the earlier messages.

For every scene image, a model that supports reference images uses the photos in the Reference group of the character gallery, in priority order, to make a new full-body scene of the same person, and shows below the image which photos were used. This also applies when the conversation does not mention the character by name. Other models generate the scene from a complete written description of the current moment and the character's appearance, written in plain words without field labels. A scene image is a full view of the current moment. By default, a scene made from reference photos shows exactly one person unless the moment calls for more. You can edit the wording the app adds to scene images in the [image prompt templates](storyloom://help/settings/image-prompt-templates).

Images are generated in the background, so you can keep using the app. The status appears in a running notice at the bottom left of the window. It starts with Preparing image, then shows Generating image, step N of M when the image model reports its steps, or Generating image when it does not. Press the Stop image generation icon on that notice to end only the image process. If a reply is running, its status stays above the message bar. If you open another chat, the image status includes the name of the chat that started the image. When the image is ready, the running notice goes away and a short Image generated notice appears at the bottom of the stack, then disappears. The running notice has no Close icon. The Image generated notice can be closed with its Close icon. Image generation also stops after 10 minutes on a GPU or 30 minutes on a CPU. Qwen Image Edit and any image made from reference photos can run for up to 30 minutes on a GPU. If generation fails, the app shows a short error.

If a reply or an image has to wait, its status shows **Waiting for other model work** or **Waiting for available memory**. It starts automatically when the earlier work finishes or enough memory is available. You can stop the active request while it waits for model resources.

### Viewing chat media {#chat-media}

Click an image, audio item, or video in a chat message to open it in a modal. The same media viewer opens media from chat, the gallery, and profile avatars. For an image, use the Zoom in and Zoom out icons, and scroll to see other parts of an enlarged image. The Fit image to window icon restores the whole image. For audio or video, use the Play and Pause icons. Move the Seek slider, or use the icons to move backward or forward 5 seconds. Press Close media viewer, press Escape, or click outside the modal to return to the same chat. Closing the modal stops its playback. The modal only displays the media; it does not change or delete it. Use the gallery to manage saved media.

Notices about stored conversations, illegal use, deepfakes, and models are in Help, under Disclaimers. They are not shown under the message bar.
