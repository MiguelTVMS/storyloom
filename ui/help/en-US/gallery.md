# Gallery {#gallery}

## What it is {#what-it-is}

The gallery is the set of photos stored with a profile. It has two groups. All media shows the avatar and every image, video, and audio item saved in the gallery. Reference contains the images used to generate new images of this profile, in the gallery and in chat.

The top-right corner of each item shows the format of the stored file, such as PNG or JPEG.

The order in Reference sets the priority, including the avatar.

Qwen-Image-Edit-2509 and Qwen-Image-Edit-2511 accept up to three reference photos and need their Qwen2.5-VL vision projector. The original Qwen Image Edit and Flux Kontext accept one photo. Qwen Image 2.1 accepts reference photos when its matching vision projector is installed. Qwen Image 2.1 accepts up to ten. Ideogram 4.6 accepts several reference photos without a vision projector, until their combined size reaches its limit of about twenty 1024 × 1024 photos. Larger photos use more of that space. An image model on another computer receives the first eight. When there are more photos than the model accepts, the app uses the first ones in Reference. After generation, the [image details](storyloom://help/gallery/image-details) show which photos were used, and chat shows the same information below the image. Models that do not support reference photos generate the scene from a written description of the moment and the character's appearance. That appearance is written in plain words, without the profile name or field labels such as "Name:", which image models may draw as text.

When a model uses reference photos, the app asks it for a new scene of the same person. The app tells the model that every reference photo shows that one person and that the scene has exactly one person unless your prompt asks for more. The first photo provides the face and identity, and the others are further views of the same person. You can edit this wording in the [image prompt templates](storyloom://help/settings/image-prompt-templates). The written appearance on the profile is left out of that request, so the likeness comes from the photos. The app also shifts the image seed for each referenced scene, because reusing the seed that made a photo tends to copy its pose and framing. With the default image settings, Qwen Image 2.1 uses guidance of 4.5 for these scenes, and Ideogram 4.6 keeps 12 steps and guidance of 1.

New gallery images go through the [image generation safeguards](storyloom://help/disclaimers/image-safety). A photo of a real person in Reference cannot be used for sexual or intimate images, while a clothed portrait or scene still works. The [image safety rules](storyloom://help/settings/image-safety-rules) are built in. Storyloom verifies both AI labels before adding an image to the gallery. If marking fails, no new image appears. Images depicting minors are blocked by default, even when child characters are allowed in chats. For ordinary family pictures, review [Settings → Safety](storyloom://help/settings/image-safety-rules).

## What it is not {#what-it-is-not}

The gallery is not the chat transcript. A picture already sent in a conversation stays on that chat while any profile still keeps that photo.

The gallery is not the model list. An image model is a model setup. A gallery photo is a reference picture.

A reference photo is not automatically the avatar. The profile photo and the Reference group are separate choices.

## How to use {#how-to-use}

1. Open the profile and select the Gallery tab. The question mark beside the notes at the top opens this Help topic.
2. Press the Add images icon beside All media to upload one or more images. Uploaded images appear in All media. The icon is available once the profile is saved. On Windows, this and the other file pickers open the Windows file dialog.
3. Drag an image, including the avatar, from All media into Reference to use it for new images. The image remains in All media.
4. Drag images inside Reference to change their priority.
5. Drag an image from Reference back to All media to stop using it as a reference.
6. Use the add or remove button to change which images are included. Drag and drop to reorder them. Changes are saved immediately.
7. To make a gallery image the profile photo, press the photo on the profile's details form and use the Choose from gallery icon, or right-click the image and choose Use as profile photo. The image replaces the current profile photo, stays first when it is in Reference, and keeps its recorded source for the safety checks. See [Profile photo](storyloom://help/profiles/profile-photo).
8. Press a gallery item to open it in a modal in the center of the screen. The gallery itself does not expand. The modal is the same media viewer used in chat. The same media viewer opens media from chat, the gallery, and profile avatars. For an image, use the Zoom in and Zoom out icons, and scroll to see other parts of an enlarged image. The Fit image to window icon restores the whole image. The Image details icon next to them opens the prompt, model, and settings of the item. For audio or video, use the Play and Pause icons. Move the Seek slider, or use the icons to move backward or forward 5 seconds. Other files are shown as a link. Delete photo is in that modal. The app modal then asks for confirmation. Delete removes that item from this gallery. The file is removed when no other profile still keeps it. A chat picture that used that file then leaves the chat. Cancel leaves the item as it is.
9. Right-click a gallery or Reference item, or press Shift+F10 or the Menu key on it, to open it, use it as a reference, move or remove a reference, use an image as the profile photo, or delete it.

You can change the prompt or number of images and press Generate image again while work is running. Each request keeps the profile, prompt, and count you submitted. Storyloom runs gallery requests, chat images, and replies in submission order. A notice shows how many requests are waiting. Stopping the current batch keeps any finished images and lets the next request start. The queue lasts until you close Storyloom.

While a gallery image is being generated, a running notice at the bottom left of the window shows Preparing image, then Generating image with the current step when available. Press the Stop image generation icon in that notice to end only the image process. When the image is ready, that running notice goes away and a short Image generated notice appears at the bottom of the stack, then disappears. The running notice has no Close icon. The Image generated notice can be closed with its Close icon. The profile summary does not show a second copy of that status.

## How to choose options {#how-to-choose}

In New image, describe the place, the action or pose, and the framing, such as full-body. Change clothing there only when the new scene should use different clothes.

Choose reference photos that show the character clearly, including clothing and the parts of the body the scenes should keep. Prefer photos of the same person, and put the clearest photo first.

Add the current profile photo to Reference when the avatar is already the right reference. Add more photos to Reference when one picture does not show enough of the character. Appearance details and the description on the profile guide models that do not use reference photos. Save the profile before generating so those details are used.

Keep unrelated pictures out of Reference. The app asks the image model to treat every reference photo as the same person.

Illegal use of images, including deepfakes, is covered in Help, under Disclaimers. The gallery screen does not show that notice.

## Number of images {#image-count}

Number of images sets how many gallery images one press of Generate image makes from the same prompt. It is not a way to upload several files; use the Add images icon for that.

Choose a number from 1 to 8 below the New image field, then press Generate image. The number sits on the right of its row, beside a question-mark button that opens this section. The running notice shows which image is being made, such as Image 2 of 4. Images are made one after another, and each one appears in the gallery as soon as it is ready. Press the Stop image generation icon to cancel the current image and the rest of that batch. The images already finished stay in the gallery. This also works with an image model on another computer on the local network. The helper can do the same with the count option of generate_gallery_image.

Keep 1 when you want a single result. Choose a few images to compare variations of the same prompt. Each extra image adds generation time.

## Image details {#image-details}

The Image details icon, an i in a circle next to the controls under a gallery item, opens a window in front of the image with the details saved for it. The viewer no longer shows those details under the image.

The window shows the prompt, the chat the image came from while that chat exists, and the reference photos that were used. Generation shows the image model, the computer that generated the image, the runner, the device, and the final prompt sent to the model when it differs. Settings used lists every setting the runner used for that image, such as steps, guidance, width, height, seed, sampler, negative prompt, art style, model parts, and any edited prompt templates. When another computer on the local network generated the image, these are the settings that computer actually used, which can differ from yours.

Press the Close image details icon or Escape to return to the image. The window is read-only. Change the values for new images in Settings or on the profile. Uploaded images have no generation settings. Images made before these details were saved show only what was written into the image file, if anything. The helper can read the same details in the generation field of list_gallery.
