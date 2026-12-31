# Conversas {#chats}

## O que é {#what-it-is}

Conversas é a área da conversa. O painel da esquerda lista as conversas. O painel do meio mostra a conversa atual. O painel da direita guarda as configurações da conversa, as linhas fixadas e a busca no histórico.

Uma conversa pertence a um perfil de usuário e a um ou mais personagens. As respostas são escritas pelo modelo do personagem que você escolheu. Configurações > Tipos e tamanho das respostas escolhe o estilo e a meta de caracteres dessas respostas. Uma resposta é um turno do personagem. O aplicativo guarda a transcrição, os arquivos que você compartilha e as configurações que valem só nesta conversa.

## O que não é {#what-it-is-not}

Conversas não é o lugar para editar a identidade, a aparência ou o conjunto de fotos de um personagem. Isso fica em Perfis.

Conversas não é o lugar para criar, renomear ou editar bancos de memória. Fatos e resumos ficam em Memória. Uma conversa ainda pode buscar o próprio histórico.

Conversas não é o catálogo de modelos. Instalar, baixar ou escolher o modelo de Conversa acontece em Modelos e em Configurações. O personagem usa esse modelo de Conversa.

As configurações da conversa não são padrões globais. Mudá-las aqui afeta somente esta conversa.

Excluir uma conversa não é o mesmo que excluir as memórias dela. O aplicativo pergunta se as memórias escritas a partir dessa conversa também devem ser excluídas. As fotos da galeria ficam com a galeria do perfil.

A lista de conversas não inclui o chat de configuração. Abra esse chat pelo ícone Assistente na barra da extrema esquerda.

Se um perfil usado por uma conversa for excluído, essa conversa permanece na lista e ainda pode ser lida. Ela fica bloqueada e não pode mais ser usada.

## Como usar {#how-to-use}

1. Abra Conversas na barra superior.
2. Use o botão de adição. Escolha sua persona e de um a três personagens de IA. Em grupo, digite @ para escolher quem responde.
3. Digite uma mensagem e pressione Enter ou Enviar. Shift+Enter adiciona uma linha, e a caixa de mensagem cresce enquanto você digita. Se o teclado ainda estiver compondo um caractere, Enter termina esse caractere primeiro. Logo acima da barra de mensagem, a conversa mostra Carregando o modelo com a porcentagem da carga enquanto o modelo carrega, e depois Pensando quando o modelo está pronto e a resposta ainda não começou. Parar aparece só enquanto essa resposta está carregando ou sendo gerada. Então o personagem responde à mensagem mais recente na primeira pessoa. Mensagens curtas também recebem essa resposta. A resposta fica em um turno do personagem e para se o modelo começar a escrever as suas falas, o rótulo de outro falante, ou a mesma linha de novo. O texto de roleplay fica em itálico roxo mais claro. Um trecho de cena mantém os asteriscos e fica mais claro que essa linha, mais perto do branco nos dois balões no Ocean e mais escuro no balão do personagem no Porcelain. O texto escrito como **negrito** fica mais forte que a linha ao redor.
4. Anexe um documento ou uma foto quando a resposta deve usar um arquivo. Documentos ficam na mensagem. Fotos ficam disponíveis para o modelo quando o modelo consegue ler imagens.
5. Use Responder para continuar a partir de uma mensagem anterior, ou os controles de edição em uma linha do usuário ou do assistente para reescrever essa linha e continuar dali. A caixa de edição tem um ícone de confirmação para salvar o novo texto e um ícone de X para deixar a linha como estava.
6. Fixe uma linha quando ela deve permanecer visível no painel lateral.
7. Abra uma conversa e pressione o botão de excluir no topo dessa conversa. O modal do aplicativo pergunta. Escolha Excluir conversa e memórias, Excluir conversa e manter memórias, ou Cancelar.
8. Abra Detalhes para consultar o personagem. Fixe o painel para mantê-lo ao lado da conversa.
9. A barra lateral mostra o uso recente de recursos. No macOS e Linux, a CPU e a memória do aplicativo incluem subprocessos. O uso da GPU considera todo o sistema. Um traço indica que a medida está indisponível.
10. Clique com o botão direito em uma conversa, uma mensagem ou a mídia dela para abrir um menu com as ações que esse item já tem. Veja Menus de contexto.

## Como escolher opções {#how-to-choose}

### Menus de contexto {#context-menus}

Um menu de contexto reúne as ações que uma conversa, uma mensagem ou uma mídia da conversa já tem. Ele não acrescenta ações novas. Clique com o botão direito no item, ou coloque o foco nele e pressione Shift+F10 ou a tecla Menu. Mova-se com as setas, escolha com Enter e feche com Esc. Enquanto você edita uma mensagem, o campo de texto mantém o menu de edição habitual.

Em uma conversa da lista, escolha Abrir, Renomear para ir ao nome da conversa, Configurações do chat ou Excluir. Em uma mensagem, escolha Editar, Ramificar, Voltar ou Gerar de novo quando esses botões aparecem. Em uma mídia da conversa, escolha Abrir, ou Aceitar imagem quando a imagem ainda espera aprovação. O visualizador de mídia oferece do mesmo jeito os controles de reprodução, zoom e Fechar.

### Estado da resposta {#reply-status}

Você pode enviar outra mensagem, pedir uma resposta ou solicitar uma imagem da conversa enquanto há uma geração em andamento. A conversa Configuração também aceita mensagens na fila. O Storyloom inicia essas solicitações e os lotes da galeria na ordem de envio, usando a conversa de onde você enviou cada solicitação. O aviso na parte inferior da janela principal mostra quantas solicitações aguardam. Parar encerra a solicitação ativa. A próxima solicitação pode então começar. Fechar o Storyloom limpa a fila.

Carregando o modelo aparece enquanto o modelo do personagem carrega. A porcentagem sobe enquanto o modelo carrega e chega a 100 quando o modelo está pronto. Pensando aparece em seguida, enquanto a resposta ainda não começou. O estado some quando o texto da resposta começa. Se o arquivo não puder carregar, a carga para e a conversa mostra o erro. Uma tabela PLE não é um modelo de conversa, então uma configuração que aponta para ela não consegue responder. Depois de uma resposta, o modelo fica na memória por cinco minutos, para a próxima resposta não carregá-lo de novo. Enquanto um modelo local está carregado, o círculo acima dos ícones da máquina na barra da extrema esquerda se preenche com essa memória. Passe o ponteiro sobre o círculo para ver a memória do modelo e a RAM disponível. Quando o aplicativo fecha, esse modelo carregado e os processos auxiliares param. Se o aplicativo travar, a próxima abertura para os processos que sobraram deste aplicativo.

### Parar {#stop}

Parar aparece só enquanto uma resposta está carregando ou sendo gerada. Pressione para encerrar essa resposta. Parar fica oculto quando a conversa está parada.

### Chat de configuração {#helper-chat}

O chat de configuração ajuda você a configurar o aplicativo. Ele se chama Configuração, ou Setup em inglês. Ele fica em um painel flutuante próprio, então não aparece na lista de conversas e pode ser usado em qualquer tela.

1. Abra Assistente na barra superior. Em Modelos, selecione Assistente para escolher um modelo separado ou herdar o modelo de conversa.
2. Digite uma mensagem e pressione Enter ou a seta Enviar. Você também pode usar o ícone de microfone. A barra de mensagem funciona como a das outras conversas: Shift+Enter adiciona uma linha e a caixa cresce enquanto você digita.
3. Fixe o assistente para mantê-lo ao lado da área de trabalho. Use o alfinete riscado para desafixá-lo.
4. Pressione o ícone de lápis na barra de cima para renomear o chat e depois pressione Enter. Escape mantém o nome anterior.
5. Use os ícones abaixo de uma mensagem para editá-la, voltar até ela ou gerar a resposta de novo. A edição usa a mesma caixa, o mesmo ícone de confirmação e o mesmo ícone de X das outras conversas.
6. Pressione o ícone Abrir em uma janela própria para levar o chat a uma janela separada. Você pode arrastar essa janela para qualquer lugar da tela, fora do aplicativo.
7. Pressione o ícone Voltar para o aplicativo nessa janela, ou o ícone Assistente na barra, para trazer o chat de volta ao painel flutuante.
8. Feche o painel com o ícone Fechar assistente, com Esc ou com o ícone Assistente. Feche a janela separada com o ícone Fechar assistente ou com o botão de fechar da própria janela.

O painel flutuante e a janela separada mostram a mesma conversa e nunca ficam abertos juntos. Abrir um fecha o outro. Fechar a janela separada fecha o chat de configuração por completo. Pressione o ícone Assistente para abri-lo de novo.

Use o painel flutuante quando quiser uma ajuda rápida enquanto trabalha no aplicativo. Use a janela separada quando quiser ver o aplicativo inteiro e o assistente lado a lado.

O chat de configuração não é uma conversa de roleplay. Ele não tem painel do personagem, configurações do chat nem botão de imagem. Os perfis de usuário e de ajuda ficam ocultos, então não aparecem em Perfis, nas escolhas de nova conversa nem no painel do personagem. O assistente guarda uma memória privada do que funcionou e do que falhou: modelos que rodaram ou falharam, partes de modelo que faltam, mudanças que ele fez e escolhas que você confirmou. Essa memória fica fora da tela Memória e só o assistente a usa. Para vê-la ou alterá-la, ligue Depuração do assistente em Configurações > Avançado. Ele não pode ser excluído, ramificado nem copiado para um segundo chat de configuração. As respostas seguem o idioma do aplicativo. Se nenhum modelo de texto estiver instalado, o chat diz isso e mostra um link para Conversa em Modelos. Um download, uma instalação ou uma exclusão espera até você responder sim. Depois, o chat informa brevemente se essa ação foi concluída. A busca na web usa os provedores ligados em Configurações > Busca na web. O DuckDuckGo vem ligado. Se a busca na web estiver desligada, a busca diz isso. O chat pode ler uma página https de documentação como texto. As conversas de roleplay não usam essas ferramentas de gerenciamento.

Peça ao assistente para criar ou editar um perfil, listar os modelos que você tem ou mostrar quais modelos estão sem alguma parte. Ele também pode mudar qualquer configuração, escolher o modelo de conversa, reconhecimento de imagem, geração de imagem ou embeddings de memória e gerenciar configurações de modelo, bancos de memória, fotos da galeria e downloads. Ele pode listar as [opções de modelo](storyloom://help/model-setups/model-options) do aplicativo e baixar e configurar a opção que você pedir, como um modelo de conversa Folgado, Equilibrado ou Quase todo o computador, ou um modelo Recomendado, Pequeno ou Extrapequeno de outro tipo. Ele pode baixar ou escolher as partes que faltam em um modelo de imagem e pausar, parar, retomar ou cancelar um download. O assistente fala com o seu modelo de conversa pelo modelo de chat e pela chamada de ferramentas desse modelo, com pelo menos 16.384 tokens de contexto de trabalho quando o modelo aceita. Para um modelo de imagem incompleto, ele verifica as partes e lista os arquivos sugeridos, com os tamanhos, antes de você confirmar. As mudanças que ele faz aparecem no aplicativo depois da resposta. As respostas podem incluir [links do aplicativo](storyloom://help/links/setup-links) que abrem e destacam a parte do aplicativo mencionada.

### Fala para texto {#speech-to-text}

O ícone de microfone ao lado da caixa de mensagem transforma o que você fala em texto. O mesmo ícone fica no chat de configuração. Pressione, fale e pressione de novo para parar. O texto é adicionado à entrada, então você pode editá-lo antes de enviar. A gravação para sozinha depois de dois minutos. A fala para texto não envia a mensagem por você e não guarda a gravação. Quando há outra geração em andamento, a transcrição aguarda a vez.

O aplicativo usa o reconhecimento de fala do sistema operacional quando ele existe, no macOS e no Windows. Permita o acesso ao microfone e ao reconhecimento de fala quando o sistema pedir. Se nenhuma palavra for reconhecida, o aplicativo avisa e continua usando o mesmo mecanismo. Quando o sistema não tem reconhecimento de fala, ou ele falha, o aplicativo oferece baixar o modelo local Cohere Transcribe 2.0 Nano. Em um Mac com Apple silicon ele roda no MLX-Audio e tem cerca de 570 MB. Em outros computadores ele roda no llama.cpp e tem cerca de 470 MB. O reconhecimento de fala do Windows não tem português, então o português usa o modelo local ali. O idioma segue o idioma do aplicativo, a menos que você mude Idioma da fala na página Áudio de Modelos. Para escolher o mecanismo, defina `speech_engine` em Configurações > Avançado como `auto`, `os` ou `local`. Deixe `auto`, a menos que queira forçar um mecanismo. Quando o download do modelo local começa, um [aviso de download](storyloom://help/downloads/download-notice) curto oferece Ver download para acompanhá-lo em Arquivos de modelo.

### Excluir conversa {#delete-chat}

O botão de excluir fica no topo da conversa aberta. O modal do aplicativo pergunta. Excluir conversa e memórias remove a conversa e as memórias escritas a partir dela. Excluir conversa e manter memórias remove a conversa e deixa essas memórias no banco. Cancelar deixa a conversa como está. As fotos da galeria ficam com a galeria do perfil. Avisos e outras confirmações usam o mesmo modal.

### Configurações da conversa {#chat-settings}

Nas configurações da conversa, escolha o estilo da conversa, as descrições de cena e o envio de mídia desta conversa. Deixe um campo em Herdar quando esta conversa deve seguir Configurações. Pressione Salvar as configurações da conversa para guardar a mudança. Cada opção é uma linha com o nome à esquerda e a lista à direita, no mesmo formato da aba Conversa do perfil. Para renomear a conversa, digite em Nome do chat e pressione Enter ou o ícone Renomear ao lado.

Mensagens curtas mantêm as respostas breves. Escrita longa de cena deixa a resposta descrever a cena. Descrições de cena ligadas deixam a resposta incluir a cena. O personagem responde a essa cena com a própria voz. O envio de mídia controla com que frequência uma resposta pode incluir uma imagem. O texto de roleplay permanece em itálico roxo mais claro no Ocean e no Porcelain. Um trecho de cena mantém os asteriscos e aparece mais claro que essa linha. O texto escrito como **negrito** aparece mais forte que as palavras ao redor.

As imagens de uma conversa passam pelas [proteções da geração de imagens](storyloom://help/disclaimers/image-safety). Se uma imagem for recusada, um aviso diz o motivo e nenhuma imagem é feita.

O resumo e a extração de memória seguem a configuração de modelo do personagem. Ligue ou desligue esses interruptores na configuração. A resposta usa os fatos duradouros que combinam com a mensagem quando o personagem tem um banco de memória. Uma resposta, uma pergunta que já está na conversa, uma ação passageira ou um momento de cena não é anexado de novo como memória para a próxima resposta. Um fato duradouro continua disponível depois que a conversa segue. Quando a mensagem pergunta o que era verdade antes, a resposta também recebe o fato anterior, marcado como Passado. Se um detalhe necessário falta na memória, a conversa pode recuperá-lo nas mensagens anteriores.

Em todas as imagens de cena, um modelo que aceita imagens de referência usa as fotos do grupo Referência da galeria do personagem, em ordem de prioridade, para criar uma cena nova de corpo inteiro da mesma pessoa, e mostra abaixo da imagem quais fotos foram usadas. Isso também acontece quando a conversa não menciona o personagem pelo nome. Outros modelos geram a cena a partir de uma descrição escrita completa do momento atual e da aparência do personagem, escrita em palavras simples e sem rótulos de campo. Uma imagem de cena é uma visão completa do momento atual. Por padrão, uma cena feita com fotos de referência mostra exatamente uma pessoa, a menos que o momento peça mais. Você pode editar o texto que o aplicativo acrescenta às imagens de cena nos [modelos de prompt de imagem](storyloom://help/settings/image-prompt-templates).

As imagens são geradas em segundo plano, então você pode continuar usando o aplicativo. O estado aparece em um aviso de andamento no canto inferior esquerdo da janela. Ele começa com Preparando imagem e depois mostra Gerando imagem, etapa N de M quando o modelo de imagem informa as etapas, ou Gerando imagem quando não informa. Pressione o ícone Parar geração da imagem nesse aviso para encerrar somente o processo da imagem. Se uma resposta estiver em andamento, o estado dela continua acima da barra de mensagem. Se você abrir outra conversa, o estado da imagem incluirá o nome da conversa que iniciou a imagem. Quando a imagem fica pronta, o aviso de andamento sai e um aviso curto Imagem gerada aparece na parte de baixo da pilha e depois desaparece. O aviso de andamento não tem ícone Fechar. O aviso Imagem gerada pode ser fechado com o ícone Fechar. A geração também para após 10 minutos em uma GPU ou 30 minutos em uma CPU. O Qwen Image Edit e qualquer imagem feita com fotos de referência podem funcionar por até 30 minutos em uma GPU. Se a geração falhar, o aplicativo mostrará um erro curto.

Se uma resposta ou uma imagem precisar esperar, o estado mostra **Aguardando outros trabalhos do modelo** ou **Aguardando memória disponível**. O trabalho começa automaticamente quando o trabalho anterior termina ou há memória suficiente. Você pode parar a solicitação ativa enquanto ela aguarda recursos do modelo.

### Visualizar mídia da conversa {#chat-media}

Clique em uma imagem, um áudio ou um vídeo em uma mensagem da conversa para abri-lo em um modal. O mesmo visualizador de mídia abre mídias da conversa, da galeria e dos avatares dos perfis. Para uma imagem, use os ícones Aumentar zoom e Diminuir zoom, e role para ver outras partes da imagem ampliada. O ícone Ajustar imagem à janela restaura a imagem inteira. Para áudio ou vídeo, use os ícones Reproduzir e Pausar. Mova o controle deslizante ou use os ícones para retroceder ou avançar 5 segundos. Pressione Fechar visualizador de mídia, pressione Escape ou clique fora do modal para voltar à mesma conversa. Fechar o modal interrompe a reprodução. O modal apenas exibe a mídia; ele não a altera nem a exclui. Use a galeria para gerenciar a mídia salva.

Os avisos sobre conversas armazenadas, uso ilegal, deepfakes e modelos estão na Ajuda, em Avisos legais. Eles não aparecem sob a barra de mensagem.
