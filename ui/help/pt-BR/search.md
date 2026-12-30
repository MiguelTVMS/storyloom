# Busca de modelos {#search}

## O que é {#what-it-is}

A Busca de modelos encontra modelos de um tipo nos seus [provedores](storyloom://help/models/providers). Ela abre a partir de uma página de modelo e fica limitada ao tipo daquela página. Por exemplo, buscar Qwen em Conversa procura no Hugging Face quando Local está ligado e em todos os outros provedores que oferecem modelos de conversa.

Abrir a Busca de modelos mostra sugestões para aquele tipo antes de você digitar. As sugestões locais vêm das [opções de modelo](storyloom://help/model-setups/model-options) do aplicativo e das recomendações do Hugging Face, que ficam em cache e são atualizadas de tempos em tempos. Abrir um resultado do Hugging Face mostra o cartão do modelo e os arquivos que podem ser baixados.

Todo resultado mostra o nome do modelo, o provedor, um resumo curto e o que acontece ao escolhê-lo. Os resultados do Hugging Face também mostram downloads, curtidas, a data de atualização e o formato. O resumo deles traz uma ou duas frases do README de quem publicou, em texto simples.

Enquanto uma busca está em andamento, um indicador de carregamento ocupa a área onde os resultados vão aparecer.

Os resultados de uma busca no Hugging Face ficam em cache por uma hora. Repetir a mesma consulta para o mesmo tipo, formato, ordenação e filtros nesse intervalo reutiliza os resultados salvos em vez de consultar o Hugging Face de novo. O assistente de Configuração compartilha esse cache com o aplicativo.

A Busca de modelos mantém a última consulta, os filtros, os resultados e o modelo selecionado quando você volta ao mesmo tipo. Buscar outro tipo começa do zero. Tudo é apagado quando o aplicativo é fechado.

O README abaixo de um resultado aberto é o cartão do modelo, escrito por quem o publicou. Ele aparece formatado, com títulos, parágrafos, listas, tabelas, código, links e imagens.

## O que não é {#what-it-is-not}

A Busca de modelos não é a lista de modelos instalados. Um repositório no Hugging Face não fica local até que um arquivo seja baixado.

A lista recomendada que abre com a Busca de modelos não é o catálogo completo do Hugging Face. Se um modelo não estiver ali, digite uma consulta.

Uma contagem de curtidas não é uma nota de qualidade para roleplay. É um sinal de popularidade.

O resumo de um resultado não é o cartão completo do modelo. Títulos, fileiras de links, selos e avisos como uma nota sobre um repositório complementar ficam de fora. Quando o README não tem uma descrição aproveitável, o resumo mostra a tarefa do modelo.

Uma recomendação em cache não é um ranking ao vivo. O cache é reutilizado até ficar antigo o bastante para atualizar.

Resultados de busca em cache não são ao vivo. Um modelo publicado na última hora pode não aparecer até esse cache expirar.

O estado da tela mantido enquanto você navega não é salvo de forma permanente. Depois que o aplicativo é fechado, a Busca de modelos recomeça com as recomendações.

O README não é documentação do aplicativo, e os comandos e números dele são afirmações de quem publicou o modelo. Ele fica no idioma em que foi escrito. Scripts e HTML inseguro são removidos antes de ele ser exibido.

## Como usar {#how-to-use}

1. Abra um tipo de modelo em Modelos e pressione o ícone de busca no topo da página. Sugestões para aquele tipo aparecem sem uma consulta. Em Geração de imagem, Áudio e Embeddings, a busca abre dentro do provedor escolhido naquela página.
2. Digite um nome de modelo, um autor ou uma frase no campo Buscar modelos. Pressione Enter ou Buscar para começar e espere o indicador de carregamento terminar.
3. Limpe a consulta e pressione Enter ou Buscar para voltar aos modelos recomendados.
4. Escolha Todos os provedores em Provedor para buscar em todos, ou escolha um provedor para buscar só nele.
5. Escolha uma ordenação. Os resultados são atualizados na hora. Abra [Filtros avançados](storyloom://help/search/advanced-filters) para restringir a busca no Hugging Face.
6. Abra um resultado. Quando o resultado aberto fica abaixo da lista, a página rola até ele. Para um modelo hospedado ou uma das opções do aplicativo, pressione o ícone de seleção ou de download para usá-lo. Para um resultado do Hugging Face, leia o cartão do modelo e escolha um arquivo em Opção de download. Você pode chegar a essa lista com Tab e trocá-la com as teclas de seta. Pressione Baixar ao lado da lista para obter o arquivo escolhido. Um [aviso de download](storyloom://help/downloads/download-notice) curto aparece, e o link Ver download abre a transferência em Arquivos de modelo.
7. Role o resultado aberto para ler o README. Um link para outra seção do README leva até ela. Os outros links da web abrem no seu navegador.
8. Acompanhe a transferência em Arquivos de modelo. Depois que um arquivo de conversa chega, é criada uma configuração que o usa.
9. Arraste o divisor para mudar a largura dos resultados. A última largura é salva.
10. Clique com o botão direito em um resultado para abri-lo, ou clique com o botão direito no resultado aberto para baixar a opção escolhida.
11. Para consultar um modelo que você já tem, pressione o [link do modelo](storyloom://help/downloads/model-link) em Arquivos de modelo. O repositório dele é buscado e selecionado aqui.
12. Pressione a seta de voltar no canto superior esquerdo para retornar à página de onde você veio.

O MCP local busca com `search_type_models`, que também aceita `sort` e `filters`, e usa um resultado hospedado com `use_provider_model`. Os resultados hospedados trazem em `details` o que o provedor informa. `hub_model` com a categoria `card` lê os detalhes de qualquer repositório público sem opções de download.

## Como escolher opções {#how-to-choose}

Abra a busca a partir do tipo de modelo de que você precisa. Use Todos os provedores para comparar modelos locais, da rede local e hospedados. Escolha um provedor quando já souber onde o modelo deve rodar. Você também pode iniciar uma busca dentro de um provedor com o ícone de busca ao lado da lista de modelos dele ou na tela Provedores. O modelo de embedding padrão é multilingual-e5-small. Ele pode ser baixado pela Busca de modelos, inclusive quando o repositório publica pesos e um tokenizador em vez de um arquivo GGUF ou MLX. Os resultados do Llama Guard informam que usá-los significa aceitar os termos da Meta, com um link para a licença. Repositórios restritos ficam de fora, a menos que você os peça em Filtros avançados.

Busque pela família do modelo quando souber o nome. Busque por uma palavra da tarefa quando souber só o trabalho.

Cada tipo busca modelos que fazem o seu trabalho. Reconhecimento de imagem procura modelos que leem fotos. Geração de imagem encontra modelos que desenham figuras. Embeddings encontra modelos que transformam texto em vetores para a busca de memória. Baixar um modelo de visão GGUF também baixa o projetor de visão de que ele precisa para ler fotos. Baixar um modelo MLX inclui os arquivos de processamento de que um modelo de visão precisa.

Geração de imagem busca no Hugging Face repositórios GGUF que desenham ou editam figuras e lista até 24 modelos que o aplicativo consegue executar. São modelos completos em um único arquivo, como Stable Diffusion e SD-Turbo, e transformers cujo codificador de texto e VAE o aplicativo oferece: Qwen Image, Qwen Image Edit, Qwen Image 2.1, Z-Image, FLUX.2, FLUX.2 klein, FLUX.3 e Ideogram 4.6. Codificadores de texto, auxiliares de prompt, LoRAs, modelos de vídeo, modelos de preenchimento e famílias que o aplicativo não consegue executar ficam de fora. Escolha GGUF e MLX ou GGUF para essa tarefa, porque o filtro MLX não lista modelos de imagem. Um transformer precisa das outras partes depois do download; veja [Partes do modelo de imagem](storyloom://help/models/image-parts).

Escolha GGUF ou MLX quando o motor do modelo importar. Deixe o motor em GGUF e MLX para ver os dois, e também modelos de embedding que não são GGUF nem MLX.

Prefira um repositório cujo cartão nomeie o modelo de conversa, a quantização e o uso pretendido. Baixe a quantização que cabe neste computador. Cada Opção de download informa a quantização, o tamanho, se ela é recomendada e se cabe neste computador. A opção recomendada é o melhor arquivo para a tarefa selecionada que este computador executa com folga. Uma tabela PLE não é um modelo de conversa, e um repositório que só tem essa tabela não aparece como modelo de conversa GGUF.

Use a ordenação recomendada quando escolhas da equipe e modelos que cabem neste computador devem subir. Use a ordenação por downloads quando quiser arquivos que muitas pessoas já buscaram. Nenhuma ordenação substitui a leitura do cartão.

As outras ordenações pedem ao Hugging Face os resultados nessa ordem:

- **Em alta** mostra o que está popular agora.
- **Curtidas** e **Curtidas nos últimos 30 dias** ordenam por todas as curtidas ou pelas recentes.
- **Atualizado** mostra repositórios alterados recentemente.
- **Criados recentemente** e **Mais antigos** ordenam pela data de criação do repositório.
- **Mais parâmetros** e **Menos parâmetros** ordenam pelo tamanho do modelo. Adicione um máximo ou mínimo de parâmetros para manter a faixa útil.
- **Id do repositório** ordena alfabeticamente. Use com um autor ou uma consulta, porque é lento no catálogo inteiro.

Prefira uma sugestão cujo tamanho caiba neste computador. Um modelo muito grande pode ser recomendado e ainda assim ser inadequado para a memória.

## Filtros avançados {#advanced-filters}

Filtros avançados restringe a busca local no Hugging Face. A caixa de nome, o formato e a ordenação continuam visíveis. Os outros filtros ficam atrás do botão Filtros avançados, que mostra quantos estão em uso.

Esses filtros valem para toda a busca no Hugging Face, então resultados fora dos primeiros habituais também são encontrados. Eles não mudam os resultados hospedados e não garantem que um modelo seja bom. Enquanto um filtro está em uso, as opções de modelo do próprio aplicativo ficam fora dos resultados.

1. Pressione Filtros avançados.
2. Preencha os campos de que precisa. Escolha uma sugestão ou digite um valor do Hugging Face. Os valores diferenciam maiúsculas de minúsculas. Separe vários valores com vírgulas.
3. Pressione Enter ou Aplicar filtros. O painel fecha e os resultados são atualizados.
4. Pressione Limpar filtros para remover todos.

- **Tarefa**, **Biblioteca**, **Licença** e **Idioma** correspondem a tags do Hugging Face, como `text-generation`, `transformers`, `apache-2.0` e `pt`. Várias tarefas aceitam qualquer uma delas. Vários valores nos outros campos de tag precisam corresponder todos.
- **Mínimo de parâmetros** e **Máximo de parâmetros** aceitam valores como `500M` ou `8B`. Modelos sem contagem conhecida ficam de fora.
- **Quantização** corresponde a tags como `4-bit` ou `awq` quando o publicador as usou. Tipos de arquivo GGUF como Q4_K_M são escolhidos depois em Opção de download.
- **Relação na árvore de modelos** encontra modelos base, adaptadores, ajustes finos, quantizações, fusões ou modelos de rascunho. **Modelo base** encontra modelos derivados de um repositório.
- **Autor** e **Id exato do repositório** aceitam qualquer um dos nomes listados.
- **Aplicativos** encontra modelos que funcionam com aplicativos locais como `llama.cpp`. **Hardware** aceita um nome de dispositivo como `rtx-4090`.
- **Provedor de inferência** e **Status de inferência** indicam se o Hugging Face pode hospedar o modelo. Use um ou outro.
- **Implantação com um clique**, **Outras tags**, **Conjunto de dados de treino**, **Artigo** e **Região** correspondem às demais facetas do Hugging Face.
- **Acesso restrito** pode listar só repositórios restritos. Eles aparecem para consulta e não podem ser baixados aqui.
- **Criado em ou depois de** e **Criado em ou antes de** limitam a data de criação.
- **Mínimo de downloads**, **Mínimo de curtidas** e **Atualizado em ou depois de** são verificados pelo aplicativo enquanto ele lê até 1.000 repositórios correspondentes.

Comece com um ou dois filtros. Cada filtro adicionado deixa menos resultados.

## Resultados da busca {#search-results}

Cada resultado indica o provedor e diz o que acontece ao escolhê-lo:

- **Baixar um arquivo local** salva o modelo neste computador.
- **Usar o arquivo que já está neste computador** escolhe um modelo que você já baixou.
- **Usar um modelo hospedado** roda o modelo naquele provedor com o acesso que você salvou. Nada é baixado.
- **Usar um modelo em um computador pela rede local** roda o modelo naquele computador autorizado. Nada é baixado.

Os resultados do OpenRouter mostram o [preço](storyloom://help/model-setups/model-prices) na lista e nos detalhes do resultado selecionado.

Abrir qualquer resultado mostra a descrição dele e uma lista de Detalhes, em todos os tipos de modelo. Uma das opções do aplicativo mostra o nível, o tamanho, o formato, a licença, os arquivos e se está instalada, junto com os downloads, as curtidas, as datas e os parâmetros do repositório dela no Hugging Face. Um resultado do Hugging Face que não pode ser usado ainda mostra os mesmos detalhes do repositório. Um modelo hospedado mostra o que o provedor informa, como a descrição, o autor, a janela de contexto, o que o modelo recebe e gera e quando foi adicionado. Cada provedor informa detalhes diferentes, então um detalhe que o provedor não informa não aparece. Quando os pesos de um modelo hospedado estão no Hugging Face, os detalhes e o README desse repositório também aparecem. Um modelo da Rede local mostra o computador, o formato e o tamanho.

O ícone de link em cada resultado abre no navegador a página daquele modelo no site de origem, como a página do modelo no OpenRouter ou o repositório no Hugging Face. Um servidor personalizado leva ao endereço do próprio servidor. Abrir o link não escolhe nem baixa o modelo.

Alguns resultados não podem ser usados. Eles aparecem esmaecidos e dizem o motivo: o modelo é grande demais para este computador, não lê imagens, o repositório é restrito, ou o aplicativo só roda as próprias opções para aquele tipo, como em Áudio e Proteção de conteúdo locais. Os resultados que você pode usar vêm primeiro.

Se não for possível buscar em um provedor, um aviso acima dos resultados informa isso. Os resultados dos outros provedores continuam aparecendo. Verifique o acesso desse provedor em Provedores ou ligue o compartilhamento da Rede local.

## Opções de download {#download-options}

Opção de download lista os arquivos do repositório aberto que fazem a tarefa selecionada e cabem na memória deste computador. Modelos guardados em subpastas também aparecem. Um modelo dividido em vários arquivos aparece uma vez, e Baixar traz todos os arquivos dele para uma mesma pasta.

Conversa e Reconhecimento de imagem listam o próprio modelo de linguagem. Geração de imagem lista o modelo que desenha figuras, sem o VAE, o codificador de texto ou o ControlNet dele. Embeddings lista modelos de embedding. LoRAs, projetores, modelos de rascunho, arquivos imatrix, vetores de controle e outras partes ficam fora dessas listas.

A opção recomendada é a quantização de maior qualidade que cabe com folga. Conversa e Reconhecimento de imagem param em arquivos de 6 bits. Geração de imagem e Embeddings vão até 8 bits. Só uma opção marcada Cabe nesta máquina pode ser recomendada. Quando nenhuma cabe assim, nenhuma opção é recomendada.

Para escolher outro arquivo, abra Opção de download e selecione-o. Escolha uma opção menor para sobrar memória em conversas mais longas, ou uma maior quando a qualidade importar mais que a memória. Se nada servir para a tarefa neste computador, a lista fica vazia, Baixar é desativado e outro repositório pode ajudar.

### Cabe nesta máquina {#fit}

Cabe nesta máquina significa que o modelo pode ser executado agora e ainda deixar livre pelo menos um décimo da memória disponível. Cabe com pouco espaço significa que ele pode ser executado com menos folga. Uma opção que precisaria de mais memória do que a disponível não é listada. Toda opção menor que pode ser executada continua na lista.

A estimativa soma o tamanho do modelo a cerca de 512 MB mais 15 por cento desse tamanho, para os buffers de execução e o contexto da conversa. Visão também conta o projetor de visão. Geração de imagem também conta a memória de trabalho da imagem.

A memória disponível é a memória do sistema livre quando você abre o resultado, menos uma pequena reserva para a área de trabalho, e nunca passa do que os limites de carregamento de modelos ou o limite de memória permitem. Quando os modelos rodam em uma placa de vídeo com memória dedicada, a memória livre da placa, menos até 1 GB, também limita a estimativa, porque todas as camadas são carregadas na placa. Para Embeddings, ou quando CPU é escolhida nas configurações de dispositivo, só a memória do sistema conta. A memória ocupada pelo modelo que este aplicativo carregou conta como disponível.

Alguns modelos GGUF, como o Qwen4, guardam uma grande tabela de embeddings que o llama.cpp lê do disco quando precisa. Essa tabela fica fora da memória de que o modelo precisa, tanto aqui quanto quando o modelo é carregado.

A estimativa é feita quando um resultado é aberto. Selecione o resultado de novo depois de fechar outros aplicativos para atualizá-la. A estimativa de cabimento não garante uma velocidade.

## README do modelo {#readme}

O README vem do repositório do modelo selecionado no Hugging Face. Ele aparece nas opções do aplicativo e nos modelos hospedados cujos pesos estão no Hugging Face. Repositórios com acesso restrito não mostram README. O cabeçalho de metadados fica oculto, e o texto é organizado como uma página. As imagens vêm dos endereços seguros da web indicados no README, e os arquivos guardados nesse repositório vêm do Hugging Face. Seções recolhidas abrem quando você pressiona o título delas. Tabelas largas e linhas longas de código rolam para os lados.

Um link só abre uma página da web. Nada no README é executado, baixado ou instalado sozinho.

Se o repositório não tiver README, uma mensagem curta diz que ele não foi encontrado. Se não for possível carregar o README, selecione o modelo de novo para tentar outra vez. As opções de download continuam funcionando nos dois casos.
