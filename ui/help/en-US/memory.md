# Memory {#memory}

## What it is {#what-it-is}

Memory holds banks of short current facts and summaries. Only AI profiles can have a memory bank. Human profiles cannot have memory. Each AI profile uses one active bank. The same bank can be used by more than one AI profile. A new fact or summary is visible at once to every profile that uses that bank.

After a reply is saved, the desktop app updates summaries and memories in the background when the GPU is free. It combines pending turns, memory extraction, and memory cleanup into fewer model runs. When possible, one run writes both a summary and the memory updates. New memories may therefore appear a few seconds after the reply. If you close the app before this work finishes, the pending updates resume the next time the app starts.

A bank keeps lasting facts. Lasting facts stay until the story changes them, such as where the spare key is kept. A short place can stay as the current scene. A passing action, a scene beat, and a reply-like line are not kept.

After a reply, the model follows the memory instructions in Settings. Those instructions can be edited. They cannot be saved blank. The writer is given the profile name and the user's name. A stored fact uses those names. It does not call the character by the model name.

When a memory action starts and no embedding model is installed, the app says it will download multilingual-e5-small, downloads that model, and uses it for memory search. Press View download on that short notice to follow the transfer on Model files. The download does not start before a memory action or before you add the Local provider in Providers. You can also download it, or a smaller embedding model, from the Embedding page on Models. Memory search also needs Python 3 on this computer. On Windows the app uses a real Python install, including pyenv, and skips the Microsoft Store shortcut that only opens the Store. If indexing memories with the embedding model fails, a notice shows the error. Memories are still saved and can be found by their words.

A lasting fact the user stated stays in the bank. It can restate that user's line. A finished event that already happened, such as a dinner after work, stays as Past. A passing action, such as a glance, sitting down, or setting a cup down, is not kept. A scene beat, such as a dinner invitation or a plan for the evening, is not kept. A line that restates the reply is not kept. When a lasting fact changes, the new fact is current and the earlier fact stays under Past. The same rule covers a move, a job change, or a finished book.

When a lasting fact changes, the new fact replaces the older one. The old line stays in the bank as past and comes back only when someone asks about earlier. A later reply uses the current fact. When someone asks what used to be true, the reply also receives the earlier fact, marked Past. A paraphrase of the same claim stays one row. A line marked Past is history, not a scene beat.

The left list shows the banks. The main pane shows the selected bank, the profiles that use it, and the facts and summaries stored in it. Current facts come first. Past facts follow under Past. The list shows the fact itself. It does not show an internal id.

## What it is not {#what-it-is-not}

Memory does not list the Setup helper's private memory. You can see that memory only with Helper debugging in Settings > Advanced.

A memory bank is not a chat transcript. Chat history stays with the chat, including after older lines are folded into summaries. A reply, a long slice of a reply, a question already in the chat, a past-tense rewrite of a reply, a passing action, a scene beat, a reply-like line, and an internal memory id are not saved as facts. A lasting fact the user stated can be saved even when it restates that line. Lasting facts stay, and a changed lasting fact stays under Past. Gallery photos stay with the profile gallery. A summary is not stored again as a second copy of a fact that is already in the bank.

Memory is not a profile editor. An AI profile only chooses which bank it uses. Human profiles do not appear in the bank's profile list. Creating, renaming, copying, deleting, and editing the contents of a bank happens here.

Detaching a bank from a profile does not delete the bank. Deleting a bank removes its facts and summaries and clears it from every profile that used it.

Deleting a chat does not by itself delete the bank. When a chat is deleted, the app asks whether memories written from that chat should also be deleted. Memories kept after the chat is gone stay in the bank.

## How to use {#how-to-use}

1. Open Characters, select an AI character and choose Memory.
2. Switch between Facts and Summaries. Use the source filters to hide or restore matching items. An edited item keeps its original source icon.
3. Enter a fact or summary and save it. Use the pencil to update an editable entry or the trash icon to delete one.
4. Choose Settings and open Memory instructions to change what the model remembers.

## How to choose options {#how-to-choose}

Use Facts for lasting details and Summaries for a short account of events. Each character opens its assigned memory automatically. If existing characters share memory, changes apply to all of them.
