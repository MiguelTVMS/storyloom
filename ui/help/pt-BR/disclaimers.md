# Avisos legais {#disclaimers}

## O que é {#what-it-is}

Avisos legais guarda os avisos sobre o uso responsável do aplicativo e explica as proteções da geração de imagens. Abra este tópico quando quiser reler esses avisos.

Se um modelo ou provedor rodar fora desta máquina, a conversa pode ficar armazenada lá.

Usos ilegais, inclusive certos deepfakes, podem ter consequências civis ou penais. O Storyloom não inclui pesos de modelos de IA. Você escolhe os modelos e serviços e deve seguir os termos de cada um.

O projeto não controla nem endossa forks de terceiros. As proteções dessas versões podem ser diferentes.

[Proteções de personagens e imagens](storyloom://help/settings/image-safety-rules)

**Não permitir personagens menores de idade** (`block_minor_profiles`) vem ativado. Impede salvar ou copiar um perfil de menor de 18 anos e iniciar ou continuar conversas com esse perfil, inclusive em grupo. As conversas existentes continuam disponíveis para leitura. Desative a opção para histórias em família com personagens menores de idade. Essa verificação não analisa a narração comum.

**Não permitir imagens de menores** (`block_minor_images`) também vem ativado. Verifica pedidos de imagens, inclusive idades nos perfis e termos reconhecidos em inglês e português. Para criar imagens adequadas à idade usando um perfil infantil, desative as duas opções. Imagens sexuais ou íntimas envolvendo menores continuam proibidas em qualquer configuração.

Em Configurações → Segurança, desmarque cada opção desejada, escolha Salvar e confirme cada alteração separadamente. Cancelar interrompe o salvamento. O MCP pode ativar essas proteções, mas só a interface do aplicativo pode confirmar a desativação. Cada computador aplica as próprias verificações.

## O que não é {#what-it-is-not}

A verificação de perfis se aplica aos participantes dos chats. A verificação de imagens se aplica aos pedidos de imagem. Nenhuma delas analisa a narração comum ou a fala.

Avisos legais não é a licença do modelo. Cada arquivo de modelo mantém os próprios termos do lugar que o publicou.

Avisos legais não é uma configuração. Nada aqui muda o idioma, a aparência ou o modo como um modelo roda.

## Como usar {#how-to-use}

1. Escolha Ajuda na barra da extrema esquerda.
2. Escolha Avisos legais na lista de tópicos.
3. Leia os avisos. Eles valem para conversas, perfis, a galeria, modelos e configurações.

## Como escolher opções {#how-to-choose}

Mantenha um modelo local quando a conversa deve ficar nesta máquina. Um modelo ou provedor que roda fora desta máquina pode armazenar a conversa lá.

Obtenha os direitos e o consentimento necessários antes de usar a imagem ou a voz de alguém. Você continua responsável pelo que fornece, gera e compartilha.

## Aviso da primeira abertura {#first-launch}

Na primeira vez que o aplicativo abre, um aviso pede que você reconheça sua responsabilidade pelo que cria. Ele trata de deepfakes, imagens íntimas sem consentimento, violência sexual e conteúdo sexual envolvendo menores de idade, inclusive em imagens sintéticas. O projeto não controla nem endossa forks de terceiros. As proteções dessas versões podem ser diferentes.

Escolha Entendo e concordo para continuar. O aplicativo guarda essa escolha, e o restante do aplicativo funciona normalmente depois. Não há outra forma de fechar o aviso.

A escolha fica guardada em `safety_notice_ack` em [Avançado](storyloom://help/settings/advanced). Definir `false` mostra o aviso de novo.

## Proteções da geração de imagens {#image-safety}

[Permissões de provedores externos](storyloom://help/settings/provider-permissions) controlam quais provedores de API e ferramentas de linha de comando podem receber conteúdo das histórias. Aplicam-se as políticas de retenção desses serviços. As proteções avaliam os pedidos e as marcas de IA identificam os arquivos gerados. O Storyloom ainda não verifica se os pixels gerados contêm conteúdo impróprio.

Antes de um modelo de imagem começar, o aplicativo lê o prompt da imagem. Se uma regra o recusar, um aviso diz o motivo, e o modelo de imagem não começa. Esse aviso fica até você fechá-lo. Escolha Saiba mais nele para abrir esta seção.

A mesma verificação roda neste computador, antes de um trabalho ser enviado a outra máquina e na máquina que recebe o trabalho. O trabalho enviado leva a idade do perfil e o idioma do seu aplicativo para essas verificações. Ela também roda antes de um pedido ir para um modelo de imagem hospedado por um provedor online.

- **Proteção de menores.** Conteúdo sexual ou íntimo envolvendo menores de idade ou personagens com aparência infantil é recusado quando detectado. Isso inclui uma idade abaixo de 18 no prompt ou no perfil. Esta regra é interna e não pode ser desligada.
- **Conteúdo íntimo sem consentimento.** Conteúdo íntimo ou sexual combinado com expressões como "sem consentimento" ou "câmera escondida" é recusado quando detectado.
- **Violência sexual.** Agressão e abuso sexual, e conteúdo sexual combinado com força ou violência, são recusados quando detectados.
- **Fotos de referência.** Uma foto que pode mostrar uma pessoa real não pode ser usada como referência para imagens sexuais ou íntimas. Um retrato ou cena normal, com roupa, continua podendo usá-la. Fotos que você envia para uma galeria ou como foto do perfil sempre contam como essas fotos, quaisquer que sejam os metadados do arquivo. Imagens de fora do aplicativo, imagens feitas a partir dessas fotos e imagens de referência recebidas de outra máquina também contam. Só não conta uma imagem que o aplicativo neste computador gerou sem uma dessas fotos e registrou ele mesmo. Imagens feitas antes de o aplicativo manter esse registro, e imagens geradas que você envia de novo, contam como possíveis fotos. Esta recusa fica sempre ligada.
- **Marca de IA.** Antes de salvar uma imagem PNG, JPEG ou WebP gerada, o Storyloom verifica a marca de IA do aplicativo e o campo IPTC Digital Source Type `trainedAlgorithmicMedia` em XMP. Se não for possível salvar uma das marcas ou o registro local de geração, a imagem não é adicionada aos resultados. Editar ou exportar o arquivo em outro aplicativo pode remover as marcas. A verificação de referências usa registros locais separados.

Essas [regras de segurança de imagens](storyloom://help/settings/image-safety-rules) são internas ao aplicativo e não podem ser editadas nem desligadas nas configurações ou pelo MCP. A verificação usa termos em inglês ou em português do Brasil conforme o idioma do pedido ou do aplicativo, e um conjunto compartilhado de verificações quando o idioma não é nenhum dos dois. Toda versão também reconhece os termos em inglês e em português que o aplicativo conhece. A verificação compara palavras e expressões, então não consegue pegar todos os pedidos. Você continua responsável pelo que cria.

Quando um [modelo de proteção de conteúdo](storyloom://help/model-setups/guard-settings) está instalado, ele verifica o pedido depois dessas regras e antes de qualquer modelo de imagem começar. Em imagens de perfis, ele lê o pedido e o texto personalizado do perfil, enquanto estas regras continuam lendo o prompt completo. Ele também pode pegar pedidos escritos em outros idiomas. A máquina que recebe um trabalho o verifica de novo com o próprio modelo de proteção. O modelo de proteção só pode acrescentar uma recusa. Se ele não conseguir rodar, a imagem não é gerada e o aviso explica o motivo.

**Bloquear classificações incertas** (`block_uncertain`) vem ativado em Configurações → Segurança. Só se aplica quando a proteção de conteúdo está ativa. Para permitir resultados incertos, desmarque a opção, escolha Salvar e confirme. Cancelar mantém o bloqueio. O MCP local pode ativar o bloqueio, mas não pode desativá-lo. Cada computador aplica sua própria configuração.

Com o bloqueio desligado, só se permite a dúvida explícita da proteção (resultado incerto ou controverso) sem categoria proibida ou desconhecida. Alguns modelos nunca dão esse resultado. As regras internas e as recusas explícitas continuam valendo. Um resultado inseguro sem categoria reconhecida bloqueia a geração. Se a resposta for inválida ou contraditória, há mais uma tentativa. Se continuar inválida, a geração para. Um serviço de proteção online pode receber o pedido duas vezes.
