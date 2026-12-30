# Arquivos de modelo {#downloads}

## O que é {#what-it-is}

Arquivos de modelo é a tela de arquivos em Modelos. Ela mostra quanto espaço em disco os modelos baixados usam, arquivos em download, arquivos que já estão aqui e arquivos que uma configuração ainda precisa e que não estão mais neste computador. Cada download mostra o nome do arquivo, a quantidade recebida e os controles que se aplicam ao estado: pausar, retomar, parar e cancelar. Um download concluído fica nessa lista só por um instante e depois o arquivo aparece com os arquivos que já estão neste computador.

Cada arquivo que já está aqui é uma linha. O nome do modelo vem primeiro, depois os ícones pequenos de capacidade. O tipo, se o arquivo está instalado, o tamanho e os botões de ação ficam à direita dessa mesma linha. Abaixo do nome aparece o endereço do repositório no Hugging Face quando o arquivo tem um.

Um modelo de imagem que precisa de mais de um arquivo lista as partes abaixo dessa linha: o transformer, o codificador de texto e o VAE. Uma parte ausente pode ser baixada depois que você confirma, ou escolhida em um arquivo que já está neste computador. Qualquer parte pode ser trocada com a sua lista de arquivos ou o ícone de pasta, e aqui a mudança vale na hora. O download da parte aparece com as outras transferências, com a quantidade recebida e pausar, retomar, parar e cancelar. Um modelo completo como o SD-Turbo continua em uma linha.

Abrir um arquivo mostra o arquivo, o tamanho e o que ele consegue fazer.

## O que não é {#what-it-is-not}

Arquivos de modelo não é a lista de Modelos. Modelos lista configurações. Um arquivo de conversa fica utilizável em uma configuração depois que chega.

Arquivos de modelo não é onde você escolhe um modelo novo. Escolha uma das [opções de modelo](storyloom://help/model-setups/model-options) em Modelos, e a transferência aparece aqui.

O total em disco é o tamanho dos arquivos que já estão aqui. Ele não inclui uma transferência que ainda não terminou.

Pausar não é cancelar. Um download pausado, parado ou que falhou mantém os bytes já recebidos. Cancelar remove esses bytes.

Parar não é o mesmo que pausar. Parar encerra a transferência atual e mantém o que já chegou.

Um download concluído não permanece em Downloads. Depois da confirmação curta, o arquivo passa a ficar com os arquivos que já estão aqui.

## Como usar {#how-to-use}

1. Inicie um download em um tipo de modelo em Modelos.
2. Pressione Ver download no aviso que aparece, ou abra Modelos e depois Arquivos de modelo, para acompanhar a transferência e ver o espaço em disco usado. Quando o download terminar, espere um instante para o arquivo passar aos arquivos que já estão aqui.
3. Use os filtros de capacidade para manter só os arquivos que atendem a texto, imagem, ferramentas, geração de imagem ou embeddings.
4. Pause quando quiser continuar depois.
5. Retome um download pausado ou parado, ou tente de novo um download que falhou. O download continua a partir dos bytes que já estão aqui.
6. Cancele quando o arquivo não deve continuar e os bytes parciais puderem ser apagados.
7. Abra um arquivo que já está aqui para ver o tamanho e as capacidades. Se um modelo de imagem estiver sem o codificador de texto ou o VAE, use a linha da parte abaixo desse arquivo para confirmar um download ou escolher um arquivo neste computador.
8. Leia o endereço do Hugging Face abaixo de um arquivo para ver de onde ele veio.
9. Baixe de novo quando uma configuração ainda precisar de um arquivo que não está mais neste computador.
10. Exclua um arquivo ou um download quando ele deve sair deste computador. O modal do aplicativo pergunta primeiro.
11. Clique com o botão direito em um download ou em uma linha de arquivo de modelo, ou pressione Shift+F10 ou a tecla Menu em um dos botões dela, e escolha uma das ações que essa linha mostra.

## Como escolher opções {#how-to-choose}

Filtre por Texto quando o arquivo deve executar um modelo de conversa ou de resumo.

Filtre por Imagem quando o arquivo deve ler fotos.

Filtre por Ferramentas quando o arquivo deve chamar ferramentas.

Filtre por Geração de imagem quando o arquivo desenha imagens.

Filtre por Embeddings quando o arquivo transforma texto em vetores para a busca de memória.

Prefira um arquivo quantizado que caiba na memória. Uma quantização menor baixa mais cedo e usa menos RAM, com alguma perda de qualidade. Uma quantização maior guarda mais qualidade e precisa de mais memória e disco.

Pause um download grande quando precisar da rede ou do disco para outra coisa. Cancele quando tiver escolhido o arquivo errado.

Se vários arquivos do mesmo modelo estiverem listados, escolha uma quantização e um formato. Baixar todas as variantes enche o disco sem acrescentar uma família nova de modelo.

Uma tabela PLE não é um modelo de conversa. Os downloads pulam esses arquivos. Um repositório que só tem uma tabela PLE não é oferecido como modelo de conversa GGUF.

## Retomar um download {#resume-download}

Retomar continua um download de modelo interrompido a partir dos bytes já salvos neste computador. Depois de uma pausa, uma parada, uma falha, uma queda de conexão ou o fechamento do aplicativo, iniciar o mesmo download de novo pede ao servidor só o restante. A barra de progresso começa de onde parou, e uma nota abaixo do download diz quanto foi mantido.

Em um modelo com vários arquivos, os arquivos que já terminaram ficam, e o arquivo inacabado continua a partir dos bytes salvos. Isso inclui arquivos dentro de pastas de um repositório. Retomar em Arquivos de modelo mantém o arquivo do repositório que você escolheu primeiro, e uma parte de imagem mantém a parte escolhida primeiro.

Retomar não continua um download que você cancelou ou excluiu. Se o servidor não puder enviar o restante de um arquivo, ou se a parte salva não corresponder ao tamanho esperado agora, só esse arquivo recomeça do início, e a nota indica o arquivo e o motivo.

Deixe um download interrompido na lista quando ainda quiser o arquivo. Exclua-o, ou cancele e tente de novo, quando quiser começar do zero.

## Link do modelo {#model-link}

O endereço do Hugging Face abaixo de um arquivo de modelo mostra de qual repositório esse arquivo veio. Pressione-o para abrir esse repositório na [Busca de modelos](storyloom://help/search/how-to-use).

Use para ler o cartão do modelo ou baixar outro arquivo do mesmo repositório. A seta de voltar retorna a Arquivos de modelo.

## Aviso de download {#download-notice}

Quando um download de modelo começa ou é retomado, um aviso curto no canto inferior esquerdo da janela dá o nome do download e oferece Ver download. Isso vale para downloads em Modelos e em Arquivos de modelo, partes de modelos de imagem, o modelo local de fala e o modelo de embeddings da memória.

Ver download abre Arquivos de modelo dentro do aplicativo, onde o download mostra o progresso e os controles. O aviso em si não mostra o progresso, e fechá-lo ou deixá-lo sumir não pausa nem para o download.

O aviso desaparece depois de cerca de 4 segundos, como os outros avisos curtos. Pressione o ícone Fechar para dispensá-lo antes. Use Ver download quando quiser acompanhar a transferência na hora, ou abra Arquivos de modelo depois em Modelos enquanto o download continua.
