# Characters {#profiles}

## What it is {#what-it-is}

Profiles holds the people in the roleplay: the user you play, and the characters who answer. Each profile stores identity, appearance, clothing, personality, speech, system text, first message, and a photo. The list can show every profile, only User profiles, or only AI profiles.

The details form on the left is where that data is edited. The photo on that form is the same image shown in the summary.
Age is optional. Enter a whole number of years, including 0 for an infant. If an older profile has an unclear age, edit it before using it again. A blank or ambiguous age cannot establish adulthood for an intimate image. The app considers the selected character and other chat participants it recognizes by name or handle in the image request. It cannot reliably identify everyone from a description.

[Character and image protections](storyloom://help/settings/image-safety-rules)

**Disallow minor characters** (`block_minor_profiles`) is on by default. It prevents saving or copying a profile under 18 and starting or continuing chats with that profile, including group chats. Existing chats remain readable. Turn it off for family stories with child characters. Ordinary narration is outside this check.

## What it is not {#what-it-is-not}

Profiles is not a chat. Writing messages happens on Chats, after a character is attached to a conversation.

Profiles does not show the hidden Setup profiles. Those profiles only serve the Setup chat.

A profile photo is not the gallery. The photo is the current avatar. Extra images, including the photos used as a base for scene images, live in the gallery.

A profile does not download models and does not choose a model. Profiles inherit the Conversation model chosen on Models. A saved profile keeps any earlier setup choice in its stored data.

A profile does not edit memories. An AI profile only chooses which memory bank it uses. A human profile cannot have memory and does not receive a bank. Facts and summaries are managed on Memory.

Deleting a profile is not deleting a chat. A chat that used the deleted profile stays in the list and can still be read. That chat is blocked and cannot be used anymore.

The list filter is not a kind change. Showing only User or only AI hides the other rows. It does not turn a character into a user, or a user into a character.

After a profile is created, its kind cannot change. A human profile stays human, and an AI profile stays AI. The Kind control is locked on the profile screen.

## How to use {#how-to-use}

1. Open Characters and search by name or @handle. Filter by All, Your persona or AI character.
2. Select a character or use the plus button to create an AI character or your own persona.
3. Give each AI character a unique handle for group conversations.
4. Open Appearance to add, edit or remove attributes. Preview the prompt to check the description.
5. Open Gallery to add media and arrange reference images in priority order.
6. Save the character. Open Memory to review facts and summaries.
7. Press the Copy icon on the profile header to duplicate the profile, or Save profile to keep the edits. The delete button sits next to Save profile. It asks in the app modal before deleting. The summary on the right only shows the saved details. In a narrow window it moves below the form. Start a chat from Chats.
8. Drag the splitter to change the profile list width. The last width is saved.
9. Right-click a profile in the list, or press Shift+F10 or the Menu key on it, and choose Open, Copy, or Delete. Right-click the photo to manage it, upload one, or choose one from the gallery.

Click the avatar in the profile summary or in a conversation to open it in the media viewer, where you can zoom in, zoom out, and fit the image to the window.

## How to choose options {#how-to-choose}

### Profile photo {#profile-photo}

Choose from gallery changes the profile photo to an image already stored in this profile's [gallery](storyloom://help/gallery/what-it-is). It does not upload, create, or move an image, and the chosen image stays in the gallery. Videos, audio, and other files are left out of this choice.

Press the photo on the details form, then press the Choose from gallery icon beside Upload photo. A window shows the images in this profile's gallery. Select one to save it as the profile photo immediately. The current photo is outlined when it came from that gallery. The Close icon or Esc leaves the photo as it is. The icon appears only on a saved profile. When the gallery has no images, add some on the Gallery tab or use Upload photo.

You can also right-click an image on the Gallery tab, or press Shift+F10 or the Menu key on it, and choose Use as profile photo. That choice does the same thing and replaces the current profile photo.

If the avatar or the chosen image is in Reference, the new profile photo is the first reference. The previous avatar's image stays in All media when it came from the gallery. Deleting the chosen image from the gallery also clears the profile photo once no other profile keeps that file.

The chosen image keeps its recorded source. An uploaded photo, or an image made from one, is still treated as a possible photo of a real person by the [image generation safeguards](storyloom://help/disclaimers/image-safety).

Use Choose from gallery for an image already saved with the profile. Use Upload photo for a file on your computer. That icon opens the same kind of file picker as Add images in the gallery, and the line below it shows the chosen file. On a new profile, the photo is saved when you press Save profile. Prefer a clear, front-facing picture for the avatar. The helper can do the same with set_profile_avatar_from_gallery, using an id from list_gallery.

### Generation {#conversation-tab}

For AI characters, choose a writing style, scene descriptions and media frequency. Choose Inherit from Settings to follow changes in [Conversation settings](storyloom://help/settings/conversation). Your persona keeps only image preferences here.

Set the art style and review the references. The chat supplies scene direction. Open Models to change the model.

### Delete profile {#delete-profile}

The delete button sits on the profile header, next to Save profile. It appears only for a saved profile. The app asks before deleting. If a chat uses the profile, the question warns that the chat will be blocked and cannot be used anymore. Confirming deletes the profile and its memories. The chat stays, in read-only mode. Cancel leaves the profile as it is.

Choose User for the person you play. Choose AI for someone the model will voice. Make that choice when you create the profile. After that, the kind stays fixed.

Choose All on the list when you want every profile. Choose User to see only the people you play. Choose AI to see only the characters. The filter changes the list. It does not change a profile's kind.

Turn on Apply system text when the profile's system text should be sent to the model. Turn on Apply first message when a new chat should open with that first message.

Write physical details in the Appearance fields when scene descriptions should follow a specific build, face, hair, and clothing. Leave a field blank when the model may invent that detail.

Use Tags to mark a profile for later filtering. Tags do not change what the model is told unless those words also appear in the profile text.

On an AI profile, choose that character's own bank when it should keep separate memories. Choose a shared bank when another AI profile should see the same facts and summaries. A new memory in a shared bank is visible to every AI profile that uses it. A human profile cannot choose a bank.

Notices about illegal use, including deepfakes, are in Help, under Disclaimers. The profile photo controls do not show them. Images made from this profile go through the [image generation safeguards](storyloom://help/disclaimers/image-safety).
