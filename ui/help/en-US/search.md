# Model Search {#search}

## What it is {#what-it-is}

Model Search finds models of one type across your [providers](storyloom://help/models/providers). It opens from a model page and stays limited to that page's type. For example, searching Conversation for Qwen looks on Hugging Face when Local is on, and in every other provider that offers chat models.

Opening Model Search shows suggestions for that type before you type. Local suggestions come from the app's [model options](storyloom://help/model-setups/model-options) and from Hugging Face recommendations, which are cached and refresh from time to time. Opening a Hugging Face result shows the model card and the files that can be downloaded.

Every result shows the model name, its provider, a short summary, and what choosing it does. Hugging Face results also show downloads, likes, the update date, and the format. Their summary is a sentence or two from the publisher's README, shown as plain text.

While a search runs, a loading indicator fills the area where the results will appear.

Hugging Face search results are cached for one hour. Repeating the same query for the same type, format, sort, and filters within that hour reuses the saved results instead of asking Hugging Face again. The Setup helper shares this cache with the app.

Model Search keeps your last query, filters, results, and selected model when you come back to the same type. Searching another type starts fresh. Everything is cleared when the app closes.

The README below an opened result is the model's card, written by its publisher. It is shown formatted, with headings, paragraphs, lists, tables, code, links, and images.

## What it is not {#what-it-is-not}

Model Search is not the installed model list. A repository on Hugging Face is not local until a file is downloaded.

The recommended list that opens with Model Search is not the full Hugging Face catalog. If a model is missing there, type a query.

A like count is not a quality score for roleplay. It is one popularity signal.

A result summary is not the whole model card. Headings, link rows, badges, and notices such as a companion repository note are left out. When the README has no usable description, the summary shows the model's task instead.

A cached recommendation is not a live ranking. The cache is reused until it is old enough to refresh.

Cached search results are not live. A model published in the last hour may not appear until that cache expires.

The screen state kept while you navigate is not saved permanently. After the app closes, Model Search starts again with recommendations.

The README is not app documentation, and its commands and figures are the publisher's claims. It stays in the language its publisher wrote it in. Scripts and unsafe HTML are removed before it is shown.

## How to use {#how-to-use}

1. Open a model type on Models and press the search icon at the top of the page. Suggestions for that type appear without a query. On Image generation, Audio, and Embeddings, the search opens inside the provider chosen on that page.
2. Type a model name, author, or phrase in the Search models field. Press Enter or Search to start and wait for the loading indicator to finish.
3. Clear the query and press Enter or Search to return to the recommended models.
4. Choose All providers under Provider to search everywhere, or pick one provider to search only there.
5. Choose a sort order. The results refresh right away. Open [Advanced filters](storyloom://help/search/advanced-filters) to narrow the Hugging Face search.
6. Open a result. When the opened result sits under the list, the page scrolls to it. For a hosted model or one of the app's options, press the check or download icon to use it. For a Hugging Face result, read the model card and pick a file under Download option. You can reach that list with Tab and change it with the arrow keys. Press Download beside the list to fetch the chosen file. A short [download notice](storyloom://help/downloads/download-notice) appears, and its View download link opens the transfer on Model files.
7. Scroll the opened result to read the README. A link to another section of the README jumps there. Other web links open in your browser.
8. Watch the transfer on Model files. After a chat file arrives, a setup is made that uses it.
9. Drag the splitter to change the results width. The last width is saved.
10. Right-click a result to open it, or right-click the opened result to download the chosen option.
11. To look up a model you already have, press its [model link](storyloom://help/downloads/model-link) on Model files. Its repository is searched for and selected here.
12. Press the back arrow at the top left to return to the page you came from.

The local MCP searches with `search_type_models`, which also takes `sort` and `filters`, and uses a hosted result with `use_provider_model`. Hosted results carry what the provider lists in `details`. `hub_model` with the category `card` reads any public repository's details without download options.

## How to choose options {#how-to-choose}

Open search from the model type you need. Use All providers to compare local, local network, and hosted models. Pick one provider when you already know where the model should run. You can also start a search inside one provider with the search icon beside its model list or on the Providers screen. The default embedding model is multilingual-e5-small. It can be downloaded from Model Search, including when the repository publishes weights and a tokenizer rather than a GGUF or MLX file. Llama Guard results say that using them means accepting Meta's terms, with a link to the license. Gated repositories are left out unless you ask for them in Advanced filters.

Search by the model family when you know the name. Search by a task word when you only know the job.

Each type searches for models that do its job. Image recognition looks for models that read photos. Image generation finds models that draw pictures. Embeddings finds models that turn text into vectors for memory search. Downloading a GGUF vision model also downloads the vision projector it needs to read photos. Downloading an MLX model includes the processor files a vision model needs.

Image generation searches GGUF repositories on Hugging Face that draw or edit pictures and lists up to 24 models the app can run. These are complete single-file models, such as Stable Diffusion and SD-Turbo, and transformers whose text encoder and VAE the app offers: Qwen Image, Qwen Image Edit, Qwen Image 2.1, Z-Image, FLUX.2, FLUX.2 klein, FLUX.3, and Ideogram 4.6. Text encoders, prompt helpers, LoRAs, video models, inpainting models, and families the app cannot run are left out. Choose GGUF and MLX or GGUF for this task, because the MLX filter lists no image models. A transformer needs its other parts after download; see [Image model parts](storyloom://help/models/image-parts).

Choose GGUF or MLX when the model engine matters. Leave the engine on GGUF and MLX to see both, plus embedding models that are not GGUF or MLX.

Prefer a repository whose card names the chat template, the quantization, and the intended use. Download the quantization that fits this computer. Each Download option names the quantization, its size, whether it is recommended, and whether it fits this computer. The recommended option is the best file for the selected task that this computer runs comfortably. A PLE table is not a chat model, and a repository that only has that table is not listed as a GGUF chat model.

Use recommended sort when staff picks and models that fit this computer should rise. Use download sort when you want files many people have already fetched. No sort replaces reading the card.

The other sorts ask Hugging Face for results in that order:

- **Trending** shows what is popular right now.
- **Likes** and **Likes in the last 30 days** rank by all likes or by recent ones.
- **Updated** shows recently changed repositories.
- **Recently created** and **Oldest** order by when the repository was created.
- **Most parameters** and **Least parameters** order by model size. Add a maximum or minimum parameter count to keep the range useful.
- **Repository id** orders alphabetically. Use it with an author or a query, because it is slow across the whole catalog.

Prefer a suggestion whose size fits this computer. A very large model can be recommended and still be a poor fit for memory.

## Advanced filters {#advanced-filters}

Advanced filters narrows the Local search on Hugging Face. The name box, format, and sort stay visible. The other filters sit behind the Advanced filters button, which shows how many are in use.

These filters apply to the whole Hugging Face search, so matches outside the usual top results are found. They do not change hosted results, and they are not a guarantee that a model is good. While a filter is in use, the app's own model options are hidden from the results.

1. Press Advanced filters.
2. Fill in the fields you need. Pick a suggestion or type a Hugging Face value. Values are case-sensitive. Separate several values with commas.
3. Press Enter or Apply filters. The panel closes and the results refresh.
4. Press Clear filters to remove them all.

- **Task**, **Library**, **License**, and **Language** match Hugging Face tags, such as `text-generation`, `transformers`, `apache-2.0`, and `pt`. Several tasks match any of them. Several values in the other tag fields must all match.
- **Minimum parameters** and **Maximum parameters** take counts such as `500M` or `8B`. Models without a known count are left out.
- **Quantization** matches tags such as `4-bit` or `awq` when the publisher used them. GGUF file types such as Q4_K_M are chosen later under Download option.
- **Model tree relation** finds base models, adapters, fine-tunes, quantizations, merges, or drafters. **Base model** finds models derived from one repository.
- **Author** and **Exact repository id** match any of the listed names.
- **Apps** finds models that work with local apps such as `llama.cpp`. **Hardware** takes a device name such as `rtx-4090`.
- **Inference provider** and **Inference status** describe whether Hugging Face can host the model. Use one or the other.
- **One-click deployment**, **Other tags**, **Training dataset**, **Paper**, and **Region** match the remaining Hugging Face facets.
- **Gated access** can list only gated repositories. They are shown for reference and cannot be downloaded here.
- **Created on or after** and **Created on or before** limit the creation date.
- **Minimum downloads**, **Minimum likes**, and **Updated on or after** are checked by the app while it reads up to 1,000 matching repositories.

Start with one or two filters. Each added filter leaves fewer results.

## Search results {#search-results}

Each result names its provider and says what choosing it does:

- **Download a local file** saves the model on this computer.
- **Use the file already on this computer** chooses a model you already downloaded.
- **Use a hosted model** runs the model at that provider with the sign-in you saved. Nothing is downloaded.
- **Use a model on a computer over the local network** runs the model on that allowed computer. Nothing is downloaded.

OpenRouter results show their [price](storyloom://help/model-setups/model-prices) in the list and in the details of the selected result.

Opening any result shows its description and a Details list, for every model type. One of the app's options shows its tier, size, format, license, files, and whether it is installed, together with the downloads, likes, dates, and parameters of its Hugging Face repository. A Hugging Face result that cannot be used still shows the same repository details. A hosted model shows what its provider lists, such as a description, the author, the context window, what the model takes and gives, and when it was added. Providers list different details, so a detail a provider leaves out is not shown. When a hosted model's weights are on Hugging Face, that repository's details and README appear too. A Local network model shows its computer, format, and size.

The link icon on each result opens that model's page on the site it comes from in your browser, such as the OpenRouter model page or the Hugging Face repository. A custom server links to the server's own address. Opening the link does not choose or download the model.

Some results cannot be used. They appear dimmed and say why: the model is too large for this computer, it does not read images, the repository is gated, or the app only runs its own options for that type, as with local Audio and Content guard. Results you can use come first.

If a provider cannot be searched, a note above the results says so. The other providers' results still appear. Check that provider's sign-in on Providers, or turn on sharing for Local network.

## Download options {#download-options}

Download option lists the files of the opened repository that do the selected task and fit in this computer's memory. Models stored in subfolders are included. A model split into several files is listed once, and Download fetches all of its files into one folder.

Conversation and Image recognition list the language model itself. Image generation lists the model that draws pictures, without its VAE, text encoder, or ControlNet. Embeddings lists embedding models. LoRAs, projectors, draft models, imatrix files, control vectors, and other parts are left out of those lists.

The recommended option is the highest-quality quantization that fits with room to spare. Conversation and Image recognition stop at 6-bit files. Image generation and Embeddings go up to 8-bit. Only an option marked Fits this machine can be recommended. When none does, no option is recommended.

To choose another file, open Download option and pick it. Pick a lower option to save memory for longer conversations, or a higher one when quality matters more than memory. If nothing suits the task on this computer, the list stays empty, Download is disabled, and another repository may help.

### Fits this machine {#fit}

Fits this machine means the model can run now and still leave at least a tenth of the available memory free. Tight fit means it can run with less room than that. An option that would need more memory than is available is not listed. Every smaller option that can run stays in the list.

The estimate adds the model's size to about 512 MB plus 15 percent of that size for the runtime buffers and the conversation context. Vision also counts the vision projector. Image generation also counts the working memory for the image.

The available memory is the system memory free when you open the result, less a small reserve for the desktop, and never more than your model loading guardrails or memory limit allow. When models run on a graphics card with its own dedicated memory, the card's free memory, less up to 1 GB, limits the estimate too, because every layer is loaded onto the card. For Embeddings, or when CPU is chosen in device settings, only system memory counts. Memory held by the model this app has loaded counts as available.

Some GGUF models, such as Qwen4, store a large embedding table that llama.cpp reads from disk as needed. That table is left out of the memory a model needs, both here and when the model is loaded.

The estimate is made when a result is opened. Select the result again after closing other applications to refresh it. A fit estimate does not promise a speed.

## Model README {#readme}

The README is fetched from the selected model's Hugging Face repository. It appears for the app's options and for hosted models whose weights are on Hugging Face. Gated repositories show no README. Its metadata header is hidden, and the text is laid out as a page. Images load from the secure web addresses the README names, and files stored in that repository load from Hugging Face. Collapsed sections open when you press their title. Wide tables and long code lines scroll sideways.

A link opens only a web page. Nothing in the README runs, downloads, or installs by itself.

If the repository has no README, a short message says none was found. If the README could not be loaded, select the model again to retry. The download options still work either way.
