<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Cascade" width="76" />

# Cascade
### Gerenciador de Arquivos em Colunas Estilo Finder para Linux

<p align="center">
  <img src="docs/media/social-preview.png" alt="Cascade — Gerenciador de Arquivos para Linux" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> · <b>Português (BR)</b> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <b>Gerenciador de arquivos desktop rápido, limpo e extremamente confortável de usar no Linux, construído com Tauri v2, Rust e React.</b><br>
  Feito para oferecer leitura cristalina, navegação profunda sem perder o contexto, pré-visualização instantânea e transferências sem travamentos no Ubuntu / GNOME / Wayland.
</p>

<p align="center">
  <a href="https://github.com/andremporto/cascade-files/releases/latest"><img src="https://img.shields.io/github/v/release/andremporto/cascade-files?style=flat-square&color=1F1E1C&label=Release" height="22" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Plataforma-Linux%20%7C%20GNOME%20%7C%20Wayland-4C7BD9?style=flat-square&logo=linux&logoColor=white" height="22" alt="Plataforma" />
  <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-E05A4F?style=flat-square&logo=rust&logoColor=white" height="22" alt="Stack" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/Licença-MIT-2FA86E?style=flat-square" height="22" alt="Licença" /></a>
</p>

</div>

---

## 💡 Por que usar o Cascade?

A maioria dos gerenciadores de arquivos no Linux obriga você a ficar indo e voltando entre pastas, abrir programas pesados só para conferir um arquivo ou travar a janela inteira ao copiar pastas grandes para um HD externo.

**O Cascade resolve esses problemas com uma interface limpa, de ótima visualização e focada em produtividade:**
- **Navegação profunda sem se perder:** As **Colunas Miller** mantêm todo o caminho aberto lado a lado, com rolagem suave e controle total pelo teclado.
- **Pré-visualização instantânea (`Espaço`):** O **Quick Look** embutido abre imagens, vídeos, áudios, PDFs, DOCX/ODT, PSDs e código na hora, sem depender de outros aplicativos.
- **Cópias grandes sem congelar:** Transferências pesadas para pendrives e HDs USB rodam em segundo plano em blocos, com cartão de progresso, velocidade em tempo real e botão **Cancelar**.
- **Visão clara do disco e limpeza rápida:** Acompanhe o uso de armazenamento por categoria e libere espaço com segurança em poucos cliques.

### 📑 Índice

1. [🎬 Demonstração](#preview)
2. [📸 Galeria de Telas](#gallery)
3. [✨ Recursos e Destaques](#features)
4. [📦 Instalação](#installation)
5. [⌨️ Atalhos de Teclado](#shortcuts)
6. [🔒 Privacidade e Segurança](#privacy)
7. [🤝 Contribuindo](#contributing)
8. [☕ Apoie o Projeto](#support)

---

<a id="preview"></a>
## 🎬 Demonstração

<p align="center">
  <img src="docs/media/demo.gif" alt="Demonstração do Cascade — Colunas Miller, Armazenamento, Limpeza e Modo Escuro" width="100%" />
</p>

---

<a id="gallery"></a>
## 📸 Galeria de Telas

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/01-miller-columns.png" alt="Colunas Miller e Pré-visualização" width="100%" />
      <br /><sub><b>Colunas Miller, Tags e Pré-visualização</b> — Visual limpo e de alto contraste</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/02-storage-overview.png" alt="Visão de Armazenamento" width="100%" />
      <br /><sub><b>Armazenamento</b> — Gráfico Donut por Categoria e Discos Externos</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/03-system-cleaner.png" alt="Limpeza do Sistema" width="100%" />
      <br /><sub><b>Limpeza</b> — Remoção Segura do Usuário e Opções Administrativas</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/04-dark-gallery.png" alt="Modo Escuro e Modo Galeria" width="100%" />
      <br /><sub><b>Modo Galeria e Tema Escuro</b> — Tira de Miniaturas e Ações Rápidas</sub>
    </td>
  </tr>
</table>

---

<a id="features"></a>
## ✨ Recursos e Destaques

- 🧭 **4 Modos de Visualização Integrados:**
  - Alterne instantaneamente entre **Ícones** (`Ctrl+1`), **Lista** (`Ctrl+2`), **Colunas Miller** (`Ctrl+3`) e **Galeria** (`Ctrl+4`).
  - Rolagem horizontal automática mantém as colunas ativas visíveis mesmo em árvores de pastas muito profundas.
- 🔍 **Quick Look Embutido (`Espaço`) e Pré-visualização Rica:**
  - Visualize imagens (com zoom e resolução em pixels), vídeos (com servidor local HTTP Range para avançar instantaneamente), áudios, PDFs multipágina, DOCX/ODT, PSD e código-fonte.
  - Cache híbrido de miniaturas gera versões reduzidas para capturas 4K e fotos pesadas sem consumir memória à toa.
- 🏷️ **Tags Estilo Finder e Cores de Pastas:**
  - Organize arquivos com 7 tags coloridas (além de tags personalizadas) e filtre tudo rapidamente pela barra lateral.
  - Pinte pastas individualmente pelo menu de contexto para bater o olho e identificar projetos.
- 💽 **Armazenamento e Detecção de Discos USB:**
  - Gráfico donut interativo detalhando **Aplicativos**, **Imagens**, **Documentos**, **Vídeos**, **Áudios** e **Sistema e Outros**.
  - Pendrives e HDs externos aparecem automaticamente abaixo do disco principal com botões rápidos **Abrir** e **Ejetar**.
- 🧹 **Limpeza Segura do Sistema:**
  - Limpeza sem senha para Lixeira, miniaturas, caches de apps/Flatpak e `/tmp`.
  - Opções extras de sistema (cache do APT, Pacman ou DNF e logs antigos do `journalctl`) executadas com confirmação única via `pkexec`.
- ⚡ **Transferências sem Travamentos e Integração Nativa:**
  - Cópia e movimentação em blocos em segundo plano com progresso, velocidade e botão **Cancelar** que limpa parciais.
  - Abas reordenáveis, barra de caminho editável/copiável (`Ctrl+L` / `Ctrl+Shift+C`), arrastar e soltar e clipboard nativo GTK3/GNOME.
- 🎨 **Integra-se ao seu Desktop:**
  - **Seguir o desktop** (o padrão) usa o que você definiu no seu desktop, padrão ou personalizado: as cores do seu tema (esquema de cores do Plasma, tema do COSMIC ou tema GTK de `~/.local/share/themes`, `~/.themes` e das pastas do sistema), modo claro/escuro, cor de destaque e fonte da interface, atualizados ao vivo quando você os altera.
  - Ou escolha **Cascade** em **Aparência → Estilo** para o visual próprio do Cascade. Funciona nas versões `.deb`, AppImage e Flatpak.
  - Usa o seu **tema de ícones** (Breeze, Papirus, Cosmic, Mint-Y…) para arquivos, pastas, locais e discos no KDE, GNOME, COSMIC, XFCE, Cinnamon e MATE; o estilo Cascade mantém seus próprios ícones.

---

<a id="installation"></a>
## 📦 Instalação

Baixe o pacote ideal para a sua distribuição Linux na página de [**Releases**](https://github.com/andremporto/cascade-files/releases/latest):

### 1. Debian / Ubuntu / Linux Mint / Pop!_OS (`.deb`)
```bash
sudo apt install ./Cascade_0.4.1_amd64.deb
```

### 2. Flatpak Universal (`.flatpak`)
```bash
flatpak install --user ./Cascade_0.4.1_x86_64.flatpak
flatpak run com.cascade.files
```

### 3. AppImage Portátil (`.AppImage`)
```bash
chmod +x ./Cascade_0.4.1_amd64.AppImage
./Cascade_0.4.1_amd64.AppImage
```

> [!TIP]
> **Qual formato escolher?**
> - Use **`.deb`** no Ubuntu/Debian/Mint para integração máxima com o sistema e menor tamanho (~3,5 MB).
> - Use **`.flatpak`** no Fedora, Arch, openSUSE ou sistemas imutáveis.
> - Use **`.AppImage`** se quiser um executável único portátil sem instalar nada.
> - Confira a integridade dos downloads a qualquer momento com `sha256sum -c SHA256SUMS.txt`.

<details>
<summary>🛠️ <b>Compilar do Código-Fonte (para desenvolvedores)</b></summary>

<br />

**Pré-requisitos:** Node.js 22+, Rust (stable), `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `ffmpeg` e `poppler-utils`.

```bash
git clone https://github.com/andremporto/cascade-files.git
cd cascade-files
npm install
cargo test --manifest-path src-tauri/Cargo.toml
npm run tauri build -- --bundles deb,appimage
./packaging/flatpak/build-flatpak.sh
```

</details>

---

<a id="shortcuts"></a>
## ⌨️ Atalhos de Teclado

| Atalho | Ação |
| :--- | :--- |
| `Ctrl+1` / `2` / `3` / `4` | Alternar entre Ícones, Lista, Colunas e Galeria |
| `Espaço` | Abrir / fechar Quick Look |
| `Ctrl+T` / `Ctrl+W` | Nova aba / Fechar aba atual |
| `Ctrl+L` | Editar ou copiar barra de caminho |
| `Ctrl+Shift+C` | Copiar caminho do item ou pasta atual |
| `Ctrl+F` | Focar na busca (pasta atual ou computador inteiro) |
| `Ctrl+H` | Mostrar / ocultar arquivos ocultos |
| `Ctrl++` / `Ctrl+-` / `Ctrl+0` | Aumentar / diminuir / redefinir o tamanho dos ícones (também `Ctrl+Shift+=`, `Ctrl`+roda do mouse ou o controle na barra de status) |
| `Ctrl+Shift+N` | Criar nova pasta |
| `F2` / `Del` | Renomear / Mover para a Lixeira |
| `Alt+←` / `Alt+→` | Voltar / Avançar no histórico |

---

<a id="privacy"></a>
## 🔒 Privacidade e Segurança

- **Tudo local:** zero telemetria, zero rastreamento e uma única requisição externa: a busca por atualizações, que pergunta ao GitHub a versão mais nova uma vez por dia (a versão Flatpak não faz isso sozinha).
- **Permissões sob seu controle:** ações administrativas na limpeza (cache do APT, Pacman ou DNF e logs do `journalctl`) só executam se você marcar explicitamente e autorizar via `pkexec`.
- **O Flatpak aqui não isola:** um gerenciador de arquivos precisa dos seus arquivos, então a versão Flatpak acessa o sistema inteiro (`--filesystem=host`) e executa comandos fora da sandbox (`org.freedesktop.Flatpak`). Confie nela como confiaria em um app instalado por `.deb`.
- **Armazenamento Local:** todas as preferências (tags, cores de pastas, fixados, janela) ficam salvas exclusivamente em `~/.config/cascade-files/`.

---

<a id="contributing"></a>
## 🤝 Contribuindo

Contribuições da comunidade open-source são muito bem-vindas! Se quiser reportar um bug, sugerir melhorias ou enviar PRs:

1. Faça um **Fork** do repositório.
2. Crie uma branch para sua alteração (`git checkout -b feature/minha-melhoria`).
3. Faça o commit (`git commit -m 'feat: adiciona nova melhoria'`).
4. Envie para o seu fork (`git push origin feature/minha-melhoria`).
5. Abra um **Pull Request**.

Para detalhes de configuração, arquitetura e testes, consulte o [Guia de Contribuição (CONTRIBUTING.md)](CONTRIBUTING.md).

---

<a id="support"></a>
## ☕ Apoie o Projeto

Se o **Cascade** ajuda no seu dia a dia no Linux e você quiser apoiar a evolução contínua do projeto, considere pagar um café! ☕

<table>
  <tr>
    <td align="center" width="190">
      <img src="docs/media/pix-qrcode.png" alt="QR Code PIX — André Porto" width="168" />
    </td>
    <td>
      <img src="https://img.shields.io/badge/PIX-Apoie%20via%20PIX-32BCAD?style=flat-square&logo=pix&logoColor=white" height="24" alt="Apoie via Pix" /><br /><br />
      <b>Chave PIX (Aleatória):</b><br />
      <code>883e07ea-968b-44eb-ba00-4ee5cef1221d</code><br /><br />
      <sub><b>Destinatário:</b> André Menezes Porto (Banco Inter)</sub><br />
      <sub><i>Qualquer valor ajuda muito e incentiva novos recursos!</i></sub>
    </td>
  </tr>
</table>

---

## 📄 Licença

Distribuído sob a licença [MIT](LICENSE). Desenvolvido para a comunidade Linux por <a href="https://andreporto.vercel.app/" target="_blank">André Porto</a>.
