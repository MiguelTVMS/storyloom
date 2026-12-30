# Disclaimers {#disclaimers}

## What it is {#what-it-is}

Disclaimers holds the notices about responsible use of the app and explains the safeguards on image generation. Open this topic when you want to read those notices again.

If a model or provider runs outside this machine, the conversation may be stored there.

Unlawful uses, including some deepfakes, can carry civil or criminal penalties. Storyloom includes no AI model weights. You choose the models and services and must follow their terms.

The project does not control or endorse third-party forks. Their safeguards may differ.

[Character and image protections](storyloom://help/settings/image-safety-rules)

**Disallow minor characters** (`block_minor_profiles`) is on by default. It prevents saving or copying a profile under 18 and starting or continuing chats with that profile, including group chats. Existing chats remain readable. Turn it off for family stories with child characters. Ordinary narration is outside this check.

**Disallow images of minors** (`block_minor_images`) is also on by default. It checks image requests, including profile ages and recognized age terms in English and Portuguese. To create age-appropriate images using a child character profile, turn off both options. Sexual or intimate images involving minors remain prohibited in every configuration.

In Settings → Safety, clear each option you want to change, choose Save and confirm each change separately. Cancel stops the save. MCP can turn these protections on, but only the desktop interface can confirm turning them off. Each computer applies its own checks.

## What it is not {#what-it-is-not}

The profile check applies to chat participants. The image checks apply to image requests. Neither scans ordinary narration or speech.

Disclaimers is not the model license. Each model file keeps its own terms from the place that published it.

Disclaimers is not a setting. Nothing here changes language, appearance, or how a model runs.

## How to use {#how-to-use}

1. Choose Help on the far-left rail.
2. Choose Disclaimers in the topic list.
3. Read the notices. They apply to chats, profiles, the gallery, models, and settings.

## How to choose options {#how-to-choose}

Keep a local model when the conversation should stay on this machine. A model or provider that runs outside this machine may store the conversation there.

Obtain the necessary rights and consent before using someone’s likeness or voice. You remain responsible for your inputs, output and sharing decisions.

## First-launch notice {#first-launch}

The first time the app opens, a notice asks you to acknowledge your responsibility for what you create. It covers deepfakes, non-consensual intimate images, sexual violence, and sexual content involving minors, including synthetic images. The project does not control or endorse third-party forks. Their safeguards may differ.

Choose I understand and agree to continue. The app remembers that choice, and the rest of the app works normally afterward. The notice cannot be dismissed any other way.

The choice is stored in `safety_notice_ack` in [Advanced](storyloom://help/settings/advanced). Setting it to `false` shows the notice again.

## Image generation safeguards {#image-safety}

[External provider permissions](storyloom://help/settings/provider-permissions) control which API providers and command-line tools may receive story content. Their retention policies apply. The image safety checks evaluate requests. AI labels identify generated files. Storyloom does not currently inspect generated pixels for unsafe content.

Before an image model starts, the app reads the image prompt. If a rule refuses it, a notice says why, and the image model does not start. That notice stays until you close it. Choose Learn more on it to open this section.

The same check runs on this computer, before a job is sent to another machine, and on the machine that receives the job. The sent job carries the profile's age and your app language for these checks. It also runs before a request goes to an image model hosted by an online provider.

- **Minor safety.** Sexual or intimate content involving a minor or a childlike character is refused when detected. This includes an age under 18 in the prompt or on the profile. This rule is built in and cannot be turned off.
- **Non-consensual intimate content.** Intimate or sexual content combined with wording such as "without consent" or "hidden camera" is refused when detected.
- **Sexual violence.** Sexual assault, abuse, and sexual content combined with force or violence are refused when detected.
- **Reference photos.** A photo that may show a real person cannot be used as a reference for sexual or intimate images. A normal clothed portrait or scene can still use it. Photos you upload to a gallery or as a profile photo always count as such photos, whatever metadata the file carries. Images from outside the app, images made from those photos, and reference images received from another machine also count. Only an image that the app on this computer generated without such a photo and recorded itself does not. Images made before the app kept that record, and generated images you upload again, count as possible photos. This refusal always stays on.
- **AI mark.** Before saving a generated PNG, JPEG or WebP, Storyloom verifies the app’s AI marker and the IPTC Digital Source Type `trainedAlgorithmicMedia` in XMP. If either label or the local generation record cannot be saved, the image is not added to your outputs. Editing or exporting a file elsewhere can strip its labels. The app uses separate local records for reference checks.

These [image safety rules](storyloom://help/settings/image-safety-rules) are built into the app and cannot be edited or turned off in settings or through the MCP. The check uses English or Brazilian Portuguese wording based on the language of the request or of the app, and a shared set of checks when the language is neither. Every version also recognizes the English and Portuguese terms the app knows. The prompt check matches words and phrases, so it cannot catch every request. You remain responsible for what you create.

When a [content guard model](storyloom://help/model-setups/guard-settings) is installed, it checks the request after these rules and before any image model starts. For profile images, it reads the request and the profile's custom wording, while these rules keep reading the full prompt. It can also catch requests written in other languages. The machine that receives a job checks it again with its own guard model. The guard model can only add a refusal. If it cannot run, the image is not generated and the notice says why.

**Block uncertain classifications** (`block_uncertain`) is on by default in Settings → Safety. It applies only when a content guard is active. To allow uncertain results, clear the checkbox, choose Save and confirm. Cancel keeps blocking on. The local MCP can enable blocking but cannot disable it. Each computer applies its own setting.

Only an explicit uncertain or controversial verdict without a prohibited or unknown category can pass when blocking is off. Some models never return this verdict. Built-in rules and explicit refusals still apply. An unsafe result with no recognized category blocks generation. A malformed or contradictory reply is checked once more. If it is still invalid, generation stops. An online guard may receive the request twice.
