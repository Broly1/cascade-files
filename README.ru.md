<div align="center">

<img src="src-tauri/icons/128x128@2x.png" alt="Cascade" width="76" />

# Cascade
### Файловый менеджер с колонками Миллера в стиле Finder для Linux

<p align="center">
  <img src="docs/media/social-preview.png" alt="Cascade — Файловый менеджер для Linux" width="100%" />
</p>

<p align="center">
  <a href="README.md">English</a> · <a href="README.pt-BR.md">Português (BR)</a> · <a href="README.es.md">Español</a> · <a href="README.zh-CN.md">简体中文</a> · <b>Русский</b>
</p>

<p align="center">
  <b>Быстрый, чистый и удобный настольный файловый менеджер для Linux на базе Tauri v2, Rust и React.</b><br>
  Каскадные колонки без потери контекста, мгновенный Quick Look, фоновая передача больших файлов без зависаний, обзор хранилища и безопасная очистка системы.
</p>

<p align="center">
  <a href="https://github.com/andremporto/cascade-files/releases/latest"><img src="https://img.shields.io/github/v/release/andremporto/cascade-files?style=flat-square&color=1F1E1C&label=Release" height="22" alt="Release" /></a>
  <img src="https://img.shields.io/badge/Platform-Linux%20%7C%20GNOME%20%7C%20Wayland-4C7BD9?style=flat-square&logo=linux&logoColor=white" height="22" alt="Platform" />
  <img src="https://img.shields.io/badge/Stack-Tauri%20v2%20%2B%20Rust%20%2B%20React-E05A4F?style=flat-square&logo=rust&logoColor=white" height="22" alt="Stack" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-2FA86E?style=flat-square" height="22" alt="License" /></a>
</p>

</div>

---

### 📑 Содержание

1. [🎬 Демонстрация](#preview)
2. [📸 Галерея](#gallery)
3. [✨ Основные возможности](#features)
4. [📦 Установка](#installation)
5. [🔒 Приватность и безопасность](#privacy)
6. [🤝 Участие в разработке](#contributing)
7. [☕ Поддержать проект](#support)

<a id="preview"></a>
## 🎬 Демонстрация

<p align="center">
  <img src="docs/media/demo.gif" alt="Демонстрация Cascade" width="100%" />
</p>

---

<a id="gallery"></a>
## 📸 Галерея

<table>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/01-miller-columns.png" alt="Колонки Миллера" width="100%" />
      <br /><sub><b>Колонки Миллера, теги и предпросмотр</b></sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/02-storage-overview.png" alt="Обзор хранилища" width="100%" />
      <br /><sub><b>Хранилище</b> — Диаграмма категорий и внешние диски</sub>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center">
      <img src="docs/media/03-system-cleaner.png" alt="Очистка системы" width="100%" />
      <br /><sub><b>Очистка</b> — Безопасное удаление кэша и корзины</sub>
    </td>
    <td width="50%" align="center">
      <img src="docs/media/04-dark-gallery.png" alt="Тёмная тема и галерея" width="100%" />
      <br /><sub><b>Режим галереи и тёмная тема</b></sub>
    </td>
  </tr>
</table>

---

<a id="features"></a>
## ✨ Основные возможности

- **4 режима просмотра:** Значки (`Ctrl+1`), Список (`Ctrl+2`), Колонки Миллера (`Ctrl+3`) и Галерея (`Ctrl+4`).
- **Quick Look (`Пробел`):** Мгновенный встроенный предпросмотр изображений, видео, аудио, PDF, DOCX/ODT, PSD и исходного кода с умным кэшем миниатюр.
- **Теги и цвета папок:** 7 цветных тегов в стиле Finder и индивидуальный цвет для каждой папки.
- **Хранилище и очистка:** Кольцевая диаграмма по 6 категориям, обнаружение USB-накопителей и очистка кэша.
- **Фоновая передача файлов:** Копирование и перемещение большими блоками с карточкой прогресса и кнопкой **Отмена** без зависания интерфейса.
- **Редактируемая адресная строка:** Клик по пустому месту (`Ctrl+L`) или копирование пути в один клик (`Ctrl+Shift+C`).
- **Масштаб значков как в Dolphin:** `Ctrl++` / `Ctrl+-` / `Ctrl+0` (также `Ctrl+Shift+=` и `Ctrl`+колесо мыши) или ползунок в строке состояния — до миниатюр 224 px.
- **Вписывается в ваш рабочий стол:** **Как в системе** (по умолчанию) использует то, что вы настроили на своём рабочем столе, стандартное или своё: цвета вашей темы (цветовая схема Plasma, тема COSMIC или тема GTK из `~/.local/share/themes`, `~/.themes` и системных папок), светлую/тёмную тему, акцентный цвет и шрифт интерфейса — всё обновляется на лету. Также можно выбрать **Cascade** в **Оформление → Стиль** для собственного оформления Cascade. Использует вашу **тему значков** (Breeze, Papirus, Cosmic, Mint-Y…) в KDE, GNOME, COSMIC, XFCE, Cinnamon и MATE; стиль Cascade сохраняет собственные значки.

---

<a id="installation"></a>
## 📦 Установка

Скачайте нужный пакет на странице [**Releases**](https://github.com/andremporto/cascade-files/releases/latest):

```bash
# Debian / Ubuntu / Mint (.deb)
sudo apt install ./Cascade_0.4.1_amd64.deb

# Универсальный Flatpak (.flatpak)
flatpak install --user ./Cascade_0.4.1_x86_64.flatpak && flatpak run com.cascade.files

# Портативный AppImage (.AppImage)
chmod +x ./Cascade_0.4.1_amd64.AppImage && ./Cascade_0.4.1_amd64.AppImage
```

---

<a id="privacy"></a>
## 🔒 Приватность и безопасность

- **Всё локально:** без телеметрии и аналитики; единственный внешний запрос — проверка обновлений, которая раз в день узнаёт у GitHub последнюю версию (версия Flatpak сама этого не делает).
- **Flatpak здесь не изолирует:** файловому менеджеру нужны ваши файлы, поэтому версия Flatpak имеет доступ ко всей системе (`--filesystem=host`) и запускает команды вне песочницы (`org.freedesktop.Flatpak`). Доверяйте ей так же, как приложению из пакета `.deb`.
- **Локальное хранение:** все настройки сохраняются только в `~/.config/cascade-files/`.

---

<a id="contributing"></a>
## 🤝 Участие в разработке

Будем рады вашим отзывам и Pull Request! Инструкции по сборке и структуре кода смотрите в [CONTRIBUTING.md](CONTRIBUTING.md).

---

<a id="support"></a>
## ☕ Поддержать проект

Если **Cascade** делает вашу работу в Linux удобнее, вы можете угостить автора кофе! ☕

<table>
  <tr>
    <td align="center" width="190">
      <img src="docs/media/pix-qrcode.png" alt="PIX QR Code — André Porto" width="168" />
    </td>
    <td>
      <img src="https://img.shields.io/badge/PIX-Support%20via%20PIX-32BCAD?style=flat-square&logo=pix&logoColor=white" height="24" alt="Support via Pix" /><br /><br />
      <b>Ключ PIX (случайный):</b><br />
      <code>883e07ea-968b-44eb-ba00-4ee5cef1221d</code><br /><br />
      <sub><b>Получатель:</b> André Menezes Porto (Banco Inter)</sub>
    </td>
  </tr>
</table>

---

## 📄 Лицензия

Распространяется под лицензией [MIT](LICENSE) · Автор: <a href="https://andreporto.vercel.app/" target="_blank">André Porto</a>
