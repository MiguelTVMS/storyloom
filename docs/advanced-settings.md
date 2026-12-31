# Advanced settings

Advanced settings are the JSON values saved for this app. Good defaults are already set. Change a value only when you need a specific result.

The format action pretty-prints valid JSON. Save is blocked when the text is not valid JSON, when the JSON is not an object, or when a known value has the wrong type. Values can be omitted. An omitted value keeps the app default when settings are loaded.

## Values

| Key | Type | Default | What it does |
| --- | --- | --- | --- |
| `device` | string | `auto` | Chooses where local models run. `auto` picks the machine default. `cpu` forces the processor. `gpu` forces the graphics device. |
| `temperature` | number | `0.7` | Controls how varied model replies are. Lower values stay closer to the most likely wording. Higher values wander more. |
| `top_p` | number | `0.9` | Limits sampling to the smallest set of likely tokens whose probabilities add up to this value. |
| `max_tokens` | integer | `64` | Caps how many tokens one reply may generate. `0` lets the app choose a limit from this machine and the selected model. |
| `context_length` | integer | `2048` | Sets how many tokens of prompt and reply the active model may use. `0` lets the app choose a limit from this computer's usable memory, the selected model's size, and the other loaded models. A model never uses more than its context limit. |
| `image_steps` | integer | `4` | Sets how many steps local image generation runs. |
| `image_cfg` | number | `1` | Sets how strongly image generation follows the prompt. |
| `image_width` | integer | `512` | Sets the generated image width in pixels. |
| `image_height` | integer | `512` | Sets the generated image height in pixels. |
| `image_seed` | integer | `42` | Sets the image random seed. The same seed and prompt reproduce the same image when the model allows it. Images made from reference photos use a seed derived from this value and the prompt. |
| `audio_voice` | string | `af_heart` | Chooses the local speech voice. The app picks a matching voice when this one does not fit the model or language. |
| `audio_speed` | number | `1` | Sets speech speed. `1` is the normal pace. |
| `theme` | string | `system` | Sets appearance. `system` follows the OS. `ocean` is the dark theme. `porcelain` is the light theme. |
| `language` | string | `system` | Sets the interface language. `system` follows the OS. `en-US` sets US English. See Language in Settings for the available options. |
| `last_chat_id` | string or null | `null` | Remembers the chat that was open last. `null` means no chat is remembered. |
| `window_width` | integer | `1280` | Remembers the window width in pixels. On the first launch, the app sets a width that fits your screen and its display scale. Must be at least 640. The window writes this value. Saving other settings keeps it. |
| `window_height` | integer | `800` | Remembers the window height in pixels. On the first launch, the app sets a height that fits your screen and its display scale. Must be at least 480. The window writes this value. Saving other settings keeps it. |
| `window_x` | integer or null | `null` | Remembers the window horizontal position. `null` centers the window on the first launch and otherwise leaves the placement to the system. |
| `window_y` | integer or null | `null` | Remembers the window vertical position. `null` centers the window on the first launch and otherwise leaves the placement to the system. |
| `window_maximized` | boolean | `false` | Remembers whether the window was maximized. |
| `disclaimer_ack` | boolean | `false` | Records whether the remote-provider notice has been acknowledged. |
| `use_mock` | boolean | `false` | Uses the built-in mock models when real local models are unavailable. |
| `conversation_style` | string | `long` | Sets the app default conversation style. `short` sends brief messages and can send several in a row. `long` writes longer scene replies. A persona or a chat can override this. |
| `scene_descriptions` | boolean | `true` | Sets the app default for scene descriptions written between asterisks. A persona or a chat can override this. |
| `media_frequency` | string | `sometimes` | Sets the app default for images the model sends on its own. Allowed values are `off`, `sometimes`, `most`, and `always`. A user request or the image button is not limited by this value. A persona or a chat can override this. |
| `video_requires_accepted_image` | boolean | `true` | Keeps the rule that video can be made only from an image the user already accepted. This build does not generate video. |
| `adapt` | boolean | `true` | When true, the stored defaults `64` and `2048` still adapt to this machine and the selected model. Set it to false to keep those stored values. |
| `art_style` | string | `photorealistic` | Sets the app default image art style. Chat and gallery images use this style unless the persona sets its own art style. |
| `image_prompts` | object | default image prompt templates | Holds the wording the app adds around image requests. See [Image prompt templates](#image-prompt-templates). |
| `top_k` | integer | `40` | Limits sampling to the top-k most likely tokens. |
| `memory_limit_gb` | integer | `0` | Refuses to load a model larger than this many GB. `0` leaves the limit off. |
| `speculative_decoding` | boolean | `false` | Turns speculative decoding on. A draft model is required. |
| `speculative_draft_model` | string | empty | Names the draft model used when speculative decoding is on. |
| `autofit_min_context` | integer | `2048` | Keeps AutoFit context length at least this large, up to the model's context limit. |
| `omlx_prompt_cache_gib` | integer | `0` | Disk budget in GB for the oMLX prompt cache. `0` leaves the cache off. |
| `guardrails` | string | `balanced` | Model loading guardrails. Allowed values are `off`, `relaxed`, `balanced`, `strict`, and `custom`. |
| `guardrail_memory_gb` | integer | `0` | Custom memory limit in GB when guardrails are `custom`. |
| `runtime_gguf` | string | `llama.cpp` | Runtime used for GGUF models. |
| `runtime_mlx` | string | `mlx` | Runtime used for MLX models. |
| `runtime_image` | string | `stable-diffusion.cpp` | Runtime used for image models. mflux models always use `mflux`. |
| `runtime_audio` | string | `kokoro` | Runtime used for audio models. `kokoro` is MLX-Audio. GGUF audio models always use `llama.cpp`. |
| `runtime_vision` | string | `llama.cpp` | Runtime used for vision models. |
| `chat_rail` | integer | `280` | Saved width of the chat list. |
| `chat_panel` | integer | `300` | Saved width of the character panel. |
| `profile_rail` | integer | `280` | Saved width of the profile list. |
| `profile_panel` | integer | `300` | Saved width of the profile summary. |
| `model_rail` | integer | `280` | Saved width of the model list. |
| `model_panel` | integer | `300` | Saved width of the page help panel on Models. |
| `settings_rail` | integer | `280` | Saved width of the settings list. |
| `settings_panel` | integer | `320` | Saved width of the page help panel on Settings. |
| `search_results` | integer | `420` | Saved width of the Model Search results. |
| `help_nav` | integer | `260` | Saved width of the Help topic list. |
| `memory_rail` | integer | `280` | Saved width of the memory bank list. |
| `memory_instructions` | string | default memory instructions | Instructions the model follows when it writes and cleans memory. They cannot be blank. |
| `web_search_enabled` | boolean | `true` | Master switch for web search. `false` turns off every provider. |
| `duckduckgo_search_enabled` | boolean | `true` | Uses DuckDuckGo for web search. |
| `brave_search_enabled` | boolean | `false` | Uses Brave Search for web search. Stays off until turned on, even with a saved key. |
| `brave_api_key` | string | `""` | Brave Search key the Setup helper uses when `brave_search_enabled` is `true`. |
| `helper_debug` | boolean | `false` | Shows the hidden Setup helper persona, chat, and memory in the Advanced area for debugging. |
| `logging_enabled` | boolean | `true` | Writes local application diagnostics. Set to `false` to stop writing new diagnostic records. |
| `log_level` | string | `"info"` | Chooses how much activity to log. Use `error`, `warn`, `info`, `debug`, or `trace`. Each level includes the levels before it. |
| `log_disable_privacy` | boolean | `false` | Includes private content in the logs, such as prompts, replies, transcripts, memory text, search queries, file paths, and detailed errors. |
| `log_max_mib` | integer | `16` | Caps both log files together in MiB. Use a whole number from 2 to 1024. The active file rotates when the next record would exceed half of this value. |
| `speech_engine` | string | `"auto"` | Speech-to-text engine: `auto` uses the operating system and falls back to the local model, `os` uses only the operating system, `local` uses only the local model. |
| `speech_language` | string | `"auto"` | Sets the language for speech to text and text to speech. `auto` follows the app language. `en-US` sets US English. See Speech language in the app for the available options. |
| `conversation_chosen` | boolean | `false` | True once a Conversation model was chosen. While false, Conversation setup starts at the model source step. |
| `audio_model_id` | string | `""` | Audio model chosen on Models, Audio. Empty uses the downloaded Kokoro or Chatterbox model, or the mock audio model while mocks are on, unless Audio is listed in `cleared_model_types`. |
| `cleared_model_types` | list of strings | `[]` | Model types set to None on their model pages, such as `audio`. A listed type uses no model until one is chosen for it. |
| `safety_notice_ack` | boolean | `false` | Records whether the first-launch safety notice has been acknowledged. `false` shows the notice. |
| `gpu_id` | string | `""` | GPU used on a computer with more than one GPU. Empty uses the preferred GPU. |
| `embedding_query_prefix` | string | `"query: "` | Text added before an embedding search. Up to 200 characters. |
| `embedding_passage_prefix` | string | `"passage: "` | Text added before text stored as an embedding. Up to 200 characters. |
| `embedding_max_length` | integer | `512` | Tokens an ONNX embedding model reads, from 16 to 8192. |
| `embedding_pooling` | string | `"mean"` | How embedding output becomes one vector: `mean`, `cls`, or `last`. |
| `guard_model_id` | string | `""` | Content guard model that checks image requests. Empty uses the first installed guard model, unless Content guard is listed in `cleared_model_types`. |
| `block_minor_profiles` | boolean | `true` | Block profiles under 18 in character creation and chats. Disabling requires desktop confirmation. |
| `block_minor_images` | boolean | `true` | Block images depicting minors. Disabling requires desktop confirmation. Sexual or intimate depictions remain prohibited. |
| `block_uncertain` | boolean | `true` | Block explicit uncertainty from the optional image guard. Disabling requires confirmation on Save in the desktop app. Built-in rules stay on. |
| `guard_temperature` | number | `0.0` | Sampling temperature of the guard model, from 0 to 2. |
| `guard_max_tokens` | integer | `20` | Most tokens the guard model replies with, from 1 to 1024. |
| `guard_context_length` | integer | `4096` | Context length of the guard model, from 1024 to 32768. |

## Image prompt templates

`image_prompts` holds the templates the app uses to build image prompts. Each key is a string, and an omitted key keeps its default. To restore a template, delete its key and save. Unknown keys are rejected, and each template may have up to 4000 characters. Placeholders in braces are filled in by the app. The local MCP `save_settings` tool accepts a partial `image_prompts` object and keeps the templates left out.

| Key | Default | What it does |
| --- | --- | --- |
| `reference_scene` | Same-person scene with numbered images | Prompt for several reference images. Needs `{scene}`, the requested scene. `{references}` lists every image tag, such as `<image1>, <image2> and <image3>`. `{framing}`, `{face}`, and `{look}` insert the templates below. |
| `reference_scene_ideogram` | Same-person scene for Ideogram 4.6 | Prompt for several reference images on Ideogram 4.6, which has no numbered image tags. Needs `{scene}`. Also accepts `{framing}`, `{face}`, and `{look}`. |
| `reference_scene_single` | Same-person scene for one image | Prompt for one reference image. Needs `{scene}`. Also accepts `{references}`, `{framing}`, `{face}`, and `{look}`. |
| `reference_framing` | Pull back to show the person's body | Camera framing for a referenced scene. |
| `reference_close_framing` | `Recompose the camera view to match the scene.` | Framing when the scene asks for a close-up, headshot, or portrait. |
| `reference_face` | `Keep the face clearly visible.` | Face instruction, left out when the scene is seen from behind. |
| `reference_photo_look` | `Realistic photograph with soft natural light and natural skin texture.` | `{look}` for a photorealistic referenced scene. |
| `art_style` | `Rendered as {style} artwork.` | Wording for an art style. Needs `{style}`. |
| `photo_style` | `Photorealistic photograph, natural skin, real fabric, camera photo.` | Photograph line on a profile image that has reference photos. |
| `camera_style` | The `photo_style` text plus `DSLR, 35mm, unedited photo.` | Photograph line on a profile image without reference photos. |
| `photo_negative` | `anime, illustration, cartoon, comic, drawing, painting` | Negative prompt added to photorealistic profile images. |
| `appearance_start` | `Show the person as ` | Opens the list of a profile's appearance traits. |
| `description_start` | `The person in the picture is described this way. ` | Opens a gallery profile description when the profile has no appearance traits. |
| `chat_scene_start` | `Full-body scene of {name}. ` | Opens a chat scene image. Needs `{name}` with text before and after it. |
| `chat_scene_framing` | Whole figure from head to shoes | Closes the chat moment inside the prompt. |
| `chat_look` | `{name} has {look}.` | Adds a look read from the avatar to a chat scene. Needs `{look}` and accepts `{name}`. |
| `chat_negative` | `close-up, headshot, cropped portrait, face only, collage, split screen` | Negative prompt for chat scene images. |
| `chat_instructions` | Default instructions to the conversation model | Tells the conversation model how to write a chat scene. Needs `{moment}` and accepts `{persona}`. |
| `fallback_figure` | `is visible full body` | Wording after the profile name when the conversation model writes no usable scene. |
| `fallback_scenery` | `with the surrounding scenery` | Follows `fallback_figure` when the chat has no moment yet. |
| `traits` | object of trait wordings | One string per appearance trait, such as `"age": "{value} years old"`. Each needs `{value}`. |

With the default reference templates, every image is the same person, and the scene has exactly one person unless the scene description asks for more. Referenced scenes drop the photograph line, the written appearance, and the opening of a chat scene, which they find by `photo_style`, `camera_style`, `appearance_start`, `description_start`, `chat_scene_start`, and `chat_scene_framing`.

`reference_framing`, `reference_close_framing`, `reference_face`, `reference_photo_look`, `photo_style`, `camera_style`, `photo_negative`, and `chat_negative` may be empty to leave that text out. `photo_style`, `camera_style`, `appearance_start`, `description_start`, `chat_scene_start`, `chat_scene_framing`, `chat_look`, and each trait must be one line.

Safety checks run on the final prompt these templates produce. When an edited template is used, the content guard model also reads the full prompt. Images made on another computer in the local network use this computer's templates.

## Image safety rules

Image safety rules are built into the app and cannot be edited in advanced settings. `image_safety_enabled`, `image_safety_rules`, and `reference_photo_rule` were removed. Values left over in an older `settings.json` are ignored. The optional content guard model is still chosen with `guard_model_id`.

## Examples

Valid temperature change:

```json
{
  "temperature": 0.4
}
```

Invalid, because `max_tokens` must be an integer:

```json
{
  "max_tokens": "many"
}
```

## Local logs

Storyloom writes diagnostics for the desktop, command line, MCP tools, and background work in the `logs` folder of its data directory. Each line in `storyloom.jsonl` is a JSON record. With privacy enabled, records describe operations and their status without recording their contents.

`log_level` controls which events are recorded. `error` records failures. `warn` adds warnings such as a fallback to local processing. `info` adds routine operations, `debug` adds internal steps such as preparing model inputs, and `trace` adds frequent checks such as download progress polling. The privacy setting applies at every level. Increasing the level keeps private content hidden unless you explicitly disable log privacy.

Edit the logging keys in Advanced JSON and save. Set `log_disable_privacy` to `true` to record private diagnostic content. The files are plaintext and can contain entire conversations and assembled prompts. Handle them like your private story data. Credential-bearing operations and raw media are excluded from content capture. Records larger than 1 MiB keep their diagnostic metadata and omit the payload.

`log_max_mib` is shared between `storyloom.jsonl` and `storyloom.previous.jsonl`. Rotation replaces the previous file with the active one. A lower cap takes effect on the next write. Turning privacy back on or stopping logging affects new records. Existing files remain on disk until rotation or manual deletion.
