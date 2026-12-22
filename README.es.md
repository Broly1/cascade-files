<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Cascade" width="76" />

# Cascade
### Gestor de Archivos en Columnas Estilo Finder para Linux

<p align="center">
  <img src="docs/media/social-preview.png" alt="Cascade — Gestor de Archivos para Linux" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.pt-BR.md">Português (BR)</a> · <b>Español</b> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ru.md">Русский</a>
</p>

<p align="center">
  <b>Gestor de archivos de escritorio rápido, limpio y cómodo de usar para Linux, construido con Tauri v2, Rust y React.</b><br>
  Pensado para ofrecer lectura clara, navegación profunda sin perder el contexto, vista previa instantánea y transferencias sin bloqueos en Ubuntu / GNOME / Wayland.
</p>

<p align="center">
  <a href="https://github.com/andremporto/cascade-files/releases/latest"><img src="https://img.shields.io/github/v/release/andremporto/cascade-files?style=flat-square&color=1F1E1C&label=Release" height="22" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Plataforma-Linux%20%7C%20GNOME%20%7C%20Wayland-4C7BD9?style=flat-square&logo=linux&logoColor=white" height="22" alt="Plataforma" />
  <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-E05A4F?style=flat-square&logo=rust&logoColor=white" height="22" alt="Stack" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/Licencia-MIT-2FA86E?style=flat-square" height="22" alt="Licencia" /></a>
</p>

</div>

---

### 📑 Índice

1. [🎬 Vista en Vivo](#preview)
2. [📸 Galería Visual](#gallery)
3. [✨ Características Principales](#features)
4. [📦 Instalación](#installation)
5. [🔒 Privacidad y Seguridad](#privacy)
6. [🤝 Contribuir](#contributing)
7. [☕ Apoyar el Proyecto](#support)

<a id="preview"></a>
## 🎬 Vista en Vivo

<p align="center">
  <img src="docs/media/demo.gif" alt="Demostración de Cascade" width="100%" />
</p>

---

<a id="gallery"></a>
## 📸 Galería Visual

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/01-miller-columns.png" alt="Columnas Miller" width="100%" />
      <br /><sub><b>Columnas Miller, Etiquetas y Vista Previa</b></sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/02-storage-overview.png" alt="Almacenamiento" width="100%" />
      <br /><sub><b>Almacenamiento</b> — Gráfico Circular y Discos Externos</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/03-system-cleaner.png" alt="Limpieza del Sistema" width="100%" />
      <br /><sub><b>Limpieza</b> — Espacio de Usuario y Opciones Admin</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/04-dark-gallery.png" alt="Modo Oscuro y Galería" width="100%" />
      <br /><sub><b>Modo Galería y Tema Oscuro</b></sub>
    </td>
  </tr>
</table>

---

<a id="features"></a>
## ✨ Características Principales

- **4 Modos de Vista:** Iconos (`Ctrl+1`), Lista (`Ctrl+2`), Columnas Miller (`Ctrl+3`) y Galería (`Ctrl+4`).
- **Quick Look (`Espacio`):** Vista previa integrada de imágenes, vídeo, audio, PDF, DOCX/ODT, PSD y código fuente, con caché inteligente de miniaturas para imágenes 4K.
- **Etiquetas y Colores de Carpetas:** 7 etiquetas de colores estilo Finder y personalización de color por carpeta.
- **Almacenamiento y Limpieza:** Gráfico circular por categorías, detección de unidades USB externas y limpieza segura de cachés y papelera.
- **Transferencias en Segundo Plano:** Copia y movimiento por bloques con progreso, velocidad y botón **Cancelar** sin congelar la interfaz.
- **Barra de Ruta Editable y Copiable:** Haz clic en el espacio vacío (`Ctrl+L`) o copia la ruta en un clic (`Ctrl+Shift+C`).
- **Zoom de Iconos como en Dolphin:** `Ctrl++` / `Ctrl+-` / `Ctrl+0` (también `Ctrl+Shift+=` y `Ctrl`+rueda del ratón) o el control deslizante de la barra de estado, hasta miniaturas de 224 px.
- **Se Integra con tu Escritorio:** **Seguir el escritorio** (por defecto) usa lo que configuraste en tu escritorio, predeterminado o personalizado: los colores de tu tema (esquema de colores de Plasma, tema de COSMIC o tema GTK de `~/.local/share/themes`, `~/.themes` y las carpetas del sistema), modo claro/oscuro, color de acento y fuente de la interfaz, actualizados al instante. También puedes elegir **Cascade** en **Apariencia → Estilo** para el aspecto propio de Cascade. Usa tu **tema de iconos** (Breeze, Papirus, Cosmic, Mint-Y…) en KDE, GNOME, COSMIC, XFCE, Cinnamon y MATE; el estilo Cascade mantiene sus propios iconos.

---

<a id="installation"></a>
## 📦 Instalación

Descarga el paquete desde la página de [**Releases**](https://github.com/andremporto/cascade-files/releases/latest):

```bash
# Debian / Ubuntu / Mint (.deb)
sudo apt install ./Cascade_0.4.1_amd64.deb

# Flatpak Universal (.flatpak)
flatpak install --user ./Cascade_0.4.1_x86_64.flatpak && flatpak run com.cascade.files

# AppImage Portátil (.AppImage)
chmod +x ./Cascade_0.4.1_amd64.AppImage && ./Cascade_0.4.1_amd64.AppImage
```

---

<a id="privacy"></a>
## 🔒 Privacidad y Seguridad

- **Todo local:** cero telemetría, cero rastreo y una única petición externa: la búsqueda de actualizaciones, que consulta a GitHub la última versión una vez al día (la versión Flatpak no lo hace por sí sola).
- **Flatpak aquí no aísla:** un gestor de archivos necesita tus archivos, así que la versión Flatpak accede a todo el sistema (`--filesystem=host`) y ejecuta comandos fuera de la sandbox (`org.freedesktop.Flatpak`). Confía en ella como en una app instalada con `.deb`.
- **Preferencias Locales:** toda la configuración se guarda únicamente en `~/.config/cascade-files/`.

---

<a id="contributing"></a>
## 🤝 Contribuir

¡Las contribuciones son muy bienvenidas! Consulta la [Guía de Contribución (CONTRIBUTING.md)](CONTRIBUTING.md) para ver cómo compilar y enviar un Pull Request.

---

<a id="support"></a>
## ☕ Apoyar el Proyecto

Si **Cascade** te ayuda en tu trabajo diario, considera invitarme a un café! ☕

<table>
  <tr>
    <td align="center" width="190">
      <img src="docs/media/pix-qrcode.png" alt="QR Code PIX — André Porto" width="168" />
    </td>
    <td>
      <img src="https://img.shields.io/badge/PIX-Support%20via%20PIX-32BCAD?style=flat-square&logo=pix&logoColor=white" height="24" alt="Support via Pix" /><br /><br />
      <b>Clave PIX (Aleatoria):</b><br />
      <code>883e07ea-968b-44eb-ba00-4ee5cef1221d</code><br /><br />
      <sub><b>Destinatario:</b> André Menezes Porto (Banco Inter)</sub>
    </td>
  </tr>
</table>

---

## 📄 Licencia

Distribuido bajo la licencia [MIT](LICENSE) por <a href="https://andreporto.vercel.app/" target="_blank">André Porto</a>.
