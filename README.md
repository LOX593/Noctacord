# Noctacord

Нативный клиент Discord на Rust для Windows. Основа — [Rustcord от r0sc](https://github.com/r0sc/Rustcord/tree/b07b2a0316daf88e25a96d53899d87a3e797008c) под лицензией MIT. В оформлении Noctacord Graphite мятный цвет отмечает активный канал, фокус и основные действия.

## Скачать для Windows x64

В [релизе 0.1.61](https://github.com/LOX593/Noctacord/releases/tag/v0.1.61) доступны два варианта запуска.

- [Установщик](https://github.com/LOX593/Noctacord/releases/download/v0.1.61/Noctacord-Setup-0.1.61.exe) добавит приложение в меню «Пуск» и список установленных приложений Windows. Папку, ярлык на рабочем столе и автозапуск можно выбрать при установке.
- [Клиент без установки](https://github.com/LOX593/Noctacord/releases/download/v0.1.61/Noctacord-0.1.61.exe) можно запустить сразу после скачивания.

Оба файла можно проверить по [контрольным суммам SHA-256](https://github.com/LOX593/Noctacord/releases/download/v0.1.61/SHA256SUMS.txt).

## Скриншоты

**Чат во время звонка** · Noctacord Graphite

![Канал «общий» с иллюстрацией ночного города, реакциями и списком участников голосового канала](docs/screenshots/0.1.61/main.png)

**Демонстрация экрана** · Участники и управление звонком остаются под видео

![Трансляция Red Eclipse и пять участников в голосовом канале «На крыше»](docs/screenshots/0.1.61/stream.png)

<table>
  <tr>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/call.png" alt="Пять участников в голосовом канале и кнопка просмотра трансляции"><br>Групповой звонок</td>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/dm.png" alt="Переписка с Соней и список диалогов"><br>Личные сообщения</td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/profile.png" alt="Карточка пользователя с баннером, статусом и игровой активностью"><br>Профиль</td>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/viewer.png" alt="Иллюстрация ночного города в просмотрщике вложений"><br>Просмотр изображений</td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/settings.png" alt="Настройки внешнего вида с выбранной темой Noctacord Graphite"><br>Выбор темы</td>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/plugins.png" alt="Поиск и включение встроенных плагинов"><br>Плагины</td>
  </tr>
  <tr>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/login.png" alt="Форма входа и ночной город с котом в наушниках"><br>Вход в Noctacord</td>
    <td align="center" width="50%"><img src="docs/screenshots/0.1.61/light.png" alt="Общий чат в светлом оформлении Lilac"><br>Светлая тема Lilac</td>
  </tr>
</table>

<sub>Снимки сделаны в Noctacord 0.1.61 на тестовых данных. В окне трансляции показан статичный игровой кадр. <a href="#credits">Авторы изображений</a>.</sub>

## Что изменилось

В 0.1.61 исправлен выбор микрофона и наушников в меню звонка и на боковой панели. Во время демонстрации можно менять устройства без выхода из звонка. Первый Escape закрывает список устройств, второй — меню.

В 0.1.60 быстрый переход между чатами доступен по кнопке в заголовке или через Ctrl+K. Во время звонка на её месте появляются название канала и управление связью. Обновлены список каналов, сообщения и поле ввода, звонки, просмотр трансляций, профили, вход и настройки. Раздел «Внешний вид» показывает миниатюры тем. Сохранённые темы остаются доступными. [Оформление и проверка](docs/DESIGN_0.1.60.md).

В 0.1.59 приём демонстрации учитывает временные метки кадров и даёт потерянным пакетам время на повторную доставку. В версии 0.1.60 эти изменения сохранены.

В новогодней версии 0.1.58 можно печатать сразу после открытия чата. Выбери эмодзи и нажми Enter, чтобы отправить сообщение. По умолчанию звучит [Discord Winter 2026](assets/sounds/discord-winter-2026/README.md) с мелодией Exyl Sounds. Вернуть Halloween 2026 можно в разделе «Настройки → Уведомления → Звуки → Набор звуков». Свои файлы и отключённые события сохраняются.

В Windows сочетания Ctrl+Shift+M и Ctrl+Shift+D переключают микрофон и звук даже в трее. Ctrl+Enter отвечает на входящий звонок, когда он поступает. Для режима стримера сначала назначь сочетание. Другие действия можно включить по отдельности в разделе «Настройки → Горячие клавиши → В фоне». Подойдут сочетания с Ctrl или Alt и функциональные клавиши, кроме F12. Если Windows сообщает о конфликте, выбери другое сочетание.

Аватарки, эмодзи и стикеры загружаются отдельно от крупных вложений. Картинки из дискового кеша доступны, даже если все сетевые запросы заняты. При временной ошибке сети клиент повторно запрашивает видимую картинку через пять секунд.

В 0.1.57 в панели звонка отображается пинг голосового сервера в миллисекундах.

В 0.1.56 переработана демонстрация экрана. На отправке превью и кодировщик используют общий кадр, а преобразование цветов ускорено на процессорах с AVX2. При просмотре клиент собирает пакеты группами и после восстановления потери сразу показывает актуальный кадр.

В 0.1.55 исправлена потеря голосовых кадров при кратких задержках обработки DeepFilterNet3. При длительной перегрузке процессора включается RNNoise с уведомлением. [Подробности](docs/DEEPFILTER_0.1.55.md).

В 0.1.54 новое оформление Noctacord Graphite: нейтральные чёрно-серые панели, светлые основные кнопки, читаемый текст и меньше декоративного свечения. Сохранённые пользовательские CSS-темы остаются доступны. [Подробности](docs/DESIGN_0.1.54.md).

В 0.1.53 добавлены кнопки под сообщениями ботов: отображение, обработка нажатий через Discord API и обновление состояния кнопок. [Подробности](docs/BOT_BUTTONS_0.1.53.md).

В 0.1.52 поток видеоприёма больше не ждёт блокировку интерфейса при пробуждении окна. Запросы обновления объединяются в ограниченной очереди; отдельный обработчик существует только при активном видео. [Подробности](docs/STREAM_0.1.52.md).

В 0.1.51 ускорено восстановление входящей демонстрации после потерь: готовый ключевой кадр обходит старый разрыв, запрос восстановления отправляется параллельно RTX. Добавлена совместимость Transport-CC с WebRTC-разметкой. [Подробности](docs/STREAM_0.1.51.md).

В 0.1.50 исправлен приём служебных RTP-пакетов, которые ошибочно считались потерянными и могли останавливать входящую демонстрацию. Добавлено восстановление зависшего декодирования и расширена диагностика. [Подробности](docs/STREAM_0.1.50.md).

В 0.1.49 основное шумоподавление микрофона — DeepFilterNet3: встроенная модель, обработка локально в отдельном потоке. RNNoise остаётся в выборе; выключение шумоподавления сохраняется. [Подробности](docs/DEEPFILTER_0.1.49.md).

В 0.1.48 добавлены выбор папки установки и возврат к автоматическому пути. Автозапуск и запуск свёрнутым выбираются отдельно; исправлено включение после отключения в Windows. Автообновление сохраняет папку и выбор пользователя. [Подробности](docs/INSTALLER_0.1.48.md).

В 0.1.47 включено автообновление с gothcity.fun: подпись Ed25519, контрольная сумма установщика, загрузка в фоне и установка с сохранением настроек. Версии до 0.1.47 требуют одного ручного обновления. [Подробности](docs/UPDATES_0.1.47.md).

В 0.1.46 добавлено воспроизведение HEVC Main (8 бит) в MP4 через системный декодер Windows и копирование фотографий через контекстное меню. [Подробности](docs/MEDIA_0.1.46.md).

В 0.1.45 исправлена прозрачность окна в CSS-темах: подложка всегда непрозрачная, текст и поверхности получают читаемый контраст. Светлая тема применяется к области звонка, половины кнопок используют общую палитру. Уже сохранённые темы исправляются при загрузке. [Подробности](docs/CSS_RENDERING_0.1.45.md).

В 0.1.44 импорт CSS загружает внешние зависимости в фоне, разрешает относительные ссылки и распознаёт дополнительные палитры и фоны. Уже сохранённые CSS-темы нужно импортировать заново. Совместимость с браузерной разметкой остаётся частичной. [Подробности](docs/CSS_0.1.44.md).

В 0.1.43 ускорено кодирование демонстрации и разделены захват кадра и кодирование. На одинаковой детальной сцене 1080p частота в движении выросла с 27.60 до 56.14 FPS; ровные 60 FPS во всех сценах не гарантируются. [Результаты и ограничения](docs/ENCODER_0.1.43.md).

В 0.1.38 добавлены громкость участников без включения плагинов, быстрые меню микрофона/камеры и изменение параметров активной демонстрации. [Подробности](docs/CALL_CONTROLS_0.1.38.md).

В 0.1.37 приложение переименовано в **Noctacord**: интерфейс, переводы, меню трея, установщик, ярлыки и сведения Windows. Существующие аккаунты и настройки используют прежнее хранилище. [Подробности](docs/NOCTACORD_0.1.37.md).

В 0.1.36 добавлены отчёты о приёме видео: Transport-CC по фактическому времени доставки и RTCP Receiver Reports. Они отправляются и при одном только просмотре. Диагностика различает исходное разрешение и размер вывода, показывает средний битрейт, количество пакетов, переполнение очереди и счётчики отчётов. Рост качества на живом сервере пока не подтверждён. [Подробности](docs/RECEIVE_FEEDBACK_0.1.36.md).

В 0.1.35 улучшен приём демонстраций: выбор активного слоя максимального качества, запрос Full HD через pixelCounts, увеличенный UDP-буфер для всплесков ключевых кадров, приём датаграмм без прежнего ограничения 1500 байт. Добавлены входящий битрейт и «Скопировать диагностику демки» в меню правой кнопки. Кодирование отправителя и исправление звука не менялись. Живое качество с официальным Discord ещё требует проверки.

В 0.1.34 музыкальная активность SoundCloud и других сервисов получила таймлайн, как Spotify: название трека, исполнитель, текущее время, полоса и длительность рядом с обложкой. Без переданной длительности показывается только прошедшее время.

В 0.1.33 стикеры PNG/APNG/GIF и пользовательские эмодзи отправляются ссылками FakeNitro. Ссылки эмодзи в Rustcord отображаются обычными эмодзи: 22 px внутри текста и 48 px отдельно; стикеры — 160 px. Реакции остаются обычными реакциями Discord. Настройки звука и исправление any=100 сохранены.

В 0.1.32 добавлены кнопка и вкладка стикеров: поиск по названиям/тегам, стикеры серверов, загрузка стандартных наборов и отправка через sticker_ids. Исправлен op 15: any=100 сохраняет звук демонстрации и RTX, отключаются только известные скрытые видео. Живой звонок с официальным клиентом в этой сборке не проверен.

В 0.1.30 добавлен выпадающий список сохранённых тем в настройках внешнего вида и редакторе. Импорт CSS автоматически сохраняет тему; выбор сохраняется после перезапуска.

В 0.1.29 исправлено обновление иконок Windows: установщик использует отдельный файл серой иконки для ярлыков и списка приложений, уведомляет оболочку об изменениях. Это обходит старый значок R в кэше Проводника.

В 0.1.28 добавлены анимированные фоны GIF, APNG и WebP из CSS-тем. В редакторе темы появился переключатель «Анимировать фон»; анимация приостанавливается в неактивном окне и при уменьшении движения. Кадры декодируются по очереди с ограниченной очередью, фон сохраняет масштаб, положение и затемнение. [Подробности](docs/ANIMATED_BACKGROUNDS_0.1.28.md).



В 0.1.25 проект переименован в **Rustcord Vladik Edition**. Обновлены название приложения, установщик, ярлыки и список установленных программ. Прежние аккаунт, настройки и папка существующей установки сохраняются. Подробнее: [docs/RENAME_0.1.25.md](docs/RENAME_0.1.25.md).

В 0.1.24 иконка заменена на символ Discord в чёрно-серых тонах: в окне, на панели задач, в трее, установщике и внутри клиента.

В 0.1.23 встроен набор Discord Halloween 2026 со звонком The Living Tombstone: звонки, сообщения, вход/выход, микрофон и наушники. Звуки работают без интернета. Прослушать каждый можно в настройках уведомлений. Подробнее: [docs/SOUNDS_0.1.23.md](docs/SOUNDS_0.1.23.md).

В 0.1.22 область звонка над личными сообщениями можно растягивать за разделитель. Демонстрация масштабируется вместе с ней и окном, сохраняя пропорции; двойной щелчок по границе возвращает половину доступной высоты. Подробнее: [docs/RESIZE_0.1.22.md](docs/RESIZE_0.1.22.md).

В 0.1.21 выбор языка действительно меняет интерфейс: русский и английский применяются сразу и сохраняются на устройстве. Переведены меню, настройки, звонки, системные подписи и даты. Подробнее: [docs/LANGUAGE_0.1.21.md](docs/LANGUAGE_0.1.21.md).

В 0.1.19 исправлена привязка звука демонстрации из объявления видеопотока. Передача экрана сохраняет заданные 60 FPS на неподвижной картинке, ограничение предпросмотра в 30 FPS убрано. Реальный тест Full HD показал 60,00 FPS в среднем; кодеки — H.264 и Opus. Результаты и ограничения: [docs/STREAM_0.1.19.md](docs/STREAM_0.1.19.md).

В 0.1.17 добавлен звук демонстрации через [захват аудио процессов Windows](https://learn.microsoft.com/en-us/samples/microsoft/windows-classic-samples/applicationloopbackaudio-sample/). При выборе окна передаётся звук его приложения и дочерних процессов; при выборе экрана — звук компьютера, кроме самого Rustcord. Переключатель «Передавать звук» включён по умолчанию. Правый клик по просматриваемому стриму открывает остановку просмотра, заглушение, громкость, приглушение при разговоре, отдельное окно и настройки. Звук стрима отделён от громкости голоса. Предпросмотр экрана вынесен из потока кодирования, чтобы тяжёлый интерфейс не задерживал отправку видео. Подробности проверки и ограничения: `docs/STREAM_0.1.17.md`.

В 0.1.16 сокращён расход памяти: бюджет текстур изображений уменьшен с 12 до 8 МиБ, скрытые анимации освобождаются через 3 секунды, обычные изображения — через 15 секунд. Одновременно загружаются и декодируются не более двух изображений, включая локальные оформления. Потоковые анимации хранят один кадр вперёд вместо двух. Предпросмотр собственной демонстрации подстраивается под размер плитки и возвращает исходное качество при разворачивании; разрешение и FPS передаваемого потока не меняются. Ограничен кэш разобранного текста, освобождается запас памяти после длинной истории. Методика и результаты замеров: `docs/MEMORY_NOTES.md`.

В 0.1.15 исправлено ограничение около **48 FPS на экране 144 Гц**. Значение `Default` у захвата Windows оставляло системный минимальный интервал около 16,7 мс. Теперь для 60 FPS явно задаётся нулевой интервал Windows, а лишние кадры отбрасывает ограничитель клиента. На реальном захвате тестовой анимации результат изменился с **47,63 до 59,49 FPS** после кодирования. Проверка не подключалась к Discord; качество у другого участника отдельно зависит от сети и приёмника. [Описание поведения Windows Capture](https://github.com/NiiightmareXD/windows-capture/issues/190)

В 0.1.14 демонстрация по умолчанию выбирает **1080p / 60 FPS** независимо от подписки. Разрешение и частота одинаково применяются к захвату, кодировщику и объявлению потока Discord. Для HD или 60 FPS целевой битрейт — 9 Мбит/с; для остальных режимов — 3,5 Мбит/с. Кодировщик экрана больше не пропускает кадры ради битрейта: при сложном изображении он может кратковременно превышаться. Источник меньше Full HD не увеличивается искусственно.

Ускорено преобразование экрана BGRA → I420, для экрана выбран быстрый режим кодирования. Поверх крупной плитки трансляции показаны фактический размер и FPS: **encoded** — кадры, подготовленные к отправке, **received** — кадры, декодированные здесь. Это не обещание частоты у друга: она зависит также от сети, приёмника и поведения Discord. При неподвижном экране Windows может не выдавать новые кадры, и счётчик снижается. Аппаратное кодирование/декодирование GPU в этой версии не реализовано; OpenH264 работает на CPU.

В 0.1.13 добавлены четыре нативных аналога функций Vencord в **Settings → Plugins**. Все выключены по умолчанию.

- **AnonymiseFileNames** заменяет имена вложений при отправке в чат и при создании поста форума. Режимы: случайное имя, постоянное имя и время отправки. Расширение и спойлер сохраняются. Содержимое файлов и метаданные внутри них не очищаются.
- **HideMedia** добавляет «Hide media» / «Show media» в меню сообщения. Скрывает его вложения, стикеры и embeds только у тебя. Настройка хранится отдельно для аккаунта, до 1000 сообщений; после этого забывается самое старое скрытие.
- **NoTypingAnimation** оставляет индикаторы набора текста статичными в чате и списке каналов.
- **NoServerEmojis** фильтрует подсказки после `:`: только Unicode, Unicode и текущий сервер или все эмодзи. Панель выбора эмодзи остаётся доступной.

Теперь встроено 57 плагинов. Это самостоятельные реализации на Rust, без среды выполнения Vencord и без поддержки загрузки его JavaScript-плагинов. Остальные функции требуют отдельного переноса.

Кнопка **Full screen** на плитке демонстрации открывает расширенный просмотр: демонстрация сверху, участники и кнопки звонка снизу. Пропорции видео сохраняются. Выход — **Esc** или кнопка в верхнем правом углу. Шумоподавление микрофона на базе RNNoise включено по умолчанию. Его можно переключить в **Voice & Video → Noise suppression**.

Для трансляций на 60 FPS захват Windows использует один ограничитель частоты, а локальный предпросмотр обновляется реже. Фактическое качество у другого участника нужно проверять в живом звонке.

Когда черновик превышает лимит сообщений Discord, кнопка **Send as text file** отправляет его как `message.txt`. Для этого в канале должно быть разрешено прикреплять файлы. Темы приложения и локальное оформление профиля доступны бесплатно, а локальное оформление видно в этом клиенте.

В версии 0.1.8 демонстрация экрана по умолчанию запрашивает 60 FPS. Клиент принимает вложения свыше 20 МБ до своего технического предела в 500 МиБ, а доступный размер отправки определяет Discord. Клиент больше не публикует активность «Играет в Rustcord Vladik Edition».

Клиент подключается к Discord напрямую. Для этой сборки используется отдельный профиль и отдельная запись в диспетчере учётных данных Windows. Discord может ограничить аккаунт за использование неофициального клиента. [Правила Discord](https://support.discord.com/hc/en-us/articles/115002192352-Automated-User-Accounts-Self-Bots)

Офлайн-демо открывает тестовый сервер и чат без входа в Discord.

```powershell
pwsh -File .\scripts\tactics-demo.ps1
```

Для сборки из исходников нужны Rust с MSVC, компоненты C++ Build Tools и Windows SDK.
Добавь NASM в `PATH` перед первой сборкой, чтобы OpenH264 использовал ассемблерные оптимизации.

```powershell
pwsh -File .\scripts\build-installer.ps1
```

Сборка приложения для запуска без установки.

```powershell
cargo build --locked --bin rustcord
New-Item -ItemType Directory -Force .\dist | Out-Null
Copy-Item .\target\debug\rustcord.exe .\dist\Rustcord-Vladik-Edition.exe
```

Ниже приведена документация исходного проекта. Релизы по её ссылкам относятся к стандартной сборке Rustcord.

---

<p align="center">
  <img src="assets/logo.svg" width="112" alt="Rustcord logo">
</p>

<h1 align="center">Rustcord</h1>

<p align="center">
  Rustcord is an unofficial desktop client for Discord, written in Rust with egui and tokio.<br>
  It runs on Windows, Linux and macOS and talks to Discord's HTTP API and Gateway directly.
</p>

<p align="center">
  <a href="https://getrustcord.netlify.app/">Website</a> ·
  <a href="#download">Download</a> ·
  <a href="https://github.com/r0sc/Rustcord/issues">Issues</a>
</p>

<p align="center">
  <img alt="Status: beta" src="https://img.shields.io/badge/status-beta-a42bea">
  <img alt="Rust" src="https://img.shields.io/badge/Rust-2024-a42bea?logo=rust&logoColor=white">
  <img alt="Platform" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux%20%7C%20macOS-0078d6">
  <img alt="License" src="https://img.shields.io/badge/license-MIT-green">
  <a href="https://github.com/r0sc/Rustcord/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/r0sc/Rustcord?label=release"></a>
  <a href="https://github.com/r0sc/Rustcord/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/r0sc/Rustcord/total"></a>
</p>

Rustcord is in beta. Almost all of the code was written with AI coding tools (Claude Code).
Many features have only been tested with offline demo data, not with a live account. The Linux
and macOS builds have had the least testing. Please report bugs as a
[GitHub issue](https://github.com/r0sc/Rustcord/issues).

> [!WARNING]
> Third-party clients that log in with a user account break Discord's Terms of Service and can
> get the account banned. Use Rustcord at your own risk. Rustcord does not automate anything and
> keeps to Discord's rate limits, but the risk remains. By default your activity shows "Playing Rustcord", so friends and Discord can see that
> you use a third-party client. Turn it off in Settings → Activity privacy. Rustcord is not
> affiliated with Discord.

## Features

### Chat and media

- Server list with folders and drag and drop, channel lists, DM list and member list.
- Message history that loads more while you scroll up.
- Markdown (bold, italic, underline, strike, code, code blocks, links, spoilers, quotes,
  headings, lists, timestamps), mentions, custom and Unicode emoji, image and GIF attachments,
  stickers, basic embeds and forwarded messages.
- Send, edit and delete your messages, reply with or without a ping, react, and forward a
  message to one channel.
- Polls: vote, remove your vote, see who voted and create one.
- File uploads by button, drag and drop or paste. Emoji and GIF pickers and `@ # :`
  autocomplete.
- Role icons next to names in chat and the member list, like Discord.
- Hidden words: messages with your words fold into one line and their pictures stay covered,
  only on your screen.
- Typing indicator, pins, search and mark unread.
- Threads: sidebar rows, the thread panel and creating threads.
- Forum and media channels with posts, tags and creating a post.
- Video uploads, video embeds and GIFV play inline. The player supports MP4 with H.264 and AAC.
- Images, GIFs and videos open in a viewer with zoom, pan, arrow keys, Save, Copy image and Copy
  link. The browser opens only from "Open in browser", for videos the player cannot play (WebM)
  and for YouTube or Twitch.
- Unread indicators, mention badges, a "new messages" bar, jump to present and a message
  context menu.
- Save messages to Inbox > Saved and get a reminder (in 1 hour, this evening, tomorrow or any
  time) while Rustcord runs. Only on this device; the text loads when shown.
- Quick switcher (Ctrl+K) for servers, channels, DMs and friends, with the `@ # ! *` prefixes.
- Tabs: middle-click a channel or DM to open it in a tab (drag to reorder), and Open in split view shows two chats side by side. Only the chat you are in counts as read.
- Focus mode (Ctrl+Shift+F) folds the server and channel lists away and centres the chat.
- Discord's navigation keys: Alt+↑/↓, Alt+Shift+↑/↓, Ctrl+Alt+↑/↓, Esc and Shift+Esc to mark
  read, and Ctrl+/. All keys can be changed under Settings → Keybinds.
- A disk cache of servers, channels, DMs, recent messages and images. Later starts show the
  cached UI at once and refresh it in the background.

### Servers and friends

- Friends (online, all, pending, blocked, add by username), DMs and group DMs.
- Edit name: set a friend's nickname (saved on Discord) or give anyone a name, tag or colour that only you see; their own name shows on hover.
- Message requests (accept, ignore, spam) and the inbox with mentions and unreads.
- Server administration: channels, categories, roles, permission overwrites, members, kick and
  ban, bans, invites, emoji and notification settings.
- Verified and partnered marks and the boost level show before the server name in the server
  bar tooltip and the server header ("Boost level 2, 9 boosts").

### Voice and video

- Voice channels and calls with DAVE end-to-end encryption, camera, screen share (Go Live) and
  watching streams.
- Camera and screen are only captured after an explicit click. Camera and screen share are
  Windows only for now. On Linux and macOS you can still watch others.
- A call island in the title bar shows the current voice call with mute and disconnect.

### Profiles and activity

- User profiles with notes.
- Online status and custom status, with presets you set again in one click.
- Profile cosmetics from Discord: avatar decorations, nameplates, profile effects and frames,
  display-name styles, profile themes, clan tags, badges, connections and games. An uploaded
  banner fades into the profile's background color.
- Clicking a badge shows what it means instead of opening a link, with its date when Discord
  gives one ("Subscriber since …").
- Clicking a server tag opens that server's card with Go to server, Join server or Apply to
  join.
- A local profile banner and avatar in Settings → Local profile. The banner can be any image or
  GIF, the avatar a GIF, APNG, animated WebP or still image. They replace your banner and avatar
  everywhere in this client and are only visible to you on this device. "Only on hover"
  animation keeps idle CPU at zero, and each override has its own *Reset* button.
- A cosmetics editor with Discord's shop catalog. Items you own go on your account only
  through "Apply to account". Without full Nitro, your picks show only in this client and are
  not sent.
- Activities: games with their art, party size and elapsed time, Spotify with album art and a
  progress bar, streaming and watching. They show in the member list, DMs, friends and profile
  cards.
- Your activity shows Rustcord by default, with the version and how long it has been open. A
  game you play shows first. Settings → Activity privacy has the switch and a preview.
- An optional Application ID in Settings → Activity privacy: the icon of an app you create in
  the Discord Developer Portal becomes the activity's picture.
- Game detection every 15 s, against Discord's list of detectable games and the games you add
  in Settings → Registered games. "Add it!" picks an open window. On Linux it also finds Wine
  and Proton games, on macOS app bundles.
- Detected games show their icon, or a controller when there is none. Others only see your
  game while "Share detected activity" in Settings → Activity privacy is on. That switch is
  synced with your account, as in the official app. Your added games stay on this PC.
- Discord Quests: a Quests row under Friends lists your quests, their rewards and your Orbs.
  Accept and claim each one with a click.
- Video quests only count while the video plays in Rustcord's player in a visible window. Discord
  counts play and stream quests only from its desktop app, so they have to be finished there.

### Account and settings

- Log in by QR code, with an email or phone number and password (with 2FA), or with a pasted
  token. The session token is kept in the OS credential store, and logging out clears it (see
  [Logging in](#logging-in)).
- User settings follow Discord's pages and order and can be searched. The pages include My
  Account, Profiles, Content & Social, Data & Privacy, Devices, Authorized Apps, Connections,
  Friend Requests, Appearance, Accessibility, Voice & Video, Chat, Notifications, Keybinds,
  Language, Streamer Mode, Advanced, Activity Privacy and more.
- Synced options are written to your account's settings. Options whose effect could not be
  confirmed are left out. Log Out and other destructive actions ask first.
- My Account security: email and phone, Change Password, SMS backup, View/Generate Backup Codes
  and Account Standing.
- Authenticator app setup (QR code and key, then backup codes) and removal. Security keys can be
  renamed and removed.
- The 2FA re-check that Discord asks for is supported. Disable and Delete Account only open
  discord.com.
- Passwords and codes are wiped from memory when their dialog closes. A rotated login token
  replaces the stored one.
- Themes in TOML with a live editor, three built-in themes, and import and export (see
  [Themes](#themes)).
- Gradient app themes (the Nitro color themes), free and only on this device.
- Settings open as a floating panel over the app.
- A custom title bar with window buttons, and a floating user panel.
- Channel icons keep Discord's meanings (`#` for text, a speaker for voice, megaphone, forum,
  media, stage, rules), with lock and age-restricted variants. No icon files are copied from
  Discord.
- Discord's UI font (gg sans) is downloaded at runtime from discord.com into the cache folder
  and never bundled. Settings → Appearance turns it off.
- Without gg sans, Rustcord uses the system font: Segoe UI on Windows, Noto Sans or DejaVu Sans
  on Linux, Arial on macOS.
- Decorated channel and role names (`・〢┊꒰ᘏ`, 𝐛𝐨𝐥𝐝 letters, box drawing) use the system's
  fallback fonts instead of empty boxes.

### Desktop

- A tray icon (notification area on Windows, system tray on Linux, menu bar on macOS), close to
  tray and open at login.
- An installer for each system, and automatic updates (see [Install](#install) and
  [Updates](#updates)).
- Desktop notifications for mentions and DMs, also while minimized. They use Windows
  notifications, freedesktop notifications on Linux and Notification Center on macOS.
- App sounds for messages, mentions, calls, voice join and leave, mute, deafen, push to talk and
  streams. Each sound can be turned off, and one volume setting covers all of them. Messages,
  mentions and incoming calls can use your own WAV or Ogg Opus file, everywhere or for one
  server, channel or DM.
- Music controls above the user panel on Windows and Linux: what the computer plays, with pause and next. Only you see it, and it can be turned off in Settings → Appearance.
- App lock: an optional PIN (and Windows Hello on Windows) at start, after a time without use and when opened from the tray. Notifications show no message text while it is locked. It only hides the window; the cache on disk is not encrypted. A forgotten PIN means signing out.
- Keyword alerts: your words get a notification and the mention highlight, even in muted
  channels.
- Quiet hours, with a pause from the tray or the account menu. Keyword alerts and quiet hours
  stay on this device.
- Game overlay on Windows (Settings → Game overlay). While a detected game is in front, two
  small click-through windows show who is talking in your voice channel and notification cards.
  Nothing is injected into the game, and only borderless or windowed games are supported.
- Crash reports: after a panic, Rustcord saves a small text report in the config folder
  (`crash/`, the newest 5). It holds the version, the system, the panic's message and place,
  and which plugins were on.
- The next start shows the report in a card with Copy report, Report on GitHub and Dismiss. If
  the panic came from a plugin, the card offers to turn that plugin off. Nothing is sent.

### Plugins

- 57 plugins in Settings → Plugins, modeled on Vencord's. All of them are off by default and
  only change this app. Their options are stored in `plugins.toml`.
- Translate sends a message's text to Google Translate, or to DeepL if you saved your key, only when
  you pick Translate on that message. Google's endpoint is unofficial and can stop working.

<details>
<summary>The 57 plugins</summary>

AccountPanelServerProfile, AnonymiseFileNames, BetterFolders, BetterRoleDot, CallTimer, CharacterCounter,
ClearURLs, ClientDiagnostics (frame, memory and connection numbers in Settings → Advanced),
CopyUserURLs, CustomIdle, FavoriteEmojiFirst, FriendsSince, GameActivityToggle, HideMedia, ImageZoom,
IrcColors, MemberCount, MessageLinkEmbeds, MessageLogger (memory only), MoreUserTags,
MutualGroupDMs, NoBlockedMessages, NoReplyMention, NoServerEmojis, NoTypingAnimation, NotificationLog (a Recent tab in the Inbox,
with the silenced ones), OnePingPerDM, OpenInApp, PermissionsViewer, PinDMs, PlatformIndicators,
QuickMention (a Mention button in the hover bar), QuickReply (Ctrl+Up and Ctrl+Down to reply, with Shift to edit your own),
ReadAllNotificationsButton, RelationshipNotifier, ReplyTimestamp, ReverseImageSearch, ServerInfo, ShowConnections,
ShowBadgesInChat (grey badge marks after names), ShowHiddenChannels, ShowMeYourName, ShowTimeoutDuration, SilentMessageToggle, SilentTyping,
TextReplace, Translate (in the chat: Google, or DeepL with your key), TypingIndicator, TypingTweaks, UserVoiceShow, ValidUser, VcNarrator
(Windows speech, `say` on macOS, `spd-say` on Linux), ViewIcons, ViewRaw, VoiceMessages
(playback), VolumeBooster (up to 400 %, local mix only), WhoReacted.

</details>

Not included: other Nitro features, account creation, a sticker picker, slash commands and bot
components, and completing quests automatically.

## Download

The [website](https://getrustcord.netlify.app/) offers the file for your system. All files are
also on the [latest release](https://github.com/r0sc/Rustcord/releases/latest) page. `<version>`
is the release's version, for example `0.1.5`.

| System | File |
|---|---|
| [Windows, 64-bit](https://github.com/r0sc/Rustcord/releases/latest) | `Rustcord-Setup-<version>.exe` |
| [Debian, Ubuntu, Mint and relatives, 64-bit x86](https://github.com/r0sc/Rustcord/releases/latest) | `rustcord_<version>_amd64.deb` |
| [Any Linux, 64-bit x86, glibc 2.35+](https://github.com/r0sc/Rustcord/releases/latest) | `rustcord-<version>-linux-x86_64.tar.gz` |
| [macOS 11+, Apple silicon and Intel](https://github.com/r0sc/Rustcord/releases/latest) | `Rustcord-<version>-macos-universal.dmg` |

The release also holds the macOS update package `.app.tar.gz`, the signed update feed
`latest.json` with `latest.json.sig`, and `SHA256SUMS` for
[verifying downloads](#verifying-downloads).

The Windows setup is not code-signed and the macOS app is not notarized, so the first start
needs one extra step (see [Install](#install)). To build from source, see [Build](#build).

## Install

### Windows

`Rustcord-Setup-<version>.exe` is a single exe of about 23 MB with the app inside, built from
`src/bin/rustcord-setup`. It installs for your Windows user only and needs no administrator
rights.

The app goes to `%LOCALAPPDATA%\Programs\Rustcord`, with a Start menu shortcut, an optional
desktop shortcut and an entry in Settings → Apps. "Open Rustcord when I sign in to Windows" is
on by default and starts Rustcord hidden in the notification area. Running a newer setup by hand
updates Rustcord in place, after asking a running Rustcord to quit. `--silent` installs with the
default options and no window.

The setup is not code-signed, so SmartScreen may show "Windows protected your PC". Select
**More info**, then **Run anyway**.

Click the icon in the notification area to open the window. Right-click it for Open Rustcord,
Mute, Deafen and Quit Rustcord. Closing the window (the × in the title bar) only hides it, so
notifications and voice keep working. Settings → Windows settings has "Minimize to tray when I
close the window" (turn it off to quit on close), "Open Rustcord when I sign in to Windows" and
"Start minimized". Starting Rustcord again brings the running window to the front.
`rustcord.exe --quit` quits the running one.

To uninstall, use Settings → Apps → Rustcord → Uninstall. "Also delete my local data and sign
out" also removes the settings, the cache and the saved login.

To build the setup yourself (Windows, see [Build](#build)):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-installer.ps1   # -> dist\Rustcord-Setup-<version>.exe
```

### Linux

Two packages for 64-bit x86 with glibc 2.35 or newer (Ubuntu 22.04+, Debian 12+, Fedora 36+):

- `rustcord_<version>_amd64.deb` for Debian, Ubuntu, Mint and their relatives:
  `sudo apt install ./rustcord_<version>_amd64.deb`. `sudo apt remove rustcord` removes it.
- `rustcord-<version>-linux-x86_64.tar.gz` for any distribution, installed for your user only
  (no root):

  ```bash
  tar -xzf rustcord-<version>-linux-x86_64.tar.gz
  sh rustcord-<version>/install.sh                     # add --no-autostart to skip the login start
  sh ~/.local/share/rustcord/install.sh --uninstall    # later; --purge also deletes settings, cache and login
  ```

  It puts the app in `~/.local/bin/rustcord`, its app menu entry and icons in
  `~/.local/share`, and the login start in `~/.config/autostart/rustcord.desktop`. Running a
  newer `install.sh` by hand updates Rustcord in place and keeps your login start choice. A
  running Rustcord is asked to quit first. The tarball uses the system's libraries: ALSA,
  OpenSSL 3, OpenGL, X11 and libxkbcommon-x11. `install.sh` says when libxkbcommon-x11 is
  missing.

"Open Rustcord when I log in" is on by default. Rustcord turns it on at its first start, and
Settings → Linux settings turns it off. It starts Rustcord hidden in the system tray.

Wayland does not let an app hide its window to a tray, so Rustcord runs on X11, and through
XWayland on Wayland desktops, as Discord's app does. The tray icon needs a desktop with a
StatusNotifierItem tray, such as KDE, Xfce, Cinnamon or Ubuntu's GNOME. Plain GNOME (Fedora)
needs the AppIndicator extension, otherwise closing the window quits Rustcord. The login is kept
in the Secret Service keyring (GNOME Keyring or KWallet). Without one, Rustcord cannot remember
it.

Turn off "Open Rustcord when I log in" before `apt remove rustcord`. The login start belongs to
your user and stays behind, though it does nothing once the app is gone.

### macOS

`Rustcord-<version>-macos-universal.dmg` runs on Apple silicon and Intel Macs with macOS 11
or newer. Open it and drag Rustcord onto Applications.

The app is not notarized by Apple, since notarization needs a paid Apple developer account.
macOS therefore blocks the first start ("Apple could not verify…"). Open Rustcord once, then go to System Settings →
Privacy & Security and click **Open Anyway** next to the Rustcord message. Since macOS 15,
right-click → Open no longer skips the check. On macOS 14 and older, right-click Rustcord in
Applications → **Open** → **Open** also works. In Terminal,
`xattr -dr com.apple.quarantine /Applications/Rustcord.app` does the same.

The app is only ad-hoc signed, so macOS may ask again for the microphone and the keychain (the
saved login) after each update.

Closing the window keeps Rustcord in the menu bar. Quit it from the menu bar icon or with
Cmd+Q. "Open Rustcord when I log in" is on by default. It adds a login item in
`~/Library/LaunchAgents/io.github.r0sc.rustcord.plist`, and macOS shows a notice when it is
added. To uninstall, turn that off in Settings → macOS settings, quit Rustcord and move it from
Applications to the Trash.

### Updates

Установленные Windows-копии Noctacord начиная с 0.1.47 проверяют подписанный
файл [latest.json](https://gothcity.fun/updates/latest.json) при запуске и каждые
6 часов. Более новая версия скачивается в фоне, проверяется по подписи Ed25519,
размеру и SHA-256 и устанавливается при запуске, по кнопке или после 10 минут
в трее. Во время звонка установка откладывается. Аккаунт и настройки сохраняются.
Настройки → Windows → Обновления позволяют проверить вручную и выключить автоустановку.

В версиях до 0.1.47 проверка была отключена: на 0.1.47 нужно перейти вручную один
раз. Portable-копии получают ссылку на сайт. [Выпуск обновлений и ограничения](docs/UPDATES_0.1.47.md).

Сайт видит IP и User-Agent `Noctacord/<версия>`. Обновления не используют Discord-токен,
куки или другие заголовки аккаунта.

### Verifying downloads

Every release has `SHA256SUMS` with the SHA-256 of each file in it: compare with
`Get-FileHash Rustcord-Setup-<version>.exe` (PowerShell), `sha256sum -c SHA256SUMS
--ignore-missing` (Linux) or `shasum -a 256 <file>` (macOS).

The update feed `latest.json` names the newest version and, per system, the package's URL,
SHA-256 and size. It is signed with Ed25519 (`latest.json.sig`, base64); the public key is
[`assets/update-signing.pub`](assets/update-signing.pub), built into the app. Rustcord checks
the signature before it reads anything in the file, accepts only newer versions from this
Noctacord website, and checks the size and SHA-256 before it uses a download. To
check the signature yourself with OpenSSL 3 (bash):

```bash
{ printf '\x30\x2a\x30\x05\x06\x03\x2b\x65\x70\x03\x21\x00'; base64 -d update-signing.pub; } > pub.der
base64 -d latest.json.sig > latest.json.sig.bin
openssl pkeyutl -verify -pubin -keyform DER -inkey pub.der -rawin -in latest.json -sigfile latest.json.sig.bin
```

## Logging in

The login screen has three tabs:

- QR code (the default): open the Discord mobile app → Settings → Scan QR Code, scan the code
  and confirm on the phone. Each code lives about two minutes. After that, click *New code*;
  Rustcord never retries on its own.
- Email: an e-mail address or phone number (`+49…`) and the password. If the account uses
  two-factor authentication, Rustcord then asks for a code from the authenticator app, an SMS
  code (*Send SMS* first) or one of the backup codes.
- Token: paste an account token. The tab explains where to find it.

Discord asks for a captcha for logins it finds unusual and after many sign-in attempts. On
Windows and macOS, Rustcord then shows Discord's hCaptcha in the sign-in card, under the
password or 2FA code field. After you solve it, Rustcord sends the same login again with the
result, and *Cancel* ends the attempt. A picture challenge covers the window until you finish it
or click beside it. The captcha only talks to hCaptcha, never to Discord, and its temporary
profile is deleted afterwards. `docs/AUTH_NOTES.md` has the details and the origin it runs
under.

Limits:

- Rustcord never solves or bypasses a captcha. It shows Discord's captcha and passes your answer
  on, and Discord can still refuse an answer given in Rustcord. The QR code and token tabs do not
  depend on the captcha.
- On Linux, and on Windows without the WebView2 runtime, Rustcord cannot show the captcha. It
  says so, and more attempts do not help. Wait a while, use the token tab, or sign in once in the
  official app.
- Accounts whose only 2FA method is a security key or passkey, and Discord's "new login
  location" checks (e-mail link or SMS), need the QR code or one login in the official app.
- Every login attempt is one click. Rate limits are shown ("Wait N s") and never retried
  automatically.

What is stored: only the resulting session token, and only with *Remember on this device*
checked (in the OS credential store, see [Files and settings](#files-and-settings)). The password
and 2FA code are never written to disk or logs and are not shown in error messages. Rustcord
wipes its own copies from memory after sending them. The QR login uses a new RSA key per code
that only lives in memory.

## Build

Requirements:

- Rust stable, 1.95 or newer.
- Windows: the MSVC build tools (Visual Studio Build Tools with "Desktop development with C++").
- Linux: a C and C++ compiler, `pkg-config` and the ALSA and OpenSSL development packages. On
  Debian and Ubuntu: `sudo apt install build-essential pkg-config libasound2-dev libssl-dev`.
- macOS: the Xcode command line tools (`xcode-select --install`).

```bash
cargo build --release
```

The binary is `target/release/rustcord` (`rustcord.exe` on Windows, which embeds
`assets/rustcord.ico` via `build.rs`). Run the tests with:

```bash
cargo test
```

If the project lives in a very deep folder, the MSVC linker can fail with `LNK1104` because
of the 260-character path limit. Build into a short target directory instead:

```powershell
$env:CARGO_TARGET_DIR = 'C:\rc-target'; cargo build --release   # PowerShell
```

```bash
CARGO_TARGET_DIR='C:/rc-target' cargo build --release            # Git Bash
```

The binary is then at `C:\rc-target\release\rustcord.exe`.

The Linux and macOS packages:

```bash
bash scripts/build-linux.sh   # on Linux (needs dpkg-deb): dist/rustcord_<version>_amd64.deb and dist/rustcord-<version>-linux-x86_64.tar.gz
bash scripts/build-macos.sh   # on a Mac: dist/Rustcord-<version>-macos-universal.dmg and .app.tar.gz (both architectures, ad-hoc signed)
```

`.github/workflows/release.yml` builds all three systems on GitHub. It never runs on pushes or
pull requests. Start it under Actions → release → Run workflow to get the packages as workflow
artifacts; "check_only" runs only fmt, clippy and the tests. Pushing a tag `v<version>` that
matches the version in `Cargo.toml` also creates a draft release with the packages, the signed
update feed and `SHA256SUMS`, to publish by hand (see [Releasing](#releasing)).

The grayscale Discord app icons are made from `assets/logo.svg` and `assets/logo-small.svg`.
`assets/logo-mono.svg` is the flat mark for the tray; `logo_mark` in `src/ui/sidebar.rs` shares
the exported app image. Asset attribution is in `assets/ICON_SOURCE.md`.
After editing the SVGs, regenerate the icons with this command, which uses the dev-only
dependency `resvg`:

```bash
cargo run --example export_icons
```

## Files and settings

| What | Windows | Linux | macOS |
|---|---|---|---|
| Config (`settings.toml`) | `%APPDATA%\Rustcord\config\` | `~/.config/rustcord/` | `~/Library/Application Support/Rustcord/` |
| Themes (`*.toml`) | `…\config\themes\` | `…/themes/` | `…/themes/` |
| Local profile overrides | `…\config\overrides\` (`overrides.toml` and image copies) | `…/overrides/` | `…/overrides/` |
| Cache (snapshot, images) | `%LOCALAPPDATA%\Rustcord\cache\` | `~/.cache/rustcord/` | `~/Library/Caches/Rustcord/` |
| Updates (downloads, `state.toml`) | `%LOCALAPPDATA%\Rustcord\cache\update\` | `~/.cache/rustcord/update/` | `~/Library/Caches/Rustcord/update/` |
| Discord's device cookies and the logged-out fingerprint (`device.json`, kept across restarts and logouts; owner-only on Linux and macOS) | `…\config\device.json` | `…/device.json` | `…/device.json` |
| Login token | Windows Credential Manager (generic credential `user-token.Rustcord`) | Secret Service | Keychain |
| DeepL key (Translate plugin) | Windows Credential Manager (generic credential `deepl-api-key.Rustcord`) | Secret Service | Keychain |
| Added games, saved games list | `…\config\games.json`, `…\cache\detectable.tsv` | `…/games.json`, `~/.cache/rustcord/detectable.tsv` | `…/games.json`, `~/Library/Caches/Rustcord/detectable.tsv` |
| Installed app (setup) | `%LOCALAPPDATA%\Programs\Rustcord\` | `/usr/bin/rustcord` (.deb), `~/.local/bin/rustcord` (install.sh) | `/Applications/Rustcord.app` |
| Start at sign-in | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, value `Rustcord` | `~/.config/autostart/rustcord.desktop` | `~/Library/LaunchAgents/io.github.r0sc.rustcord.plist` |

The token is never written to a file or a log. Logging out deletes it from the credential
store and deletes the cache. `RUSTCORD_HOME=<dir>` moves config and cache to `<dir>/config`
and `<dir>/cache` (portable mode).

### settings.toml

Written by the settings page; all keys are optional.

```toml
theme = "Nightshade"          # built-in name or the name of a theme in the themes folder
desktop_notifications = true
send_read_acks = true         # mark viewed channels read on your account (syncs other devices)
show_member_list = true
animate_others = "hover"      # "always" or "hover": animated avatars and emoji of others
minimize_to_tray = true       # × hides the window to the notification area (Quit is in the tray menu)
auto_update = true            # install updates automatically (the check runs either way)
# [sounds]                    # Notifications > Sounds
# enabled = true
# volume = 70                 # percent, 0-100
# off = ["mention"]           # sounds switched off (message, mention, incoming_ring, join, ...)
# [keyword_alerts]            # Notifications > Keyword alerts
# everywhere = true           # false: only `places` (server or channel ids)
# places = ["123"]
# [[keyword_alerts.keywords]]
# text = "release"
# whole_word = true
# [[hidden_words]]           # Content & social > Hidden words (messages fold into one line)
# text = "spoilerword"
# whole_word = true
# [[custom_names]]            # Edit name (this device only)
# id = "123"                  # their user id
# name = "Ali"
# tag = "work"
# color = 4886754             # 0xRRGGBB
# [[saved]]                   # Inbox > Saved: ids only, the text loads when shown
# owner = "123"               # your user id
# channel_id = "456"
# message_id = "789"
# remind_at = 1800000000      # optional reminder (Unix seconds)
# [quiet_hours]               # Notifications > Quiet hours
# enabled = false
# days = 127                  # bit 0 Monday .. bit 6 Sunday
# start = 1320                # minutes after midnight (22:00)
# end = 420                   # 07:00
# paused_until = 1800000000   # set by the tray / account menu pause (Unix seconds)
# client_build_number = 0     # optional: sent in the client properties
# system_locale = "en-US"
```

### Themes

Rustcord has three built-in themes: **Nightshade** (the default), **Lilac** and **High
Contrast**. Create your own in Settings → Appearance (live preview, *Save as…*, *Import…*,
*Export…*) or put a file into the themes folder:

```toml
name = "Forest Night"
dark = true

[colors]
background = "#16201b"        # message area
sidebar = "#111915"           # channel / DM list
guild_bar = "#0b110e"         # server icon column
surface = "#1f2b25"           # inputs, embeds, popups
text = "#e3efe7"
text_muted = "#93a89b"
accent = "#5fbf7a"
accent_text = "#08140c"       # text drawn on the accent color
message_hover = "#1b2620"
mention_highlight = "#23402c"
link = "#8fd0ff"
danger = "#ef6b5f"
code_background = "#0f1612"

[font]
ui_font = 'C:\Windows\Fonts\georgia.ttf'   # empty = built-in
mono_font = 'C:\Windows\Fonts\consola.ttf' # empty = built-in
size = 17.0

[layout]
corner_radius = 12.0
compact = false               # true = compact rows without avatars
```

Colors are `#rrggbb` or `#rrggbbaa`. Font paths must be local files. The old built-in theme
names Ember Dark and Paper Light still load, as Nightshade and Lilac.

## Performance

| Window visible (GL context ready) | First frame (cached UI) | RAM (working set) | Idle CPU |
|---|---|---|---|
| 183 ms | 199 ms | 96.0 MB (87.0 MB private) | 0 % |

Measured with a release build on a Ryzen 7 5825U with Windows 11, median of 5 runs, offline with
cached data for 3 servers and DMs. No network images were loaded. With a live connection,
avatars and attachments add to RAM; textures are capped at a 12 MB budget and evicted when
unused.

## Development

The Gateway client handles heartbeats, zombie detection, resume, reconnect backoff and
zlib-stream compression. REST requests follow the per-bucket and global rate limits and honor
`retry_after`.

- `docs/ARCHITECTURE.md`: module layout (`gateway/`, `api/`, `cache/`, `ui/`, `theme/`,
  `assets/`), data flow, rules and test hooks (`RUSTCORD_OFFLINE`, `RUSTCORD_SCREENSHOT`, …).
- `docs/PROTOCOL_NOTES.md`: the user-API protocol details the client implements.
- `docs/AUTH_NOTES.md`: the password, 2FA and QR login (remote auth v2) protocol.
- `docs/EGUI_0_37_NOTES.md`: egui 0.37 API notes.
- `docs/FEATURES_NOTES.md`: endpoints and events for chat, social, account and server features.
- `docs/VOICE_NOTES.md`, `docs/VOICE_DESIGN.md`, `docs/VIDEO_DESIGN.md`: the voice and video
  protocol (including DAVE) and the `src/voice/` engine.
- `docs/CHAT_ESSENTIALS_DESIGN.md`, `docs/SOCIAL_DESIGN.md`, `docs/ACCOUNT_SERVER_DESIGN.md`,
  `docs/SOCIAL_UI_DESIGN.md`: backend contracts and UI hook-up per feature block.
- `docs/DESIGN.md`: the design spec for the UI.
- `docs/MEDIA_DESIGN.md`: the inline video player and the media viewer.
- `docs/QUESTS_NOTES.md`: quests, the video progress rule and why play and stream quests are not
  advanced.
- `docs/UPDATER_DESIGN.md`: the self-updater, with the feed, signature, install per system and
  test hooks.
- `docs/RELEASING.md`: the update signing key, key rotation and repository hardening.
- `scripts/preview60.py` retakes the Noctacord gallery using a temporary offline profile on Windows.
  Run `python -I scripts/preview60.py --exe dist/Noctacord-0.1.61.exe --gallery` with the standalone client.

### Releasing

1. Set `version` in `Cargo.toml` (plain `X.Y.Z`, higher than the last release), run
   `cargo build` so `Cargo.lock` follows (CI builds with `--locked`), and commit both.
   In the same commit, clear the `next` flags in `site/plugins.json` and the "Next release"
   chips in `site/index.html`, and retake `docs/screenshots/` if the app changed.
2. Tag it with the same version and push the commit and the tag:
   `git tag v0.1.1 && git push origin main v0.1.1`.
3. The release workflow builds the three systems and writes `latest.json` with
   `scripts/make-update-manifest.py`. It signs the feed with the repository secret
   `RUSTCORD_UPDATE_SIGNING_KEY` and verifies the signature against `assets/update-signing.pub`;
   a missing or wrong key fails the run. Then it adds `SHA256SUMS` and creates a **draft**
   release.
4. Check the draft: the four packages from [Download](#download), the `.app.tar.gz`,
   `latest.json` (its `version` and the four URLs point at this tag), `latest.json.sig` and
   `SHA256SUMS`. Then publish it. Installed copies pick it up within 6 hours
   (`releases/latest` ignores drafts and prereleases, so only a published release counts).

Creating, rotating and replacing the signing key is described in
[`docs/RELEASING.md`](docs/RELEASING.md).

## Credits

- The plugins do what [Vencord](https://github.com/Vendicated/Vencord)'s plugins (GPL-3.0) do.
  They are re-implemented in Rust, and no Vencord code, keys or assets are included.
- The README screenshots use the files in `docs/screenshot-assets/` (read by
  `scripts/readme-shots.py`). These files keep their own licenses; the MIT license covers
  Rustcord itself.
  - The live stream and the profile banner show one frame of
    [Red Eclipse 1,5 Gameplay 1](https://commons.wikimedia.org/wiki/File:Red_Eclipse_1,5_Gameplay_1.webm)
    by Premitre, licensed [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), via
    Wikimedia Commons (a still frame, scaled).
  - Avatars from Wikimedia Commons, cropped and scaled. Соня:
    [Cat face in sunlight](https://commons.wikimedia.org/wiki/File:Cat_face_in_sunlight_%28Unsplash%29.jpg)
    by Alicja Koczaska (CC0). Макс: [Crab Nebula](https://commons.wikimedia.org/wiki/File:Crab_Nebula.jpg)
    by NASA, ESA, J. Hester and A. Loll (public domain). Мира:
    [Neon streets](https://commons.wikimedia.org/wiki/File:Neon_streets_%28Unsplash%29.jpg) by
    JINDONG H (CC0). Даня:
    [Portrait of a labrador retriever](https://commons.wikimedia.org/wiki/File:Portrait_of_a_labrador_retriever.jpg)
    by Dktue (CC0).
  - Лёша uses the test landscape from `tests/fixtures/media/demo.png`. The chat attachment
    and the sign-in screen use the project's own artwork in `assets/night/`.

## License

MIT, see [LICENSE](LICENSE).

The Rustcord logo (`assets/`) is original to this project and does not use Discord's logo,
wordmark or brand colors. Discord's UI font (gg sans) is not part of this repository; it is
only downloaded at runtime.
