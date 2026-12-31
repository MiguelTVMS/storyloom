# Configurações {#settings}

## O que é {#what-it-is}

Configurações guarda os padrões do aplicativo: busca na web, idioma, aparência, comportamento da conversa, padrões de modelo, instruções de memória, acesso MCP e valores avançados. A lista da esquerda tem uma aba para cada seção e escolhe essa seção. O painel principal mostra essa seção. O painel da direita traz ajuda de uso para essa página e para o controle em foco. Busca na web é a primeira página. Runtime e padrões de modelo local agora ficam no [provedor Local](storyloom://models/providers/local) em Modelos. Rede local agora fica no [provedor Rede local](storyloom://help/models/network-provider).

## O que não é {#what-it-is-not}

Configurações não é uma conversa isolada. Um valor aqui é o padrão. Uma conversa pode substituir opções de conversa para si.

Configurações avançadas não são o lugar para começar. Elas expõem valores guardados, inclusive larguras de colunas, para edição direta.

O painel de ajuda à direita de Configurações não é uma configuração editável e não é a tela completa da Ajuda. Ele traz uma ajuda curta e simples sobre como usar a página aberta e seus controles.

Configurações não é a Ajuda. A Ajuda é uma tela própria na barra da extrema esquerda, sob o botão Configurações. A Ajuda explica o aplicativo. Ela não altera valores. Os avisos que ficavam em Configurações estão na Ajuda, em Avisos legais.

## Como usar {#how-to-use}

1. Abra Configurações na barra superior e escolha uma seção à esquerda.
2. Em Aparência, experimente o tema, o espaçamento, a posição das notificações e o tamanho das mensagens. Você também pode ocultar os horários.
3. Em Conversa, selecione o estilo e o tamanho das respostas. Ajuste as metas de caracteres para cada estilo.
4. Salve as alterações no topo da página. Abra Modelos para configurar cada modelo.
5. O sino na barra superior permite testar as notificações. Passe o mouse ou mova o foco sobre uma notificação para pausar o tempo. Use o botão de fechar para dispensar erros.
9. Clique com o botão direito em uma linha de configuração que tenha uma chave, uma lista ou um botão, ou em um aviso, para usar as ações dela em um menu. Veja Menus de contexto.

## Como escolher opções {#how-to-choose}

Quando estiver em dúvida sobre uma configuração, aponte para ela e leia a entrada dela no painel Como usar esta página antes de mudá-la.

### Busca na web {#web-search}

A busca na web deixa o chat de configuração pesquisar na web. Cada busca envia as palavras pesquisadas aos provedores que estão ligados.

Permitir busca na web é a chave principal e vem ligada. Desligue-a para interromper toda a busca na web. Todos os provedores passam a aparecer desligados e não podem ser alterados até você ligar a chave de novo. Ao ligá-la outra vez, os provedores que você tinha escolhido voltam.

Você pode ligar mais de um provedor ao mesmo tempo. Cada busca então consulta todos os provedores ligados e junta os resultados, deixando de fora links repetidos. Se um provedor falhar, você ainda recebe os resultados dos outros. Se nenhum provedor estiver ligado, o chat de configuração avisa.

### DuckDuckGo {#duckduckgo-search}

O DuckDuckGo é o provedor padrão. Ele não precisa de chave nem de conta. A primeira busca demora mais enquanto o aplicativo prepara a busca do DuckDuckGo neste computador. Às vezes o DuckDuckGo limita as buscas por pouco tempo. Quando isso acontecer, espere alguns minutos e tente de novo, ou ligue também o Brave Search.

### Brave Search {#brave-search}

O Brave Search é outro provedor que você pode ligar. Ele vem desligado, mesmo quando há uma chave salva. Ele precisa de uma chave do Brave Search. O aplicativo não inventa uma chave. Cole a sua chave no campo dentro do quadro do Brave Search e depois ligue o Brave Search nesse mesmo quadro. Salvar uma chave mantém o Brave Search ligado ou desligado, como estava. Se o Brave Search for o único provedor ligado e o campo estiver vazio, a busca diz que a chave falta. Salvar o campo guarda a chave neste computador. A chave não aparece no chat.

### Menus de contexto {#context-menus}

Um menu de contexto lista as ações que um item já tem, com rótulos curtos. Ele aparece em conversas e mensagens, perfis, linhas de modelo, mídias da galeria e da Referência, mídias geradas, bancos de memória e memórias, avisos, computadores e tarefas da Rede local, e linhas de configuração que tenham uma chave, uma lista ou um botão.

Um menu de contexto não acrescenta ações novas, e um campo de texto mantém o menu de edição habitual.

Clique com o botão direito no item. Com o teclado, leve o foco até o item e pressione Shift+F10 ou a tecla Menu. Use as setas para se mover, Enter ou Espaço para escolher e Esc para fechar. Leitores de tela anunciam o nome do menu e o rótulo de cada ação. O menu segue o idioma do aplicativo e o tema Ocean ou Porcelain.

Escolha a ação desejada. Uma ação esmaecida não está disponível no momento. Em uma linha de configuração com lista, escolha o valor a usar; uma chave oferece Ligar ou Desligar. Um aviso curto permanece na tela enquanto o menu dele está aberto.

### Idioma {#language}

Idioma define o idioma da interface e da Ajuda. O menu mostra cada idioma no próprio nome: English (US) e Português (Brasil). Ele não muda o idioma em que você escreve as conversas, e o [Idioma da fala](storyloom://help/model-setups/audio-settings) pode ser definido à parte.

Seguir o sistema usa o idioma da interface deste computador quando o aplicativo oferece esse idioma. No Mac, isso inclui um idioma escolhido só para este aplicativo em Ajustes do Sistema > Geral > Idioma e Região. Qualquer outro idioma do computador usa inglês. Escolha um idioma para manter o aplicativo nele, seja qual for o idioma do computador.

Você também pode definir `language` em Avançado. Os valores aceitos são `system`, `en-US` e `pt-BR`. As formas curtas `en` e `pt` são salvas como `en-US` e `pt-BR`. A interface muda assim que você salva.

Se uma página da Ajuda não puder ser carregada no idioma escolhido, o aplicativo e os controles MCP mostram a página em inglês daquele tópico.

Os controles MCP `list_help`, `read_help` e `find_link` usam o idioma do aplicativo. Passe o argumento `language`, como `en-US` ou `pt-BR`, para receber os resultados em outro idioma naquela solicitação.

As mensagens de erro do aplicativo também seguem esse idioma. As mensagens de outros computadores da rede local são traduzidas quando aparecem. Os valores dentro de uma mensagem, como caminhos de arquivos e nomes de modelos, e o texto de serviços externos ficam como foram enviados. Um erro sem tradução é mostrado com o texto original. A ferramenta de linha de comando e as conexões MCP externas relatam erros em inglês.

### Aparência {#appearance}

Sistema acompanha o tema do computador. Escolha Escuro ou Claro para manter uma paleta fixa. Use o controle de espaçamento para ajustar toda a interface. Você também pode alterar o idioma aqui.

A janela abre do jeito que você a deixou: maximizada, em tela cheia ou normal, com o mesmo tamanho e a mesma posição. O aplicativo salva esse estado sempre que você muda a janela e de novo quando você a fecha. Na primeira vez que você abre o aplicativo, a janela abre no meio da tela, em um tamanho que deixa algum espaço ao redor. Depois que você muda o tamanho, o aplicativo lembra o novo tamanho. Pressione F11 para entrar ou sair da tela cheia. No Mac, você também pode usar o botão verde da janela. Arrastar um divisor salva a largura daquela coluna do mesmo modo. Você também pode focar um divisor e usar as setas para a esquerda e para a direita, segurando Shift para passos maiores. Em uma janela estreita, a coluna da direita passa para baixo da página e, em uma janela muito estreita, as colunas ficam empilhadas e a barra vai para o topo. Salvar outras configurações mantém o tamanho lembrado da janela e das colunas.

### Uma janela do aplicativo {#single-instance}

O aplicativo de desktop roda uma vez por vez. Se o aplicativo já estiver aberto e você o abrir de novo, a janela em execução vem para a frente. Isso funciona quando você abre o aplicativo instalado, o ícone dele ou o executável do aplicativo diretamente.

Abrir o aplicativo de novo não inicia uma segunda cópia e não muda a janela. A janela mantém o tamanho, a posição e o estado maximizado ou em tela cheia, e você continua na mesma tela. Se a janela estiver minimizada, ela volta do jeito que estava.

Abra o aplicativo do jeito que você costuma abrir. Não há nenhuma configuração para escolher, porque esse comportamento fica sempre ativo. A ferramenta de linha de comando `storyloom` é separada e continua funcionando enquanto o aplicativo de desktop está aberto.

### Conversa {#conversation}

Estas opções são os padrões de uma conversa: estilo da conversa, descrições de cena, envio de mídia e estilo de arte. Uma conversa pode herdá-los ou substituí-los nas próprias configurações.

Estilo de arte descreve a aparência das imagens que os personagens enviam. Envio de mídia define com que frequência os personagens enviam imagens nas conversas. Uma conversa ainda pode substituir o envio de mídia, e um perfil pode ter o próprio estilo de arte.

### Tipos e tamanho das respostas {#response-types}

Esta seção escolhe como as respostas do chat são escritas e qual deve ser o tamanho delas. Escolha um **Tipo de resposta** e um **Tamanho da resposta** e pressione **Salvar configurações**. A escolha vale para a próxima resposta, incluindo respostas geradas novamente.

- **Texto no estilo SMS** escreve mensagens breves e diretas, como mensagens de celular, sem descrições de cena. As metas padrão para Curto, Normal, Longo e Mais longo são 80, 160, 280 e 360 caracteres.
- **Texto longo** escreve uma resposta mais completa, com diálogo e um pouco de detalhe da cena. As metas padrão para Curto, Normal, Longo e Mais longo são 400, 900, 1600 e 2200 caracteres.

Você pode editar o texto do estilo de cada formato e cada um dos seus quatro tamanhos. Digite um número inteiro de 1 a 10000 para cada tamanho. Esses valores ficam armazenados no banco de dados do aplicativo e permanecem depois que você reinicia o aplicativo.

O modelo recebe o texto do estilo e a meta de caracteres, que inclui espaços. A meta é aproximada, e o modelo recebe tokens extras para poder terminar a frase. Essas metas não alteram os resumos nem a extração de memória.

Escolha Texto no estilo SMS para trocas rápidas e Texto longo para cenas com mais diálogo. A opção de estilo da conversa em Conversa altera a mesma escolha padrão: Mensagens curtas usa Texto no estilo SMS, e Escrita longa de cena usa Texto longo. Se um chat ou uma persona tiver seu próprio estilo de conversa, esse chat ou essa persona usa o formato correspondente com o tamanho escolhido aqui. Defina o chat ou a persona como Herdar para usar o tipo de resposta escolhido nesta seção.

### Execução {#runtime}

Estas escolhas ficam no [provedor Local](storyloom://models/providers/runtime) em Modelos. Dispositivo escolhe onde os modelos locais são executados. Mantenha Automático, a menos que precise forçar CPU ou GPU. Escolha o runtime que deve carregar modelos locais. Cada escolha mostra o backend que este computador vai usar, como CUDA. Um runtime que este computador não pode usar fica de fora da lista. Mock aparece só enquanto os modelos mock estão ligados. Um runtime salvo que este computador não pode usar continua selecionado e aparece como não suportado. Mantenha o runtime que você já usa, a menos que um modelo exija outro. Mudar o runtime não baixa um modelo. llama.cpp e stable-diffusion.cpp rodam no macOS, Windows e Linux. Em um Mac com Apple silicon, o MLX-LM roda modelos de texto, o MLX-VLM roda modelos MLX que leem imagens, o MLX-Audio roda a fala, e o mflux é um runtime opcional de imagem. Alguns modelos precisam de um runtime específico: modelos de áudio GGUF usam llama.cpp, modelos de áudio MLX usam MLX-Audio, e modelos mflux usam mflux.

Um botão aparece à direita de um menu de runtime quando aquele executor precisa de atenção. Baixar instala um executor ausente. Atualizar troca um executor instalado pela versão mais nova que este aplicativo usa. O botão fica oculto quando o executor instalado está em dia. Pressione-o e espere a instalação terminar. Isso instala só o executor, não um modelo. O MCP local faz o mesmo com `install_runner`, e `list_runners` informa `update_available`.

### Padrões de modelo {#model-defaults}

Estes valores iniciam uma configuração nova de modelo: comprimento de contexto, temperatura, top-p, top-k e máximo de tokens. Eles usam os mesmos controles e limites das [páginas de modelo](storyloom://help/model-setups/temperature): temperatura vai de 0 a 2, top-p de 0 a 1 e top-k de 0 a 200. Comprimento de contexto e máximo de tokens também aceitam 0 aqui, o que deixa o aplicativo escolher. O aplicativo escolhe o comprimento de contexto a partir da memória disponível deste computador e do modelo, como em [Contexto de trabalho recomendado](storyloom://help/model-setups/recommended-context), e um modelo nunca usa mais do que o seu limite de contexto. Arraste um controle deslizante ou digite um número. Memória, decodificação especulativa e modelo de rascunho ficam no [provedor Local](storyloom://models/providers/local_defaults) em Modelos. Mude uma configuração depois em Modelos quando aquele modelo precisar de outros valores. Resumo e extração de memória são interruptores na configuração, não nesta página.

### Instruções de memória {#memory-instructions}

Estas instruções dizem ao modelo como gravar e limpar a memória. O padrão pede ao modelo, depois de cada resposta, que guarde os fatos duradouros que o usuário afirmou, uma linha curta no presente para cada fato. Ele não deve copiar a resposta nem um id interno, e não deve guardar uma ação passageira, um momento de cena ou uma linha parecida com a resposta. Ele usa o nome do perfil e o nome do usuário, e não chama o personagem pelo nome do modelo. Se um fato duradouro ou o lugar mudou, ele grava o fato novo e marca o fato anterior como passado. Se um fato já existe, ele atualiza essa linha. Na limpeza, ele junta duplicatas, mantém os fatos duradouros, mantém um fato duradouro anterior como passado e descarta ações passageiras, momentos de cena e linhas repetidas de respostas.

Edite as instruções quando este computador deve lembrar de outro modo. Salvar configurações guarda a mudança. As instruções não podem ser salvas em branco. O aplicativo continua recusando uma resposta, uma linha da conversa ou um id interno mesmo se as instruções forem editadas.

### Padrões de modelo local {#local-defaults}

Modelos > Hardware mostra a reserva do sistema, o limite de memória dos modelos e o número máximo de tarefas locais simultâneas. O aplicativo reserva 10% da RAM para outras tarefas, com um mínimo de 1 GiB e um máximo de 12 GiB. A reserva vale mesmo com os limites opcionais desativados. A memória disponível pode reduzir o limite ainda mais. Uma segunda tarefa local exige pelo menos 8 núcleos e 24 GiB de RAM. Quando o disco informa o espaço disponível, o aplicativo verifica se sobram 2 GiB além do necessário para concluir o download.

Estes valores ficam no [provedor Local](storyloom://models/providers/local_defaults) em Modelos e são para este computador: limite de memória, decodificação especulativa, modelo de rascunho, comprimento mínimo de contexto do AutoFit, orçamento em disco do cache de prompt do oMLX, proteções de carga do modelo e um limite de memória personalizado. Defina-os para a máquina em que você está. Eles não substituem os valores de amostragem de uma configuração de modelo.

Antes de gerar uma imagem, o aplicativo soma a memória usada pelo modelo de conversa carregado, pelo modelo de imagem e por todos os arquivos complementares, como o codificador de texto e o VAE. Quando falta memória, ele descarrega primeiro o modelo de conversa. A próxima mensagem carrega esse modelo novamente.

O aplicativo para desktop usa uma única fila para o trabalho dos modelos. As respostas do chat e a geração de imagens têm prioridade. Resumos, extração de memória e outros trabalhos em segundo plano aguardam com prioridade baixa até a GPU ficar livre. Se você iniciar uma resposta ou uma imagem durante um trabalho em segundo plano, esse trabalho é pausado ou interrompido e continua depois.

Antes de iniciar cada trabalho, o aplicativo verifica se os modelos necessários cabem na memória. Se não couberem, o trabalho aguarda, e o aplicativo descarrega um modelo ocioso ou executa um trabalho de cada vez. Uma resposta do chat e uma imagem podem ser executadas juntas quando ambos os modelos cabem na memória. Durante a geração de texto, o aplicativo faz pausas breves no modelo em intervalos curtos para que a tela e os outros aplicativos continuem respondendo.

Com a adaptação automática ativada, o tamanho padrão da imagem e o número de etapas seguem a memória disponível e o processador. O Qwen Image usa pelo menos 28 etapas, e outros modelos de imagem comuns usam pelo menos 20. Modelos Turbo usam menos etapas porque foram treinados para gerar imagens rapidamente. As configurações de imagem personalizadas são mantidas.

### Rede local {#local-network}

A Rede local é um [provedor](storyloom://help/models/network-provider) na tela Provedores em Modelos. Ela permite que duas cópias deste aplicativo na mesma rede local executem os modelos uma da outra. O compartilhamento vem desligado. Um computador só se anuncia e aceita conexões depois que você ativa Compartilhar modelos na rede local. A conexão é criptografada e só computadores autorizados podem usá-la.

A Rede local funciona só na rede local. Ela não é um serviço na nuvem e não sincroniza a sua biblioteca. Conversas, perfis, memórias e modelos ficam no computador a que pertencem. Os prompts e os arquivos das tarefas vão para o computador autorizado enquanto uma tarefa é executada nele. Esse computador descarta as entradas e as saídas da tarefa quando ela termina. Autorize apenas computadores em que você confia.

1. Nos dois computadores, adicione Rede local em Provedores, selecione-a e ative Compartilhar modelos na rede local. Dê um nome a cada computador e pressione o ícone Salvar.
2. Em Computadores encontrados, pressione o ícone de mais ao lado do outro computador. Se ele não aparecer, digite o endereço dele em Conectar por endereço e pressione o ícone de mais ali. O outro computador mostra o endereço dele abaixo do nome.
3. Os dois computadores mostram o mesmo código de seis dígitos na pilha de avisos do canto inferior esquerdo. Confira se os códigos são iguais e pressione o ícone de confirmação nos dois computadores. Pressione o ícone X para recusar. Você confirma uma vez para cada computador.
4. Os modelos do outro computador passam a aparecer nas páginas de modelo quando você escolhe Rede local como provedor, sob o nome desse computador. Você pode escolher qualquer modelo instalado nele para texto, reconhecimento de imagem, geração de imagem, áudio ou embeddings.
5. Para executar um tipo de trabalho no outro computador, escolha um dos modelos dele em [Modelos](storyloom://help/model-setups/models-by-computer). Para fala para texto, use o [Modelo de fala para texto](storyloom://help/model-setups/speech-to-text-model) na página Áudio.
6. Para encerrar o acesso, pressione o ícone de lixeira ao lado de um computador autorizado. Qualquer um dos dois computadores pode revogar o acesso.
7. Clique com o botão direito em uma linha, um computador, uma tarefa ou um código de pareamento da Rede local, ou coloque o foco nele e pressione Shift+F10 ou a tecla Menu, para escolher as mesmas ações em um menu de contexto.

Uma tarefa usa as configurações do computador que a pede. O computador que a executa reduz valores que não consegue atender, como um tamanho de contexto ou de imagem grande demais. Quando você escolhe um modelo de outro computador em uma lista de modelos, um aviso na pilha do canto inferior esquerdo mostra a tarefa. Pressione o ícone Parar nesse aviso para parar a tarefa. Uma imagem que você envia a outro computador entra no aviso de andamento da imagem, que mostra a tarefa depois do estado da imagem. Pressione o ícone Parar geração da imagem nesse aviso para pará-la. Se o computador do modelo escolhido estiver fechado ou ocupado, este computador executa a tarefa e um aviso curto informa isso. Outro modelo remoto que você executa diretamente espera em uma fila enquanto o computador dele está ocupado e para quando esse computador está fechado. Pressione o ícone de atualizar para verificar de novo quais computadores estão abertos.

Use um modelo de outro computador quando esse computador for mais rápido ou tiver um modelo que falta neste. Deixe o compartilhamento desligado quando usar apenas este computador.

### Problemas de descoberta {#local-network-problems}

Um aviso em Rede local explica por que este computador não encontra outros computadores ou não é encontrado por eles. Ele aparece quando a descoberta não consegue iniciar, quando este computador não consegue se anunciar ou quando não consegue escutar outros computadores. O aviso inclui o erro do sistema. Ele não indica que a sua biblioteca foi exposta e não desliga o compartilhamento.

Em um Mac, um erro No route to host ou de permissão geralmente significa que o macOS está bloqueando o acesso à rede local. Abra Ajustes do Sistema > Privacidade e Segurança > Rede Local e ative o Storyloom. Se você iniciou o aplicativo por outro aplicativo, como um editor, ative esse outro aplicativo. O aviso some em poucos segundos depois que o acesso é permitido. Se ele continuar, desligue e ligue o compartilhamento de novo.

Outros erros de descoberta costumam vir de outro programa usando a porta 47650, de um firewall ou da falta de conexão de rede. Feche o outro programa, permita este aplicativo no firewall ou conecte-se à rede local, e o aplicativo tenta de novo sozinho. Enquanto a descoberta estiver falhando, você ainda pode tentar Conectar por endereço.

### Acesso MCP {#mcp-access}

Os controles MCP do aplicativo leem e alteram perfis, conversas, memórias, modelos, downloads e configurações. O chat de configuração usa esses controles. A chave Permitir ferramentas externas neste computador decide se outras ferramentas deste computador também podem usá-los. Ela vem desligada. Enquanto está desligada, só os modelos do próprio aplicativo podem usar os controles, e o aplicativo não aceita conexões MCP.

O acesso MCP não é um serviço na nuvem e não é a Rede local. O servidor só escuta em 127.0.0.1, então outros computadores e a internet não conseguem se conectar a ele. Agentes na nuvem e chats hospedados não alcançam esse endereço.

1. Abra Configurações e escolha Acesso MCP.
2. Ative Permitir ferramentas externas neste computador e pressione Salvar configurações. O servidor inicia e mostra os dados de conexão.
3. Use os dados de conexão para adicionar o servidor à sua ferramenta. Mantenha este aplicativo aberto enquanto a ferramenta o usa.
4. Desative a chave ao terminar e pressione Salvar configurações. O servidor para.

Uma ferramenta conectada pode ver e alterar as mesmas coisas que o chat de configuração. Muitas ferramentas externas enviam o que leem ao próprio provedor. Os termos de privacidade dessa ferramenta valem para esses dados. Ferramentas que baixam, excluem ou alteram acessos primeiro pedem confirmação e só são executadas quando chamadas de novo com `confirm` igual a `true`. Leia o que a sua ferramenta vai fazer antes de concordar. O chat de configuração também pode mudar esta chave depois da sua confirmação.

Ligue quando quiser que um assistente externo configure ou gerencie o aplicativo por você. Deixe desligado quando usar apenas os modelos do próprio aplicativo. Se a página disser que o acesso MCP não pôde iniciar, desligue e ligue a chave de novo.

### Conectar uma ferramenta externa {#mcp-connection}

Os dados de conexão aparecem enquanto o acesso MCP está ligado. Cada valor tem um ícone Copiar.

- Endereço do servidor é o endereço Streamable HTTP do servidor. Dê ao servidor o nome `storyloom`. O endereço e o token continuam os mesmos depois de reiniciar o aplicativo, a menos que outro programa esteja usando aquela porta.
- Cabeçalho Authorization leva o token de acesso. Toda requisição precisa desse cabeçalho. Pressione o ícone Substituir token de acesso ao lado para criar um token novo. Ferramentas que usam o token antigo param de funcionar até você atualizar a configuração delas.
- Configuração para a sua ferramenta mostra uma configuração pronta. No Claude Code, execute o comando em um terminal deste computador. No Codex, adicione as linhas a `~/.codex/config.toml`. No Grok Build, adicione a entrada a `~/.cursor/mcp.json`, ou execute `grok mcp add --transport http storyloom` no terminal do Grok Build com o endereço do servidor e `--header` com o cabeçalho. Em Outro cliente MCP, use o JSON em um cliente que aceite servidores HTTP com cabeçalhos personalizados. Um cliente que só inicia comandos locais, como o Claude Desktop, precisa de uma ponte, como o `mcp-remote`.

### Mensagens {#messages}

Avisos curtos e erros aparecem no canto inferior esquerdo da janela e desaparecem sozinhos. Cada aviso curto tem um ícone Fechar. Pressione-o para dispensar aquele aviso. Quando outro aviso aparece, o mais novo fica embaixo e os avisos anteriores sobem. Um download de modelo mostra um [aviso de download](storyloom://help/downloads/download-notice) curto com Ver download, e o progresso fica em Arquivos de modelo. Um trabalho em andamento, como a geração de uma imagem, fica nessa mesma pilha até o trabalho terminar. As tarefas e os códigos de pareamento da [Rede local](storyloom://help/settings/local-network) também usam esta pilha. Um aviso de andamento não tem ícone Fechar. A geração de imagem mostra Preparando imagem e depois Gerando imagem com a etapa atual, quando o modelo informa. Pressione o ícone Parar geração da imagem nesse aviso de andamento para encerrar somente o processo da imagem. Quando a imagem fica pronta, o aviso de andamento sai e um aviso curto Imagem gerada aparece e depois desaparece. Esse aviso de conclusão pode ser fechado com o ícone Fechar. Uma confirmação ainda usa o modal do aplicativo e espera uma das ações. Cada ação mostra o nome ao lado do ícone, e Cancelar recebe o foco primeiro para que Enter não exclua nada por engano. Excluir perfil, excluir conversa, excluir configuração, excluir um arquivo de modelo, excluir um banco, excluir uma memória e excluir uma foto da galeria perguntam neste modal.

Uma imagem recusada mostra o motivo nesta pilha e fica até você fechá-la. O aviso da primeira abertura espera em um modal próprio até você reconhecê-lo.

### Segurança {#image-safety-rules}

**Não permitir personagens menores de idade** (`block_minor_profiles`) vem ativado. Impede salvar ou copiar um perfil de menor de 18 anos e iniciar ou continuar conversas com esse perfil, inclusive em grupo. As conversas existentes continuam disponíveis para leitura. Desative a opção para histórias em família com personagens menores de idade. Essa verificação não analisa a narração comum.

**Não permitir imagens de menores** (`block_minor_images`) também vem ativado. Verifica pedidos de imagens, inclusive idades nos perfis e termos reconhecidos em inglês e português. Para criar imagens adequadas à idade usando um perfil infantil, desative as duas opções. Imagens sexuais ou íntimas envolvendo menores continuam proibidas em qualquer configuração.

Em Configurações → Segurança, desmarque cada opção desejada, escolha Salvar e confirme cada alteração separadamente. Cancelar interrompe o salvamento. O MCP pode ativar essas proteções, mas só a interface do aplicativo pode confirmar a desativação. Cada computador aplica as próprias verificações.

A idade é opcional. Informe os anos completos, inclusive 0 para um bebê com menos de um ano. Se um perfil antigo tiver uma idade ambígua, ajuste o campo antes de usá-lo novamente. Uma idade em branco ou ambígua não comprova a maioridade para uma imagem íntima. O aplicativo considera o personagem escolhido e outros participantes que reconhece por nome ou identificador no pedido da imagem. Ele pode não identificar todas as pessoas pela descrição.

As [proteções da geração de imagens](storyloom://help/disclaimers/image-safety) são internas ao aplicativo. Elas não são configurações, então o JSON avançado e o MCP local não podem editá-las nem desligá-las. A proteção de menores, a de conteúdo íntimo sem consentimento, a de violência sexual e a recusa de fotos de referência ficam sempre ligadas.

**Bloquear classificações incertas** (`block_uncertain`) vem ativado em Configurações → Segurança. Só se aplica quando a proteção de conteúdo está ativa. Para permitir resultados incertos, desmarque a opção, escolha Salvar e confirme. Cancelar mantém o bloqueio. O MCP local pode ativar o bloqueio, mas não pode desativá-lo. Cada computador aplica sua própria configuração.

Com o bloqueio desligado, só se permite a dúvida explícita da proteção (resultado incerto ou controverso) sem categoria proibida ou desconhecida. Alguns modelos nunca dão esse resultado. As regras internas e as recusas explícitas continuam valendo. Um resultado inseguro sem categoria reconhecida bloqueia a geração. Se a resposta for inválida ou contraditória, há mais uma tentativa. Se continuar inválida, a geração para. Um serviço de proteção online pode receber o pedido duas vezes.

As antigas chaves `image_safety_enabled`, `image_safety_rules` e `reference_photo_rule` foram removidas. Se um `settings.json` antigo ainda as tiver, o aplicativo as ignora. O MCP as recusa como configurações desconhecidas.

O [idioma](storyloom://help/settings/language) que você usa escolhe a versão em inglês ou em português do Brasil da verificação. Um pedido em outro idioma usa as verificações compartilhadas. Toda versão aplica as mesmas recusas e reconhece termos em inglês e em português.

`safety_notice_ack` é `true` depois que você aceitou o aviso da primeira abertura. Para verificar também pedidos em outros idiomas, instale um [modelo de proteção de conteúdo](storyloom://help/model-setups/guard-settings). Um modelo de proteção de conteúdo que encontra conteúdo sexual em um pedido com uma foto que pode mostrar uma pessoa real recusa esse pedido.

### Permissões de provedores externos {#provider-permissions}

Ao escolher ou salvar um modelo de API ou de ferramenta de linha de comando, confira o provedor, a finalidade e os dados antes de permitir o acesso. Cancelar mantém o acesso bloqueado. Modelos locais dispensam permissão. Computadores pareados usam as [configurações da rede local](storyloom://help/settings/local-network).

Conversas incluem pedidos ao assistente, histórico, perfis, memórias e resultados de ferramentas. O reconhecimento envia imagens e texto. A geração de imagens pode enviar pedidos e fotos de referência. Áudio envia texto para síntese de fala. Vetores usam textos para indexação e pesquisa. A proteção online recebe pedidos de imagem e descrições relevantes dos personagens.

Configurações → Segurança lista as permissões. Revogar impede novos pedidos imediatamente. Isso não apaga dados já enviados. Para permitir novamente ou autorizar uma configuração antiga, escolha o modelo ou salve sua configuração. Outro provedor, finalidade ou endereço personalizado exige nova autorização. O MCP não pode conceder permissão, aceitar o aviso inicial, desativar nem substituir a proteção ativa.

### Avançado {#advanced}

Edite valores avançados só quando souber a chave. O tamanho da janela, a posição da janela e as larguras de coluna aparecem aqui. A janela e os divisores gravam esses valores. Salvar as configurações avançadas mantém o layout lembrado da janela e das colunas. O que cada valor JSON faz abre na Ajuda uma referência de cada valor, escrita no idioma do aplicativo.

O aviso de que uma conversa pode ficar armazenada quando um modelo ou provedor roda fora desta máquina está na Ajuda, em Avisos legais. Configurações não mostra esse aviso.

### Logs locais {#local-logs}

O Storyloom grava diagnósticos do aplicativo desktop, da linha de comando, das ferramentas MCP e das tarefas em segundo plano na pasta `logs` do diretório de dados. Cada linha de `storyloom.jsonl` é um registro JSON. Com a privacidade ativada, os registros mostram as operações e seu estado sem gravar seu conteúdo.

`log_level` controla quais eventos são registrados. `error` registra falhas. `warn` acrescenta avisos, como quando o processamento volta para este computador. `info` inclui operações rotineiras, `debug` inclui etapas internas, como a preparação de dados para o modelo, e `trace` inclui verificações frequentes, como consultas sobre o progresso dos downloads. A configuração de privacidade vale para todos os níveis. Aumentar o nível mantém o conteúdo privado oculto enquanto a privacidade dos logs estiver ativada.

Edite as chaves de log no JSON avançado e salve. Use `log_disable_privacy` com o valor `true` para incluir conteúdo privado. Os arquivos são de texto simples e podem conter conversas inteiras e prompts completos. Trate-os como dados privados das suas histórias. Operações que contêm credenciais e dados brutos de mídia ficam fora da captura de conteúdo. Registros maiores que 1 MiB preservam os metadados de diagnóstico e omitem o conteúdo.

`log_max_mib` é dividido entre `storyloom.jsonl` e `storyloom.previous.jsonl`. A rotação substitui o arquivo anterior pelo ativo. Um limite menor passa a valer na próxima gravação. Reativar a privacidade ou parar a gravação afeta os novos registros. Os arquivos existentes permanecem no disco até a rotação ou a exclusão manual.

### Modelos de prompt de imagem {#image-prompt-templates}

Os modelos de prompt de imagem são o texto que o aplicativo acrescenta a um pedido de imagem. Eles ficam no objeto `image_prompts` do JSON avançado, e cada um começa com o texto padrão do aplicativo. Eles cobrem as cenas feitas com fotos de referência, o estilo de arte, o estilo de fotografia e os prompts negativos, a aparência escrita do perfil e as imagens de cena das conversas.

Esses modelos não são regras de segurança. As [regras de segurança de imagens](storyloom://help/settings/image-safety-rules) continuam verificando o prompt final que os seus modelos produzem, e o modelo de proteção de conteúdo lê esse prompt completo.

Para mudar um modelo, abra Avançado em Configurações, edite o valor dele em `image_prompts` e salve. Mantenha os marcadores entre chaves, como `{scene}` para a cena pedida. Para voltar a um padrão, apague essa chave e salve. O link O que cada valor JSON faz lista todas as chaves. O MCP local altera esses valores com `save_settings`.

Mantenha os padrões, a menos que um modelo de imagem entenda mal o texto. Mude um modelo por vez e compare os resultados. Com os modelos de referência padrão, todas as fotos de referência são a mesma pessoa, e a cena tem exatamente uma pessoa, a menos que o seu prompt peça mais.

### Depuração do assistente {#helper-debug}

A Depuração do assistente mostra o assistente oculto de Configuração na área Avançado. Ela vem desligada. Ligue o interruptor ou defina `helper_debug` como `true` no JSON e depois salve. Você pode editar ou restaurar o nome, a descrição, o tom e os limites da persona do assistente, renomear ou limpar o chat do assistente e adicionar, editar ou excluir o que o assistente lembra. Excluir e restaurar pedem confirmação. Esse painel não leva o assistente para Perfis ou Memória, e desligá-lo oculta o painel de novo sem remover nada. Deixe desligado no uso normal.
