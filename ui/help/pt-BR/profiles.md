# Personagens {#profiles}

## O que é {#what-it-is}

Perfis guarda as pessoas do roleplay: o usuário que você interpreta e os personagens que respondem. Cada perfil guarda identidade, aparência, roupa, personalidade, fala, texto de sistema, primeira mensagem e uma foto. A lista pode mostrar todos os perfis, só os perfis de Usuário ou só os perfis de IA.

O formulário de detalhes à esquerda é onde esses dados são editados. A foto nesse formulário é a mesma imagem mostrada no resumo.
A idade é opcional. Informe os anos completos, inclusive 0 para um bebê com menos de um ano. Se um perfil antigo tiver uma idade ambígua, ajuste o campo antes de usá-lo novamente. Uma idade em branco ou ambígua não comprova a maioridade para uma imagem íntima. O aplicativo considera o personagem escolhido e outros participantes que reconhece por nome ou identificador no pedido da imagem. Ele pode não identificar todas as pessoas pela descrição.

[Proteções de personagens e imagens](storyloom://help/settings/image-safety-rules)

**Não permitir personagens menores de idade** (`block_minor_profiles`) vem ativado. Impede salvar ou copiar um perfil de menor de 18 anos e iniciar ou continuar conversas com esse perfil, inclusive em grupo. As conversas existentes continuam disponíveis para leitura. Desative a opção para histórias em família com personagens menores de idade. Essa verificação não analisa a narração comum.

## O que não é {#what-it-is-not}

Perfis não mostra os perfis ocultos de Configuração. Esses perfis servem só ao chat de configuração.

Perfis não é uma conversa. Escrever mensagens acontece em Conversas, depois que um personagem é anexado a uma conversa.

A foto do perfil não é a galeria. A foto é o avatar atual. Outras imagens, inclusive as fotos usadas como base para imagens de cena, ficam na galeria.

Um perfil não baixa modelos e não escolhe um modelo. Os perfis herdam o modelo de Conversa escolhido em Modelos. Um perfil salvo guarda nos dados qualquer escolha de configuração anterior.

Um perfil não edita memórias. Um perfil de IA só escolhe qual banco de memória usa. Um perfil humano não pode ter memória e não recebe um banco. Fatos e resumos são gerenciados em Memória.

Excluir um perfil não é excluir uma conversa. Uma conversa que usava o perfil excluído permanece na lista e ainda pode ser lida. Essa conversa fica bloqueada e não pode mais ser usada.

O filtro da lista não muda o tipo. Mostrar só Usuário ou só IA esconde as outras linhas. Isso não transforma um personagem em usuário, nem um usuário em personagem.

Depois que um perfil é criado, o tipo não pode mudar. Um perfil humano permanece humano, e um perfil de IA permanece IA. O controle Tipo fica bloqueado na tela de perfil.

## Como usar {#how-to-use}

1. Abra Personagens e pesquise por nome ou @identificador. Filtre por Todos, Sua persona ou Personagem de IA.
2. Escolha um personagem ou use o botão de adição para criar um personagem de IA ou sua própria persona.
3. Defina um identificador exclusivo para cada personagem de IA nas conversas em grupo.
4. Em Aparência, adicione, edite ou remova atributos. Confira a descrição na prévia do prompt.
5. Abra a Galeria para adicionar mídias e ordenar as imagens de referência por prioridade.
6. Salve o personagem. Abra Memória para revisar fatos e resumos.
7. Pressione o ícone Copiar no cabeçalho do perfil para duplicar o perfil, ou Salvar perfil para guardar as edições. O botão de excluir fica ao lado de Salvar perfil. Ele pergunta no modal do aplicativo antes de excluir. O resumo à direita só mostra os detalhes salvos. Em uma janela estreita, ele passa para baixo do formulário. Inicie uma conversa em Conversas.
8. Arraste o divisor para mudar a largura da lista de perfis. A última largura é salva.
9. Clique com o botão direito em um perfil da lista, ou pressione Shift+F10 ou a tecla Menu sobre ele, e escolha Abrir, Copiar ou Excluir. Clique com o botão direito na foto para gerenciar a foto, enviar uma ou escolher uma da galeria.

Clique no avatar no resumo do perfil ou em uma conversa para abri-lo no visualizador de mídia, onde você pode aumentar o zoom, diminuir o zoom e ajustar a imagem à janela.

## Como escolher opções {#how-to-choose}

### Foto do perfil {#profile-photo}

Escolher da galeria troca a foto do perfil por uma imagem já guardada na [galeria](storyloom://help/gallery/what-it-is) deste perfil. Isso não envia, não cria e não move uma imagem, e a imagem escolhida continua na galeria. Vídeos, áudios e outros arquivos ficam fora dessa escolha.

Pressione a foto no formulário de detalhes e depois o ícone Escolher da galeria ao lado de Enviar foto. Uma janela mostra as imagens da galeria deste perfil. Selecione uma para salvá-la imediatamente como foto do perfil. A foto atual aparece contornada quando veio dessa galeria. O ícone Fechar ou Esc deixa a foto como está. O ícone aparece só em um perfil salvo. Quando a galeria não tem imagens, adicione algumas na aba Galeria ou use Enviar foto.

Você também pode clicar com o botão direito em uma imagem na aba Galeria, ou pressionar Shift+F10 ou a tecla Menu sobre ela, e escolher Usar como foto do perfil. Essa opção faz o mesmo e substitui a foto do perfil atual.

Se o avatar ou a imagem escolhida estiver em Referência, a nova foto do perfil é a primeira referência. A imagem do avatar anterior continua em Todas as mídias quando veio da galeria. Excluir a imagem escolhida da galeria também limpa a foto do perfil quando nenhum outro perfil guarda esse arquivo.

A imagem escolhida mantém a origem registrada. Uma foto enviada, ou uma imagem feita a partir de uma, continua sendo tratada como possível foto de uma pessoa real pelas [proteções da geração de imagens](storyloom://help/disclaimers/image-safety).

Use Escolher da galeria para uma imagem já salva com o perfil. Use Enviar foto para um arquivo do seu computador. Esse ícone abre o mesmo tipo de seletor de arquivo de Adicionar imagens na galeria, e a linha abaixo dele mostra o arquivo escolhido. Em um perfil novo, a foto é salva quando você pressiona Salvar perfil. Prefira uma imagem nítida e de frente para o avatar. O assistente pode fazer o mesmo com set_profile_avatar_from_gallery, usando um id de list_gallery.

### Geração {#conversation-tab}

Para personagens de IA, escolha o estilo de escrita, as descrições de cena e a frequência de mídia. Selecione a opção de herdar das [configurações de conversa](storyloom://help/settings/conversation) para acompanhar as alterações. Sua persona mantém apenas as preferências de imagem nesta aba.

Escolha o estilo artístico e confira as referências. A cena vem da conversa. Para trocar o modelo, abra Modelos.

### Excluir perfil {#delete-profile}

O botão de excluir fica no cabeçalho do perfil, ao lado de Salvar perfil. Ele aparece só para um perfil salvo. O aplicativo pergunta antes de excluir. Se uma conversa usa o perfil, a pergunta avisa que a conversa ficará bloqueada e não poderá mais ser usada. Confirmar exclui o perfil e as memórias dele. A conversa permanece, em modo somente leitura. Cancelar deixa o perfil como está.

Escolha Usuário para a pessoa que você interpreta. Escolha IA para alguém que o modelo vai interpretar. Faça essa escolha ao criar o perfil. Depois disso, o tipo fica fixo.

Escolha Todos na lista quando quiser todos os perfis. Escolha Usuário para ver só as pessoas que você interpreta. Escolha IA para ver só os personagens. O filtro muda a lista. Ele não muda o tipo de um perfil.

Ative Aplicar texto de sistema quando o texto de sistema do perfil deve ser enviado ao modelo. Ative Aplicar primeira mensagem quando uma conversa nova deve abrir com essa primeira mensagem.

Escreva detalhes físicos nos campos de Aparência quando as descrições de cena devem seguir um porte, rosto, cabelo e roupa específicos. Deixe um campo em branco quando o modelo puder inventar esse detalhe.

Use Etiquetas para marcar um perfil para filtrar depois. As etiquetas não mudam o que o modelo recebe, a menos que essas palavras também apareçam no texto do perfil.

Em um perfil de IA, escolha o próprio banco daquele personagem quando ele deve guardar memórias separadas. Escolha um banco compartilhado quando outro perfil de IA deve ver os mesmos fatos e resumos. Uma memória nova em um banco compartilhado fica visível para todos os perfis de IA que o usam. Um perfil humano não pode escolher um banco.

Os avisos sobre uso ilegal, inclusive deepfakes, estão na Ajuda, em Avisos legais. Os controles da foto do perfil não os mostram. As imagens feitas a partir deste perfil passam pelas [proteções da geração de imagens](storyloom://help/disclaimers/image-safety).
