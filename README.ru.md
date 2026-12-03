# DiskWiz

Быстрая очистка диска и анализатор занятого места в духе WizTree
для Linux и Windows (macOS по остаточному принципу). Написан на Rust с GTK4 и libadwaita.

[English](README.md)

## Возможности

**Анализатор диска:** многопоточный сканер (~260 000 файлов / 210 ГиБ за ~0.2 с на NVMe), реальные размеры
на диске, дерево каталогов, интерактивный treemap с расцветкой по типу файлов, список самых крупных файлов,
отмена сканирования, монтирование несмонтированных разделов только для чтения через udisks (Linux).

**Очистка:** до запуска показывает, сколько места освободит каждый пункт. Поддерживаются кэши браузеров
(Chrome, Firefox, Edge, Brave, Opera, Vivaldi, Яндекс, Zen), приложений и мессенджеров (Discord, Telegram,
Spotify, Teams, Slack, VS Code, Flatpak), игровых лаунчеров и шейдеров GPU (Steam, Epic, Battle.net, Riot,
DirectX, NVIDIA, AMD, Mesa), инструментов разработки (pip, npm, cargo, yarn, NuGet, JetBrains), корзина,
временные файлы, кэши пакетных менеджеров (dnf, apt, pacman, zypper, Windows Update, Homebrew), старые ядра
и неиспользуемые пакеты, журнал systemd, дампы падений, логи Windows (CBS/Minidump), среды Flatpak, старые
ревизии snap и очистка хранилища компонентов (DISM).

Системные пункты запускаются через **polkit** (Linux) или **UAC** (Windows), само приложение без прав
администратора. Показываются только пункты, актуальные для текущей системы.

Язык берётся из системной локали, принудительно задаётся через `DISKWIZ_LANG=ru` или `en`.

## Установка

```sh
sudo dnf install gtk4-devel libadwaita-devel      # Fedora (apt/pacman см. в README.md)
git clone https://github.com/violetes631/diskwiz && cd diskwiz
make && sudo make install                         # или: make install PREFIX=$HOME/.local
```

Для Windows есть архив в Releases, либо сборка через MSYS2 (см. README.md).

## Командная строка

```text
diskwiz                                  запустить GUI
diskwiz scan [ПУТЬ] [--top N] [--threads N]
diskwiz list                             список пунктов очистки и их размеры
diskwiz clean ID... | --all              выполнить очистку
```

## Свои кэши

Дополнительные папки кэша можно указать в `~/.config/diskwiz/caches.txt`
(в Windows: `%APPDATA%\diskwiz\caches.txt`), по одному пути на строку.
Относительные пути считаются от `~/.cache`, `~/` означает домашнюю папку.
Опасные пути (корень ФС, домашняя папка, `..`) игнорируются.

## Лицензия

GPL-3.0-or-later.
