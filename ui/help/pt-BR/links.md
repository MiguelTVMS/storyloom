# Links {#links}

## O que é {#what-it-is}

Um link do aplicativo é um endereço para uma parte do aplicativo, como uma tela, uma configuração, um perfil, uma seção do perfil, um modelo, uma parte de modelo, uma conversa, um item da galeria, um banco de memória ou uma seção da Ajuda. Abrir um link leva até essa parte, coloca o foco nela e a destaca por um momento.

Todo link do aplicativo começa com `storyloom://`. Por exemplo, [Tema](storyloom://settings/appearance/theme) abre a configuração de tema.

## O que não é {#what-it-is-not}

Um link do aplicativo só muda o que o aplicativo mostra. Ele não altera configurações, não salva nada, não baixa arquivos e não exclui nada.

Os links do aplicativo funcionam dentro deste aplicativo. Eles não são endereços da web, e um navegador não abre `storyloom://` sozinho. Os links para seus perfis, conversas e itens da galeria usam os ids salvos neste computador, então podem não corresponder em outro computador.

## Como usar {#how-to-use}

Clique em um link do aplicativo em uma resposta de conversa ou na Ajuda para abri-lo.

Para digitar ou colar um link, pressione Links na barra da extrema esquerda, ou pressione Ctrl+L (⌘L no Mac). A caixa mostra o link do que está aberto agora. Cole ou digite outro link por cima e pressione Enter ou o botão de seta. Nessa caixa, `storyloom://` é opcional, então `settings/appearance/theme` também funciona.

Colar um link do aplicativo em qualquer lugar do aplicativo fora de uma caixa de texto também o abre.

O botão de copiar na caixa Links copia o link mostrado ali. Clique com o botão direito em uma conversa, mensagem, perfil, item da galeria, modelo, parte de modelo, download, banco de memória, memória, configuração, campo de perfil, seção da Ajuda ou em uma tela da barra e escolha Copiar link para copiar o link desse item.

Se o destino não existir mais, o aplicativo avisa. Se o destino estiver oculto no momento, como as opções da rede local enquanto o compartilhamento está desligado, o aplicativo abre a parte visível mais próxima e avisa que o destino não está disponível.

### Links no chat de configuração {#setup-links}

O chat de configuração pode incluir links do aplicativo nas respostas. Pergunte onde algo fica e clique no link que ele der. O assistente procura o link certo com a ferramenta `find_link`. Quando o chat de configuração está em uma janela própria, o link abre na janela principal do aplicativo.

## Como escolher {#how-to-choose}

Use o link da parte mais específica que você quer. O link de uma configuração abre a página dela e coloca o foco nessa configuração. O link da página abre a página sem escolher uma configuração.

### Formato do link {#link-format}

Cada parte depois de `storyloom://` restringe o destino. Tire as partes do fim para abrir um lugar mais amplo.

- `storyloom://chats`, `storyloom://profiles`, `storyloom://memory`, `storyloom://models`, `storyloom://settings`, `storyloom://help`: uma tela.
- `storyloom://settings/<page>/<setting>`: uma página de configurações ou uma configuração. Os nomes das configurações são os mesmos usados no JSON avançado, como `temperature`.
- `storyloom://profiles/<profile-id>/<section>/<field>`: um perfil, uma seção (identity, physical, personality, writing, gallery, options, summary) ou um campo. `storyloom://profiles/new` começa um novo perfil.
- `storyloom://gallery/<profile-id>/<item-id>`: um item da galeria de um perfil.
- `storyloom://chats/<chat-id>/<section>/<field>`: uma conversa, uma seção (settings, composer, character, history) ou uma configuração da conversa. `storyloom://chats/<chat-id>/message/<message-id>` é uma mensagem. `storyloom://chats/new` começa uma nova conversa.
- `storyloom://memory/<bank-id>/<section>/<item-id>`: um banco de memória e o nome, o perfil, os fatos ou os resumos dele.
- `storyloom://models/<model-id>`: um modelo. Acrescente `info`, `download`, `setup/<setting>`, `parts` ou `parts/<part>` para uma das partes dele.
- `storyloom://models/setups/<type>/<setting>`: a configuração de conversation, image_recognition, image_generation, audio ou embedding.
- `storyloom://models/<providers|downloads|search|runners|hardware>/<item>`: uma ferramenta de modelos e um item dela.
- `storyloom://help/<topic>/<section>`: um tópico da Ajuda ou uma seção.

Caracteres como `/` e `:` dentro de um id são escritos como `%2F` e `%3A`. Copiar um link pelo aplicativo faz isso por você.

### Links no navegador e pelo MCP {#browser-and-mcp}

Quando a interface do aplicativo roda em um navegador, acrescente `#/` e o caminho do link ao endereço, como em `index.html#/settings/appearance/theme`, ou use `?link=` seguido do link.

O MCP local também tem uma ferramenta `find_link`. Ela lista os links do aplicativo que correspondem a algumas palavras e mostra o formato do link. Marcadores como `PROFILE_ID` representam ids salvos no aplicativo.
