# ViGEmClient · cópia sem alterações

Origem: <https://github.com/nefarius/ViGEmClient>, commit b66d02d57e32cc8595369c53418b843e958649b4, último da branch principal. Repositório arquivado. Licença MIT em LICENSE. Só os arquivos necessários para compilar.

## Revisão

Foram lidos os trechos de conexão, criação, envio, índice, vibração e encerramento do Xbox 360. Uma busca nos arquivos não encontrou chamadas de rede, registro, carregamento de biblioteca ou criação de processo. O código só localiza o driver ViGEmBus pela interface e troca mensagens com ele.

| Ponto encontrado | Tratamento no PadForge |
|---|---|
| Esperas sem limite de tempo pelo driver | Toda chamada fica em thread própria. A leitura do controle nunca espera |
| Cancelar a notificação de vibração não encerra a thread, que pode usar memória já liberada | Função proibida. A vibração usa leitura direta, em thread encerrada antes da liberação |
| Um identificador interno não é fechado a cada conexão, e outro quando a leitura de vibração falha | Perda pequena, só ao ligar ou desligar a saída |
| Funções DualShock 4 | Não usadas |

## SHA-256

```text
a4bf0cc2ba588708218344fecf07b95bc4748b36c27d47f32bcde5d122180a48  include/ViGEm/Client.h
766527c639a93f5fc0acfd1c873599f9e4a482e89c809a2192fa4d5c372f37bf  include/ViGEm/Common.h
6941749464e0dcfa94bb74274a0824d9a3f67015015060e15d70c77e037fdaae  include/ViGEm/Util.h
7e21cef8a670c61dd26568d7e5506accfd5893ffae1062c5a0d134613aaf751f  include/ViGEm/km/BusShared.h
e3e2b31643072138ef1f2bf79c93bb1b887d800702c2d4a98f7233b2be9f6873  src/Internal.h
632fd060864f614648b0c03f258496677010ccd31798a8a9274188ec87f3e61e  src/UniUtil.h
9006ca58d9130349df63c0bf4dbec9e2125be578e3d22b7cf274598593721601  src/ViGEmClient.cpp
445b3bccd103d39cab7e9b276dd966d60269cf5c44b4b8a118e48bc4c7c4f0db  LICENSE
```
