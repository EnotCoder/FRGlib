# 12. Шаблоны

Готовые заготовки проектов лежат в `templates/` — рядом с `src/` и `examples/`.
Они не входят ни в библиотеку, ни в её `.crate`: это отдельные Cargo-проекты,
которые разворачиваются командой.

## Зачем отдельный CLI

`cargo frglib` живёт в `tools/cargo-frglib` — отдельном workspace-крейте.
Он не зависит от `frglib`, поэтому установка не собирает SDL3, `wgpu` и
системные библиотеки:

```bash
cargo install --path tools/cargo-frglib

# Или из репозитория, без локального checkout:
cargo install --git https://github.com/EnotCoder/FRGlib.git cargo-frglib
```

`cargo add frglib` сам команду не установит: CLI ставится один раз отдельно.
После установки `cargo frglib ...` работает из любого каталога — шаблоны
вшиты в бинарник на этапе сборки через `build.rs`.

## Каталог шаблонов

| Имя | Что внутри | Фичи `frglib` |
|---|---|---|
| `basic` | Чёрное окно, `poll()`, `FrameClock`, выход по Escape | — |
| `draw` | `frame_with`, `Object`, заливка, обводка, вращение | — |
| `particles` | `ParticleSystem`, `Emitter`, фонтан за курсором и вспышка | — |
| `input` | Клавиши, мышь, движение по `dt`, обработка `FocusLost` | — |
| `tilemap` | `TileMap`, камера, видимые клетки и ходьба по карте | — |
| `ui` | `Font`, `Text`, `Button`, `Slider`, встроенный шрифт | — |
| `wgpu-2d` | `WgpuWindow`, `Renderer2D`, фигуры, текст, шрифт | `wgpu` |
| `wgpu-3d` | `WgpuWindow`, `Renderer3D`, сетка, куб, орбитальная камера | `wgpu` |
| `platformer` | 2D-платформер: `TileMap`, гравитация, прыжок, монеты, камера | — |
| `clicker` | Кликер: клик по кристаллу, магазин, частицы, растущий счёт | — |
| `fps-3d` | 3D от первого лица: WASD, обзор мышью, стрельба, прицел | `wgpu` |

`new` без `-t` использует `basic`. Игровые шаблоны — компактные стартовые
точки, а не полноценные игры: большие примеры по-прежнему лежат в
`examples/2d_games/` и `examples/3d_games/`.

## `cargo frglib new`

Создаёт отдельный проект:

```bash
cargo frglib new my-game
cargo frglib new my-game -t draw
cargo frglib new my-game -t wgpu-3d
cargo frglib new my-game -t platformer
cargo frglib new my-game -t fps-3d
```

Что происходит:

1. Имя пакета нормализуется: пробелы и `_` становятся `-`, заглавные буквы
   опускаются. `My Game` превращается в `my-game`.
2. Если каталог не существует, он создаётся. Если существует и не пуст, без
   `--force` команда откажется работать.
3. Все текстовые файлы шаблона проходят подстановку плейсхолдеров.
4. `cargo-generate.toml` в готовый проект не копируется.
5. Печатаются следующие шаги: `cd`, `cargo run` и подсказка про `bundled`.

Полезные флаги:

```bash
cargo frglib new my-game --frglib-path ../FRGLib   # path-зависимость вместо crates.io
cargo frglib new my-game --frglib-version 0.6      # другая версия в Cargo.toml
cargo frglib new my-game --force                   # непустой каталог, перезапись
```

`--frglib-path` удобен при работе над самой библиотекой: новый проект будет
собираться из локального checkout, а не из опубликованной версии.

## `cargo frglib add`

Добавляет шаблон в **существующий** Cargo-проект как пример:

```bash
cd my-game
cargo frglib add ui
cargo run --example ui

cargo frglib add wgpu-3d
cargo run --example wgpu_3d

cargo frglib add platformer
cargo run --example platformer
```

Что происходит:

- `src/main.rs` пользователя не трогается;
- шаблон пишется в `examples/<имя>.rs`, дефис заменяется на `_`;
- ассеты пишутся в `examples/<имя>_assets/`;
- в `Cargo.toml` добавляется зависимость `frglib`, если её не было, и
  нужные фичи (`wgpu`), если шаблон их требует;
- существующие фичи сохраняются, дубликаты не появляются;
- `path`/`git`-источник `frglib` сохраняется: `add` не заменяет его на
  crates.io;
- если пример или ассеты уже существуют, без `--force` команда откажется
  работать.

Cargo сам находит `examples/*.rs`, поэтому отдельная секция `[[example]]` не
нужна. В отличие от `new`, здесь `{{asset_dir}}` превращается в
`examples/<имя>_assets`, а не в `assets`.

`add` не устанавливает системные зависимости. Если в системе нет SDL3:

```bash
cargo run --example ui --features frglib/bundled
```

## `cargo frglib list`

Показывает шаблоны и фичи, которые они включают:

```text
Шаблоны FRGLib:

  basic      чёрное окно, цикл событий и FrameClock (шаблон по умолчанию)
  draw       окно и drawing через frame_with: фон, фигуры, камера
  particles  частицы: фонтан за курсором и вспышка по клику
  input      движение WASD/стрелками, мышь и сброс по Space
  tilemap    TileMap, камера, видимые клетки и ходьба по карте
  ui         текст, кнопка и слайдер поверх окна
  wgpu-2d    WgpuWindow и Renderer2D: фигуры и текст  [features: wgpu]
  wgpu-3d    WgpuWindow и Renderer3D: сетка, куб и орбитальная камера  [features: wgpu]
  platformer 2D-платформер: TileMap, гравитация, прыжок, монеты и камера
  clicker    кликер: клик по кристаллу, магазин, частицы и растущий счёт
  fps-3d     3D от первого лица: ходьба, обзор мышью, стрельба и прицел  [features: wgpu]
```

Описания лежат в `TEMPLATE_INFO` в `tools/cargo-frglib/src/main.rs`, а сами
файлы шаблонов находятся автоматически.

## Совместимость с `cargo-generate`

Каждый шаблон — обычный `cargo-generate`-шаблон: в нём есть
`cargo-generate.toml`, а файлы используют Liquid-плейсхолдеры.

```bash
cargo install cargo-generate

cargo generate --git gh:EnotCoder/FRGlib templates/ui --name my-game --silent
cargo generate --git gh:EnotCoder/FRGlib templates/wgpu-3d --name my-game --silent
```

`--silent` подставляет значения по умолчанию. Без него `cargo-generate`
спросит версию `frglib`, а для шаблонов со шрифтом — ещё и каталог ассетов.
Можно передать значения явно:

```bash
cargo generate --git gh:EnotCoder/FRGlib templates/ui \
  --name my-game -d frglib_version=0.7.0 -d asset_dir=assets
```

Из локального checkout вместо `--git` используется `--path`:

```bash
cargo generate --path /path/to/FRGLib/templates/wgpu-3d --name my-game
```

`cargo-generate` не умеет режим `add`: он всегда разворачивает шаблон в
отдельный проект. Для добавления примера в существующий проект нужен
`cargo frglib add`.

## Плейсхолдеры

| Плейсхолдер | Значение |
|---|---|
| `{{project-name}}` | Имя пакета, например `my-game` |
| `{{crate_name}}` | Имя пакета с `_`, например `my_game` |
| `{{frglib_version}}` | Версия библиотеки из корневого `Cargo.toml` |
| `{{asset_dir}}` | `assets` для `new` или `examples/<имя>_assets` для `add` |

`project-name` и `crate_name` — встроенные плейсхолдеры `cargo-generate`.
`frglib_version` и `asset_dir` объявлены в `cargo-generate.toml` каждого
шаблона, поэтому `cargo-generate` тоже умеет их подставлять.

Версия `frglib_version` по умолчанию берётся из версии пакета `frglib` в
корневом `Cargo.toml` на этапе сборки CLI. Тест
`cargo_generate_defaults_match_the_library_version` следит, чтобы
`cargo-generate.toml` не отстал от библиотеки.

## Ассеты

Шаблоны `ui`, `wgpu-2d`, `platformer`, `clicker` и `fps-3d` содержат:

```text
assets/
├── font.ttf   # Fredoka, SIL Open Font License
└── OFL.txt    # текст лицензии
```

Шрифт встроен в бинарник через `include_bytes!`, поэтому пример не зависит от
текущего каталога. Путь записан как `"../{{asset_dir}}/font.ttf"`:

- для `new` это `src/main.rs` → `../assets/font.ttf`;
- для `add` это `examples/ui.rs` → `../examples/ui_assets/font.ttf`.

В `cargo-generate.toml` у этих шаблонов стоит `exclude = ["assets/**"]`:
шрифт двоичный, и `cargo-generate` не должен пытаться прогнать его через
Liquid. При обычном копировании файлы всё равно попадают в проект.

## Свой шаблон

1. Создай `templates/<имя>/` с `Cargo.toml`, `src/main.rs`,
   `.gitignore` и `cargo-generate.toml`. Файлы находятся автоматически,
   список в `build.rs` править не нужно.
2. В `Cargo.toml` используй `{{project-name}}` и `{{frglib_version}}`:
   ```toml
   [package]
   name = "{{project-name}}"
   version = "0.1.0"
   edition = "2021"

   [workspace]

   [dependencies]
   frglib = "{{frglib_version}}"
   ```
   Пустая секция `[workspace]` делает проект самостоятельным, даже если его
   создали внутри другого workspace.
3. Если нужны фичи, перечисли их в зависимости — `cargo frglib add` перенесёт
   их в `Cargo.toml` пользователя:
   ```toml
   frglib = { version = "{{frglib_version}}", features = ["wgpu"] }
   ```
4. Добавь `cargo-generate.toml`:
   ```toml
   [template]
   cargo_generate_version = ">=0.23.0"

   [placeholders]
   frglib_version = { type = "string", prompt = "FRGLib version", default = "0.7.0" }
   ```
   Если шаблон использует `{{asset_dir}}`, объяви и его:
   ```toml
   asset_dir = { type = "string", prompt = "Asset directory", default = "assets" }
   ```
   Для двоичных ассетов добавь `exclude = ["assets/**"]` в секцию `[template]`.
5. Добавь описание в `TEMPLATE_INFO` в `tools/cargo-frglib/src/main.rs` —
   без него шаблон не покажется в `cargo frglib list`, а тест
   `templates_are_described` упадёт.
6. Проверь:
   ```bash
   cargo test -p cargo-frglib
   cargo run -p cargo-frglib -- new /tmp/my-game -t <имя>
   cd /tmp/my-game && cargo check
   ```

## Проверка после изменений

```bash
cargo test -p cargo-frglib
cargo build -p cargo-frglib

# каждый шаблон должен развернуться без незаменённых {{...}}
for t in basic draw particles input tilemap ui wgpu-2d wgpu-3d platformer clicker fps-3d; do
  cargo run -p cargo-frglib -- new "/tmp/frglib-$t" -t "$t" --force
done
```

Если менялся шрифт или путь к нему, проверь шаблоны со шрифтом вручную:
`include_bytes!` ловит неверный путь ещё на компиляции, а лицензию и бинарник
`cargo-generate` не должен обрабатывать как текст.
