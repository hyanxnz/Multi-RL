# Multi-RL

**Português** | [English](README.en.md)

Painel para quem tem mais de uma conta do Rocket League na Epic. Você troca de conta em um clique e leva a sua deadzone junto. Grátis e de código aberto.

**[Baixar a última versão](https://github.com/hyanxnz/Multi-RL/releases/latest)** (Windows 10 e 11)

![Garagem, com quatro contas de exemplo e o tempo de jogo de cada uma](imagens/garagem.png)

## O que ele faz

- Guarda várias contas, com nome, cor e emblema para cada uma.
- Tem perfis de controle: deadzone Cross, Circle, Square ou nenhuma, anti-deadzone, gatilhos e troca de botões.
- Mostra por cima do jogo, se você quiser, o que sai do controle e o que o jogo recebe. Você escolhe o tema, o lugar, o tamanho e o que aparece. Ctrl+F8 esconde e mostra.
- Compartilha a sua deadzone por código: copie, mande para um amigo e ele cola em **Controle > Compartilhar**. O código leva só o nome e os ajustes do perfil.
- Mostra quanto você jogou em cada conta, por dia e por semana. Conta o que você abre pelo painel, enquanto ele estiver aberto ou minimizado.
- Avisa quando sai versão nova. Baixar é com você.
- Fala português e inglês. Segue o idioma do Windows, e você pode trocar em **Ajustes > Idioma**.
- Abre o jogo de dois jeitos:

| Opção | O que acontece |
|---|---|
| **Deadzone ligada** | O Multi-RL aplica o seu perfil de controle, sem precisar da Steam. As mudanças valem na hora, até com o jogo aberto. |
| **Deadzone desligada** | Abre o jogo sem mexer no controle. |

A conta é a mesma do Steam Input. Ela foi comparada com 26 mil valores medidos na Steam, em 17 configurações: 97% idênticos e o resto a no máximo 0,01% de distância.

![Aba Controle: o que o seu dedo faz e o que o jogo recebe](imagens/controle.png)

## Como usar

1. Em **[Releases](https://github.com/hyanxnz/Multi-RL/releases/latest)**, baixe uma das duas opções:
   - **Instalador** (`-instalador.exe`): instala, cria os atalhos e aparece em Aplicativos instalados. Não pede administrador.
   - **Portátil** (`-portatil.zip`): não instala nada. Clique no arquivo com o botão direito e escolha **Extrair tudo**. Use uma pasta sua, como Documentos, e não Arquivos de Programas. Não abra o programa de dentro do zip.
2. Abra o Multi-RL. Ele não tem assinatura digital, então o Windows pode mostrar um aviso azul. Se você baixou desta página e quer continuar, clique em **Mais informações** e em **Executar assim mesmo**.
3. Clique em **Adicionar conta** e entre pela página da Epic. O Multi-RL procura o Rocket League sozinho. Se não achar, ele pede para você escolher o `RocketLeague.exe`, em `rocketleague\Binaries\Win64`.
4. Escolha **Deadzone ligada** ou **desligada** e clique em **Jogar**.

Precisa do Windows 10 ou 11 de 64 bits, com o WebView2 (o Windows 11 já tem) e o Rocket League da Epic.

### Deadzone ligada

Na primeira vez, clique em **Preparar**. O Multi-RL baixa o que faltar das páginas oficiais, confere cada arquivo e pede a permissão do Windows uma vez:

- [ViGEmBus](https://github.com/nefarius/ViGEmBus), que cria o controle que o jogo vê;
- [HidHide](https://github.com/nefarius/HidHide), que esconde o controle físico, para o jogo não receber tudo em dobro. Se ele for instalado agora, reinicie o Windows antes de jogar;
- um ajudante, que devolve o controle físico se o motor travar.

Funciona com um controle Xbox ou compatível (XInput) por vez, de preferência no cabo USB. Para tirar o ajudante, use **Ajustes > Remover**. Os dois drivers saem por **Aplicativos instalados**, no Windows.

### Na tela

![As sobreposições em quatro dos sete temas](imagens/temas.png)

Duas sobreposições, que você liga separadas: a da **deadzone** e a de um **controle** com os botões acendendo. Cada uma tem lugar, tamanho e opacidade do fundo próprios, de 0 a 100%.

São sete temas de cores. O controle pode ter os botões do Xbox ou do PlayStation e mostrar também o direcional, o analógico direito, Start e Select.

Funcionam com o jogo em **Sem borda** ou em janela. Em **Tela cheia**, o Windows não deixa nada aparecer por cima. Se você joga com a tela esticada, ligue a **Tela esticada** e escolha a sua resolução: ao abrir o jogo pelo painel, ele entra em Sem borda com o monitor nessa resolução. No Alt+Tab e ao fechar o jogo, a tela volta ao normal. São janelas comuns e transparentes: nada é colocado dentro do jogo.

![Aba Na tela, com os temas, o lugar e o tamanho](imagens/natela.png)

## Segurança

- A senha é digitada na página da Epic. O Multi-RL não vê nem guarda ela.
- O login salvo é protegido pelo Windows e só abre no seu usuário, no seu PC. Ele fica na pasta `dados`, ao lado do programa. Desinstalar só apaga essa pasta se você confirmar. **Não mande essa pasta para ninguém.**
- As conexões são com a Epic, para entrar, e com o GitHub, para baixar os drivers quando você pede e para ver se há versão nova. Essa consulta não leva nada seu e pode ser desligada em **Ajustes**.

## Avisos

- Projeto de fã. Não tem ligação com a Epic Games, a Psyonix, a Valve ou a Nefarius.
- O login usa a identificação pública do launcher da Epic, e não uma API oficial para outros programas. Pode parar de funcionar se a Epic mudar algo.
- Não achei regra oficial da Psyonix sobre controle virtual. O uso da deadzone ligada é por sua conta e risco. Com ela desligada, o Multi-RL não mexe no controle.

## Compilar

Precisa do Python 3.12, do Rust 1.100, do Visual Studio Build Tools (C++) e do Git Bash. O instalador usa o NSIS 3.

```sh
python -m pip install pywebview pyinstaller pillow
sh motor/construir.sh
python -m unittest discover testes
python construir.py --zip
```

Os arquivos para publicar saem em `publicar/`.

## Licença

[Apache-2.0](LICENSE). O motor usa partes do [PadForge](https://github.com/hyanxnz/PadForge). Os outros componentes estão em [LICENCAS-DE-TERCEIROS.txt](motor/LICENCAS-DE-TERCEIROS.txt).
