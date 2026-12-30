# Modelos {#models}

## O que é {#what-it-is}

Modelos tem uma única lista à esquerda que mostra todas as partes juntas: Conversa, Reconhecimento de imagem, Geração de imagem, Áudio, Embeddings, Proteção de conteúdo, Provedores, Arquivos de modelo, Motores e Hardware. Todas ficam visíveis.

Abrir um tipo mostra as opções daquele tipo: um modelo e uma configuração. A configuração aparece com o nome padrão do tipo. As outras configurações continuam guardadas. Elas não são listadas aqui.

Uma configuração cujo arquivo foi excluído continua guardada e o tipo oferece Baixar.

## O que não é {#what-it-is-not}

A lista de Modelos não é uma linha para cada configuração. As configurações extras continuam nos dados guardados. A tela mostra uma configuração para o tipo aberto.

A lista de Modelos não é o catálogo de arquivos. Arquivos de modelo, mais abaixo na mesma lista, mostra arquivos em download, arquivos que já estão aqui e arquivos que uma configuração ainda precisa.

A lista de Modelos não é uma lista de todos os modelos da internet. Cada tipo oferece as [opções de modelo](storyloom://help/model-setups/model-options) do próprio aplicativo, além dos modelos que já estão neste computador. Para procurar outros, use o ícone de busca no topo da página daquele tipo.

Um arquivo de modelo não é uma configuração. Uma configuração é a forma como aquele tipo executa o modelo escolhido, com as próprias opções de execução.

O perfil de um personagem não escolhe o modelo. Os perfis herdam o modelo de Conversa escolhido aqui.

## Como usar {#how-to-use}

1. Escolha Modelos na barra da extrema esquerda.
2. Selecione um tipo. Escolha um provedor e depois uma das [opções de modelo](storyloom://help/model-setups/model-options) daquele tipo. A página mostra só os controles que esse tipo usa. Geração de imagem, Áudio e Embeddings listam os modelos abaixo de uma [caixa de busca](storyloom://help/model-setups/conversation-model). Escolha [Nenhum](storyloom://help/model-setups/no-model) em qualquer página para limpar o modelo dela. Conversa guia você por três passos, cada um abrindo depois do anterior: provedor, modelo e os detalhes de contexto, amostragem e memória que se aplicam. Ela também sugere [três modelos de conversa para este computador](storyloom://help/model-setups/conversation-picks). Reconhecimento de imagem mostra temperatura e máximo de tokens. Geração de imagem mostra passos, orientação, tamanho e semente. Defina o estilo de arte e o envio de mídia padrão em Configurações. Áudio mostra o idioma da fala, o modelo de fala para texto e os controles de voz e velocidade que o modelo usa. Embeddings mostra prefixo, comprimento e agrupamento e permite reconstruir o índice. Proteção de conteúdo mostra o modelo que verifica os pedidos de imagem. As duas páginas oferecem um [modelo recomendado](storyloom://help/model-setups/recommended-models). Uma interrogação ao lado de um controle da configuração abre a seção correspondente da Ajuda. O [painel de ajuda](storyloom://help/model-setups/setup-explanations) à direita explica como usar a página aberta e o controle em foco.
3. Se o modelo ainda não foi baixado, pressione Baixar no topo da página. Um [aviso de download](storyloom://help/downloads/download-notice) curto aparece, e o link Ver download abre a transferência em Arquivos de modelo.
4. Abra Provedores, Arquivos de modelo, Motores ou Hardware na mesma lista. Motores mostra o backend de cada runtime, como CUDA. Um runtime que este computador não pode usar continua na lista como não suportado, e Instalar fica indisponível. Baixar um modelo instala o runtime de que ele precisa, e usar um modelo sem o seu runtime também o instala. Runtimes escritos em Python recebem a própria cópia do Python dentro da pasta de dados do aplicativo.
5. Arraste o divisor para mudar a largura da lista de tipos. A última largura é salva.
6. Clique com o botão direito em um tipo de modelo, um arquivo de modelo, uma parte de modelo de imagem ou uma mídia gerada, ou pressione Shift+F10 ou a tecla Menu sobre ele, para chegar às ações que essa linha já tem.

Enquanto uma imagem está sendo gerada, o aviso de andamento no canto inferior esquerdo da janela mostra o estado da imagem e o ícone Parar geração da imagem. Quando a imagem fica pronta, esse aviso é substituído por um aviso curto Imagem gerada. O aviso de andamento não tem ícone Fechar. O aviso Imagem gerada pode ser fechado com o ícone Fechar. O mesmo visualizador de mídia abre mídias da conversa, da galeria e dos avatares dos perfis. Para uma imagem, use os ícones Aumentar zoom e Diminuir zoom, e role para ver outras partes da imagem ampliada. O ícone Ajustar imagem à janela restaura a imagem inteira. Para áudio ou vídeo, use os ícones Reproduzir e Pausar. Mova o controle deslizante ou use os ícones para retroceder ou avançar 5 segundos.

Os modelos dos computadores que você autorizou no provedor Rede local aparecem quando você escolhe Rede local em uma página de modelo, [agrupados sob cada computador](storyloom://help/model-setups/models-by-computer). Eles são executados nesse computador, então não podem ser baixados nem excluídos aqui.

## Partes do modelo de imagem {#image-parts}

Depois que um modelo de imagem é baixado, o aplicativo lê os arquivos e diz como esse modelo está organizado. Um modelo completo é um arquivo. Um modelo dividido precisa de um transformer, um codificador de texto separado e um VAE. Uma pasta de partes é lida do mesmo jeito. Um checkpoint que chegou sem essas peças está incompleto.

Se uma peça obrigatória estiver ausente, Geração de imagem diz qual peça falta. Arquivos de modelo lista essas partes abaixo do modelo de imagem. O aplicativo oferece um arquivo correspondente, com o tamanho. O download só começa depois que você confirma, e a transferência aparece em Arquivos de modelo. Pressione Ver download no aviso curto de download para ir até lá. A geração fica desligada até todas as peças obrigatórias estarem presentes. Este painel aparece só para modelos de imagem.

Cada parte tem uma lista de arquivos. Deixe em Automático para usar o arquivo que o aplicativo encontra e recomenda. Para trocar, escolha outra parte baixada compatível na lista, pressione o ícone de pasta para procurar qualquer arquivo GGUF ou safetensors neste computador, ou escolha Digitar o caminho de um arquivo e pressione o ícone de confirmação. O ícone de seta curva volta para Automático. Escolher um arquivo não copia nem move esse arquivo. Em Geração de imagem, pressione Salvar configuração abaixo das partes para manter as suas escolhas. Em Arquivos de modelo a mudança vale na hora. As escolhas pertencem a esse arquivo de modelo de imagem.

Uma parte mostra Ausente quando o arquivo escolhido não está mais lá, e Incompleto quando aponta para um download não terminado, como um arquivo que termina em .part. O aplicativo nunca usa um download não terminado. Escolha outro arquivo ou volte para Automático. Use a escolha automática, a menos que precise de outra quantização ou de um arquivo renomeado. Um arquivo que você procura no computador é usado como está, então confira se ele foi feito para a mesma família de modelo de imagem. Uma quantização maior dá mais qualidade e usa mais memória. O MCP local faz o mesmo com model_parts, use_image_part e a opção image_parts de save_setup.

As opções de codificador de texto se limitam aos arquivos que cabem na memória deste computador. A primeira opção tem a melhor qualidade que cabe ao lado do transformer. Um codificador maior e de qualidade mais alta pode vir depois dela quando este computador tem memória suficiente para executá-los um de cada vez.

O Qwen Image 2.1 e o Qwen Image Edit também listam um projetor de visão, o arquivo mmproj que permite ler fotos de referência. O Qwen Image 2.1 usa o projetor Qwen3-VL 8B e o Qwen Image Edit usa o projetor Qwen2.5-VL 7B. O projetor é opcional para imagens do Qwen Image 2.1 feitas só com texto e obrigatório para o Qwen Image Edit. Baixe o arquivo oferecido ou escolha um arquivo deste computador. O aplicativo também encontra um projetor correspondente já salvo em qualquer lugar da pasta de modelos. O projetor F16 tem a melhor qualidade, e o Q8_0 ocupa menos espaço.

O SD-Turbo continua sendo um arquivo completo. O Qwen Image 2.1 usa o transformer, um codificador de texto Qwen3-VL correspondente e o VAE do Qwen Image 2.1. Esse modelo usa os próprios passos, a orientação, o amostrador e o tamanho, e não os padrões do SD-Turbo. Com as configurações de imagem padrão, o Qwen Image 2.1 usa o amostrador Euler e orientação 6, ou 4,5 quando usa fotos de referência. O Qwen Image Edit usa o amostrador Euler, orientação 2,5 e deslocamento de fluxo 3. O Qwen-Image-Edit-2511 sem censura da ChrisColeTech inclui o Turbo e usa 4 passos, orientação 1, o amostrador Euler, o agendador simple e o tamanho 1024 × 1024. O aplicativo também reconhece transformers Ideogram 4 e 4.6, Qwen Image, Z-Image, FLUX.2, FLUX.2 klein e FLUX.3. O Ideogram 4.6 usa um codificador de texto Qwen3-VL 8B, o VAE do FLUX.2, 12 passos Euler, orientação 1 e o tamanho 1024 × 1024, ou 768 × 768 quando há pouca memória ou a imagem roda na CPU. Ele lê fotos de referência com essas mesmas partes e não precisa de projetor de visão. O Ideogram 4 também precisa do transformer incondicional na mesma pasta. Os passos, a orientação e o tamanho de imagem personalizados e salvos são mantidos. Em um Mac com Apple silicon, o FLUX.2 klein 4B para mflux é uma alternativa opcional ao stable-diffusion.cpp. A pasta dele traz todas as partes, e ele lê até quatro fotos de referência.

A interrogação na tela de Geração de imagem abre esta seção.

## Como escolher opções {#how-to-choose}

O tipo Embeddings usa multilingual-e5-small quando esse modelo está instalado. Se ele estiver ausente e o provedor Local estiver adicionado, uma ação de memória baixa o modelo depois de um aviso curto. Pressione Ver download nesse aviso para acompanhar a transferência em Arquivos de modelo. Você também pode baixá-lo, ou um modelo de embeddings menor, na página Embeddings.

Escolha um modelo cujo arquivo combine com o tipo. Um modelo de Conversa só de texto não lê uma foto. Nesse caso o modelo escolhido em Reconhecimento de imagem lê as imagens por ele. Um modelo de Conversa que lê imagens faz essa leitura e ainda responde a texto quando nenhuma foto está anexada. Reconhecimento de imagem usa o modelo selecionado na sua página para descrever avatares de perfil quando imagens são criadas. A página da configuração mostra só as opções que o tipo aberto e o arquivo escolhido usam. Depois que um modelo é baixado, o aplicativo verifica os arquivos para saber se ele lê imagens. Modelos MLX com pesos de visão usam o MLX-VLM. Modelos GGUF leem imagens quando o projetor de visão deles, um arquivo mmproj, está disponível. O aplicativo baixa esse projetor junto com um modelo de visão do Hugging Face.

Use Arquivos de modelo quando quiser ver os arquivos que já estão neste computador e reduzir a lista pelo que eles conseguem fazer.

Hardware mostra cada GPU detectada, com o nome e a memória quando o driver informa esses dados. A barra da extrema esquerda mostra o uso da GPU. Quando há mais de uma GPU suportada, a configuração de um tipo de modelo deixa escolher qual GPU essa configuração usa. Com uma GPU, essa escolha não aparece.

Quando um modelo local está carregado, um círculo acima dos ícones da máquina na barra da extrema esquerda se preenche com a memória que esses modelos usam. Passe o ponteiro sobre o círculo para ver essa memória e a RAM disponível.

Quando o aplicativo fecha, modelos carregados, bibliotecas e processos auxiliares param. Se o aplicativo travar, a próxima abertura para os processos que sobraram deste aplicativo.

O aplicativo fornece o software, não os modelos. Esse aviso, e o aviso sobre uso ilegal, estão na Ajuda, em Avisos legais. A tela de modelos não os mostra. As imagens geradas aqui passam pelas [proteções da geração de imagens](storyloom://help/disclaimers/image-safety).

## Provedores {#providers}

Provedores lista os lugares que podem rodar seus modelos. Uma instalação nova começa sem provedores. Adicione Local para rodar modelos neste computador, adicione Rede local para usar computadores da sua rede local ou adicione serviços online e ferramentas de linha de comando. Se você já tinha executores ou modelos locais, Local continua adicionado. Se você já usava o compartilhamento de modelos, Rede local continua adicionada.

Um provedor não é um modelo. É o serviço ou a ferramenta que roda modelos. Você entra em um provedor uma vez aqui, e toda página de modelo que o usa reutiliza esse acesso.

1. Abra Provedores na lista de Modelos.
2. Escolha Local, Rede local, um serviço ou uma ferramenta em Adicionar provedor e pressione o ícone de mais.
3. Para um serviço online, preencha o [método de acesso](storyloom://help/model-setups/sign-in-methods) e pressione Entrar.
4. Vá a um tipo de modelo e escolha esse provedor.

Adicionar Local começa a baixar os executores que este computador usa. Nada é baixado para Local antes de você adicioná-lo.

Selecione um provedor em Provedores cadastrados para mostrar as configurações dele logo abaixo. Um provedor fica sempre selecionado, então essas configurações continuam à vista. Tudo o que pertence ao provedor selecionado fica em grupos abaixo do nome dele: Configurações do provedor, Acesso para serviços online e ferramentas de linha de comando, e os grupos de Local ou Rede local.

Pressione o ícone de busca ao lado do nome de um provedor para procurar modelos só dele. Pressione o ícone de lixeira para removê-lo. Remover encerra o acesso e esquece os modelos que você escolheu dele. As escolhas de Geração de imagem, Áudio, Embeddings e Proteção de conteúdo dele voltam ao padrão. Local não pode ser removido. Remover Rede local desliga o compartilhamento de modelos e mantém os computadores que você autorizou.

O MCP local faz o mesmo com `list_providers`, `add_provider`, `configure_provider` e `remove_provider`.

### Configurações do provedor {#provider-settings}

O grupo Configurações do provedor, abaixo do nome do provedor selecionado, guarda estas configurações:

- **Usar este provedor** liga ou desliga o provedor. Desligado, ele fica fora das páginas de modelo e da busca, mas o acesso continua salvo.
- **Nome de exibição** dá ao provedor um nome seu. Deixe vazio para usar o nome normal.
- **Tipos de modelo** decide quais páginas de modelo oferecem o provedor. Só aparecem os tipos que esse provedor consegue executar.
- **Prompt de sistema do Venice** aparece para o Venice. Deixe desligado para enviar só as suas instruções.

Em Local, o grupo Seleção de runtime guarda as escolhas de [runtime](storyloom://help/settings/runtime) e o dispositivo, e o grupo Padrões do modelo local guarda memória, decodificação especulativa e os outros [padrões de modelos locais](storyloom://help/settings/local-defaults).

Rede local guarda os [controles de compartilhamento na rede local](storyloom://help/settings/local-network): compartilhamento, nome deste computador, atualizar, computadores encontrados, conectar por endereço, computadores autorizados e tarefas na rede. O nome e o endereço ficam em linhas de configuração. Pressione Enter em qualquer um dos campos para salvar o nome ou conectar.

Desligue um provedor que você quer pausar. Remova um que não usa mais. Cada configuração de provedor fica em uma linha com o nome à esquerda e o controle à direita.

### Tipos de modelo por provedor {#provider-types}

Cada provedor oferece os tipos de modelo que realmente consegue executar:

- **Local, OpenRouter, NanoGPT, Hugging Face e Compatível com OpenAI (personalizado):** Conversa, Reconhecimento de imagem, Geração de imagem, Áudio, Embeddings e Proteção de conteúdo.
- **OpenAI:** os seis tipos com uma chave de API. Um acesso pelo ChatGPT oferece só Conversa e Reconhecimento de imagem.
- **Rede local:** Conversa, Reconhecimento de imagem, Geração de imagem, Áudio e Embeddings. A Proteção de conteúdo roda só neste computador ou em um serviço online.
- **Venice:** Conversa, Reconhecimento de imagem, Geração de imagem, Áudio e Embeddings.
- **Groq:** Conversa, Reconhecimento de imagem, Áudio e Proteção de conteúdo.
- **Together:** Conversa, Reconhecimento de imagem e Áudio.
- **Claude Code, Codex e Grok Build:** Conversa e Reconhecimento de imagem.

Um servidor personalizado oferece todos os tipos, mas cada um só funciona se esse servidor o suportar. Desligue os tipos que você não quer que um provedor atenda.

### Provedor Rede local {#network-provider}

Rede local é o provedor dos computadores que você autoriza na sua rede local. Depois de adicionada, as páginas de modelo a oferecem para os tipos que ela atende.

Ela não é um serviço online. O compartilhamento funciona só na rede local, e adicionar o provedor não liga o compartilhamento.

1. Adicione Rede local em Adicionar provedor.
2. Selecione-a e ligue Compartilhar modelos na rede local.
3. Autorize outro computador com os [controles de compartilhamento](storyloom://help/settings/local-network).
4. Em uma página de modelo, escolha Rede local como provedor e selecione um modelo.

Adicione-a quando outro computador da sua rede deve rodar alguns dos seus modelos. Deixe-a de fora quando todos os modelos rodam aqui ou online. O MCP local a adiciona com `add_provider` e `network`.

## Arquivo de modelo {#model-file}

Abrir um arquivo em Arquivos de modelo mostra as informações dele. Esta página não é a configuração de um tipo de modelo. Mude como um tipo roda pela lista de Modelos.

Leia Informações para ver o que o arquivo é e o que ele consegue fazer. Para usar o arquivo, escolha-o na página do tipo de modelo dele.

## Executores {#runners}

Executores lista os programas que executam modelos neste computador. Um executor não é um modelo. Ele é o programa que carrega e executa arquivos de modelo.

Os executores são baixados quando você adiciona o provedor Local em [Provedores](storyloom://help/models/providers). Até lá, Instalar fica indisponível. Depois disso, pressione Instalar ao lado de um executor para adicioná-lo. Um executor que este computador não pode usar continua listado como não suportado. Baixar um modelo também instala o executor de que ele precisa, então raramente é preciso instalar um aqui. Usar modelos simulados adiciona modelos de exemplo que dão respostas, imagens e áudio de espaço reservado, para você experimentar o aplicativo sem baixar um modelo.

## Hardware {#hardware}

Hardware mostra o processador, a memória e as GPUs encontradas neste computador, e os formatos de modelo recomendados para ele. A visão em si é apenas de leitura e não tem configurações para mudar.

Confira antes de escolher um modelo grande. Escolha modelos que caibam na memória disponível e prefira os formatos recomendados.

Abaixo da visão, o cartão [modelos de conversa para este computador](storyloom://help/model-setups/conversation-picks) sugere três modelos de conversa que cabem nessa memória e nessa placa de vídeo. Pressione o ícone de confirmação para usar um deles e abrir Conversa, ou pressione o ícone de download para baixar o arquivo.
