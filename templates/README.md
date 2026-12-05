# Шаблоны FRGLib

Готовые проекты для `cargo frglib` и `cargo-generate`. Каждый каталог — обычный
Cargo-проект со своим `Cargo.toml`, `src/main.rs` и `cargo-generate.toml`.

| Шаблон | Что показывает |
|---|---|
| [`basic`](basic/) | Чёрное окно, `poll()`, `FrameClock`. Шаблон по умолчанию |
| [`draw`](draw/) | `frame_with`, `Object`, заливка и обводка, поворот |
| [`particles`](particles/) | `ParticleSystem`, `Emitter`, фонтан за курсором и вспышка |
| [`input`](input/) | Клавиши, мышь, движение по `dt` и обработка `FocusLost` |
| [`tilemap`](tilemap/) | `TileMap`, камера, `visible` и ходьба по карте |
| [`ui`](ui/) | `Font`, `Text`, `Button`, `Slider` и встроенный шрифт |
| [`wgpu-2d`](wgpu-2d/) | `WgpuWindow`, `Renderer2D`, фигуры и текст |
| [`wgpu-3d`](wgpu-3d/) | `WgpuWindow`, `Renderer3D`, сетка, куб и камера |
| [`platformer`](platformer/) | 2D-платформер: `TileMap`, гравитация, прыжок, монеты и камера |
| [`clicker`](clicker/) | Кликер: клик по кристаллу, магазин, частицы и счёт |
| [`fps-3d`](fps-3d/) | 3D от первого лица: ходьба, обзор мышью, стрельба и прицел |

## Быстрый старт

```bash
# один раз
cargo install --path tools/cargo-frglib

cargo frglib list
cargo frglib new my-game
cargo frglib new my-game -t wgpu-3d
```

`new` без `-t` создаёт минимальный проект с чёрным окном (`basic`). В уже
существующий проект шаблон добавляется как пример:

```bash
cd my-game
cargo frglib add ui
cargo run --example ui
```

## Без своего CLI

Шаблоны совместимы с [`cargo-generate`](https://cargo-generate.github.io/cargo-generate/):

```bash
cargo install cargo-generate

cargo generate --git gh:EnotCoder/FRGlib templates/ui --name my-game --silent
cargo generate --git gh:EnotCoder/FRGlib templates/wgpu-3d --name my-game --silent
```

`--silent` подставляет значения по умолчанию. Без него `cargo-generate`
спросит версию `frglib` (и каталог ассетов для шаблонов со шрифтом). Из
локального checkout вместо `--git` можно использовать `--path`:

```bash
cargo generate --path /path/to/FRGLib/templates/wgpu-3d --name my-game
```

## Плейсхолдеры

| Плейсхолдер | Значение |
|---|---|
| `{{project-name}}` | Имя пакета, например `my-game` |
| `{{crate_name}}` | Имя пакета с `_`, например `my_game` |
| `{{frglib_version}}` | Версия библиотеки из корневого `Cargo.toml` |
| `{{asset_dir}}` | `assets` для нового проекта или `examples/<имя>_assets` для `add` |

`cargo frglib` подставляет их сам. `cargo-generate` знает первые два как
встроенные, а `frglib_version` и `asset_dir` объявлены в `cargo-generate.toml`
каждого шаблона.

## Ассеты

Шаблоны `ui`, `wgpu-2d`, `platformer`, `clicker` и `fps-3d` содержат `assets/font.ttf` — шрифт
[Fredoka](https://github.com/hafontia/Fredoka-One) под SIL Open Font License.
Лицензия лежит рядом в `assets/OFL.txt`. Ассеты встроены в бинарник через
`include_bytes!`, поэтому пример работает из любого каталога.

В `cargo-generate.toml` эти шаблоны исключают `assets/**` из Liquid-обработки:

шрифт двоичный, и трогать его нельзя.

## Свой шаблон

1. Создай `templates/<имя>/` с `Cargo.toml`, `src/main.rs` и
   `cargo-generate.toml`.
2. Используй плейсхолдеры из таблицы выше. Для версии `frglib` объяви в
   `cargo-generate.toml`:
   ```toml
   [placeholders]
   frglib_version = { type = "string", prompt = "FRGLib version", default = "0.7.0" }
   ```
3. Если нужны фичи, укажи их в зависимости — `cargo frglib add` перенесёт их в
   `Cargo.toml` пользователя:
   ```toml
   frglib = { version = "{{frglib_version}}", features = ["wgpu"] }
   ```
4. Добавь описание в `TEMPLATE_INFO` в `tools/cargo-frglib/src/main.rs`. Тест
   `templates_are_described` напомнит, если этого не сделать: файлы шаблона
   подхватываются автоматически, а описание для `cargo frglib list` — нет.
5. Проверь генерацию:
   ```bash
   cargo test -p cargo-frglib
   cargo run -p cargo-frglib -- new /tmp/my-game -t <имя>
   ```
