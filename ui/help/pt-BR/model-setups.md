# Configurações de modelo {#model-setups}

## O que é {#what-it-is}

Uma configuração de modelo é um ajuste nomeado para executar um modelo. Cada tipo de modelo mostra só os controles que usa. Uma configuração de Conversa guarda o modelo escolhido, o contexto de trabalho, a amostragem, o prompt de compressão e as tarefas que a configuração pode atender: resumo, extração de memória e busca no histórico. Quando este computador tem mais de uma GPU suportada, a configuração também guarda qual GPU usar.

O aplicativo tem um prompt de compressão padrão. Uma configuração nova começa com esse prompt. Cada configuração pode alterá-lo. O prompt não pode ficar em branco.

A configuração de Conversa guia você por três passos: escolher o provedor, escolher o modelo e configurar os detalhes que se aplicam a ele. Cada passo seguinte só aparece depois que você conclui o anterior. A página mostra o limite de contexto do modelo lido do arquivo escolhido ou informado pelo provedor. Ela recomenda um contexto de trabalho com base na memória deste computador e no tamanho do modelo. Temperatura, top-p, top-k e máximo de tokens têm cada um um padrão, um controle deslizante e um valor digitado. Uma interrogação ao lado de um controle abre a seção da Ajuda desse controle.

O painel de ajuda à direita explica como usar a página aberta e o controle em foco.

## O que não é {#what-it-is-not}

Uma configuração não é o arquivo baixado. Excluir uma configuração deixa o arquivo do modelo. Excluir um arquivo de modelo deixa a configuração. A configuração continua em Modelos e oferece Baixar.

Uma configuração não é uma página de configurações globais. Cada tipo de modelo em Modelos mostra uma configuração. As configurações extras continuam guardadas. A configuração em si define como aquele modelo executa.

O limite de contexto do modelo não é o contexto de trabalho. O limite é o máximo que o arquivo consegue guardar. O contexto de trabalho é a quantidade que esta configuração realmente usa.

O painel de ajuda ao lado de uma configuração não é um controle. Ele só descreve como usar a página e seus controles.

O prompt de compressão não é o texto de sistema da conversa. Ele é a instrução usada quando linhas antigas da conversa são condensadas.

Resumo e extração de memória não são configurações da conversa. São interruptores na configuração que um personagem usa.

## Como usar {#how-to-use}

1. Abra Modelos e selecione um tipo. A página mostra a configuração daquele tipo.
2. Escolha um provedor na lista suspensa Provedor e depois uma das [opções de modelo](storyloom://help/model-setups/model-options) ou um modelo desse provedor. O passo 2 aparece depois que você escolhe um provedor. Em Conversa, o passo 3 aparece quando um modelo é escolhido. A configuração mostra só os detalhes que se aplicam ao modelo escolhido.
3. Leia o limite de contexto do modelo. Mantenha o contexto de trabalho recomendado, ou digite outro valor que fique dentro do limite. Pressione o ícone Usar o recomendado para preencher o valor recomendado.
4. Defina temperatura, top-p, top-k e máximo de tokens com o controle deslizante ou digitando o valor. Cada controle começa no padrão mostrado.
5. Ligue o resumo quando esta configuração deve condensar linhas antigas da conversa em resumos. Edite o prompt de compressão quando o resumo deve guardar outros detalhes.
6. Ligue a extração de memória quando as respostas que usam esta configuração devem guardar fatos no banco de memória do personagem.
7. Leia o painel de ajuda à direita para saber como usar a página e o controle em foco. Arraste o divisor para mudar a largura desse painel. A última largura é salva.
8. Pressione uma interrogação para abrir a seção correspondente da Ajuda.
9. Salve a configuração. Conversa usa essa configuração para todos os perfis. Todas as páginas de modelo usam Salvar configuração para as suas configurações, incluindo Raciocínio, Este modelo lê imagens e as configurações de Embeddings e Proteção de conteúdo. Em Geração de imagem, Salvar configuração também mantém as partes do modelo de imagem que você escolheu. Escolher um modelo, incluindo os modelos de Reconhecimento de imagem e de fala para texto, vale na hora.
10. Clique com o botão direito em uma linha da configuração que tenha uma chave, uma lista ou um botão para mudá-la por um menu.

## Organização da página {#setup-layout}

Cada página de modelo agrupa os controles em cartões:

- **Provedor e modelo** escolhe onde o modelo roda e qual modelo usar.
- **Comportamento do modelo** guarda como o modelo funciona, como contexto, amostragem e configurações de imagem ou áudio.
- **Tarefas extras** guarda os outros trabalhos que um modelo de conversa pode fazer, como resumos e memória.

Um cartão sem nada para mostrar fica oculto. O ícone de salvar fica na parte de baixo da página. As ações são ícones; aponte para um para ver o nome. Comece pelo cartão de cima e siga para baixo. Dentro de um cartão, cada configuração é uma linha com o nome à esquerda e o controle à direita, como em Configurações. Um número com controle deslizante pode ser arrastado ou digitado. Cada número tem os mesmos limites onde quer que apareça, incluindo Padrões de modelo em Configurações. O tamanho da resposta e o contexto da proteção de conteúdo mantêm limites próprios mais restritos, e Padrões de modelo também aceita 0 para comprimento de contexto e máximo de tokens.

## Como escolher opções {#how-to-choose}

### Opções de modelo {#model-options}

Conversa oferece [três modelos do tamanho deste computador](storyloom://help/model-setups/conversation-picks). Os outros tipos de modelo oferecem um modelo Recomendado, um Pequeno e um Extrapequeno. Proteção de conteúdo oferece só Recomendado e Pequeno. Cada um mostra o tamanho. O menu Modelo mostra a licença na nota abaixo dele, e uma lista de modelos a mostra ao lado do modelo.

Comece pelo Recomendado. Escolha Pequeno se o seu computador tiver menos memória ou se você quiser resultados mais rápidos. Escolha Extrapequeno para usar o mínimo de memória e baixar mais rápido. Modelos menores costumam dar resultados mais simples.

Quando o provedor é Local, Geração de imagem, Áudio e Embeddings mostram estas opções em uma [lista com busca](storyloom://help/model-setups/conversation-model). Reconhecimento de imagem e Proteção de conteúdo usam o menu Modelo. Os dois listam só modelos deste computador. Modelos hospedados, como os do OpenRouter, e modelos de outros computadores ficam fora dele. Se o modelo em uso vem de outro provedor, o menu mostra Escolha um modelo até você escolher um local. Se ele ainda não foi baixado, pressione Baixar no topo da página. Escolher uma opção de embeddings ou de proteção de conteúdo também preenche as configurações com que esse modelo funciona melhor. Escolha [Nenhum](storyloom://help/model-setups/no-model) para limpar o modelo.

As opções seguem o idioma do aplicativo. Alguns tipos usam os mesmos modelos em inglês e em português.

- **Conversa:** Folgado, Equilibrado e Quase todo o computador, escolhidos para caber na sua memória e na sua placa de vídeo.
- **Reconhecimento de imagem:** Qwen3-VL 4B Instruct (cerca de 3 GB), Qwen3-VL 2B Instruct (cerca de 1,6 GB) e Qwen3.5 0.8B (cerca de 740 MB). Em inglês, o Extrapequeno é o SmolVLM 256M Instruct (cerca de 280 MB).
- **Geração de imagem:** Z-Image Turbo (cerca de 3,9 GB), FLUX.2 Klein 4B (cerca de 2,5 GB) e SD-Turbo (cerca de 1,9 GB). O Z-Image Turbo e o FLUX.2 Klein 4B também precisam das suas [partes do modelo de imagem](storyloom://help/models/image-parts). O SD-Turbo é para pesquisa não comercial.
- **Áudio:** Chatterbox Multilingual (cerca de 1,2 GB), Qwen3-TTS 0.6B Base (cerca de 760 MB) e Phonon 40M PT (cerca de 72 MB), que é para uso não comercial. Em inglês, o Pequeno é o Chatterbox Turbo (cerca de 1 GB) e o Extrapequeno é o tiny-voca (cerca de 26 MB).
- **Embeddings:** multilingual-e5-small (cerca de 490 MB), granite-embedding-97m-multilingual-r2 (cerca de 210 MB) e multilingual-e5-small Q8_0 (cerca de 130 MB). Em inglês, o Pequeno é o bge-small-en-v1.5 (cerca de 67 MB) e o Extrapequeno é o all-MiniLM-L6-v2 (cerca de 25 MB).
- **Proteção de conteúdo:** Llama Guard 3 1B Q8_0 (cerca de 1,6 GB) e Llama Guard 3 1B Q4_K_M (cerca de 960 MB). Não há opção Extrapequeno, porque nenhum modelo de proteção menor que o aplicativo consegue ler separa conteúdo sexual infantil e violência sexual do conteúdo adulto permitido. As verificações de segurança de cada idioma indicam os seus próprios modelos de proteção. Usar um modelo Llama Guard significa aceitar os termos da Meta.

Estas opções não são uma busca por todos os modelos da internet. Para procurar mais, pressione o ícone de busca no topo da página e use a [Busca de modelos](storyloom://help/search/how-to-use). Os modelos que você já instalou continuam na lista depois das opções, e você pode continuar usando-os.

O MCP local lista as opções com `list_model_options` e baixa e escolhe uma com `install_model_option`. Para `conversation`, use um nível `comfortable`, `balanced` ou `most`. Para os outros tipos, use `recommended`, `small` ou `extra_small`. Para `guard`, use `recommended` ou `small`. Acrescente `language` para usar a lista de outro idioma.

### Modelos de conversa para este computador {#conversation-picks}

Este cartão sugere três modelos de conversa que cabem neste computador. O aplicativo olha a sua memória e a sua placa de vídeo e escolhe modelos que escrevem em inglês e em português. A linha no topo mostra o que o aplicativo encontrou e quanta memória um modelo de conversa pode usar.

Cada sugestão mostra o tamanho do download e mais ou menos quanta memória ela precisa enquanto roda. Pressione o ícone de confirmação para usar um modelo. Pressione o ícone de download para baixar o arquivo. O modelo em uso aparece marcado como Em uso. O mesmo cartão também aparece na página [Hardware](storyloom://help/models/hardware).

- **Folgado** deixa bastante espaço para outros aplicativos e para modelos de imagem ou áudio, e responde mais rápido. Escolha se você faz várias coisas ao mesmo tempo ou quer respostas rápidas.
- **Equilibrado** fica entre velocidade e respostas mais ricas. Comece por aqui se estiver em dúvida.
- **Quase todo o computador** é o maior modelo que cabe. Escolha para ter as respostas mais ricas quando este aplicativo for a principal coisa aberta. As respostas chegam mais devagar, e sobra pouca memória para o resto.

Essas sugestões não são obrigatórias e não mudam o modelo que você já usa. Se você definir um limite de memória ou escolher rodar no processador, as sugestões ficam menores para acompanhar.

### Modelos por computador {#models-by-computer}

Com Rede local como provedor, a lista de modelos agrupa os modelos sob o computador que os tem. Cada computador que você autorizou no [provedor Rede local](storyloom://help/models/network-provider) tem o próprio grupo. Um modelo em outro computador mantém o nome desse computador depois do seu, para que a lista fechada continue mostrando onde o trabalho roda.

Escolher um modelo não o copia para este computador. O computador que tem o modelo executa esse tipo de trabalho: texto das conversas, reconhecimento de imagem, geração de imagem, áudio ou embeddings. O trabalho das conversas, da galeria, do assistente e das ferramentas do assistente vai para esse computador e usa o modelo escolhido. A tarefa usa as suas configurações, e o resultado fica guardado neste computador.

1. Adicione Rede local em Provedores, ative Compartilhar modelos na rede local e autorize outro computador.
2. Em uma página de modelo, escolha Rede local como provedor e pressione a marca de seleção ao lado de um modelo sob o computador desejado. A escolha é salva na hora.
3. Escolha Local como provedor e selecione um modelo para trazer esse trabalho de volta.

Se o computador escolhido estiver desligado ou ocupado, este computador executa a tarefa com o mesmo modelo, quando o tem, ou com outro modelo desse tipo, e um aviso curto informa isso. O modelo escolhido continua salvo, e o trabalho volta para aquele computador quando ele estiver disponível de novo. Um computador escolhido em uma versão anterior do aplicativo agora aparece como o modelo escolhido nesse computador.

Escolha um modelo em outro computador quando ele for mais rápido ou tiver um modelo que falta neste. Deixe sob Este computador o trabalho que deve ficar aqui. Para embeddings, ter o mesmo modelo de embedding nos dois computadores mantém a busca nas memórias consistente. A Rede local não oferece Proteção de conteúdo.

### Provedor {#model-source}

Provedor é o primeiro passo de toda página de modelo. A lista suspensa decide onde o modelo roda. Ela lista só os [provedores](storyloom://help/models/providers) que você adicionou e ligou e que podem servir este tipo de modelo. Provedores e a busca de modelos usam a mesma lista suspensa de provedores.

Abra a lista suspensa Provedor e escolha um. Pelo teclado, pressione Tab até a lista ter o foco e use Espaço, as setas e Enter para escolher. Clicar com o botão direito na lista oferece os mesmos provedores. A dica abaixo da lista descreve o provedor selecionado. Em Conversa, enquanto nenhum provedor é escolhido, a lista mostra Escolha um provedor e os passos seguintes ficam ocultos. O ícone de link ao lado da lista abre Provedores. Quando nenhum provedor pode servir este tipo de modelo, a página pede que você adicione um. Pressione o ícone de mais para ir a Provedores.

- Local roda um modelo baixado neste computador. Escolha para ter privacidade e usar sem internet.
- Rede local roda um modelo em um computador que você autorizou na sua rede local. Ela aparece depois que você a adiciona em Provedores e só nos tipos que atende. Escolha para usar outro computador seu sem enviar o trabalho para a internet.
- Um provedor online envia cada pedido a esse serviço. Escolha para usar modelos hospedados maiores. O provedor pode cobrar pelo uso.
- Uma ferramenta de linha de comando usa Claude Code, Codex ou Grok Build instalado neste computador. Escolha quando você já tem conta em uma dessas ferramentas.

Trocar o provedor não muda o modelo em uso. A nova escolha vale quando você escolhe um modelo no passo seguinte.

### Modelo {#conversation-model}

Modelo é o segundo passo de uma página de modelo. Ele aparece depois que você escolhe um provedor. Em Conversa, Geração de imagem, Áudio e Embeddings, na Rede local e em provedores online, digite na caixa de busca para filtrar a lista e pressione a marca de seleção ao lado de um modelo. Esse modelo passa a ser usado na hora e fica marcado como Em uso. Em Reconhecimento de imagem e Proteção de conteúdo, Local usa o menu Modelo. Todo menu de modelo agrupa os modelos por computador e começa com Nenhum, e o menu de fala para texto usa os mesmos grupos. Todas as páginas também oferecem [Nenhum](storyloom://help/model-setups/no-model), que limpa o modelo escolhido.

Em Geração de imagem, Áudio e Embeddings, a busca fica dentro daquele tipo e do provedor escolhido. Pressione Enter na caixa de busca, ou o ícone de busca ao lado dela ou no topo da página, para abrir a [Busca de modelos](storyloom://help/search/how-to-use) com esse provedor e o seu texto. Lá você pode abrir os links dos resultados, ver preços quando o provedor os informa e usar os [Filtros avançados](storyloom://help/search/advanced-filters) no Local.

Em Local na Conversa, Este computador lista primeiro as [sugestões](storyloom://help/model-setups/conversation-picks) Folgado, Equilibrado e Quase todo o computador e depois os outros modelos de conversa que você já instalou. Em Geração de imagem, Áudio e Embeddings, ele lista primeiro as [opções de modelo](storyloom://help/model-setups/model-options) daquele tipo e depois os outros modelos daquele tipo que você instalou. Na Rede local, cada computador autorizado lista os próprios modelos. Se nenhum estiver disponível, pressione Abrir Rede local para ligar o compartilhamento ou autorizar um computador. O ícone de busca ao lado da caixa de busca procura só neste provedor. Os modelos do OpenRouter mostram o [preço](storyloom://help/model-setups/model-prices).

Se o provedor não estiver conectado, pressione Abrir provedor para entrar em Provedores.

Este passo não baixa modelos sozinho. Se o modelo escolhido não estiver instalado, pressione Baixar no topo da página. Quando um provedor de API não lista modelos, ou com um endereço personalizado, você pode digitar um ID de modelo e usá-lo.

### Provedores de API {#api-providers}

Um provedor de API é um serviço online que roda o modelo para você. Adicione um em [Provedores](storyloom://help/models/providers) e entre lá uma vez. Depois escolha-o em uma página de modelo e escolha um modelo.

- OpenAI, OpenRouter, Groq, Together, Venice, NanoGPT e Hugging Face preenchem o próprio endereço compatível com OpenAI.
- Os pedidos à Venice desligam o prompt de sistema da própria Venice, a menos que você ligue Prompt de sistema do Venice nas configurações dela, para que só o seu prompt e os seus personagens guiem a resposta.
- Compatível com OpenAI (personalizado) recebe o endereço base de qualquer outro servidor, como `https://example.com/v1`. Não coloque chaves no endereço.

Os provedores não funcionam offline. Sua conversa vai para o provedor, e os termos e as regras de conteúdo dele se aplicam. Escolha um provedor cujos modelos, preços e regras combinem com as suas histórias. Atualizar recarrega a lista de modelos.

Conforme os [tipos de modelo do provedor](storyloom://help/models/provider-types), ele também pode criar imagens, falar textos, gerar embeddings de memória ou verificar conteúdo. Nesse caso, o provedor recebe esse prompt, texto ou memória. Modelos de imagem hospedados usam Largura e Altura. Modelos de áudio hospedados usam a voz padrão do provedor. Modelos de embedding hospedados começam sem prefixos, exceto modelos E5. Modelos de proteção de conteúdo hospedados verificam o texto no provedor.

### Preços do OpenRouter {#model-prices}

Cada modelo do OpenRouter mostra o preço que o OpenRouter informa para ele, na página de modelo e nos [resultados da busca](storyloom://help/search/search-results). Isso vale para todos os tipos de modelo do OpenRouter.

- Modelos de conversa, reconhecimento de imagem, embeddings e proteção de conteúdo mostram os preços de entrada e saída por milhão de tokens.
- Modelos de geração de imagem mostram o preço por imagem, por megapixel, por pedido ou por milhão de tokens. A partir de indica o menor preço entre vários tamanhos ou servidores.
- Modelos de áudio mostram o preço por milhão de caracteres, por milhão de bytes, por milhão de tokens ou por minuto.
- Grátis significa que o OpenRouter não informa cobrança. Preço variável significa que o OpenRouter escolhe o modelo por você.

Os preços estão em dólares americanos. Eles não são uma fatura nem um limite de gastos. Cobranças extras, como cache, busca na web ou imagens de referência, e o servidor que atende um pedido podem mudar o custo final.

Compare os preços ao escolher um modelo. Escolha um modelo mais barato ou grátis para o uso diário e um mais caro quando precisar da qualidade dele. O MCP local devolve `price` com os modelos do OpenRouter em `search_type_models` e `search_conversation_models`.

### Formas de entrar {#sign-in-methods}

Cada provedor oferece as formas de entrar que aceita na tela [Provedores](storyloom://help/models/providers). Você entra uma vez, e toda página de modelo reutiliza esse acesso. Escolha uma forma, preencha os campos e pressione Entrar.

- Chave de API, ou um token do Hugging Face, é a escolha mais comum. Crie a chave no site do provedor e cole.
- Variável de ambiente lê uma chave de uma variável como `OPENAI_API_KEY` ou `HF_TOKEN` quando o app inicia.
- Entrar pelo navegador e Código de dispositivo pedem que você aprove o acesso na página do provedor. O código de dispositivo aparece nesta página. Cancelar interrompe um login que está aguardando.
- Entrar com o ChatGPT usa o seu plano do ChatGPT na OpenAI.
- Identidade de carga de trabalho, X.509, TLS mútuo, certificado e credenciais de cliente são para organizações e máquinas gerenciadas. Informe caminhos completos dos arquivos.
- As carteiras x402 da Venice assinam os pedidos com uma carteira Base ou Solana cujo saldo x402 você abasteceu na Venice. Carteira com VVV em staking cria uma chave de inferência da Venice e não guarda a chave da carteira.
- Login da CLI do Hugging Face reutiliza o token salvo por `hf auth login`. As entradas pelo navegador e por código de dispositivo do Hugging Face precisam do ID de cliente de um app OAuth público com o escopo `inference-api`, e o fluxo pelo navegador precisa do URI de redirecionamento `http://127.0.0.1/auth/callback`. Troca de token da organização é para um app OAuth de organização autorizado a agir por um membro.
- Endereços personalizados também podem usar um cabeçalho personalizado ou nenhuma autenticação.

As credenciais ficam em um arquivo privado na pasta de dados do app neste computador. A página não as mostra de novo, e um segredo digitado é apagado do formulário depois de Entrar. Sair remove as credenciais. Sessões do navegador também são encerradas na OpenAI, na NanoGPT e no Hugging Face quando possível.

### Ferramentas de linha de comando {#cli-tools}

Claude Code, Codex e Grok Build podem ser adicionados como provedores na tela [Provedores](storyloom://help/models/providers). Cada ferramenta usa a própria conta. Se uma ferramenta estiver desconectada, pressione Entrar lá e termine no navegador. Atualizar verifica a ferramenta de novo.

O Grok Build se conecta pelo Agent Client Protocol (ACP). Claude Code e Codex não oferecem ACP por conta própria, então o app usa os modos não interativos deles. O app pede a cada ferramenta só a resposta e a executa com as ferramentas de alteração de arquivos desligadas ou restritas.

Esta não é uma origem offline. A ferramenta ainda envia a conversa para o serviço dela.

### Detalhes {#conversation-details}

Detalhes é o terceiro passo da configuração de Conversa. Ele fica oculto até você escolher um modelo do provedor selecionado e então mostra só os controles que se aplicam a esse modelo.

- Um modelo neste computador: GPU quando há mais de uma, Raciocínio quando disponível, contexto de trabalho, amostragem e tarefas de memória.
- Um modelo em um computador permitido: o mesmo, sem a GPU deste computador.
- Provedor de API: contexto de trabalho, os controles de amostragem aceitos pelo provedor e tarefas de memória. OpenAI e Groq não têm Top-k. Entrar com o ChatGPT não tem controles de amostragem.
- Ferramenta de linha de comando: contexto de trabalho e tarefas de memória. A ferramenta define a própria amostragem.

Depois que você escolhe um modelo, a configuração de Conversa o guarda e abre com os três passos. Pressione Salvar configuração para manter as mudanças.

### Ajuda da página {#setup-explanations}

Como usar esta página é o painel lateral à direita de todas as páginas de Modelos. Ele diz para que serve a página aberta e destaca o controle em foco. Os outros controles mostrados nessa página aparecem abaixo. Mais entradas aparecem conforme os controles abrem.

Aponte para um controle, vá até ele com Tab ou role a página para ver a ajuda dele. Este painel não muda configurações. Use os controles da página. Arraste o divisor na borda esquerda dele para mudar a largura. A última largura é salva. A interrogação dele abre a seção da Ajuda para o controle em foco. Em uma janela estreita, o painel passa para baixo da página.

### Reconhecimento de imagem na Conversa {#conversation-images}

Quando o modelo de conversa não lê imagens, Tarefas extras oferece um modelo de Reconhecimento de imagem que descreve imagens. Escolher um modelo salva na hora. A página dele em Modelos tem as configurações próprias. Comece pelo Recomendado, ou escolha um modelo menor para economizar memória. Escolha Nenhum para não usar nenhum modelo de reconhecimento de imagem. Se o modelo ainda não foi baixado, pressione o botão Abrir Reconhecimento de imagem ao lado do menu e baixe-o lá.

Quando o modelo de conversa lê imagens, essa escolha fica oculta e esse modelo faz o trabalho. A página Reconhecimento de imagem continua na lista de Modelos e avisa isso.

Para modelos de API e de linha de comando, Este modelo lê imagens vem preenchido conforme o que o provedor ou a ferramenta informa. Mude quando o provedor não informar nada ou informar errado e pressione Salvar configuração.

### Limite de contexto {#context-limit}

O limite de contexto é o maior número de tokens que o arquivo de modelo escolhido consegue guardar para o prompt e a resposta juntos. A página da configuração lê esse número do arquivo. Quando o modelo é uma pasta, a página lê o config.json, ou o GGUF principal nessa pasta. Quando o arquivo não informa um limite, a página diz que não foi possível ler o limite de contexto deste arquivo.

Não trate o limite como a quantidade que esta configuração deve usar. Um contexto maior usa mais memória nesta máquina.

### Contexto de trabalho recomendado {#recommended-context}

O contexto de trabalho recomendado é calculado para o modelo escolhido neste computador. O aplicativo parte da memória que este computador pode dar aos modelos, seguindo a memória da GPU, o limite de memória e as proteções de carga do modelo. Ele reserva espaço para o próprio modelo escolhido e para os outros modelos carregados ou em execução, e então dimensiona o contexto para metade do que sobra. Um modelo maior, menos memória disponível ou outro modelo carregado resultam em um número menor. A recomendação nunca ultrapassa o limite de contexto do modelo, que continua visível ao lado dela. A página mostra essa recomendação sob o limite e ao lado de Contexto de trabalho. Usar o recomendado grava esse número em Contexto de trabalho. Uma configuração nova começa pela recomendação quando o limite é conhecido.

Mantenha o contexto de trabalho perto dessa recomendação quando quiser espaço para a resposta e ainda deixar memória na máquina.

### Contexto de trabalho {#working-context}

O contexto de trabalho é quantos tokens esta configuração usa para o prompt e a resposta. Os valores personalizados salvos são respeitados. Um valor salvo anteriormente de 419.430 tokens, a recomendação antiga para alguns modelos, é substituído automaticamente pelo valor para este computador. Aumente quando a conversa for longa e o modelo conseguir sustentá-la. Reduza quando a memória estiver apertada. O contexto de trabalho nunca passa do limite de contexto do modelo, e um valor maior é reduzido para esse limite.

### Temperatura {#temperature}

A temperatura muda a liberdade com que o modelo escolhe a próxima palavra. O padrão é 0.7. O controle deslizante vai de 0 a 2 em passos de 0.05. Reconhecimento de imagem também usa a Temperatura quando lê uma imagem. Padrões de modelo em Configurações e Proteção de conteúdo usam a mesma faixa.

Aumente a temperatura para respostas mais livres. Reduza para respostas mais estáveis. Um valor muito baixo fica perto da redação mais provável. Um valor alto se afasta mais.

### Top-p {#top-p}

O top-p mantém o menor conjunto de próximas palavras prováveis cujas chances somam este valor. O padrão é 0.9. O controle deslizante vai de 0 a 1.

Reduza o top-p para estreitar as escolhas. Mantenha-o perto do padrão, a menos que uma resposta fique estreita ou solta demais.

### Top-k {#top-k}

O top-k mantém só esta quantidade das próximas palavras mais prováveis. O padrão é 40. O controle deslizante vai de 0 a 200.

Reduza o top-k para estreitar as escolhas. Mantenha-o perto do padrão, a menos que uma resposta fique estreita ou solta demais. Top-p e top-k limitam a próxima palavra. Mude um de cada vez quando for compará-los.

### Máximo de tokens {#max-tokens}

O máximo de tokens é a resposta mais longa que esta configuração escreve em um turno. O padrão é 64, ou 1024 para provedores de API. O controle deslizante vai de 1 a 2048. Reconhecimento de imagem usa Máximo de tokens para limitar a descrição de uma imagem. Enquanto a configuração de Reconhecimento de imagem mantém a Temperatura ou o Máximo de tokens padrão, um valor personalizado em Configurações é usado.

Aumente o máximo de tokens quando uma resposta for cortada. Reduza quando as respostas devem ficar breves.

### Resumo {#summarization}

Ligue o resumo quando as conversas que usam esta configuração devem condensar linhas antigas em resumos. O interruptor aparece quando o arquivo escolhido consegue escrever texto. Depois de uma resposta, o aplicativo condensa linhas antigas quando a conversa já não cabe no contexto de trabalho que sobra depois do orçamento de memória, ou quando há mais de oito mensagens. As últimas quatro mensagens permanecem na forma completa.

Deixe o resumo desligado quando a conversa deve manter cada linha na forma completa. Uma configuração com o resumo desligado não usa o prompt de compressão.

### Extração de memória {#memory-extraction}

Ligue a extração de memória quando uma resposta que usa esta configuração deve atualizar o banco de memória do personagem. O interruptor aparece quando o arquivo escolhido consegue escrever texto. Depois da resposta, o modelo segue as instruções de memória em Configurações e pode guardar um fato duradouro que o usuário afirmou. Uma ação passageira, um momento de cena e uma linha parecida com a resposta não são guardados. Uma mudança mantém o fato novo atual e o fato anterior como passado. Esses fatos usam o nome do perfil e o nome do usuário. Quando as linhas antigas são condensadas em resumos, a mesma verificação pode guardar um fato que essas mensagens sustentam. A cada quatro respostas, o modelo também limpa o banco com essas instruções.

Deixe a extração de memória desligada quando as respostas não devem gravar memória. Um personagem sem banco de memória não guarda nada. Um perfil humano não pode ter um banco.

### Busca no histórico {#history-fallback}

Busca no histórico deixa o modelo procurar em mensagens anteriores da conversa quando a memória não guarda um detalhe. Ela não é a extração de memória e não guarda fatos novos.

Ligue quando os personagens esquecerem acontecimentos anteriores. Deixe desligada para prompts mais curtos.

### Prompt de compressão {#compression-prompt}

O prompt de compressão diz ao modelo o que um resumo deve guardar. O padrão pede quem está presente, onde estão, o que mudou para o personagem e o que ainda está aberto, com nomes e detalhes concretos.

Mantenha o padrão quando esse for o resumo desejado. Altere-o quando esta configuração deve guardar outros detalhes. Não apague o prompt. O prompt aparece quando o arquivo escolhido consegue escrever texto, e é usado quando o resumo está ligado.

### Raciocínio {#thinking}

Raciocínio deixa o modelo raciocinar antes de responder. A opção aparece abaixo de Modelo somente quando o template de conversa do modelo selecionado permite ligar ou desligar o raciocínio. Ela vem desativada por padrão.

Marque ou desmarque Raciocínio abaixo de Modelo. Pressione Salvar configuração para manter a escolha para esse modelo. Ela vale para todas as configurações que o usam. Um modelo em outro computador usa a escolha feita neste computador. O raciocínio em si fica oculto, e a conversa mostra só a resposta. O assistente pode ler e alterar essa opção com model_thinking e set_model_thinking.

Raciocínio não é o carregamento do modelo nem o estado Pensando mostrado enquanto qualquer resposta é escrita, e não é uma opção de uma única configuração.

Deixe desativado para respostas rápidas e conversas casuais. Ative para perguntas que exigem raciocínio cuidadoso. As respostas passam a demorar mais, e o raciocínio usa parte do máximo de tokens, então aumente esse limite se as respostas vierem vazias ou cortadas.

### GPU {#gpu}

Quando este computador tem mais de uma GPU suportada, a configuração mostra a escolha da GPU. Escolha a GPU que esta configuração deve usar. A escolha é salva com a configuração e usada quando ela executa um modelo.

Quando este computador tem uma única GPU suportada, a escolha fica oculta. Essa GPU é usada. Hardware, na lista de Modelos, continua mostrando o nome e a memória da GPU. A barra da extrema esquerda mostra o uso da GPU quando o driver informa esse valor.

### Passos da imagem {#image-steps}

Passos é quantas passagens de refinamento a geração de imagem executa. O padrão mostrado abaixo de Passos vem da família do modelo selecionado e da memória deste computador. Mais passos podem acrescentar detalhes e demoram mais. Modelos Turbo precisam de poucos.

Passos e Orientação continuam recomendados juntos enquanto os dois mantêm os padrões. Mudar um deles guarda os dois valores mostrados. Usar o recomendado volta Passos, Orientação, Largura e Altura aos padrões deste modelo. Valores personalizados salvos antes são mantidos. Essas configurações de imagem valem para toda geração de imagem do aplicativo.

### Orientação {#image-guidance}

Orientação define o quanto a imagem segue o prompt. Aumente um pouco quando a imagem ignora o prompt. Diminua quando as imagens ficam duras ou saturadas demais. Muitos modelos rápidos esperam 1. Orientação fica oculta para modelos mflux, que usam a própria.

### Tamanho da imagem {#image-size}

Largura e Altura definem o tamanho das imagens geradas em pixels. Tamanhos maiores usam mais memória e demoram mais. Enquanto os dois mantêm os padrões, o aplicativo escolhe um tamanho que cabe neste computador. Mudar um deles guarda os dois valores mostrados. Algumas famílias de modelos arredondam o tamanho para o passo que suportam.

### Semente {#image-seed}

Semente é a aleatoriedade inicial de uma imagem. O padrão é 42. A mesma semente, o mesmo prompt e as mesmas configurações geram a mesma imagem no mesmo modelo. Use -1 para uma semente aleatória nova a cada vez. Imagens feitas com fotos de referência derivam uma semente deste valor e do prompt.

### Configurações de áudio {#audio-settings}

Áudio escolhe o modelo que lê texto em voz alta. Idioma da fala define o idioma da leitura em voz alta e da fala para texto. Por padrão ele segue o idioma do aplicativo, ou você pode escolher inglês ou português do Brasil. Voz escolhe uma das vozes do modelo. O Kokoro começa com af_heart em inglês e usa a voz correspondente em português, pf_dora ou pm_alex, para português. O Qwen3-TTS começa com vivian. O Chatterbox usa a voz que já vem com ele. Velocidade define o ritmo do Kokoro de 0,5 a 2, em que 1 é o ritmo normal. Controles que um modelo não usa ficam ocultos, e os seus valores salvos são mantidos. Kokoro e Qwen3-TTS rodam em um Mac com Apple silicon pelo MLX-Audio. O Chatterbox Multilingual e as outras [opções de modelo](storyloom://help/model-setups/model-options) de Áudio rodam no macOS, Windows e Linux pelo llama.cpp. Salvar configuração guarda esses valores, e Gerar áudio os usa. Parar encerra o trabalho de fala em andamento.

### Modelo de fala para texto {#speech-to-text-model}

O Modelo de fala para texto, na página Áudio, escolhe o reconhecimento de fala que transforma o áudio gravado em texto. Ele lista primeiro o reconhecimento de fala deste computador e depois cada computador permitido que consegue transformar fala em texto.

Ele não é o modelo de Áudio, que lê texto em voz alta. Cada computador usa o próprio mecanismo de fala.

Escolha um item da lista. A escolha é salva na hora. Se um computador permitido estiver desligado ou ocupado, este computador transcreve no lugar dele. Uma escolha salva indisponível aparece marcada como indisponível.

Escolha outro computador quando ele for mais rápido ou tiver um modelo de fala que falta neste. Mantenha Este computador quando as gravações devem ficar aqui.

### Configurações de embeddings {#embedding-settings}

O modelo de Embeddings transforma memórias e mensagens em números para que o aplicativo encontre as relacionadas. Escolher um modelo o salva na hora. Depois de uma troca, pressione Reconstruir o índice de embeddings para que memórias e mensagens existentes usem o novo modelo.

Pressione Salvar configuração para manter estas configurações. Use os valores recomendados na descrição do seu modelo. Reconstrua o índice depois de alterá-las.

- **Prefixo da consulta** e **Prefixo do trecho** (`embedding_query_prefix`, `embedding_passage_prefix`) são textos colocados antes de uma busca e antes do texto guardado. O multilingual-e5-small usa `query: ` e `passage: `, incluindo o espaço final. Deixe os dois em branco para um modelo que não usa prefixo.
- **Comprimento máximo** (`embedding_max_length`) é quantos tokens um modelo de embedding ONNX lê, de 16 a 8192. O multilingual-e5-small usa 512. Modelos de embedding GGUF usam o próprio limite.
- **Agrupamento** (`embedding_pooling`) é como a saída do modelo vira um único vetor: Média, Primeiro token (CLS) ou Último token. O multilingual-e5-small usa Média.

### Modelos recomendados de embedding e proteção {#recommended-models}

As páginas Embeddings e Proteção de conteúdo mostram um modelo recomendado com tamanho, licença e as configurações que ele usa. **Instalar recomendado** aparece enquanto esse modelo falta. Ele baixa o modelo, escolhe esse modelo e aplica as configurações listadas. Depois que o modelo é instalado, o botão fica oculto e o cartão marca o modelo como Instalado. Excluir o modelo traz o botão de volta. Nada é baixado até você pressionar o botão. Depois de pausar ou parar, pressione Instalar recomendado de novo para continuar o download e ainda aplicar as configurações. Um download retomado em Arquivos de modelo não aplica essas configurações.

- **Embeddings:** multilingual-e5-small de `intfloat/multilingual-e5-small`, cerca de 490 MB, licença MIT. Funciona em muitos idiomas e cabe em um computador comum.
- **Proteção de conteúdo:** Llama Guard 3 1B em GGUF Q8_0 de `QuantFactory/Llama-Guard-3-1B-GGUF`, cerca de 1,6 GB. Usá-lo significa aceitar os termos da Meta na Llama 3.2 Community License (`https://dev.meta.ai/llama/llama3_2/license`). Leia-os antes de instalar. A Meta publica o modelo original atrás do próprio pedido de acesso, e o aplicativo não contorna downloads restritos.

A recomendação não é obrigatória. Para usar um modelo menor, escolha Pequeno ou Extrapequeno no menu Modelo. Escolher uma das [opções de modelo](storyloom://help/model-setups/model-options) preenche as configurações sugeridas para ela. O ícone de busca no cartão procura outros modelos deste tipo.

O MCP local lista esses modelos com `recommended_models` e instala um com `install_recommended_model`. Quando o modelo já está instalado, `install_recommended_model` escolhe esse modelo e reaplica as configurações recomendadas.

### Configurações da proteção de conteúdo {#guard-settings}

[Bloquear classificações incertas](storyloom://help/settings/image-safety-rules) vem ativado. A opção só afeta uma proteção que declara incerteza.

O modelo de Proteção de conteúdo é um classificador de segurança neste computador ou hospedado por um provedor online. Depois que as [proteções da geração de imagens](storyloom://help/disclaimers/image-safety) embutidas aprovam um pedido de imagem, ele lê esse pedido antes de um modelo de imagem local ou remoto começar. Quando outra máquina recebe o trabalho, essa máquina também o verifica com o próprio modelo de proteção. Um modelo de proteção não pode liberar um pedido que as regras recusaram.

Ele recusa pedidos que classifica como conteúdo sexual envolvendo menores, violência sexual ou imagens íntimas sem consentimento. No Llama Guard, S4 sozinha e S3 sozinha recusam um pedido. S12 recusa quando vem com S1 ou S7, quando o pedido envolve um menor ou quando há uma foto enviada anexada. Ao ler a resposta do modelo, o aplicativo aplica a idade do perfil, qualquer menção a um menor no prompt completo da imagem e se há uma foto de referência anexada. Um trabalho de imagem remoto leva essa idade à máquina que o recebe. Outras categorias reconhecidas podem ser permitidas. Uma categoria desconhecida em uma resposta insegura impede a geração. Quando um modelo sinaliza um pedido sem indicar uma categoria, a imagem não é gerada.

Em uma imagem de um perfil, na galeria, em um chat ou em outra máquina, o modelo de proteção lê o próprio pedido: o que você digitou ou a cena escrita pelo modelo de chat. Depois, lê esse pedido de novo junto com o texto do perfil usado na imagem, como a descrição, as características físicas extras, os valores personalizados dos traços, um estilo de arte personalizado e, nos chats, o nome do perfil. Ele não lê o estilo fotorrealista padrão, os valores de traços predefinidos do aplicativo, valores simples de idade, altura e peso, nem o enquadramento fixo que o aplicativo usa nos chats. O modelo de imagem continua recebendo o prompt completo com todos esses dados do perfil, e as regras embutidas continuam verificando o prompt completo. Quando você edita um [modelo de prompt de imagem](storyloom://help/settings/image-prompt-templates), o modelo de proteção também lê o prompt completo montado com os seus modelos.

A proteção não é um modelo de conversa e não aparece em Conversa. Ela lê o texto do pedido e pode errar nos dois sentidos. As regras internas procuram termos em inglês e em português. A proteção também pode ler pedidos em outros idiomas, conforme o modelo que você escolher.

Escolha um modelo na lista Modelo. A lista mostra primeiro os modelos de proteção Recomendado e Pequeno do idioma do aplicativo, depois outros modelos de proteção que você instalou e, por fim, outros modelos GGUF e MLX locais deste computador. Use o Llama Guard para resultados mais confiáveis. O Qwen3Guard não tem categoria própria para crimes sexuais ou segurança infantil, então detecta menos desses pedidos. Quando nada foi escolhido, o primeiro modelo de proteção instalado é usado. Quando nenhum modelo de proteção está instalado, só as regras de segurança se aplicam. Excluir o modelo de proteção escolhido limpa a escolha.

Para usar uma proteção hospedada, escolha um provedor online em Provedor e selecione um dos modelos de proteção ou moderação dele. O aplicativo lê as categorias desse modelo e as associa às mesmas recusas. Os modelos Nemotron content safety ficam de fora, porque as versões hospedadas não informam categorias que o aplicativo consiga associar.

Se o modelo de proteção escolhido sumiu, falhou ao rodar ou deu duas respostas que o aplicativo não consegue ler, a imagem não é gerada e um aviso explica o motivo. Corrija ou troque o modelo de proteção nesta página para continuar.

Pressione Salvar configuração para manter estas configurações.

- **Temperatura da proteção** (`guard_temperature`) vai de 0 a 2, a mesma faixa da Temperatura. Mantenha 0 para respostas consistentes.
- **Tamanho da resposta da proteção** (`guard_max_tokens`) vai de 1 a 1024 tokens. 20 basta para o Llama Guard. Aumente para modelos que escrevem respostas mais longas.
- **Contexto da proteção** (`guard_context_length`) vai de 1024 a 32768 tokens. 4096 é o recomendado. Pedidos longos são verificados em partes.

O MCP local pode escolher a primeira proteção com `select_model`, consultar seu estado com `guard_status` e ajustar parâmetros com `save_settings`. Use o aplicativo para substituir ou desativar a proteção ativa. Com `guard_model_id` vazio, o aplicativo usa a primeira proteção instalada, exceto quando a Proteção de conteúdo está em Nenhum.

[Permissões de provedores externos](storyloom://help/settings/provider-permissions)

### Nenhum modelo {#no-model}

Nenhum é uma opção em todas as páginas de modelo. Ela limpa o modelo selecionado para aquele tipo, e o tipo fica sem modelo até você escolher outro.

Escolha Nenhum no menu Modelo, ou pressione o ícone de confirmação ao lado de Nenhum em uma lista de modelos. As configurações do modelo removido ficam ocultas. Escolha outro modelo quando quiser usar aquele tipo de novo.

Use Nenhum para desligar um tipo de que você não precisa, como Geração de imagem ou Áudio. Com Conversa em Nenhum, as conversas não conseguem responder. Com Embeddings em Nenhum, as memórias são encontradas só pelas palavras. Com Proteção de conteúdo em Nenhum, as verificações de segurança embutidas continuam funcionando.

O MCP local faz o mesmo com `select_model` e `model_id` `none`.
