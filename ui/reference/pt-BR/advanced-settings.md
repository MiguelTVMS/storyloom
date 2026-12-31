# Configurações avançadas

As configurações avançadas são os valores JSON salvos para este aplicativo. Os valores padrão já foram bem escolhidos. Altere um valor só quando precisar de um resultado específico.

A ação de formatar organiza um JSON válido em linhas legíveis. Não é possível salvar quando o texto não é um JSON válido, quando o JSON não é um objeto ou quando um valor conhecido tem o tipo errado. Valores podem ser omitidos. Um valor omitido mantém o padrão do aplicativo quando as configurações são carregadas.

## Valores

| Chave | Tipo | Padrão | O que faz |
| --- | --- | --- | --- |
| `device` | string | `auto` | Escolhe onde os modelos locais rodam. `auto` usa o padrão da máquina. `cpu` força o processador. `gpu` força o dispositivo gráfico. |
| `temperature` | number | `0.7` | Controla quanto as respostas do modelo variam. Valores menores ficam mais perto da redação mais provável. Valores maiores se afastam mais. |
| `top_p` | number | `0.9` | Limita a amostragem ao menor conjunto de tokens prováveis cujas probabilidades somam este valor. |
| `max_tokens` | integer | `64` | Limita quantos tokens uma resposta pode gerar. `0` deixa o aplicativo escolher um limite com base nesta máquina e no modelo selecionado. |
| `context_length` | integer | `2048` | Define quantos tokens de prompt e de resposta o modelo ativo pode usar. `0` deixa o aplicativo escolher um limite com base na memória disponível deste computador, no tamanho do modelo selecionado e nos outros modelos carregados. Um modelo nunca usa mais do que o seu limite de contexto. |
| `image_steps` | integer | `4` | Define quantas etapas a geração local de imagens executa. |
| `image_cfg` | number | `1` | Define com que intensidade a geração de imagens segue o prompt. |
| `image_width` | integer | `512` | Define a largura da imagem gerada, em pixels. |
| `image_height` | integer | `512` | Define a altura da imagem gerada, em pixels. |
| `image_seed` | integer | `42` | Define a semente aleatória da imagem. A mesma semente e o mesmo prompt reproduzem a mesma imagem quando o modelo permite. Imagens feitas a partir de fotos de referência usam uma semente derivada deste valor e do prompt. |
| `audio_voice` | string | `af_heart` | Escolhe a voz de fala local. O aplicativo escolhe uma voz compatível quando esta não combina com o modelo ou o idioma. |
| `audio_speed` | number | `1` | Define a velocidade da fala. `1` é o ritmo normal. |
| `theme` | string | `system` | Define a aparência. `system` segue o sistema operacional. `ocean` é o tema escuro. `porcelain` é o tema claro. |
| `language` | string | `system` | Define o idioma da interface. `system` segue o sistema operacional. `en-US` é inglês. `pt-BR` é português. `en` e `pt` são salvos como `en-US` e `pt-BR`. |
| `last_chat_id` | string ou null | `null` | Lembra o último chat aberto. `null` significa que nenhum chat está lembrado. |
| `window_width` | integer | `1280` | Lembra a largura da janela, em pixels. Na primeira abertura, o aplicativo define uma largura adequada à sua tela e à escala de exibição. Deve ser pelo menos 640. A janela grava este valor. Salvar outras configurações não o altera. |
| `window_height` | integer | `800` | Lembra a altura da janela, em pixels. Na primeira abertura, o aplicativo define uma altura adequada à sua tela e à escala de exibição. Deve ser pelo menos 480. A janela grava este valor. Salvar outras configurações não o altera. |
| `window_x` | integer ou null | `null` | Lembra a posição horizontal da janela. `null` centraliza a janela na primeira abertura e, nos demais casos, deixa a posição a cargo do sistema. |
| `window_y` | integer ou null | `null` | Lembra a posição vertical da janela. `null` centraliza a janela na primeira abertura e, nos demais casos, deixa a posição a cargo do sistema. |
| `window_maximized` | boolean | `false` | Lembra se a janela estava maximizada. |
| `disclaimer_ack` | boolean | `false` | Registra se o aviso sobre provedores remotos foi confirmado. |
| `use_mock` | boolean | `false` | Usa os modelos simulados embutidos quando não há modelos locais reais disponíveis. |
| `conversation_style` | string | `long` | Define o estilo de conversa padrão do aplicativo. `short` envia mensagens curtas e pode enviar várias seguidas. `long` escreve respostas de cena mais longas. Uma persona ou um chat pode substituir este valor. |
| `scene_descriptions` | boolean | `true` | Define o padrão do aplicativo para descrições de cena escritas entre asteriscos. Uma persona ou um chat pode substituir este valor. |
| `media_frequency` | string | `sometimes` | Define o padrão do aplicativo para imagens que o modelo envia por conta própria. Os valores permitidos são `off`, `sometimes`, `most` e `always`. Um pedido do usuário ou o botão de imagem não é limitado por este valor. Uma persona ou um chat pode substituir este valor. |
| `video_requires_accepted_image` | boolean | `true` | Mantém a regra de que um vídeo só pode ser feito a partir de uma imagem que o usuário já aceitou. Esta versão não gera vídeo. |
| `adapt` | boolean | `true` | Quando verdadeiro, os padrões armazenados `64` e `2048` ainda se adaptam a esta máquina e ao modelo selecionado. Use falso para manter esses valores armazenados. |
| `art_style` | string | `photorealistic` | Define o estilo de arte padrão das imagens do aplicativo. As imagens do chat e da galeria usam este estilo, a menos que a persona defina o próprio estilo de arte. |
| `image_prompts` | object | modelos de prompt de imagem padrão | Guarda o texto que o aplicativo acrescenta aos pedidos de imagem. Veja [Modelos de prompt de imagem](#modelos-de-prompt-de-imagem). |
| `top_k` | integer | `40` | Limita a amostragem aos top-k tokens mais prováveis. |
| `memory_limit_gb` | integer | `0` | Recusa carregar um modelo maior que esta quantidade de GB. `0` deixa o limite desligado. |
| `speculative_decoding` | boolean | `false` | Liga a decodificação especulativa. Um modelo de rascunho é necessário. |
| `speculative_draft_model` | string | vazio | Indica o modelo de rascunho usado quando a decodificação especulativa está ligada. |
| `autofit_min_context` | integer | `2048` | Mantém o tamanho de contexto do AutoFit pelo menos neste valor, até o limite de contexto do modelo. |
| `omlx_prompt_cache_gib` | integer | `0` | Espaço em disco, em GB, para o cache de prompt do oMLX. `0` deixa o cache desligado. |
| `guardrails` | string | `balanced` | Limites de carregamento do modelo. Os valores permitidos são `off`, `relaxed`, `balanced`, `strict` e `custom`. |
| `guardrail_memory_gb` | integer | `0` | Limite de memória personalizado, em GB, quando os limites de carregamento estão em `custom`. |
| `runtime_gguf` | string | `llama.cpp` | Runtime usado para modelos GGUF. |
| `runtime_mlx` | string | `mlx` | Runtime usado para modelos MLX. |
| `runtime_image` | string | `stable-diffusion.cpp` | Runtime usado para modelos de imagem. Modelos mflux sempre usam `mflux`. |
| `runtime_audio` | string | `kokoro` | Runtime usado para modelos de áudio. `kokoro` é o MLX-Audio. Modelos de áudio GGUF sempre usam `llama.cpp`. |
| `runtime_vision` | string | `llama.cpp` | Runtime usado para modelos de visão. |
| `chat_rail` | integer | `280` | Largura salva da lista de chats. |
| `chat_panel` | integer | `300` | Largura salva do painel do personagem. |
| `profile_rail` | integer | `280` | Largura salva da lista de perfis. |
| `profile_panel` | integer | `300` | Largura salva do resumo do perfil. |
| `model_rail` | integer | `280` | Largura salva da lista de modelos. |
| `model_panel` | integer | `300` | Largura salva do painel de ajuda da página em Modelos. |
| `settings_rail` | integer | `280` | Largura salva da lista de configurações. |
| `settings_panel` | integer | `320` | Largura salva do painel de ajuda da página em Configurações. |
| `search_results` | integer | `420` | Largura salva dos resultados da Busca de modelos. |
| `help_nav` | integer | `260` | Largura salva da lista de tópicos da Ajuda. |
| `memory_rail` | integer | `280` | Largura salva da lista de bancos de memória. |
| `memory_instructions` | string | instruções de memória padrão | Instruções que o modelo segue ao gravar e limpar a memória. Não podem ficar em branco. |
| `web_search_enabled` | boolean | `true` | Chave principal da busca na web. `false` desliga todos os provedores. |
| `duckduckgo_search_enabled` | boolean | `true` | Usa o DuckDuckGo na busca na web. |
| `brave_search_enabled` | boolean | `false` | Usa o Brave Search na busca na web. Fica desligado até ser ligado, mesmo com uma chave salva. |
| `brave_api_key` | string | `""` | Chave do Brave Search que o assistente de Configuração usa quando `brave_search_enabled` é `true`. |
| `helper_debug` | boolean | `false` | Mostra a persona, o chat e a memória ocultos do assistente de Configuração na área Avançado, para depuração. |
| `logging_enabled` | boolean | `true` | Grava diagnósticos locais do aplicativo. Use `false` para interromper a gravação de novos registros. |
| `log_level` | string | `"info"` | Define o nível de detalhe dos logs. Use `error`, `warn`, `info`, `debug` ou `trace`. Cada nível inclui os anteriores. |
| `log_disable_privacy` | boolean | `false` | Inclui conteúdo privado nos logs, como prompts, respostas, transcrições, texto das memórias, consultas, caminhos de arquivos e erros detalhados. |
| `log_max_mib` | integer | `16` | Limita o tamanho total dos dois arquivos de log em MiB. Use um número inteiro de 2 a 1024. O arquivo ativo é rotacionado quando o próximo registro ultrapassaria metade desse valor. |
| `speech_engine` | string | `"auto"` | Mecanismo de fala para texto: `auto` usa o sistema operacional e recorre ao modelo local se for preciso, `os` usa só o sistema operacional, `local` usa só o modelo local. |
| `speech_language` | string | `"auto"` | Idioma da fala para texto e do texto para fala: `auto` segue o idioma do aplicativo, `en-US` usa inglês, `pt-BR` usa português do Brasil. |
| `conversation_chosen` | boolean | `false` | Verdadeiro depois que um modelo de Conversa foi escolhido. Enquanto for falso, a configuração de Conversa começa na etapa de origem do modelo. |
| `audio_model_id` | string | `""` | Modelo de áudio escolhido em Modelos, Áudio. Vazio usa o modelo Kokoro ou Chatterbox baixado, ou o modelo de áudio simulado enquanto os modelos simulados estiverem ligados, a menos que Áudio esteja em `cleared_model_types`. |
| `cleared_model_types` | lista de strings | `[]` | Tipos de modelo definidos como Nenhum nas páginas de modelo, como `audio`. Um tipo listado não usa nenhum modelo até que um seja escolhido para ele. |
| `safety_notice_ack` | boolean | `false` | Registra se o aviso de segurança da primeira abertura foi confirmado. `false` mostra o aviso. |
| `gpu_id` | string | `""` | GPU usada em um computador com mais de uma GPU. Vazio usa a GPU preferida. |
| `embedding_query_prefix` | string | `"query: "` | Texto adicionado antes de uma busca por embeddings. Até 200 caracteres. |
| `embedding_passage_prefix` | string | `"passage: "` | Texto adicionado antes do texto armazenado como embedding. Até 200 caracteres. |
| `embedding_max_length` | integer | `512` | Tokens que um modelo de embeddings ONNX lê, de 16 a 8192. |
| `embedding_pooling` | string | `"mean"` | Como a saída do embedding vira um único vetor: `mean`, `cls` ou `last`. |
| `guard_model_id` | string | `""` | Modelo de proteção de conteúdo que verifica os pedidos de imagem. Vazio usa o primeiro modelo de proteção instalado, a menos que a Proteção de conteúdo esteja em `cleared_model_types`. |
| `block_minor_profiles` | boolean | `true` | Bloqueia perfis de menores de 18 anos na criação de personagens e nos chats. Desativar exige confirmação no aplicativo. |
| `block_minor_images` | boolean | `true` | Bloqueia imagens de menores. Desativar exige confirmação no aplicativo. Representações sexuais ou íntimas continuam proibidas. |
| `block_uncertain` | boolean | `true` | Bloqueia a dúvida explícita da proteção de imagens opcional. Para desativar, confirme ao salvar no aplicativo. As regras internas continuam ativas. |
| `guard_temperature` | number | `0.0` | Temperatura de amostragem do modelo de proteção, de 0 a 2. |
| `guard_max_tokens` | integer | `20` | Máximo de tokens na resposta do modelo de proteção, de 1 a 1024. |
| `guard_context_length` | integer | `4096` | Tamanho de contexto do modelo de proteção, de 1024 a 32768. |

## Modelos de prompt de imagem

`image_prompts` guarda os modelos que o aplicativo usa para montar os prompts de imagem. Cada chave é um texto, e uma chave omitida mantém o padrão. Para restaurar um modelo, apague a chave dele e salve. Chaves desconhecidas são recusadas, e cada modelo pode ter até 4000 caracteres. Os marcadores entre chaves são preenchidos pelo aplicativo. A ferramenta `save_settings` do MCP local aceita um objeto `image_prompts` parcial e mantém os modelos não enviados.

| Chave | Padrão | O que faz |
| --- | --- | --- |
| `reference_scene` | Cena da mesma pessoa com imagens numeradas | Prompt para várias imagens de referência. Precisa de `{scene}`, a cena pedida. `{references}` lista todas as marcações de imagem, como `<image1>, <image2> and <image3>`. `{framing}`, `{face}` e `{look}` inserem os modelos abaixo. |
| `reference_scene_ideogram` | Cena da mesma pessoa para o Ideogram 4.6 | Prompt para várias imagens de referência no Ideogram 4.6, que não tem marcações de imagem numeradas. Precisa de `{scene}`. Também aceita `{framing}`, `{face}` e `{look}`. |
| `reference_scene_single` | Cena da mesma pessoa para uma imagem | Prompt para uma imagem de referência. Precisa de `{scene}`. Também aceita `{references}`, `{framing}`, `{face}` e `{look}`. |
| `reference_framing` | Afastar a câmera para mostrar o corpo da pessoa | Enquadramento da câmera em uma cena com referências. |
| `reference_close_framing` | `Recompose the camera view to match the scene.` | Enquadramento quando a cena pede um close, uma foto de rosto ou um retrato. |
| `reference_face` | `Keep the face clearly visible.` | Instrução sobre o rosto, omitida quando a cena é vista de costas. |
| `reference_photo_look` | `Realistic photograph with soft natural light and natural skin texture.` | `{look}` de uma cena fotorrealista com referências. |
| `art_style` | `Rendered as {style} artwork.` | Texto para um estilo de arte. Precisa de `{style}`. |
| `photo_style` | `Photorealistic photograph, natural skin, real fabric, camera photo.` | Linha de fotografia em uma imagem de perfil que tem fotos de referência. |
| `camera_style` | O texto de `photo_style` mais `DSLR, 35mm, unedited photo.` | Linha de fotografia em uma imagem de perfil sem fotos de referência. |
| `photo_negative` | `anime, illustration, cartoon, comic, drawing, painting` | Prompt negativo acrescentado às imagens de perfil fotorrealistas. |
| `appearance_start` | `Show the person as ` | Abre a lista de características de aparência de um perfil. |
| `description_start` | `The person in the picture is described this way. ` | Abre a descrição de um perfil da galeria quando o perfil não tem características de aparência. |
| `chat_scene_start` | `Full-body scene of {name}. ` | Abre uma imagem de cena de conversa. Precisa de `{name}` com texto antes e depois. |
| `chat_scene_framing` | Corpo inteiro, da cabeça aos sapatos | Fecha o momento da conversa dentro do prompt. |
| `chat_look` | `{name} has {look}.` | Acrescenta a uma cena de conversa a aparência lida no avatar. Precisa de `{look}` e aceita `{name}`. |
| `chat_negative` | `close-up, headshot, cropped portrait, face only, collage, split screen` | Prompt negativo das imagens de cena de conversa. |
| `chat_instructions` | Instruções padrão para o modelo de conversa | Diz ao modelo de conversa como escrever uma cena de conversa. Precisa de `{moment}` e aceita `{persona}`. |
| `fallback_figure` | `is visible full body` | Texto depois do nome do perfil quando o modelo de conversa não escreve uma cena utilizável. |
| `fallback_scenery` | `with the surrounding scenery` | Vem depois de `fallback_figure` quando a conversa ainda não tem um momento. |
| `traits` | objeto com textos das características | Um texto por característica de aparência, como `"age": "{value} years old"`. Cada um precisa de `{value}`. |

Com os modelos de referência padrão, todas as imagens são a mesma pessoa, e a cena tem exatamente uma pessoa, a menos que a descrição da cena peça mais. Cenas com referências retiram a linha de fotografia, a aparência escrita e a abertura de uma cena de conversa, que elas localizam por `photo_style`, `camera_style`, `appearance_start`, `description_start`, `chat_scene_start` e `chat_scene_framing`.

`reference_framing`, `reference_close_framing`, `reference_face`, `reference_photo_look`, `photo_style`, `camera_style`, `photo_negative` e `chat_negative` podem ficar vazios para omitir esse texto. `photo_style`, `camera_style`, `appearance_start`, `description_start`, `chat_scene_start`, `chat_scene_framing`, `chat_look` e cada característica precisam ocupar uma só linha.

As verificações de segurança rodam sobre o prompt final produzido por esses modelos. Quando um modelo editado é usado, o modelo de proteção de conteúdo também lê o prompt completo. Imagens geradas em outro computador da rede local usam os modelos deste computador.

## Regras de segurança de imagens

As regras de segurança de imagens são embutidas no aplicativo e não podem ser editadas nas configurações avançadas. `image_safety_enabled`, `image_safety_rules` e `reference_photo_rule` foram removidas. Valores que restaram em um `settings.json` antigo são ignorados. O modelo opcional de proteção de conteúdo continua sendo escolhido com `guard_model_id`.

## Exemplos

Alteração de temperatura válida:

```json
{
  "temperature": 0.4
}
```

Inválido, porque `max_tokens` precisa ser um inteiro:

```json
{
  "max_tokens": "many"
}
```

## Logs locais

O Storyloom grava diagnósticos do aplicativo desktop, da linha de comando, das ferramentas MCP e das tarefas em segundo plano na pasta `logs` do diretório de dados. Cada linha de `storyloom.jsonl` é um registro JSON. Com a privacidade ativada, os registros mostram as operações e seu estado sem gravar seu conteúdo.

`log_level` controla quais eventos são registrados. `error` registra falhas. `warn` acrescenta avisos, como quando o processamento volta para este computador. `info` inclui operações rotineiras, `debug` inclui etapas internas, como a preparação de dados para o modelo, e `trace` inclui verificações frequentes, como consultas sobre o progresso dos downloads. A configuração de privacidade vale para todos os níveis. Aumentar o nível mantém o conteúdo privado oculto enquanto a privacidade dos logs estiver ativada.

Edite as chaves de log no JSON avançado e salve. Use `log_disable_privacy` com o valor `true` para incluir conteúdo privado. Os arquivos são de texto simples e podem conter conversas inteiras e prompts completos. Trate-os como dados privados das suas histórias. Operações que contêm credenciais e dados brutos de mídia ficam fora da captura de conteúdo. Registros maiores que 1 MiB preservam os metadados de diagnóstico e omitem o conteúdo.

`log_max_mib` é dividido entre `storyloom.jsonl` e `storyloom.previous.jsonl`. A rotação substitui o arquivo anterior pelo ativo. Um limite menor passa a valer na próxima gravação. Reativar a privacidade ou parar a gravação afeta os novos registros. Os arquivos existentes permanecem no disco até a rotação ou a exclusão manual.
