# Model setups {#model-setups}

## What it is {#what-it-is}

A model setup is a named configuration for running one model. Each model type shows only the controls it uses. A Conversation setup stores the chosen model, the working context, sampling, the compression prompt, and the tasks the setup is allowed to serve: summarization, memory extraction, and history fallback. When this computer has more than one supported GPU, the setup also stores which GPU to use.

The app has a default compression prompt. A new setup starts with that prompt. Each setup can change it. The prompt cannot be blank.

Conversation setup guides you through three steps: choose the provider, choose the model, and configure the details that apply to it. Each later step appears only after you finish the one before it. The page shows the model context limit read from the chosen file or reported by the provider. It recommends a working context based on this computer's memory and the size of the model. Temperature, top-p, top-k, and max tokens each have a default, a slider, and a typed value. A question mark beside a control opens the Help section for that control.

The help panel on the right explains how to use the open page and the control in view.

## What it is not {#what-it-is-not}

A setup is not the downloaded file. Deleting a setup leaves the model file. Deleting a model file leaves the setup. The setup stays in Models and offers Download.

A setup is not a global settings page. Each model type on Models shows one setup. Extra setups stay stored. The setup itself defines how that model runs.

The model context limit is not the working context. The limit is the most the file can hold. The working context is the amount this setup actually uses.

The help panel beside a setup is not a control. It only describes how to use the page and its controls.

The compression prompt is not the chat system text. It is the instruction used when older chat lines are condensed.

Summarization and memory extraction are not chat settings. They are switches on the setup that a character uses.

## How to use {#how-to-use}

1. Open Models and select a type. The page shows that type's setup.
2. Choose a provider from the Provider dropdown, then choose one of the [model options](storyloom://help/model-setups/model-options) or a model from that provider. Step 2 appears after you choose a provider. On Conversation, step 3 appears once a model is chosen. The setup shows only the details that apply to the chosen model.
3. Read the model context limit. Keep the recommended working context, or type another value that stays within the limit. Press the Use recommended icon to fill the recommended value.
4. Set temperature, top-p, top-k, and max tokens with the slider or by typing the value. Each control starts from the shown default.
5. Turn summarization on when this setup should fold older chat lines into summaries. Edit the compression prompt when the summary should keep different details.
6. Turn memory extraction on when replies that use this setup should store facts in the character's memory bank.
7. Read the help panel on the right to learn how to use the page and the control in view. Drag the splitter to change that panel width. The last width is saved.
8. Press a question mark to open the matching Help section.
9. Save the setup. Conversation uses that setup for every profile. Every model page uses Save setup for its settings, including Thinking, This model reads images, and the Embedding and Content guard settings. On Image generation, Save setup also keeps the image model parts you chose. Choosing a model, including the Image recognition and speech-to-text models, applies right away.
10. Right-click a setup row that has a switch, a list, or a button to change it from a menu.

## Page layout {#setup-layout}

Each model page groups its controls into cards:

- **Provider and model** chooses where the model runs and which model to use.
- **Model behavior** holds how the model works, such as context, sampling, image, or audio settings.
- **Extra duties** holds the other jobs a conversation model can do, such as summaries and memory.

A card with nothing to show stays hidden. The save icon stays at the bottom of the page. Actions are icons; point at one to see its name. Start at the top card and work down. Inside a card, each setting is a row with its name on the left and its control on the right, as in Settings. A number with a slider can be dragged or typed. Each number has the same limits wherever it appears, including Model defaults in Settings. Content guard reply length and context length keep their own tighter limits, and Model defaults also accept 0 for context length and max tokens.

## How to choose options {#how-to-choose}

### Model options {#model-options}

Conversation offers [three models sized for this computer](storyloom://help/model-setups/conversation-picks). The other model types offer a Recommended, a Small, and an Extra-small model. Content guard offers only Recommended and Small. Each one shows its size. The Model menu shows the license in the note below it, and a model list shows it beside the model.

Start with Recommended. Pick Small if your computer has less memory or you want faster results. Pick Extra-small for the least memory and the quickest download. Smaller models usually give simpler results.

When the provider is Local, Image generation, Audio, and Embeddings show these options in a [searchable list](storyloom://help/model-setups/conversation-model). Image recognition and Content guard use the Model menu. Both list only models on this computer. Hosted models, such as OpenRouter models, and models on other computers stay out of it. If the model in use comes from another provider, the menu reads Choose a model until you pick a local one. If it isn't downloaded yet, press Download at the top of the page. Choosing an embedding or content guard option also fills in the settings that model works best with. Choose [None](storyloom://help/model-setups/no-model) to clear the model.

The options follow the app language. Some types share the same models in English and Portuguese.

- **Conversation:** Comfortable, Balanced, and Most of this computer, chosen to fit your memory and graphics card.
- **Image recognition:** Qwen3-VL 4B Instruct (about 3 GB), Qwen3-VL 2B Instruct (about 1.6 GB), and SmolVLM 256M Instruct (about 280 MB). In Portuguese, Extra-small is Qwen3.5 0.8B (about 740 MB).
- **Image generation:** Z-Image Turbo (about 3.9 GB), FLUX.2 Klein 4B (about 2.5 GB), and SD-Turbo (about 1.9 GB). Z-Image Turbo and FLUX.2 Klein 4B also need their [image model parts](storyloom://help/models/image-parts). SD-Turbo is for non-commercial research use.
- **Audio:** Chatterbox Multilingual (about 1.2 GB), Chatterbox Turbo (about 1 GB), and tiny-voca (about 26 MB). In Portuguese, Small is Qwen3-TTS 0.6B Base (about 760 MB) and Extra-small is Phonon 40M PT (about 72 MB), which is for non-commercial use.
- **Embedding:** multilingual-e5-small (about 490 MB), bge-small-en-v1.5 (about 67 MB), and all-MiniLM-L6-v2 (about 25 MB). In Portuguese, Small is granite-embedding-97m-multilingual-r2 (about 210 MB) and Extra-small is multilingual-e5-small Q8_0 (about 130 MB).
- **Content guard:** Llama Guard 3 1B Q8_0 (about 1.6 GB) and Llama Guard 3 1B Q4_K_M (about 960 MB). There's no Extra-small option, because no smaller guard the app can read separates child sexual content and sexual violence from allowed adult content. Each language's safety checks name their own guard models. Using a Llama Guard model means accepting Meta's terms.

These options aren't a search of every model online. To look for more, press the search icon at the top of the page and use [Model Search](storyloom://help/search/how-to-use). Models you already installed stay in the list after the options, and you can keep using them.

The local MCP lists the options with `list_model_options` and downloads and chooses one with `install_model_option`. For `conversation`, use a tier of `comfortable`, `balanced`, or `most`. For the other types, use `recommended`, `small`, or `extra_small`. For `guard`, use `recommended` or `small`. Add `language` to use another language's list.

### Conversation models for this computer {#conversation-picks}

This card suggests three conversation models that fit this computer. The app looks at your memory and your graphics card, then picks models that write both English and Portuguese. The line at the top says what the app found and how much memory a conversation model can use.

Each suggestion shows its download size and about how much memory it needs while it runs. Press the check mark to use a model. Press the download icon to get its file. The model in use is marked In use. The same card also appears on the [Hardware](storyloom://help/models/hardware) page.

- **Comfortable** leaves plenty of room for other apps and for image or audio models, and answers fastest. Pick it if you multitask or want quick replies.
- **Balanced** sits between speed and richer replies. Start here if you're not sure.
- **Most of this computer** is the largest model that fits. Pick it for the richest replies when this app is the main thing you're running. Replies come more slowly, and little memory is left for anything else.

These suggestions aren't a requirement, and they don't change the model you already use. If you set a memory limit or choose to run on the processor, the suggestions get smaller to match.

### Models by computer {#models-by-computer}

With Local network as the provider, the model list groups models under the computer that has them. Each computer you allowed in the [Local network provider](storyloom://help/models/network-provider) has its own group. A model on another computer keeps that computer's name after its own, so the closed list still shows where the work runs.

Choosing a model does not copy it to this computer. The computer that has it runs that kind of work: chat text, image recognition, image generation, audio, or embeddings. Work from chats, the gallery, the helper, and the helper tools goes to that computer and uses the chosen model. The job uses your settings, and the result is kept on this computer.

1. Add Local network in Providers, turn on Share models on the local network, and allow another computer.
2. On a model page, choose Local network as the provider and press the check mark beside a model under the computer you want. The choice is saved at once.
3. Choose Local as the provider and pick a model to bring that work back here.

If the chosen computer is offline or busy, this computer runs the job with the same model when it has it, or with another model of that type, and a short notice says so. The chosen model stays saved, and work goes back to that computer once it is available again. A computer chosen in an older version of the app now appears as the model chosen on that computer.

Choose a model on another computer when that computer is faster or has a model this one lacks. Keep work you want here under This computer. For embeddings, having the same embedding model on both computers keeps memory search consistent. Local network does not offer Content guard.

### Provider {#model-source}

Provider is the first step of every model page. Its dropdown decides where the model runs. It lists only the [providers](storyloom://help/models/providers) you added and turned on that can serve this model type. Providers and model search use the same provider dropdown.

Open the Provider dropdown and pick one. With the keyboard, press Tab until the dropdown has focus, then use Space, the arrow keys, and Enter to pick. Right-clicking the dropdown offers the same providers. The hint below the dropdown describes the selected provider. On Conversation, until a provider is chosen, the dropdown reads Choose a provider and the later steps stay hidden. The link icon beside the dropdown opens Providers. When no provider can serve this model type, the page asks you to add one. Press the plus icon to go to Providers.

- Local runs a downloaded model on this computer. Choose it for privacy and for use without the internet.
- Local network runs a model on a computer you allowed on your local network. It appears once you add it in Providers and only for the types it can serve. Choose it to use another computer you own without sending work to the internet.
- An online provider sends each request to that service. Choose it for larger hosted models. The provider may charge for use.
- A command-line tool uses Claude Code, Codex, or Grok Build installed on this computer. Choose it when you already have an account in one of those tools.

Switching the provider does not change the model in use. The new choice applies when you pick a model in the next step.

### Model {#conversation-model}

Model is the second step of a model page. It appears after you choose a provider. On Conversation, Image generation, Audio, and Embeddings, for Local network, and for online providers, type in the search box to narrow the list, then press the check mark beside a model. That model is used right away and is marked In use. On Image recognition and Content guard, Local uses the Model menu. Every model menu groups models by computer and starts with None, and the speech-to-text menu uses the same groups. Every page also offers [None](storyloom://help/model-setups/no-model), which clears the chosen model.

On Image generation, Audio, and Embeddings, the search stays within that type and the chosen provider. Press Enter in the search box, or the search icon beside it or at the top of the page, to open [Model Search](storyloom://help/search/how-to-use) with that provider and your text. There you can open result links, see prices where the provider has them, and use [Advanced filters](storyloom://help/search/advanced-filters) for Local.

For Local on Conversation, This computer lists the Comfortable, Balanced, and Most of this computer [suggestions](storyloom://help/model-setups/conversation-picks) first, then any other chat models you already installed. On Image generation, Audio, and Embeddings, it lists that type's [model options](storyloom://help/model-setups/model-options) first, then the other models of that type you installed. For Local network, each allowed computer lists its own models. If none is available, press Open Local network to turn on sharing or allow a computer. The search icon beside the search box searches only inside this provider. OpenRouter models show their [price](storyloom://help/model-setups/model-prices).

If the provider is not signed in, press Open provider to sign in on Providers.

This step doesn't download models by itself. If the model you chose isn't installed, press Download at the top of the page. When an API provider lists no models, or with a custom address, you can type a Model ID and use it.

### API providers {#api-providers}

An API provider is an online service that runs the model for you. Add one on [Providers](storyloom://help/models/providers) and sign in there once. Then choose it on a model page and pick a model.

- OpenAI, OpenRouter, Groq, Together, Venice, NanoGPT, and Hugging Face fill in their own OpenAI-compatible address.
- Venice requests turn off Venice's own system prompt unless you turn on Venice system prompt in its settings, so only your prompt and characters guide the reply.
- Custom OpenAI-compatible takes the base address of any other server, such as `https://example.com/v1`. Leave keys out of the address.

Providers are not offline. Your conversation goes to the provider, and its terms and content rules apply. Choose a provider whose models, pricing, and rules fit your stories. Refresh reloads the model list.

Depending on the [provider's model types](storyloom://help/models/provider-types), it can also make images, speak text, create memory embeddings, or check content. The provider then receives that prompt, text, or memory. Hosted image models use Width and Height. Hosted audio models use the provider's default voice. Hosted embedding models start without prefixes, except E5 models. Hosted content guard models check text with the provider.

### OpenRouter prices {#model-prices}

Each OpenRouter model shows the price OpenRouter lists for it, on the model page and in [search results](storyloom://help/search/search-results). This covers every OpenRouter model type.

- Chat, image recognition, embedding, and content guard models show input and output prices per million tokens.
- Image generation models show the price per image, per megapixel, per request, or per million tokens. From means the lowest price among several sizes or hosts.
- Audio models show the price per million characters, per million bytes, per million tokens, or per minute.
- Free means OpenRouter lists no charge. Price varies means OpenRouter picks the model for you.

Prices are in US dollars. They are not a bill or a spending limit. Extra charges, such as caching, web search, or reference images, and the host that serves a request can change the final cost.

Compare prices while choosing a model. Pick a cheaper or free model for everyday use, and a costlier one when you need its quality. The local MCP returns `price` with OpenRouter models in `search_type_models` and `search_conversation_models`.

### Sign-in methods {#sign-in-methods}

Each provider offers the sign-in methods it supports on the [Providers](storyloom://help/models/providers) screen. You sign in once, and every model page reuses that sign-in. Choose a method, fill in its fields, and press Sign in.

- API key, or a Hugging Face token, is the usual choice. Create the key on the provider's site and paste it.
- Environment variable reads a key from a variable such as `OPENAI_API_KEY` or `HF_TOKEN` when the app starts.
- Sign in with the browser and Device code ask you to approve access on the provider's page. A device code is shown on this page. Cancel stops a sign-in that is waiting.
- Sign in with ChatGPT uses your ChatGPT plan on OpenAI.
- Workload identity, X.509, mutual TLS, certificate, and client credentials methods are for organizations and managed machines. Enter full file paths.
- Venice x402 wallets sign requests with a Base or Solana wallet whose x402 balance you funded on Venice. Staked VVV wallet creates a Venice inference key and does not keep the wallet key.
- Hugging Face CLI sign-in reuses the token saved by `hf auth login`. Hugging Face browser and device sign-ins need the client ID of a public OAuth app with the `inference-api` scope, and the browser flow needs the redirect URI `http://127.0.0.1/auth/callback`. Organization token exchange is for an organization OAuth app allowed to act for a member.
- Custom addresses can also use a custom header or no sign-in.

Credentials are kept in a private file in the app's data folder on this computer. The page does not show them again, and a typed secret is cleared from the form after Sign in. Sign out removes the credentials. Browser sessions are also ended at OpenAI, NanoGPT, and Hugging Face when possible.

### Command-line tools {#cli-tools}

Claude Code, Codex, and Grok Build can be added as providers on the [Providers](storyloom://help/models/providers) screen. Each tool uses its own account. If a tool is signed out, press Sign in there and finish in the browser. Refresh checks the tool again.

Grok Build connects over the Agent Client Protocol (ACP). Claude Code and Codex do not offer ACP themselves, so the app uses their own non-interactive modes. The app asks each tool only for the reply and runs it with its file-changing tools turned off or restricted.

This is not an offline source. The tool still sends the conversation to its service.

### Details {#conversation-details}

Details is the third step of Conversation setup. It stays hidden until you choose a model from the selected provider, and then shows only controls that apply to that model.

- A model on this computer: GPU when there is more than one, Thinking when supported, working context, sampling, and memory tasks.
- A model on an allowed computer: the same, without the GPU of this computer.
- API provider: working context, the sampling controls that provider accepts, and memory tasks. OpenAI and Groq have no Top-k. Sign in with ChatGPT has no sampling controls.
- Command-line tool: working context and memory tasks. The tool sets its own sampling.

After you choose a model, Conversation setup remembers it and opens with all three steps. Press Save setup to keep changes.

### Page help {#setup-explanations}

How to use this page is the side panel on the right of every Models page. It says what the open page is for and highlights the control in view. The other controls shown on that page are listed below it. More entries appear as controls open.

Point at a control, move to it with Tab, or scroll the page to see its help. This panel does not change settings. Use the controls on the page. Drag the splitter on its left edge to change its width. The last width is saved. Its question mark opens the Help section for the control in view. In a narrow window the panel moves below the page.

### Image recognition in Conversation {#conversation-images}

When the conversation model cannot read images, Extra duties offers an Image recognition model that describes images. Choosing one saves it right away. Its page in Models holds its own settings. Start with Recommended, or pick a smaller model to save memory. Choose None to use no image recognition model. If the model isn't downloaded yet, press the Open Image recognition button beside the menu and download it there.

When the conversation model reads images, this choice is hidden and that model does the work. The Image recognition page stays in the Models list and says so.

For API and command-line models, This model reads images is filled in from what the provider or tool reports. Change it when the provider reports nothing or reports wrongly, then press Save setup.

### Context limit {#context-limit}

The context limit is the largest number of tokens the chosen model file can hold for the prompt and the reply together. The setup page reads that number from the file. When the model is a folder, the page reads config.json, or the main GGUF in that folder. When the file does not report a limit, the page says the model context limit could not be read from this file.

Do not treat the limit as the amount this setup should use. A larger context uses more memory on this machine.

### Recommended working context {#recommended-context}

The recommended working context is computed for the chosen model on this computer. The app starts from the memory this computer can give to models, following the GPU memory, the memory limit, and the model loading guardrails. It leaves room for the chosen model itself and for the other models that are loaded or running, then sizes the context to half of what remains. A larger model, less usable memory, or another loaded model gives a smaller number. The recommendation never exceeds the model context limit, which stays shown beside it. The page shows that recommendation under the limit and beside Working context. Use recommended writes that number into Working context. A new setup starts from the recommendation when the limit is known.

Keep the working context near that recommendation when you want room for the reply and still leave memory on the machine.

### Working context {#working-context}

Working context is how many tokens this setup uses for the prompt and the reply. Saved custom values are respected. A previously saved value of 419,430 tokens, the old recommendation for some models, is replaced automatically by the value for this computer. Raise it when the chat is long and the model can hold it. Lower it when memory is tight. Working context never goes above the model context limit, and a higher value is lowered to that limit.

### Temperature {#temperature}

Temperature changes how freely the model picks the next word. The default is 0.7. The slider runs from 0 to 2 in steps of 0.05. Image recognition also uses Temperature when it reads an image. Model defaults in Settings and Content guard use the same range.

Raise temperature for freer replies. Lower it for steadier replies. A very low value stays close to the most likely wording. A high value wanders more.

### Top-p {#top-p}

Top-p keeps the smallest set of likely next words whose chances add up to this value. The default is 0.9. The slider runs from 0 to 1.

Lower top-p to narrow the choices. Keep it near the default unless a reply is too narrow or too loose.

### Top-k {#top-k}

Top-k keeps only this many of the most likely next words. The default is 40. The slider runs from 0 to 200.

Lower top-k to narrow the choices. Keep it near the default unless a reply is too narrow or too loose. Top-p and top-k both limit the next word. Change one at a time when you compare them.

### Max tokens {#max-tokens}

Max tokens is the longest reply this setup will write in one turn. The default is 64, or 1024 for API providers. The slider runs from 1 to 2048. Image recognition uses Max tokens to limit its description of an image. While the Image recognition setup keeps the default Temperature or Max tokens, a value customized in Settings is used.

Raise max tokens when a reply is cut short. Lower it when replies should stay brief.

### Summarization {#summarization}

Turn summarization on when chats that use this setup should fold older lines into summaries. The switch appears when the chosen file can write text. After a reply, the app folds older lines when the conversation no longer fits the working context left after the memory budget, or when there are more than eight messages. The last four messages stay in full form.

Leave summarization off when the chat should keep every line in full form. A setup with summarization off does not use the compression prompt.

### Memory extraction {#memory-extraction}

Turn memory extraction on when a reply that uses this setup should update the character's memory bank. The switch appears when the chosen file can write text. After the reply, the model follows the memory instructions in Settings and can store a lasting fact the user stated. A passing action, a scene beat, and a reply-like line are not stored. A change keeps the new fact current and the earlier fact past. Those facts use the profile name and the user's name. When older lines are folded into summaries, the same check can store a fact those messages support. Every fourth reply, the model also cleans the bank with those instructions.

Leave memory extraction off when replies should not write memory. A character with no memory bank stores nothing. A human profile cannot have a bank.

### History fallback {#history-fallback}

History fallback lets the model look through earlier chat messages when memory does not hold a detail. It is not memory extraction and does not store new facts.

Turn it on when characters forget earlier events. Leave it off for shorter prompts.

### Compression prompt {#compression-prompt}

The compression prompt tells the model what a summary should keep. The default asks for who is present, where they are, what changed for the character, and what is still open, with names and concrete details.

Keep the default when that is the summary you want. Change it when this setup should keep different details. Do not clear the prompt. The prompt appears when the chosen file can write text, and it is used when summarization is on.

### Thinking {#thinking}

Thinking lets a model reason before it answers. The switch appears below Model only when the selected model's chat template can turn thinking on or off. It is off by default.

Check or clear Thinking under Model. Press Save setup to keep the choice for that model. It applies to every setup that uses it. A model on another computer uses the choice you make on this computer. The reasoning itself is hidden, so the conversation shows only the answer. The helper can read and change it with model_thinking and set_model_thinking.

Thinking is not the model loading or the Thinking status shown while any reply is being written, and it is not a setting for one setup.

Keep it off for quick replies and casual conversation. Turn it on for questions that need careful reasoning. Replies then take longer, and the reasoning uses part of Max tokens, so raise Max tokens if answers come back empty or cut off.

### GPU {#gpu}

When this computer has more than one supported GPU, the setup shows a GPU choice. Pick the GPU this setup should use. The choice is saved with the setup and used when that setup runs a model.

When this computer has one supported GPU, the choice is hidden. That GPU is used. Hardware, in the Models list, still shows the GPU name and memory. The far-left rail shows GPU usage when the driver reports it.

### Image steps {#image-steps}

Steps is how many refinement passes image generation runs. The default shown under Steps comes from the selected model's family and this computer's memory. More steps can add detail and take longer. Turbo models need only a few.

Steps and Guidance stay recommended together while both keep their defaults. Changing either one keeps both shown values. Use recommended returns Steps, Guidance, Width, and Height to the defaults for this model. Custom values you saved earlier are kept. These image settings are shared by all image generation in the app.

### Guidance {#image-guidance}

Guidance sets how closely an image follows the prompt. Raise it a little when the image ignores the prompt. Lower it when images look harsh or oversaturated. Many fast models expect 1. Guidance is hidden for mflux models, which use their own.

### Image size {#image-size}

Width and Height set the size of generated images in pixels. Larger sizes use more memory and take longer. While both keep their defaults, the app picks a size that fits this computer. Changing either one keeps both shown values. Some model families round the size to the nearest step they support.

### Seed {#image-seed}

Seed is the starting randomness of an image. The default is 42. The same seed, prompt, and settings make the same image on the same model. Use -1 for a new random seed each time. Images made from reference photos derive a seed from this value and the prompt.

### Audio settings {#audio-settings}

Audio chooses the model that reads text aloud. Speech language sets the language for reading aloud and for speech to text. By default it follows the app language, or you can pick English or Brazilian Portuguese. Voice picks one of the model's voices. Kokoro starts with af_heart in English and uses the matching Portuguese voice, pf_dora or pm_alex, for Portuguese. Qwen3-TTS starts with vivian. Chatterbox uses its own built-in voice. Speed sets the Kokoro pace from 0.5 to 2, where 1 is the normal pace. Controls a model does not use are hidden, and your saved values are kept. Kokoro and Qwen3-TTS run on a Mac with Apple silicon through MLX-Audio. Chatterbox Multilingual and the other Audio [model options](storyloom://help/model-setups/model-options) run on macOS, Windows, and Linux through llama.cpp. Save setup stores these values, and Generate audio uses them. Stop ends speech work that is running.

### Speech-to-text model {#speech-to-text-model}

Speech-to-text model, on the Audio page, chooses the speech recognition that turns recorded audio into text. It lists this computer's speech recognition first, then each allowed computer that can turn speech into text.

It is not the Audio model, which reads text aloud. Each computer uses its own speech engine.

Choose an entry from the list. The choice is saved at once. If an allowed computer is offline or busy, this computer transcribes instead. A saved choice that is unavailable is marked as unavailable.

Choose another computer when it is faster or has a speech model this one lacks. Keep This computer when recordings should stay here.

### Embedding settings {#embedding-settings}

The Embedding model turns memories and messages into numbers so the app can find related ones. Choosing a model saves it right away. After a change, press Rebuild embedding index so existing memories and messages use the new model.

Press Save setup to keep these settings. Use the values your model card recommends. Rebuild the index after changing them.

- **Query prefix** and **Passage prefix** (`embedding_query_prefix`, `embedding_passage_prefix`) are text added before a search and before stored text. multilingual-e5-small uses `query: ` and `passage: `, including the trailing space. Leave both blank for a model that uses no prefix.
- **Max length** (`embedding_max_length`) is how many tokens an ONNX embedding model reads, from 16 to 8192. multilingual-e5-small uses 512. GGUF embedding models use their own limit.
- **Pooling** (`embedding_pooling`) is how the model's output becomes one vector: Mean, First token (CLS), or Last token. multilingual-e5-small uses Mean.

### Recommended embedding and guard models {#recommended-models}

The Embeddings and Content guard pages show one recommended model with its size, license, and the settings it uses. **Install recommended** appears while that model is missing. It downloads the model, chooses it, and applies the listed settings. Once the model is installed, the button is hidden and the card marks the model as Installed. Deleting the model brings the button back. Nothing is downloaded until you press the button. After a pause or stop, press Install recommended again to continue the download and still apply the settings. A download resumed from Model files does not apply those settings.

- **Embeddings:** multilingual-e5-small from `intfloat/multilingual-e5-small`, about 490 MB, MIT license. It works across many languages and fits a typical computer.
- **Content guard:** Llama Guard 3 1B in Q8_0 GGUF from `QuantFactory/Llama-Guard-3-1B-GGUF`, about 1.6 GB. Using it means accepting Meta's terms in the Llama 3.2 Community License (`https://dev.meta.ai/llama/llama3_2/license`). Read them before you install. Meta publishes the original model behind its own access request, and the app does not get around gated downloads.

The recommendation isn't required. To use a smaller model, pick Small or Extra-small in the Model menu. Picking one of the [model options](storyloom://help/model-setups/model-options) fills in its suggested settings. The search icon on the card looks for other models of this type.

The local MCP lists these models with `recommended_models` and installs one with `install_recommended_model`. When the model is already installed, `install_recommended_model` chooses it and reapplies its recommended settings.

### Content guard settings {#guard-settings}

[Block uncertain classifications](storyloom://help/settings/image-safety-rules) is on by default. It affects only a guard that reports uncertainty.

The Content guard model is a safety classifier on this computer or hosted by an online provider. After the built-in [image generation safeguards](storyloom://help/disclaimers/image-safety) pass an image request, it reads that request before a local or remote image model starts. When another machine receives the job, that machine also checks it with its own guard model. A guard model cannot allow a request the rules refused.

It refuses requests it classifies as sexual content involving minors, sexual violence, or non-consensual intimate imagery. For Llama Guard, S4 alone and S3 alone each refuse a request. S12 refuses when it comes with S1 or S7, when the request involves a minor, or when an uploaded photo is attached. The app applies the profile's age, any mention of a minor in the full image prompt, and whether a reference photo is attached when it reads the guard's answer. A remote image job carries that age to the receiving machine. Other recognized categories can be allowed. An unrecognized unsafe category stops generation. When a model flags a request without naming a category, the image is not generated.

For an image of a profile, in the gallery, in a chat, or on another machine, the guard reads the request itself: what you typed or the scene the chat model wrote. It then reads that request again together with the profile wording used in the image, such as the description, extra physical features, custom trait values, a custom art style, and in chats the profile's name. The guard does not read the default photorealistic style, the app's preset trait values, plain age, height, and weight values, or the app's fixed chat framing. The image model still receives the full prompt with all of that profile data, and the built-in rules still check the full prompt. When you edit an [image prompt template](storyloom://help/settings/image-prompt-templates), the guard also reads the full prompt built from your templates.

The guard is not a chat model and is not listed on Conversation. It reads the request text and can make mistakes in either direction. The built-in rules look for English and Portuguese terms. The guard can also read requests in other languages, depending on the model you choose.

Choose a model in the Model list. The list shows the Recommended and Small guard models for the app language first, then other guard models you installed, and then other local GGUF and MLX models on this computer. Use Llama Guard for the most reliable results. Qwen3Guard has no separate sex-crime or child-safety category, so it catches fewer of these requests. When nothing was chosen, the first installed guard model is used. When no guard model is installed, only the safety rules apply. Deleting the chosen guard model clears the choice.

To use a hosted guard, pick an online provider in Provider and choose one of its guard or moderation models. The app reads that model's categories and maps them onto the same refusals. Nemotron content safety models are left out, because hosted versions do not report categories the app can map.

If the chosen guard model is missing, fails to run, or gives an unreadable answer twice, the image is not generated and a notice says why. Fix or change the guard model on this page to continue.

Press Save setup to keep these settings.

- **Guard temperature** (`guard_temperature`) goes from 0 to 2, the same range as Temperature. Keep 0 for repeatable answers.
- **Guard reply length** (`guard_max_tokens`) is from 1 to 1024 tokens. 20 is enough for Llama Guard. Raise it for models that write longer answers.
- **Guard context length** (`guard_context_length`) is from 1024 to 32768 tokens. 4096 is recommended. Long requests are checked in parts.

The local MCP can select a first guard with `select_model`, inspect it with `guard_status` and tune it with `save_settings`. Use the desktop to replace or disable an active guard. An empty `guard_model_id` selects the first installed guard unless Content guard is set to None.

[External provider permissions](storyloom://help/settings/provider-permissions)

### No model {#no-model}

None is a choice on every model page. It clears the model selected for that type, so the type uses no model until you choose another one.

Choose None in the Model menu, or press the check mark beside None in a model list. The settings of the cleared model are hidden. Choose another model whenever you want to use that type again.

Use None to turn off a type you do not need, such as Image generation or Audio. With Conversation set to None, chats cannot reply. With Embeddings set to None, memories are found by their words only. With Content guard set to None, the built-in safety checks still run.

The local MCP does the same with `select_model` and `model_id` `none`.
