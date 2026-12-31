# Galeria {#gallery}

## O que é {#what-it-is}

A galeria é o conjunto de fotos guardado com um perfil. Ela tem dois grupos. Todas as mídias mostra o avatar e todas as imagens, vídeos e áudios salvos na galeria. Referência contém as imagens usadas para gerar novas imagens deste perfil, na galeria e na conversa.

O canto superior direito de cada item mostra o formato do arquivo salvo, como PNG ou JPEG.

A ordem em Referência define a prioridade, inclusive a do avatar.

O Qwen-Image-Edit-2509 e o Qwen-Image-Edit-2511 aceitam até três fotos de referência e precisam do projetor de visão Qwen2.5-VL. O Qwen Image Edit original e o Flux Kontext aceitam uma foto. O Qwen Image 2.1 aceita fotos de referência quando o projetor de visão correspondente está instalado. O Qwen Image 2.1 aceita até dez. O Ideogram 4.6 aceita várias fotos de referência sem projetor de visão, até que o tamanho somado delas alcance o limite de cerca de vinte fotos de 1024 × 1024. Fotos maiores ocupam mais desse espaço. Um modelo de imagem em outro computador recebe as oito primeiras. Quando há mais fotos do que o modelo aceita, o aplicativo usa as primeiras em Referência. Depois da geração, os [detalhes da imagem](storyloom://help/gallery/image-details) mostram quais fotos foram usadas, e a conversa mostra a mesma informação abaixo da imagem. Modelos que não aceitam fotos de referência geram a cena a partir de uma descrição escrita do momento e da aparência do personagem. Essa aparência é escrita em palavras simples, sem o nome do perfil e sem rótulos de campo como "Name:", que modelos de imagem podem desenhar como texto.

Quando um modelo usa fotos de referência, o aplicativo pede uma cena nova da mesma pessoa. O aplicativo diz ao modelo que todas as fotos de referência mostram essa mesma pessoa e que a cena tem exatamente uma pessoa, a menos que o seu prompt peça mais. A primeira foto fornece o rosto e a identidade, e as outras são vistas adicionais da mesma pessoa. Você pode editar esse texto nos [modelos de prompt de imagem](storyloom://help/settings/image-prompt-templates). A aparência escrita no perfil fica fora desse pedido, para que a semelhança venha das fotos. O aplicativo também desloca a semente da imagem para cada cena com referência, porque reutilizar a semente que criou uma foto tende a copiar a pose e o enquadramento dela. Com as configurações de imagem padrão, o Qwen Image 2.1 usa orientação 4,5 nessas cenas, e o Ideogram 4.6 mantém 12 passos e orientação 1.

Novas imagens da galeria passam pelas [proteções da geração de imagens](storyloom://help/disclaimers/image-safety). A foto de uma pessoa real em Referência não pode ser usada para imagens sexuais ou íntimas, enquanto um retrato ou cena com roupa continua funcionando. As [regras de segurança de imagens](storyloom://help/settings/image-safety-rules) são internas. O Storyloom verifica as duas marcas de IA antes de adicionar uma imagem à galeria. Se a marcação falhar, nenhuma imagem nova aparece. Imagens de menores são bloqueadas por padrão, mesmo quando personagens menores são permitidos nos chats. Para fotos comuns em família, consulte [Configurações → Segurança](storyloom://help/settings/image-safety-rules).

## O que não é {#what-it-is-not}

A galeria não é a transcrição da conversa. Uma imagem já enviada em uma conversa fica nessa conversa enquanto algum perfil ainda guardar essa foto.

A galeria não é a lista de modelos. Um modelo de imagem é uma configuração de modelo. Uma foto da galeria é uma imagem de referência.

Uma foto de referência não é automaticamente o avatar. A foto do perfil e o grupo Referência são escolhas separadas.

## Como usar {#how-to-use}

1. Abra o perfil e selecione a aba Galeria. A interrogação ao lado das notas no topo abre este tópico da Ajuda.
2. Pressione o ícone Adicionar imagens ao lado de Todas as mídias para enviar uma ou mais imagens. As imagens enviadas aparecem em Todas as mídias. O ícone fica disponível depois que o perfil é salvo. No Windows, este e os outros seletores de arquivo abrem a janela de arquivos do Windows.
3. Arraste uma imagem, inclusive o avatar, de Todas as mídias para Referência para usá-la em novas imagens. A imagem continua em Todas as mídias.
4. Arraste as imagens dentro de Referência para mudar a prioridade.
5. Arraste uma imagem de Referência de volta para Todas as mídias para deixar de usá-la como referência.
6. Use os botões de adicionar ou remover para escolher as imagens. Arraste e solte para mudar a ordem. As mudanças são salvas imediatamente.
7. Para tornar uma imagem da galeria a foto do perfil, pressione a foto no formulário de detalhes do perfil e use o ícone Escolher da galeria, ou clique com o botão direito na imagem e escolha Usar como foto do perfil. A imagem substitui a foto do perfil atual, fica em primeiro quando está em Referência e mantém a origem registrada para as verificações de segurança. Veja [Foto do perfil](storyloom://help/profiles/profile-photo).
8. Pressione um item da galeria para abri-lo em um modal no centro da tela. A galeria em si não se expande. O modal é o mesmo visualizador de mídia usado na conversa. O mesmo visualizador de mídia abre mídias da conversa, da galeria e dos avatares dos perfis. Para uma imagem, use os ícones Aumentar zoom e Diminuir zoom, e role para ver outras partes da imagem ampliada. O ícone Ajustar imagem à janela restaura a imagem inteira. O ícone Detalhes da imagem ao lado deles mostra o prompt, o modelo e as configurações do item. Para áudio ou vídeo, use os ícones Reproduzir e Pausar. Mova o controle deslizante ou use os ícones para retroceder ou avançar 5 segundos. Outros arquivos são mostrados como um link. Excluir foto fica nesse modal. O modal do aplicativo então pede confirmação. Excluir remove esse item desta galeria. O arquivo é removido quando nenhum outro perfil ainda o guarda. Uma imagem da conversa que usava esse arquivo então sai da conversa. Cancelar deixa o item como está.
9. Clique com o botão direito em um item da galeria ou da Referência, ou pressione Shift+F10 ou a tecla Menu sobre ele, para abrir o item, usá-lo como referência, mover ou remover uma referência, usar uma imagem como foto do perfil, ou excluí-lo.

Você pode mudar o pedido ou a quantidade de imagens e pressionar Gerar imagem de novo enquanto há trabalho em andamento. Cada solicitação guarda o perfil, o pedido e a quantidade que você enviou. O Storyloom processa solicitações da galeria, imagens de conversa e respostas na ordem de envio. Um aviso mostra quantas solicitações aguardam. Parar o lote atual mantém as imagens prontas e permite que a próxima solicitação comece. A fila dura até você fechar o Storyloom.

Enquanto uma imagem da galeria está sendo gerada, um aviso de andamento no canto inferior esquerdo da janela mostra Preparando imagem e depois Gerando imagem com a etapa atual, quando disponível. Pressione o ícone Parar geração da imagem nesse aviso para encerrar somente o processo da imagem. Quando a imagem fica pronta, esse aviso de andamento sai e um aviso curto Imagem gerada aparece na parte de baixo da pilha e depois desaparece. O aviso de andamento não tem ícone Fechar. O aviso Imagem gerada pode ser fechado com o ícone Fechar. O resumo do perfil não mostra uma segunda cópia desse estado.

## Como escolher opções {#how-to-choose}

Em Nova imagem, descreva o lugar, a ação ou a pose e o enquadramento, como corpo inteiro. Mude a roupa ali só quando a nova cena deve usar outra roupa.

Escolha fotos de referência que mostrem o personagem com clareza, inclusive a roupa e as partes do corpo que as cenas devem manter. Prefira fotos da mesma pessoa e coloque a foto mais nítida em primeiro.

Adicione a foto atual do perfil à Referência quando o avatar já for a referência certa. Adicione mais fotos à Referência quando uma imagem não mostrar o suficiente do personagem. Os detalhes de aparência e a descrição do perfil orientam modelos que não usam fotos de referência. Salve o perfil antes de gerar para que esses detalhes sejam usados.

Mantenha fotos sem relação fora de Referência. O aplicativo pede ao modelo de imagem que trate todas as fotos de referência como a mesma pessoa.

O uso ilegal de imagens, inclusive deepfakes, está na Ajuda, em Avisos legais. A tela da galeria não mostra esse aviso.

## Quantidade de imagens {#image-count}

Quantidade de imagens define quantas imagens da galeria um toque em Gerar imagem cria a partir do mesmo pedido. Não é uma forma de enviar vários arquivos; para isso, use o ícone Adicionar imagens.

Escolha um número de 1 a 8 abaixo do campo Nova imagem e pressione Gerar imagem. O número fica à direita da sua linha, ao lado de um botão de interrogação que abre esta seção. O aviso de andamento mostra qual imagem está sendo criada, como Imagem 2 de 4. As imagens são criadas uma após a outra, e cada uma aparece na galeria assim que fica pronta. Pressione o ícone Parar geração da imagem para cancelar a imagem em criação e o restante desse lote. As imagens já concluídas ficam na galeria. Isso também funciona com um modelo de imagem em outro computador da rede local. O assistente pode fazer o mesmo com a opção count de generate_gallery_image.

Mantenha 1 quando quiser um único resultado. Escolha algumas imagens para comparar variações do mesmo pedido. Cada imagem extra aumenta o tempo de geração.

## Detalhes da imagem {#image-details}

O ícone Detalhes da imagem, um i dentro de um círculo ao lado dos controles abaixo de um item da galeria, abre uma janela na frente da imagem com os detalhes salvos dela. O visualizador não mostra mais esses detalhes abaixo da imagem.

A janela mostra o prompt, a conversa de onde a imagem veio enquanto essa conversa existir e as fotos de referência usadas. Geração mostra o modelo de imagem, o computador que gerou a imagem, o executor, o dispositivo e o prompt final enviado ao modelo quando ele for diferente. Configurações usadas lista cada configuração que o executor usou naquela imagem, como passos, orientação, largura, altura, semente, amostrador, prompt negativo, estilo de arte, partes do modelo e modelos de prompt editados. Quando outro computador da rede local gerou a imagem, essas são as configurações que aquele computador realmente usou, que podem ser diferentes das suas.

Pressione o ícone Fechar detalhes da imagem ou Esc para voltar à imagem. A janela é somente leitura. Altere os valores das novas imagens em Configurações ou no perfil. Imagens enviadas não têm configurações de geração. Imagens feitas antes de esses detalhes serem salvos mostram apenas o que foi gravado no arquivo da imagem, se houver algo. O assistente pode ler os mesmos detalhes no campo generation de list_gallery.
