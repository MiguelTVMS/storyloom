# Models {#models}

## What it is {#what-it-is}

Models has one list on the left that shows every part together: Conversation, Image recognition, Image generation, Audio, Embeddings, Content guard, Providers, Model files, Runners, and Hardware. All of them stay in view.

Opening a type shows the settings for that type: one model and one setup. The setup is shown with the type's default name. Other setups stay stored. They are not listed here.

A setup whose file was deleted stays stored and the type offers Download.

## What it is not {#what-it-is-not}

The Models list is not a row for every setup. Extra setups stay in the stored data. The screen shows one setup for the open type.

The Models list is not the file catalog. Model files, further down the same list, shows files downloading, files already here, and files a setup still needs.

The Models list is not a list of every model online. Each type offers the app's own [model options](storyloom://help/model-setups/model-options), plus models already on this computer. To look for others, use the search icon at the top of that type's page.

A model file is not a setup. A setup is the way that type runs its chosen model, with its own runtime options.

A character profile does not choose the model. Profiles inherit the Conversation model chosen here.

## How to use {#how-to-use}

1. Choose Models on the far-left rail.
2. Select a type. Pick a provider, then choose one of the [model options](storyloom://help/model-setups/model-options) for that type. The page shows only the controls that type uses. Image generation, Audio, and Embeddings list their models under a [search box](storyloom://help/model-setups/conversation-model). Choose [None](storyloom://help/model-setups/no-model) on any page to clear its model. Conversation guides you through three steps, each opening after the one before it: provider, model, and the context, sampling, and memory details that apply. It also suggests [three conversation models for this computer](storyloom://help/model-setups/conversation-picks). Image recognition shows temperature and max tokens. Image generation shows steps, guidance, size, and seed. Set the default art style and media sending in Settings. Audio shows the speech language, the speech-to-text model, and the voice and speed controls the model uses. Embedding shows prefix, length, and pooling settings and lets you rebuild the index. Content guard shows the model that checks image requests. Both pages offer a [recommended model](storyloom://help/model-setups/recommended-models). A question mark beside a setup control opens the matching Help section. The [help panel](storyloom://help/model-setups/setup-explanations) on the right explains how to use the open page and the control in view.
3. If the model isn't downloaded yet, press Download at the top of the page. A short [download notice](storyloom://help/downloads/download-notice) appears, and its View download link opens the transfer on Model files.
4. Open Providers, Model files, Runners, or Hardware from the same list. Runners shows the backend for each runtime, such as CUDA. A runtime this computer cannot use stays listed as not supported, and Install stays unavailable. Downloading a model installs the runtime it needs, and using a model whose runtime is missing installs it too. Runtimes written in Python get their own copy of Python inside the app's data folder.
5. Drag the splitter to change the type list width. The last width is saved.
6. Right-click a model type, a model file, an image model part, or generated media, or press Shift+F10 or the Menu key on it, to reach the actions that row already has.

While an image is being generated, the running notice at the bottom left of the window shows the image status and the Stop image generation icon. When the image is ready, that notice is replaced by a short Image generated notice. The running notice has no Close icon. The Image generated notice can be closed with its Close icon. The same media viewer opens media from chat, the gallery, and profile avatars. For an image, use the Zoom in and Zoom out icons, and scroll to see other parts of an enlarged image. The Fit image to window icon restores the whole image. For audio or video, use the Play and Pause icons. Move the Seek slider, or use the icons to move backward or forward 5 seconds.

Models from computers you allowed in the Local network provider appear when you choose Local network on a model page, [grouped under each computer](storyloom://help/model-setups/models-by-computer). They run on that computer, so they cannot be downloaded or deleted here.

## Image model parts {#image-parts}

After an image model is downloaded, the app reads the files and says how that model is laid out. A complete model is one file. A split model needs a transformer, a separate text encoder, and a VAE. A folder of parts is read the same way. A checkpoint that arrived without those pieces is incomplete.

If a required piece is missing, Image generation names that piece. Model files lists those parts under the image model. The app offers a matching file, with its size. Download starts only after you confirm, and the transfer shows on Model files. Press View download on the short download notice to go there. Generation stays off until every required piece is present. This panel appears only for image models.

Each part has a file list. Leave it on Automatic to use the file the app finds and recommends. To override that, pick another compatible downloaded part from the list, press the folder icon to browse for any GGUF or safetensors file on this computer, or choose Enter a file path and press the check icon. The curved arrow icon goes back to Automatic. Choosing a file does not copy or move it. On Image generation, press Save setup below the parts to keep your choices. On Model files the change applies at once. The choices belong to that image model file.

A part shows Missing when its chosen file is no longer there, and Incomplete when it points at an unfinished download, such as a file ending in .part. The app never uses an unfinished download. Pick another file or go back to Automatic. Use the automatic choice unless you need a different quantization or a renamed file. A file you browse for is used as given, so make sure it is made for the same image model family. A larger quantization gives better quality and uses more memory. The local MCP can do the same with model_parts, use_image_part, and the image_parts option of save_setup.

Text encoder choices are limited to files that fit this computer's memory. The first choice is the best quality that fits beside the transformer. A larger, higher-quality encoder can follow it when this computer has enough memory to run them in turn.

Qwen Image 2.1 and Qwen Image Edit also list a vision projector, the mmproj file that lets them read reference photos. Qwen Image 2.1 uses the Qwen3-VL 8B projector and Qwen Image Edit uses the Qwen2.5-VL 7B projector. The projector is optional for Qwen Image 2.1 text-only images and required for Qwen Image Edit. Download the offered file or choose a file on this computer. The app also finds a matching projector already saved anywhere in its models folder. The F16 projector is the better quality choice, and Q8_0 uses less space.

SD-Turbo stays one complete file. Qwen Image 2.1 uses its transformer, a matching Qwen3-VL text encoder, and the Qwen Image 2.1 VAE. That model uses its own steps, guidance, sampler, and size, not the SD-Turbo defaults. With the default image settings, Qwen Image 2.1 uses the Euler sampler and guidance of 6, or 4.5 when it uses reference photos. Qwen Image Edit uses the Euler sampler, guidance of 2.5, and a flow shift of 3. The ChrisColeTech uncensored Qwen-Image-Edit-2511 includes Turbo and uses 4 steps, guidance of 1, the Euler sampler, the simple scheduler, and a size of 1024 × 1024. The app also recognizes Ideogram 4 and 4.6, Qwen Image, Z-Image, FLUX.2, FLUX.2 klein, and FLUX.3 transformers. Ideogram 4.6 uses a Qwen3-VL 8B text encoder, the FLUX.2 VAE, 12 Euler steps, guidance of 1, and a size of 1024 × 1024, or 768 × 768 when memory is tight or the image runs on the CPU. It reads reference photos with those same parts and needs no vision projector. Ideogram 4 also needs its unconditional transformer in the same folder. Custom saved steps, guidance, and image size are kept. On a Mac with Apple silicon, FLUX.2 klein 4B for mflux is an optional alternative to stable-diffusion.cpp. Its folder holds every part, and it reads up to four reference photos.

The question mark on the Image generation screen opens this section.

## How to choose options {#how-to-choose}

The Embedding type uses multilingual-e5-small when that model is installed. If it is missing and the Local provider is added, a memory action downloads it after a short notice. Press View download on that notice to follow the transfer on Model files. You can also download it, or a smaller embedding model, from the Embedding page.

Choose a model whose file matches the type. A text-only Conversation model cannot read a photo. In that case the model chosen on Image recognition reads images for it. A Conversation model that can read images reads them itself and can still reply to text when no photo is attached. Image recognition uses the model selected on its page to describe profile avatars when images are made. The setup page shows only the options that the open type and the chosen file use. After a model is downloaded, the app checks its files to learn whether it reads images. MLX models with vision weights are read with MLX-VLM. GGUF models read images when their vision projector, an mmproj file, is available. The app downloads that projector with a vision model from Hugging Face.

Use Model files when you want to see the files already on this computer and narrow them by what they can do.

Hardware shows each detected GPU, with its name and memory when the driver reports them. The far-left rail shows GPU usage. When more than one supported GPU is present, the setup for a model type lets you choose which GPU that setup uses. With one GPU, that choice is not shown.

When a local model is loaded, a circle above the machine icons on the far-left rail fills with the memory those models use. Hover the circle for that model memory and the available RAM.

When the app closes, loaded models, libraries, and helper processes stop. If the app crashes, the next start stops leftover processes from this app.

The app provides software, not the models. That notice, and the notice about illegal use, are in Help, under Disclaimers. The models screen does not show them. Images generated here go through the [image generation safeguards](storyloom://help/disclaimers/image-safety).

## Providers {#providers}

Providers lists the places that can run your models. A new install starts with no providers. Add Local to run models on this computer, add Local network to use computers on your local network, or add online services and command-line tools. If you already had local runners or local models, Local stays added. If you already used model sharing, Local network stays added.

A provider is not a model. It is the service or tool that runs models. You sign in to a provider once here, and every model page that uses it reuses that sign-in.

1. Open Providers in the Models list.
2. Pick Local, Local network, a service, or a tool under Add a provider and press the plus icon.
3. For an online service, fill in its [sign-in method](storyloom://help/model-setups/sign-in-methods) and press Sign in.
4. Go to a model type and choose that provider.

Adding Local starts downloading the runners this computer uses. Nothing is downloaded for Local before you add it.

Select a provider in Registered providers to show its settings below. One provider is always selected, so those settings stay in view. Everything that belongs to the selected provider sits in groups under its name: Provider settings, Sign-in for online services and command-line tools, and the groups for Local or Local network.

Press the search icon beside a provider's name to look for models from that provider only. Press the trash icon to remove it. Removing signs it out and forgets the models you chose from it. Image generation, Audio, Embeddings, and Content guard choices from it return to their defaults. Local cannot be removed. Removing Local network turns model sharing off and keeps the computers you allowed.

The local MCP can do the same with `list_providers`, `add_provider`, `configure_provider`, and `remove_provider`.

### Provider settings {#provider-settings}

The Provider settings group below the selected provider's name holds these settings:

- **Use this provider** turns the provider on or off. When it is off, model pages and search leave it out, but its sign-in stays saved.
- **Display name** gives the provider your own name. Leave it empty to use its usual name.
- **Model types** decides which model pages offer the provider. Only the types that provider can run are listed.
- **Venice system prompt** appears for Venice. Leave it off to send only your own instructions.

For Local, the Runtime selections group holds the [runtime](storyloom://help/settings/runtime) choices and the device, and the Local Model Defaults group holds memory, speculative decoding, and the other [local model defaults](storyloom://help/settings/local-defaults).

Local network holds the [local network sharing controls](storyloom://help/settings/local-network): sharing, this computer's name, refresh, computers found, connect by address, allowed computers, and network jobs. The name and the address sit in setting rows. Press Enter in either field to save the name or connect.

Turn off a provider you want to pause. Remove one you no longer use. Every provider setting sits in a row with its name on the left and its control on the right.

### Provider model types {#provider-types}

Each provider offers the model types it can actually run:

- **Local, OpenRouter, NanoGPT, Hugging Face, and Custom OpenAI-compatible:** Conversation, Image recognition, Image generation, Audio, Embeddings, and Content guard.
- **OpenAI:** all six types with an API key. A ChatGPT sign-in offers only Conversation and Image recognition.
- **Local network:** Conversation, Image recognition, Image generation, Audio, and Embeddings. Content guard runs only on this computer or an online service.
- **Venice:** Conversation, Image recognition, Image generation, Audio, and Embeddings.
- **Groq:** Conversation, Image recognition, Audio, and Content guard.
- **Together:** Conversation, Image recognition, and Audio.
- **Claude Code, Codex, and Grok Build:** Conversation and Image recognition.

A custom server offers every type, but each one works only if that server supports it. Turn off types you do not want a provider to serve.

### Local network provider {#network-provider}

Local network is the provider for the computers you allow on your local network. Once it is added, model pages offer it for the types it can serve.

It is not an online service. Sharing works only on the local network, and adding the provider does not turn sharing on.

1. Add Local network under Add a provider.
2. Select it and turn on Share models on the local network.
3. Allow another computer with the [sharing controls](storyloom://help/settings/local-network).
4. On a model page, choose Local network as the provider and pick a model.

Add it when another computer on your network should run some of your models. Leave it out when every model runs here or online. The local MCP adds it with `add_provider` and `network`.

## Model file {#model-file}

Opening a file from Model files shows its information. This page is not the setup for a model type. Change how a type runs from the Models list.

Read Information to see what the file is and what it can do. To use the file, choose it on the page of its model type.

## Runners {#runners}

Runners lists the programs that run models on this computer. A runner is not a model. It is the program that loads and runs model files.

Runners download when you add the Local provider in [Providers](storyloom://help/models/providers). Until then, Install is unavailable. After that, press Install beside a runner to add it. A runner this computer cannot use stays listed as not supported. Downloading a model also installs the runner it needs, so you rarely need to install one here. Use mock models adds sample models that give placeholder replies, images, and audio, so you can try the app without downloading a model.

## Hardware {#hardware}

Hardware shows the processor, memory, and GPUs found on this computer, and the model formats recommended for it. The overview itself is read-only and has no settings to change.

Check it before choosing a large model. Pick models that fit in the available memory, and prefer the recommended formats.

Below the overview, the [conversation models for this computer](storyloom://help/model-setups/conversation-picks) card suggests three chat models that fit this memory and graphics card. Press the check mark to use one and open Conversation, or press the download icon to get its file.
