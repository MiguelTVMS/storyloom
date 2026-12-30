import { fill } from "./i18n.js";
import { conversationSource, isExternalModel, formatLabel, formatSize, modelReadsImages, guardCapable, localModels, modelCleared, modelsForType, typeSelection } from "./model-view.js";

export const TIERS = ["recommended", "small", "extra_small"];
export const CONVERSATION_TIERS = ["comfortable", "balanced", "most"];

// Matches crates/storyloom-core/src/model_options.json.
export const MODEL_OPTIONS = {
  "models": [
    {
      "spec": {
        "id": "qwen2.5-7b-instruct-q4",
        "name": "Qwen2.5 7B Instruct Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/bartowski/Qwen2.5-7B-Instruct-GGUF/resolve/main/Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        "filename": "Qwen2.5-7B-Instruct-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 4683074240
      },
      "repo": "bartowski/Qwen2.5-7B-Instruct-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen2.5-1.5b-instruct-q4",
        "name": "Qwen2.5 1.5B Instruct Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/bartowski/Qwen2.5-1.5B-Instruct-GGUF/resolve/9eadc66189c7641e1ddd226b8267a9119b2ce2d4/Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
        "filename": "Qwen2.5-1.5B-Instruct-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 986048768
      },
      "repo": "bartowski/Qwen2.5-1.5B-Instruct-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen2.5-0.5b-instruct-q4",
        "name": "Qwen2.5 0.5B Instruct Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/bartowski/Qwen2.5-0.5B-Instruct-GGUF/resolve/41ba88dbac95fed2528c92514c131d73eb5a174b/Qwen2.5-0.5B-Instruct-Q4_K_M.gguf",
        "filename": "Qwen2.5-0.5B-Instruct-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 397808192
      },
      "repo": "bartowski/Qwen2.5-0.5B-Instruct-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-0.8b-q8",
        "name": "Qwen3.5 0.8B Q8_0",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/6ab461498e2023f6e3c1baea90a8f0fe38ab64d0/Qwen3.5-0.8B-Q8_0.gguf",
        "filename": "Qwen3.5-0.8B-Q8_0.gguf",
        "files": [],
        "size_bytes": 811843840
      },
      "repo": "unsloth/Qwen3.5-0.8B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-2b-q4",
        "name": "Qwen3.5 2B Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/f6d5376be1edb4d416d56da11e5397a961aca8ae/Qwen3.5-2B-Q4_K_M.gguf",
        "filename": "Qwen3.5-2B-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 1280835840
      },
      "repo": "unsloth/Qwen3.5-2B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-4b-q4",
        "name": "Qwen3.5 4B Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-4B-GGUF/resolve/e87f176479d0855a907a41277aca2f8ee7a09523/Qwen3.5-4B-Q4_K_M.gguf",
        "filename": "Qwen3.5-4B-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 2740937888
      },
      "repo": "unsloth/Qwen3.5-4B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-9b-q4",
        "name": "Qwen3.5 9B Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q4_K_M.gguf",
        "filename": "Qwen3.5-9B-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 5680522464
      },
      "repo": "unsloth/Qwen3.5-9B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-9b-q8",
        "name": "Qwen3.5 9B Q8_0",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-9B-GGUF/resolve/3885219b6810b007914f3a7950a8d1b469d598a5/Qwen3.5-9B-Q8_0.gguf",
        "filename": "Qwen3.5-9B-Q8_0.gguf",
        "files": [],
        "size_bytes": 9527502048
      },
      "repo": "unsloth/Qwen3.5-9B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-27b-q4",
        "name": "Qwen3.5 27B Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-27B-GGUF/resolve/3221f178a6b842d04f1fb42f1c413534adcc0a6a/Qwen3.5-27B-Q4_K_M.gguf",
        "filename": "Qwen3.5-27B-Q4_K_M.gguf",
        "files": [],
        "size_bytes": 16740812704
      },
      "repo": "unsloth/Qwen3.5-27B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen4-35b-a3b-q4",
        "name": "Qwen4 35B-A3B UD-Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/resolve/e1bd2361e113c6445bcacb4f1f9c8b99e46a2dda/UD-Q4_K_M",
        "filename": "qwen4-35b-a3b-q4",
        "files": [
          "Qwen4-35B-A3B-UD-Q4_K_M-00001-of-00002.gguf",
          "Qwen4-35B-A3B-UD-Q4_K_M-00002-of-00002.gguf"
        ],
        "size_bytes": 35184587040
      },
      "repo": "unsloth/Qwen4-35B-A3B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false,
      "disk_bytes": 11520258048
    },
    {
      "spec": {
        "id": "qwen4-35b-a3b-q8",
        "name": "Qwen4 35B-A3B Q8_0",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen4-35B-A3B-GGUF/resolve/e1bd2361e113c6445bcacb4f1f9c8b99e46a2dda/Q8_0",
        "filename": "qwen4-35b-a3b-q8",
        "files": [
          "Qwen4-35B-A3B-Q8_0-00001-of-00002.gguf",
          "Qwen4-35B-A3B-Q8_0-00002-of-00002.gguf"
        ],
        "size_bytes": 59993231392
      },
      "repo": "unsloth/Qwen4-35B-A3B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false,
      "disk_bytes": 21760487424
    },
    {
      "spec": {
        "id": "qwen3.5-122b-a10b-q4",
        "name": "Qwen3.5 122B-A10B Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-122B-A10B-GGUF/resolve/51eab4d59d53f573fb9206cb3ce613f1d0aa392b/Q4_K_M",
        "filename": "qwen3.5-122b-a10b-q4",
        "files": [
          "Qwen3.5-122B-A10B-Q4_K_M-00001-of-00003.gguf",
          "Qwen3.5-122B-A10B-Q4_K_M-00002-of-00003.gguf",
          "Qwen3.5-122B-A10B-Q4_K_M-00003-of-00003.gguf"
        ],
        "size_bytes": 76536964608
      },
      "repo": "unsloth/Qwen3.5-122B-A10B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-122b-a10b-q6",
        "name": "Qwen3.5 122B-A10B Q6_K",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-122B-A10B-GGUF/resolve/51eab4d59d53f573fb9206cb3ce613f1d0aa392b/Q6_K",
        "filename": "qwen3.5-122b-a10b-q6",
        "files": [
          "Qwen3.5-122B-A10B-Q6_K-00001-of-00004.gguf",
          "Qwen3.5-122B-A10B-Q6_K-00002-of-00004.gguf",
          "Qwen3.5-122B-A10B-Q6_K-00003-of-00004.gguf",
          "Qwen3.5-122B-A10B-Q6_K-00004-of-00004.gguf"
        ],
        "size_bytes": 101009782432
      },
      "repo": "unsloth/Qwen3.5-122B-A10B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-397b-a17b-q4",
        "name": "Qwen3.5 397B-A17B Q4_K_M",
        "format": "gguf",
        "url": "https://huggingface.co/unsloth/Qwen3.5-397B-A17B-GGUF/resolve/da33c16fa4440f831149fcf53b98a22bc07785e5/Q4_K_M",
        "filename": "qwen3.5-397b-a17b-q4",
        "files": [
          "Qwen3.5-397B-A17B-Q4_K_M-00001-of-00006.gguf",
          "Qwen3.5-397B-A17B-Q4_K_M-00002-of-00006.gguf",
          "Qwen3.5-397B-A17B-Q4_K_M-00003-of-00006.gguf",
          "Qwen3.5-397B-A17B-Q4_K_M-00004-of-00006.gguf",
          "Qwen3.5-397B-A17B-Q4_K_M-00005-of-00006.gguf",
          "Qwen3.5-397B-A17B-Q4_K_M-00006-of-00006.gguf"
        ],
        "size_bytes": 244093630912
      },
      "repo": "unsloth/Qwen3.5-397B-A17B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3-vl-4b-instruct-q4",
        "name": "Qwen3-VL 4B Instruct Q4_K_M",
        "format": "vision",
        "url": "https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF/resolve/1cd86afb9a95c410a6038ab3b40d8b578c892266",
        "filename": "qwen3-vl-4b-instruct-q4",
        "files": [
          "Qwen3VL-4B-Instruct-Q4_K_M.gguf",
          "mmproj-Qwen3VL-4B-Instruct-Q8_0.gguf"
        ],
        "size_bytes": 2951255968
      },
      "repo": "Qwen/Qwen3-VL-4B-Instruct-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3-vl-2b-instruct-q4",
        "name": "Qwen3-VL 2B Instruct Q4_K_M",
        "format": "vision",
        "url": "https://huggingface.co/Qwen/Qwen3-VL-2B-Instruct-GGUF/resolve/52d6c8ffea26cc873ac5ad116f8631268d7eb503",
        "filename": "qwen3-vl-2b-instruct-q4",
        "files": [
          "Qwen3VL-2B-Instruct-Q4_K_M.gguf",
          "mmproj-Qwen3VL-2B-Instruct-Q8_0.gguf"
        ],
        "size_bytes": 1552463168
      },
      "repo": "Qwen/Qwen3-VL-2B-Instruct-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "smolvlm-256m-instruct-q8",
        "name": "SmolVLM 256M Instruct Q8",
        "format": "vision",
        "url": "https://huggingface.co/ggml-org/SmolVLM-256M-Instruct-GGUF/resolve/main",
        "filename": "smolvlm-256m-instruct-q8",
        "files": [
          "SmolVLM-256M-Instruct-Q8_0.gguf",
          "mmproj-SmolVLM-256M-Instruct-Q8_0.gguf"
        ],
        "size_bytes": 278824384
      },
      "repo": "ggml-org/SmolVLM-256M-Instruct-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3.5-0.8b-vision-q4",
        "name": "Qwen3.5 0.8B Q4_K_M",
        "format": "vision",
        "url": "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/6ab461498e2023f6e3c1baea90a8f0fe38ab64d0",
        "filename": "qwen3.5-0.8b-vision-q4",
        "files": [
          "Qwen3.5-0.8B-Q4_K_M.gguf",
          "mmproj-F16.gguf"
        ],
        "size_bytes": 737504352
      },
      "repo": "unsloth/Qwen3.5-0.8B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "z-image-turbo-q4",
        "name": "Z-Image Turbo Q4_K",
        "format": "image",
        "url": "https://huggingface.co/leejet/Z-Image-Turbo-gguf/resolve/c61c0e422dc8b541b7548cf33a4ef8302b0f8085/z_image_turbo-Q4_K.gguf",
        "filename": "z_image_turbo-Q4_K.gguf",
        "files": [],
        "size_bytes": 3864250304
      },
      "repo": "leejet/Z-Image-Turbo-gguf",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "flux2-klein-4b-q4",
        "name": "FLUX.2 Klein 4B Q4_0",
        "format": "image",
        "url": "https://huggingface.co/leejet/FLUX.2-klein-4B-GGUF/resolve/3b1f5a9dc3abb32238b053aeb3d823c30afdacbd/flux-2-klein-4b-Q4_0.gguf",
        "filename": "flux-2-klein-4b-Q4_0.gguf",
        "files": [],
        "size_bytes": 2460378560
      },
      "repo": "leejet/FLUX.2-klein-4B-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "sd-turbo-q4",
        "name": "SD-Turbo Q4",
        "format": "image",
        "url": "https://huggingface.co/samoudi/sd-turbo-gguf/resolve/main/sd_turbo_q4_0.gguf",
        "filename": "sd_turbo_q4_0.gguf",
        "files": [],
        "size_bytes": 1847909248
      },
      "repo": "samoudi/sd-turbo-gguf",
      "license": "Stability AI Non-Commercial Research Community License",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "chatterbox-multilingual-q8",
        "name": "Chatterbox Multilingual V3 Q8_0",
        "format": "audio",
        "url": "https://huggingface.co/ggml-org/chatterbox-GGUF/resolve/a5c19d4a1377a265a3488d13d9ef53314cc06e81",
        "filename": "chatterbox-multilingual-q8",
        "files": [
          "chatterbox-Q8_0.gguf",
          "mmproj-chatterbox-F16.gguf"
        ],
        "size_bytes": 1153705760
      },
      "repo": "ggml-org/chatterbox-GGUF",
      "license": "MIT",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "chatterbox-turbo-q8",
        "name": "Chatterbox Turbo Q8_0",
        "format": "audio",
        "url": "https://huggingface.co/ggml-org/chatterbox-turbo-GGUF/resolve/66f0393558d0ac1e0337e23a4d15f26e8eca0e12",
        "filename": "chatterbox-turbo-q8",
        "files": [
          "chatterbox-turbo-Q8_0.gguf",
          "mmproj-chatterbox-turbo-F16.gguf"
        ],
        "size_bytes": 1037163104
      },
      "repo": "ggml-org/chatterbox-turbo-GGUF",
      "license": "MIT",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "tiny-voca-f32",
        "name": "tiny-voca F32",
        "format": "audio",
        "url": "https://huggingface.co/ggml-org/tiny-voca-GGUF/resolve/cd50a37f77b8b75923624e1d70f9ea202fe4e969",
        "filename": "tiny-voca-f32",
        "files": [
          "tiny-voca-F32.gguf",
          "mmproj-tiny-voca-F32.gguf"
        ],
        "size_bytes": 25811168
      },
      "repo": "ggml-org/tiny-voca-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "qwen3-tts-0.6b-base-q4",
        "name": "Qwen3-TTS 0.6B Base Q4_K_M",
        "format": "audio",
        "url": "https://huggingface.co/mradermacher/Qwen3-TTS-12Hz-0.6B-Base-GGUF/resolve/0762b31e9cd99274d49dca4e895bd81863134f08",
        "filename": "qwen3-tts-0.6b-base-q4",
        "files": [
          "Qwen3-TTS-12Hz-0.6B-Base.Q4_K_M.gguf",
          "Qwen3-TTS-12Hz-0.6B-Base.mmproj-Q8_0.gguf"
        ],
        "size_bytes": 762152800
      },
      "repo": "mradermacher/Qwen3-TTS-12Hz-0.6B-Base-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "phonon-40m-pt-q8",
        "name": "Phonon 40M PT Q8_0",
        "format": "audio",
        "url": "https://huggingface.co/prithivMLmods/gradium-phonon-gguf/resolve/b632a9047757850b4cc944a1e90439f19aabffd5/phonon-40m-pt",
        "filename": "phonon-40m-pt-q8",
        "files": [
          "phonon-40m-pt.Q8_0.gguf",
          "phonon-40m-pt.mmproj-f16.gguf"
        ],
        "size_bytes": 72406176
      },
      "repo": "prithivMLmods/gradium-phonon-gguf",
      "license": "CC BY-NC 4.0",
      "license_url": null,
      "terms_required": false
    },
    {
      "spec": {
        "id": "hf:embed:intfloat/multilingual-e5-small",
        "name": "multilingual-e5-small",
        "format": "embedding",
        "url": "https://huggingface.co/intfloat/multilingual-e5-small/resolve/main",
        "filename": "intfloat--multilingual-e5-small",
        "files": [
          "config.json",
          "onnx/model.onnx",
          "sentencepiece.bpe.model",
          "special_tokens_map.json",
          "tokenizer.json",
          "tokenizer_config.json"
        ],
        "size_bytes": 492421556
      },
      "repo": "intfloat/multilingual-e5-small",
      "license": "MIT",
      "license_url": null,
      "terms_required": false,
      "settings": {
        "embedding_query_prefix": "query: ",
        "embedding_passage_prefix": "passage: ",
        "embedding_max_length": 512,
        "embedding_pooling": "mean"
      }
    },
    {
      "spec": {
        "id": "bge-small-en-v1.5-f16",
        "name": "bge-small-en-v1.5 F16",
        "format": "gguf",
        "url": "https://huggingface.co/CompendiumLabs/bge-small-en-v1.5-gguf/resolve/d32f8c040ea3b516330eeb75b72bcc2d3a780ab7/bge-small-en-v1.5-f16.gguf",
        "filename": "bge-small-en-v1.5-f16.gguf",
        "files": [],
        "size_bytes": 67308128
      },
      "repo": "CompendiumLabs/bge-small-en-v1.5-gguf",
      "license": "MIT",
      "license_url": null,
      "terms_required": false,
      "settings": {
        "embedding_query_prefix": "Represent this sentence for searching relevant passages: ",
        "embedding_passage_prefix": "",
        "embedding_max_length": 512,
        "embedding_pooling": "cls"
      }
    },
    {
      "spec": {
        "id": "all-minilm-l6-v2-q8",
        "name": "all-MiniLM-L6-v2 Q8_0",
        "format": "gguf",
        "url": "https://huggingface.co/second-state/All-MiniLM-L6-v2-Embedding-GGUF/resolve/544f204f2eaa2d71361ffc74d6df7170285b286a/all-MiniLM-L6-v2-Q8_0.gguf",
        "filename": "all-MiniLM-L6-v2-Q8_0.gguf",
        "files": [],
        "size_bytes": 25008064
      },
      "repo": "second-state/All-MiniLM-L6-v2-Embedding-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false,
      "settings": {
        "embedding_query_prefix": "",
        "embedding_passage_prefix": "",
        "embedding_max_length": 256,
        "embedding_pooling": "mean"
      }
    },
    {
      "spec": {
        "id": "granite-embedding-97m-multilingual-r2",
        "name": "granite-embedding-97m-multilingual-r2 BF16",
        "format": "gguf",
        "url": "https://huggingface.co/mykor/granite-embedding-97m-multilingual-r2-GGUF/resolve/45ce642d3fab2033d167ec09641a159010f7d9d9/granite-embedding-97M-multilingual-r2-BF16.gguf",
        "filename": "granite-embedding-97M-multilingual-r2-BF16.gguf",
        "files": [],
        "size_bytes": 206403168
      },
      "repo": "mykor/granite-embedding-97m-multilingual-r2-GGUF",
      "license": "Apache-2.0",
      "license_url": null,
      "terms_required": false,
      "settings": {
        "embedding_query_prefix": "",
        "embedding_passage_prefix": "",
        "embedding_max_length": 512,
        "embedding_pooling": "cls"
      }
    },
    {
      "spec": {
        "id": "multilingual-e5-small-q8",
        "name": "multilingual-e5-small Q8_0",
        "format": "gguf",
        "url": "https://huggingface.co/TwinSunsLLC/multilingual-e5-small-gguf/resolve/b6cac9615d4ecce28d7f22539b7322d695fc2886/multilingual-e5-small-q8_0.gguf",
        "filename": "multilingual-e5-small-q8_0.gguf",
        "files": [],
        "size_bytes": 132439008
      },
      "repo": "TwinSunsLLC/multilingual-e5-small-gguf",
      "license": "MIT",
      "license_url": null,
      "terms_required": false,
      "settings": {
        "embedding_query_prefix": "query: ",
        "embedding_passage_prefix": "passage: ",
        "embedding_max_length": 512,
        "embedding_pooling": "mean"
      }
    },
    {
      "spec": {
        "id": "hf:gguf:QuantFactory/Llama-Guard-3-1B-GGUF:Llama-Guard-3-1B.Q8_0.gguf",
        "name": "Llama Guard 3 1B (Q8_0)",
        "format": "gguf",
        "url": "https://huggingface.co/QuantFactory/Llama-Guard-3-1B-GGUF/resolve/main/Llama-Guard-3-1B.Q8_0.gguf",
        "filename": "QuantFactory--Llama-Guard-3-1B-GGUF-Llama-Guard-3-1B.Q8_0.gguf",
        "files": [],
        "size_bytes": 1600166400
      },
      "repo": "QuantFactory/Llama-Guard-3-1B-GGUF",
      "license": "Llama 3.2 Community License",
      "license_url": "https://dev.meta.ai/llama/llama3_2/license",
      "terms_required": true,
      "settings": {
        "guard_temperature": 0.0,
        "guard_max_tokens": 20,
        "guard_context_length": 4096
      }
    },
    {
      "spec": {
        "id": "llama-guard-3-1b-q4",
        "name": "Llama Guard 3 1B (Q4_K_M)",
        "format": "gguf",
        "url": "https://huggingface.co/QuantFactory/Llama-Guard-3-1B-GGUF/resolve/7e32a26b3d189c7dd17a733704f78910ab1709de/Llama-Guard-3-1B.Q4_K_M.gguf",
        "filename": "Llama-Guard-3-1B.Q4_K_M.gguf",
        "files": [],
        "size_bytes": 955443712
      },
      "repo": "QuantFactory/Llama-Guard-3-1B-GGUF",
      "license": "Llama 3.2 Community License",
      "license_url": "https://dev.meta.ai/llama/llama3_2/license",
      "terms_required": true,
      "settings": {
        "guard_temperature": 0.0,
        "guard_max_tokens": 20,
        "guard_context_length": 4096
      }
    }
  ],
  "languages": {
    "en-US": {
      "conversation": [
        "qwen2.5-0.5b-instruct-q4",
        "qwen3.5-0.8b-q8",
        "qwen3.5-2b-q4",
        "qwen3.5-4b-q4",
        "qwen3.5-9b-q4",
        "qwen3.5-9b-q8",
        "qwen3.5-27b-q4",
        "qwen4-35b-a3b-q4",
        "qwen4-35b-a3b-q8",
        "qwen3.5-122b-a10b-q4",
        "qwen3.5-122b-a10b-q6",
        "qwen3.5-397b-a17b-q4"
      ],
      "image_recognition": [
        "qwen3-vl-4b-instruct-q4",
        "qwen3-vl-2b-instruct-q4",
        "smolvlm-256m-instruct-q8"
      ],
      "image_generation": [
        "z-image-turbo-q4",
        "flux2-klein-4b-q4",
        "sd-turbo-q4"
      ],
      "audio": [
        "chatterbox-multilingual-q8",
        "chatterbox-turbo-q8",
        "tiny-voca-f32"
      ],
      "embedding": [
        "hf:embed:intfloat/multilingual-e5-small",
        "bge-small-en-v1.5-f16",
        "all-minilm-l6-v2-q8"
      ],
      "guard": [
        "hf:gguf:QuantFactory/Llama-Guard-3-1B-GGUF:Llama-Guard-3-1B.Q8_0.gguf",
        "llama-guard-3-1b-q4"
      ]
    },
    "pt-BR": {
      "conversation": [
        "qwen2.5-0.5b-instruct-q4",
        "qwen3.5-0.8b-q8",
        "qwen3.5-2b-q4",
        "qwen3.5-4b-q4",
        "qwen3.5-9b-q4",
        "qwen3.5-9b-q8",
        "qwen3.5-27b-q4",
        "qwen4-35b-a3b-q4",
        "qwen4-35b-a3b-q8",
        "qwen3.5-122b-a10b-q4",
        "qwen3.5-122b-a10b-q6",
        "qwen3.5-397b-a17b-q4"
      ],
      "image_recognition": [
        "qwen3-vl-4b-instruct-q4",
        "qwen3-vl-2b-instruct-q4",
        "qwen3.5-0.8b-vision-q4"
      ],
      "image_generation": [
        "z-image-turbo-q4",
        "flux2-klein-4b-q4",
        "sd-turbo-q4"
      ],
      "audio": [
        "chatterbox-multilingual-q8",
        "qwen3-tts-0.6b-base-q4",
        "phonon-40m-pt-q8"
      ],
      "embedding": [
        "hf:embed:intfloat/multilingual-e5-small",
        "granite-embedding-97m-multilingual-r2",
        "multilingual-e5-small-q8"
      ],
      "guard": [
        "hf:gguf:QuantFactory/Llama-Guard-3-1B-GGUF:Llama-Guard-3-1B.Q8_0.gguf",
        "llama-guard-3-1b-q4"
      ]
    }
  }
};

const BY_ID = new Map(MODEL_OPTIONS.models.map((item) => [item.spec.id, item]));

export function optionModel(id) {
  return BY_ID.get(id) || null;
}

// Hugging Face downloads are tracked under their repository.
export function downloadJobId(id) {
  const item = BY_ID.get(id);
  return item && id.startsWith("hf:") ? `hf:${item.repo}` : id;
}

export function optionLanguage(locale) {
  return Object.hasOwn(MODEL_OPTIONS.languages, locale) ? locale : "en-US";
}

const GIB = 1024 ** 3;

// Mirrors crates/storyloom-core/src/conversation_picks.rs for the preview and before the core reports.
export function sizeConversationPicks(machine, locale = "en-US") {
  const needed = (item) => {
    const weights = item.spec.size_bytes - (item.disk_bytes || 0);
    return weights + Math.min(GIB / 2, Math.floor(machine.ram_bytes / 16)) + Math.floor(weights / 20) * 3;
  };
  const sorted = MODEL_OPTIONS.languages[optionLanguage(locale)].conversation
    .map((id) => ({ id, memory: needed(BY_ID.get(id)) }))
    .sort((a, b) => a.memory - b.memory);
  const chosen = [];
  let ceiling = sorted.length;
  for (let tier = 2; tier >= 0; tier -= 1) {
    const limit = Math.floor(machine.budget_bytes / 100) * [30, 60, 90][tier];
    chosen[tier] = Math.max(tier, sorted.slice(0, ceiling).findLastIndex((item) => item.memory <= limit));
    ceiling = chosen[tier];
  }
  return { machine, picks: CONVERSATION_TIERS.map((tier, index) => ({ tier, model_id: sorted[chosen[index]].id, memory_bytes: sorted[chosen[index]].memory })) };
}

const FALLBACK_PICKS = sizeConversationPicks({ ram_bytes: 8 * GIB, gpu: null, gpu_bytes: null, budget_bytes: Math.floor(8 * GIB / 100) * 85 });
let currentPicks = FALLBACK_PICKS;

// Takes the conversation picks the core sized for this computer.
export function useConversationPicks(report) {
  const usable = report?.picks?.length === CONVERSATION_TIERS.length && report.picks.every((pick) => BY_ID.has(pick.model_id));
  currentPicks = usable ? report : FALLBACK_PICKS;
}

export function conversationPicks() {
  return currentPicks;
}

// The models offered for one type in one language. Conversation picks fit this computer.
export function modelOptionsFor(type, locale) {
  if (type === "conversation") {
    return currentPicks.picks.map((pick) => ({ ...BY_ID.get(pick.model_id), type, tier: pick.tier, memory_bytes: pick.memory_bytes }));
  }
  return (MODEL_OPTIONS.languages[optionLanguage(locale)][type] || []).map((id, index) => ({ ...BY_ID.get(id), type, tier: TIERS[index] }));
}

export function tierLabel(tier, copy) {
  return {
    recommended: copy.tierRecommended, small: copy.tierSmall, extra_small: copy.tierExtraSmall,
    comfortable: copy.tierComfortable, balanced: copy.tierBalanced, most: copy.tierMost,
  }[tier] || "";
}

// The app's options for a type, followed by every other model of that type already installed.
export function optionChoices(models, type, locale) {
  const list = models || [];
  const offered = modelOptionsFor(type, locale)
    .map((item) => list.find((model) => model.spec.id === item.spec.id))
    .filter((model) => model && (model.supported !== false || model.installed));
  const kept = modelsForType(list, type).filter((model) => (model.installed || model.missing) && !offered.includes(model));
  return [...offered, ...kept];
}

export function guardOptionChoices(models, settings, locale) {
  const named = optionChoices(models, "guard", locale);
  const chosen = typeSelection(settings, "guard").modelId;
  const others = (models || []).filter((model) => guardCapable(model) && (model.installed || model.spec.id === chosen) && !named.includes(model));
  return { named, others };
}

export function optionLabel(model, type, locale, copy) {
  const item = modelOptionsFor(type, locale).find((entry) => entry.spec.id === model.spec.id);
  if (!item && isExternalModel(model.spec.id)) return model.spec.name;
  if (!item) return `${model.spec.name} (${formatLabel(model.spec.format, copy)})`;
  return fill(copy.modelOptionLabel, { tier: tierLabel(item.tier, copy), model: model.spec.name, size: formatSize(item.spec.size_bytes, locale) });
}

// The app's options for a type, downloaded or not, then the other installed models of that type.
export function offeredChoices(models, locale, copy, type = "conversation") {
  const offered = modelOptionsFor(type, locale);
  return optionChoices(models, type, locale)
    .filter((model) => conversationSource(model.spec.id) === "local")
    .map((model) => {
      const item = offered.find((entry) => entry.spec.id === model.spec.id);
      const choice = { id: model.spec.id, model: model.spec.id, name: model.spec.name, vision: modelReadsImages(model), context: null };
      if (!item) return choice;
      const detail = [tierLabel(item.tier, copy), formatSize(item.spec.size_bytes, locale), model.installed ? copy.installed : copy.notInstalled];
      if (type !== "conversation" && item.license) detail.push(item.license);
      return { ...choice, model: detail.join(" · ") };
    });
}

export function optionSettings(type, id) {
  const listed = Object.values(MODEL_OPTIONS.languages).some((types) => (types[type] || []).includes(id));
  return listed ? { ...(BY_ID.get(id).settings || {}) } : {};
}

// The model a type page opens on. A saved model that was never downloaded and is not offered gives way.
export function optionTypeModel(models, settings, type, locale) {
  if (modelCleared(settings, type)) return null;
  const chosen = typeSelection(settings, type).modelId;
  if (type === "guard") {
    const { named, others } = guardOptionChoices(models, settings, locale);
    if (chosen) return [...named, ...others].find((item) => item.spec.id === chosen) || null;
    return localModels(named).find((item) => item.installed) || null;
  }
  const choices = optionChoices(models, type, locale);
  const saved = choices.find((item) => item.spec.id === chosen);
  if (saved) return saved;
  const installed = localModels(choices).filter((item) => item.installed);
  if (type === "audio") {
    const real = installed.find((item) => item.spec.id === "kokoro-82m-4bit") || installed.find((item) => item.spec.id === "chatterbox-multilingual-q8");
    const mock = installed.find((item) => item.spec.id === "mock-audio");
    if (real || mock) return real || mock;
  }
  return installed[0] || choices.find((item) => item.installed) || choices[0] || null;
}

export function previewOptionModels(installed = []) {
  return MODEL_OPTIONS.models.map((item) => ({ spec: { ...item.spec }, installed: installed.includes(item.spec.id), supported: true }));
}

// Describes the chosen app option: its tier, license, and whether it still needs a download.
export function renderOptionNote(note, model, type, locale, copy) {
  const item = model && modelOptionsFor(type, locale).find((entry) => entry.spec.id === model.spec.id);
  note.hidden = !item;
  if (!item) return;
  const parts = [fill(copy.modelOptionNote, { tier: tierLabel(item.tier, copy), license: item.license })];
  if (!model.installed) parts.push(copy.modelOptionDownload);
  if (item.terms_required && item.tier !== "recommended") parts.push(fill(copy.metaTerms, { license: item.license }));
  note.querySelector("[data-option]").textContent = parts.join(" ");
  const link = note.querySelector("a");
  link.hidden = !item.license_url || item.tier === "recommended";
  if (!link.hidden) {
    link.href = item.license_url;
    link.textContent = copy.readLicense;
  }
}
