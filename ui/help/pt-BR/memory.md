# Memória {#memory}

## O que é {#what-it-is}

Memória guarda bancos de fatos atuais curtos e resumos. Somente perfis de IA podem ter um banco de memória. Perfis humanos não podem ter memória. Cada perfil de IA usa um banco ativo. O mesmo banco pode ser usado por mais de um perfil de IA. Um fato ou resumo novo fica visível na hora para todos os perfis que usam esse banco.

Depois de salvar uma resposta, o aplicativo para desktop atualiza os resumos e as memórias em segundo plano quando a GPU está livre. Ele combina turnos pendentes, extração de memória e limpeza de memória em menos execuções do modelo. Quando possível, uma única execução escreve o resumo e as atualizações de memória. Por isso, novas memórias podem aparecer alguns segundos depois da resposta. Se você fechar o aplicativo antes de esse trabalho terminar, as atualizações pendentes continuam na próxima vez que o aplicativo iniciar.

Um banco guarda fatos duradouros. Fatos duradouros permanecem até a história mudá-los, como o lugar onde a chave reserva está guardada. Um lugar curto pode ficar como a cena atual. Uma ação passageira, um momento de cena e uma linha parecida com a resposta não ficam.

Depois de uma resposta, o modelo segue as instruções de memória em Configurações. Essas instruções podem ser editadas. Elas não podem ser salvas em branco. Quem grava a memória recebe o nome do perfil e o nome do usuário. Um fato guardado usa esses nomes. Ele não chama o personagem pelo nome do modelo.

Quando uma ação de memória começa e nenhum modelo de embedding está instalado, o aplicativo avisa que vai baixar multilingual-e5-small, baixa esse modelo e o usa na busca de memória. Pressione Ver download nesse aviso curto para acompanhar a transferência em Arquivos de modelo. O download não começa antes de uma ação de memória nem antes de você adicionar o provedor Local em Provedores. Você também pode baixá-lo, ou um modelo de embeddings menor, na página Embeddings em Modelos. A busca de memória também precisa do Python 3 neste computador. No Windows o aplicativo usa uma instalação real do Python, inclusive o pyenv, e ignora o atalho da Microsoft Store que só abre a Store. Se a indexação das memórias com o modelo de embeddings falhar, um aviso mostra o erro. As memórias continuam salvas e podem ser encontradas pelas palavras.

Um fato duradouro que o usuário afirmou permanece no banco. Ele pode repetir essa linha do usuário. Um acontecimento já terminado, como um jantar depois do trabalho, permanece sob Passado. Uma ação passageira, como um olhar, sentar ou pousar uma xícara, não fica. Um momento de cena, como um convite para jantar ou um plano para a noite, não fica. Uma linha que repete a resposta não fica. Quando um fato duradouro muda, o fato novo fica atual e o fato anterior permanece sob Passado. A mesma regra vale para uma mudança de casa, de trabalho ou um livro terminado.

Quando um fato duradouro muda, o fato novo substitui o anterior. A linha antiga fica no banco como passado e só volta quando alguém pergunta sobre o que aconteceu antes. Uma resposta seguinte usa o fato atual. Quando alguém pergunta o que era verdade antes, a resposta também recebe o fato anterior, marcado como Passado. Uma paráfrase da mesma afirmação continua uma só linha. Uma linha marcada como Passado é histórico, não um momento de cena.

A lista da esquerda mostra os bancos. O painel principal mostra o banco selecionado, os perfis que o usam e os fatos e resumos guardados nele. Os fatos atuais vêm primeiro. Os fatos passados seguem sob Passado. A lista mostra o próprio fato. Ela não mostra um id interno.

## O que não é {#what-it-is-not}

Memória não lista a memória privada do assistente de Configuração. Você só vê essa memória com a Depuração do assistente em Configurações > Avançado.

Um banco de memória não é a transcrição de uma conversa. O histórico da conversa fica com a conversa, inclusive depois que as linhas mais antigas são resumidas. Uma resposta, um trecho longo de uma resposta, uma pergunta que já está na conversa, uma reescrita no passado de uma resposta, uma ação passageira, um momento de cena, uma linha parecida com a resposta e um id interno de memória não são guardados como fatos. Um fato duradouro que o usuário afirmou pode ser guardado mesmo quando repete essa linha. Os fatos duradouros permanecem, e um fato duradouro que mudou permanece sob Passado. As fotos da galeria ficam com a galeria do perfil. Um resumo não é guardado de novo como uma segunda cópia de um fato que já está no banco.

Memória não é o editor de perfil. Um perfil de IA só escolhe qual banco usa. Perfis humanos não aparecem na lista de perfis do banco. Criar, renomear, copiar, excluir e editar o conteúdo de um banco acontece aqui.

Desanexar um banco de um perfil não exclui o banco. Excluir um banco remove seus fatos e resumos e o tira de todos os perfis que o usavam.

Excluir uma conversa não exclui o banco por si só. Quando uma conversa é excluída, o aplicativo pergunta se as memórias escritas a partir dessa conversa também devem ser excluídas. As memórias mantidas depois que a conversa some continuam no banco.

## Como usar {#how-to-use}

1. Abra Personagens, selecione um personagem de IA e escolha Memória.
2. Alterne entre Fatos e Resumos. Use os filtros de origem para ocultar ou exibir itens. Um item editado mantém o ícone de origem.
3. Digite um fato ou resumo e salve. Use o lápis para atualizar um item editável ou a lixeira para excluí-lo.
4. Abra as instruções de memória nas configurações para alterar o que o modelo lembra.

## Como escolher opções {#how-to-choose}

Use Fatos para informações duradouras e Resumos para um relato breve dos acontecimentos. Cada personagem abre sua memória automaticamente. Se personagens existentes compartilham memória, as alterações valem para todos eles.
