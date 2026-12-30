# Model files {#downloads}

## What it is {#what-it-is}

Model files is the Models screen for files. It shows how much disk space the downloaded models use, files downloading, files already here, and files a setup still needs that are no longer on this computer. Each download shows the file name, the amount received, and the controls that apply to its state: pause, resume, stop, and cancel. A finished download stays in that list only briefly, then the file appears with the files already on this computer.

Each file already here is one row. The model name comes first, then the small capability icons. The type, whether the file is installed, the size, and the action buttons sit on the right of that same line. Under the name is the Hugging Face repository address when the file has one.

An image model that needs more than one file lists its parts under that row: the transformer, the text encoder, and the VAE. A missing part can be downloaded after you confirm, or chosen from a file already on this computer. Any part can be changed with its file list or folder icon, and here the change applies at once. The part download appears with the other transfers, with the amount received and pause, resume, stop, and cancel. A complete model such as SD-Turbo stays one row.

Opening a file shows the file, its size, and what it can do.

## What it is not {#what-it-is-not}

Model files is not the Models list. Models lists setups. A chat file becomes usable in a setup after it arrives.

Model files isn't where you pick a new model. Choose one of the [model options](storyloom://help/model-setups/model-options) on Models, and the transfer appears here.

The disk total is the size of the files already here. It does not include a transfer that has not finished.

Pausing is not canceling. A paused, stopped, or failed download keeps the bytes already received. Canceling removes them.

Stopping is not the same as pause. Stop ends the current transfer and keeps what arrived.

A finished download is not kept in Downloads. After the short confirmation, the file belongs with the files already here.

## How to use {#how-to-use}

1. Start a download from a model type on Models.
2. Press View download on the notice that appears, or open Models and then Model files, to watch the transfer and see the disk space used. When the download finishes, wait a moment for the file to move to the files already here.
3. Use the capability filters to keep only files that match text, image, tools, image generation, or embeddings.
4. Pause when you want to continue later.
5. Resume a paused or stopped download, or retry a failed one. The download continues from the bytes already here.
6. Cancel when the file should not continue and its partial bytes can go.
7. Open a file that is already here to see its size and capabilities. If an image model is missing a text encoder or a VAE, use the part row under that file to confirm a download or choose a file on this computer.
8. Read the Hugging Face address under a file to see where it came from.
9. Download again when a setup still needs a file that is no longer on this computer.
10. Delete a file or a download when it should leave this computer. The app modal asks first.
11. Right-click a download or a model file row, or press Shift+F10 or the Menu key on one of its buttons, and choose one of the actions that row shows.

## How to choose options {#how-to-choose}

Filter by Text when the file should run a chat or summarization model.

Filter by Image when the file must read photos.

Filter by Tools when the file must call tools.

Filter by Image generation when the file draws pictures.

Filter by Embeddings when the file turns text into vectors for memory search.

Prefer a quantized file that fits memory. A smaller quantization downloads sooner and uses less RAM, with some loss of quality. A larger quantization keeps more quality and needs more memory and disk.

Pause a large download when you need the network or the disk for something else. Cancel when you picked the wrong file.

If several files of the same model are listed, choose one quantization and one format. Downloading every variant fills the disk without adding a new model family.

A PLE table is not a chat model. Downloads skip those files. A repository that only has a PLE table is not offered as a GGUF chat model.

## Resume a download {#resume-download}

Resume continues an interrupted model download from the bytes already saved on this computer. After a pause, a stop, a failure, a lost connection, or closing the app, starting the same download again asks the server only for the rest. The progress bar starts where it left off, and a note under the download says how much was kept.

For a model made of several files, files that already finished stay, and the unfinished file continues from its saved bytes. This includes files inside folders of a repository. Resuming from Model files keeps the repository file you first chose, and an image part keeps the part you first chose.

Resume does not continue a download you cancelled or deleted. If the server cannot send the rest of a file, or the saved part does not match the size now expected, that one file starts again from the beginning and the note names the file and the reason.

Leave an interrupted download in the list when you still want the file. Delete it, or cancel it and retry, when you want a fresh start.

## Model link {#model-link}

The Hugging Face address under a model file shows which repository that file came from. Press it to open that repository in [Model Search](storyloom://help/search/how-to-use).

Use it to read the model's card or download another file from the same repository. The back arrow returns to Model files.

## Download notice {#download-notice}

When a model download starts or resumes, a short notice at the bottom left of the window names the download and offers View download. This covers downloads from Models and Model files, image model parts, the local speech model, and the memory embedding model.

View download opens Model files inside the app, where the download shows its progress and controls. The notice itself does not show progress, and closing it or letting it go does not pause or stop the download.

The notice disappears after about 4 seconds, like other short notices. Press its Close icon to dismiss it sooner. Use View download when you want to watch the transfer right away, or open Model files later from Models while the download continues.
