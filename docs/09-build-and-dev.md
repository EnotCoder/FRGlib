# 09. Сборка, тесты и разработка

## `Cargo.toml` верхним взглядом

```toml
[package]
name = "frglib"
version = "0.7.0"
edition = "2021"
rust-version = "1.82"
license = "MIT"
include = ["src/**", "Cargo.toml", "README.md", "LICENSE", "logo.svg"]
```

`include` означает: в публикуемый `.crate` попадут только исходники,
манифест, README, лицензия и логотип. Примеры и ассеты остаются в репозитории,
но не в пакете.

### Workspace и `cargo-frglib`

Корневой `Cargo.toml` одновременно описывает пакет `frglib` и workspace:

```toml
[workspace]
members = ["tools/cargo-frglib"]
default-members = ["."]
resolver = "2"
```

`tools/cargo-frglib` — отдельный лёгкий крейт с бинарником `cargo-frglib`.
Он **не зависит** от `frglib`, поэтому `cargo install cargo-frglib` не
собирает SDL3 и GPU-стек. Шаблоны из корневого `templates/` вшиваются в него
на этапе сборки через `build.rs`, так что установленный бинарник работает без
checkout.

`default-members = ["."]` сохраняет привычное поведение: `cargo build`,
`cargo test` и `cargo run --example ...` в корне относятся к библиотеке, а не
к CLI.

```bash
cargo build -p cargo-frglib
cargo test -p cargo-frglib
cargo install --path tools/cargo-frglib
```

Сам CLI не публикуется на crates.io (`publish = false`): файлы шаблонов лежат
в родительском каталоге, а Cargo не умеет класть их в `.crate` пакета. Ставится
он из репозитория — `--path` или `--git`.

Шаблоны и команды описаны в [12-templates.md](12-templates.md).

## Зависимости

| Зависимость | Версия | Когда |
|---|---|---|
| `sdl3` | 0.20 | Всегда; включён `raw-window-handle` |
| `sdl3` (dev) | 0.20 | Только примеры; включены `ttf` и `build-from-source-static` |
| `wgpu` | 30 | Только с фичей `wgpu` |
| `pollster` | 1 | Только с фичей `wgpu`; блокирующее ожидание запросов адаптера и устройства |
| `bytemuck` | 1 | Только с фичей `wgpu`; вершины и юниформы как POD |
| `glam` | 0.34 | Только с фичей `wgpu`; математика 3D |
| `fontdue` | 0.9 | Всегда; разбор TTF/OTF и растрирование глифов |
| `gltf` | 1.4 | Только с фичей `wgpu`; загрузка моделей glTF 2.0 (`.gltf`/`.glb`) |

Текст рисует сама библиотека через `fontdue`: зависимость обычная, не
опциональная, и SDL3_ttf не нужен ни SDL-окну, ни `wgpu`-слою. Под фичей
`wgpu` `Renderer2D` тоже разбирает шрифты через `fontdue`.

Dev-зависимость `sdl3` с `build-from-source-static` нужна примерам, чтобы
собирать SDL3 из исходников там, где системного пакета нет. Первая такая
сборка занимает около минуты.

У `tools/cargo-frglib` своя единственная зависимость — `toml_edit` 0.22. Она
нужна, чтобы `cargo frglib add` дописывал фичи в `Cargo.toml` пользователя,
не ломая его форматирование и не затирая `path`/`git`-источник `frglib`.

## Фичи

### `cached-textures`

```toml
cached-textures = ["sdl3/unsafe_textures"]
```

Включает:

- `graphics/texture.rs` — `Texture`, `Store`, `Window::upload`;
- `graphics/animation.rs` — `Animation`;
- `TileMap::draw`;
- `Draw::fill_object_texture`, `fill_object_texture_polygon`,
  `fill_object_animation`;
- реэкспорты `Texture` и `Animation` из корня.

Зачем: без неё текстура привязана к создателю (`TextureCreator`), и хранить её
между кадрами нельзя — `Window` начал бы ссылаться на собственное поле.
`sdl3/unsafe_textures` снимает проверку времени жизни и разрешает использовать
текстуру с чужим canvas (UB). FRGLib гарантирует, что этого не происходит:
`Store` лежит в окне, поле объявлено до canvas, рисование достаёт текстуру из
того же окна. Но фича opt-in, чтобы крейт оставался sound по умолчанию.

### `wgpu`

```toml
wgpu = ["dep:wgpu", "dep:pollster", "dep:bytemuck", "dep:glam", "dep:gltf"]
```

Включает:

- `gpu/window.rs` — `WgpuWindow`, `WgpuWindowBuilder`, `Gpu`, `Frame`;
- `gpu/renderer.rs` — `Renderer3D`, `Camera3D`, `Mesh`, `GpuMesh`;
- `gpu/renderer2d.rs` — `Renderer2D`, `GpuTexture`;
- `gpu/font.rs` — `FontId`, `TextAlign`, атлас глифов;
- методы `Button::draw_gpu`, `Slider::draw_gpu`, `TileMap::draw_gpu`;
- реэкспорты GPU-типов из корня крейта.

Зачем отдельная фича: она приносит полный GPU-стек и меняет тип окна.
`Window` и `WgpuWindow` не смешиваются в одном окне — это разные бэкенды.

```bash
cargo run --features wgpu --example wgpu-cube
cargo run --features wgpu --example wgpu-hud
```

### `bundled`

```toml
bundled = ["sdl3/build-from-source-static"]
```

Собирает SDL3 из исходников и линкует статически. Нужны `cmake` и C-компилятор.

```bash
cargo build --release --features bundled
```

Тонкость: `sdl3-sys` переключается на статическую линковку только под
`link-static`, поэтому нужен именно `build-from-source-static`. Одного
`build-from-source` недостаточно.

### Комбинация

```bash
cargo build --release --features bundled,cached-textures
```

## Обычные команды

```bash
cargo build
cargo test
cargo test --lib          # только unit-тесты
cargo test --doc          # только doctest'ы
cargo doc --open
cargo clippy
cargo fmt
```

Запуск примеров:

```bash
cargo run --example basic-window
cargo run --features cached-textures --example basic-cached
```

## Android

Игры собираются общим Gradle-проектом в `android/`. Нужны `cargo-ndk`,
Android SDK, NDK r28+ и JDK 17:

```bash
rustup target add aarch64-linux-android x86_64-linux-android
cargo install cargo-ndk

./android/build.sh --install          # игра из android/game.properties
./android/build.sh --template         # smoke-тест всей цепочки
./android/build.sh --abi x86_64       # только эмулятор
```

`game.properties` задаёт крейт, ассеты, `applicationId`, ориентацию и ABI.
Скрипт сам находит SDK/NDK, собирает cdylib через `cargo ndk`, копирует
`libSDL3.so` в `jniLibs/<abi>/`, ассеты — в `assets/`, и
запускает Gradle. Полное руководство, включая касания, DPI и `SDL_main`:
[11-android.md](11-android.md).

## Тесты

На момент написания документации:

- `cargo test --lib` — **175 тестов**, все проходят;
- `cargo test --lib --features cached-textures` — **195 тестов** (добавляются
  20 тестов `Animation`);
- `cargo test --doc` — **17 doctest'ов**, все проходят.

Тесты не требуют окна и SDL: проверяется чистая логика. Отдельно тестируется
CLI: `cargo test -p cargo-frglib` проверяет нормализацию имён, подстановку
плейсхолдеров, слияние фич в чужой `Cargo.toml` и синхронизацию списка
шаблонов с `templates/`.

| Область | Что тестируется |
|---|---|
| `math/mod.rs` | `Vec2`, операторы, длины, поворот, `lerp`, `direction_to` |
| `math/rect.rs` | `contains` (полуоткрытость), `overlaps`, пустой прямоугольник |
| `math/mat3.rs` | identity, перенос, поворот, масштаб, композиция, определитель |
| `math/ease.rs` | `Linear` пропускает вес, значения вне `0..=1`, `Default` |
| `graphics/color.rs` | именованные цвета, RGB/RGBA, конверсии, `Lerp`, зажим каналов |
| `graphics/object.rs` | `rect`, `corners`, поворот вокруг центра, `update` |
| `graphics/camera.rs` | `to_screen`/`to_world`, зум, нулевой и отрицательный зум |
| `graphics/animation.rs` | С фичей `cached-textures`: время вместо кадров, циклы, one-shot, пустая анимация, `fps` |
| `window/builder.rs` | `pixel_art` и умолчания |
| `window/draw/geometry.rs` | проекция без камеры, с камерой, порядок поворота/зума |
| `timing.rs` | период, `dt`, `tick`, `max_dt`, отсутствие накопления долга |
| `ui/button.rs` | наведение, клик по отпусканию, уход курсора, фокус, правая кнопка |
| `ui/slider.rs` | старт, нажатие, края, шаг, перетаскивание, фокус |
| `ui/text.rs` | все `Anchor`, сохранение размера |
| `tilemap/tests.rs` | парсинг, ошибки, координаты, видимость, `clamp_camera` |

Добавляя публичное поведение, добавляйте unit-тест. Если для теста нужен SDL
или окно, скорее всего, логику можно вынести в чистую функцию (так сделаны
`place`, `polygon_vertices`, `clamp_camera`).

## Правила и стиль

- Комментарии и rustdoc — по-английски; пользовательская документация
  (`README.md`, эта папка) — по-русски.
- Публичные элементы документируются `///`, модули — `//!`.
- Собственные типы вместо типов `sdl3` в публичном API, кроме явных
  исключений (`Image::from_surface`, реэкспорты клавиш/мыши).
- Ошибки возвращаются, а не паникуют. Паника допустима только там, где
  паникует `sdl3`.
- Для `cfg(feature = ...)` поля и методы объявляются условно, чтобы сборка без
  фичи не имела мёртвых веток.
- Имена файлов — по смыслу: `map.rs`, `view.rs`, `error.rs`, а не `mod2.rs`.

## Куда добавлять код

| Задача | Куда |
|---|---|
| Новый цвет/картинка/объект/камера | `src/graphics/`, затем реэкспорт в `graphics/mod.rs` и `lib.rs` |
| Новый метод рисования | Публичный — `src/window/draw/object.rs`; если нужен новый SDL-примитив — приватный в `src/window/draw/mod.rs`; чистая математика — `src/window/draw/geometry.rs` |
| Новое событие | Вариант в `src/event.rs` + ветка в `translate`; `Window::poll` менять не нужно |
| Новый виджет | Новый файл в `src/ui/`, `mod.rs`, реэкспорт в `lib.rs` |
| Новый математический тип | Новый файл в `src/math/`, `mod.rs`, реэкспорт в `lib.rs` |
| Новое поведение тайлмапа | Хранение/координаты — `tilemap/map.rs`; видимость/рисование — `tilemap/view.rs`; ошибки — `tilemap/error.rs` |
| Новый пример | Файл в `examples/<категория>/<имя>.rs` + секция `[[example]]` в `Cargo.toml` (+ `required-features`, если нужно) |

После добавления публичного типа не забудьте:

1. `pub use` в `mod.rs` своего модуля;
2. `pub use` в `src/lib.rs`;
3. rustdoc с примером, если поведение неочевидно;
4. тест;
5. строку в `README.md` и, при необходимости, в `docs/`.

## Публикация

Пакет собирается с `include`, поэтому примеры и `docs/` в `.crate` не
попадают. Перед публикацией полезно:

```bash
cargo package --list
cargo publish --dry-run
```

`README.md` и `LICENSE` обязательны: они указаны в манифесте.

## Известные особенности и ограничения

| Особенность | Детали |
|---|---|
| Отдельного Vulkan-рендерера нет | У SDL-окна только флаг и `vulkan_instance_extensions()`; GPU-рендеринг — в `WgpuWindow` под фичей `wgpu` |
| `WgpuWindow` и `Window` несовместимы | В одном окне нельзя одновременно `SDL_Renderer` и `wgpu` |
| Атлас шрифтов фиксирован | 2048×2048 без вытеснения; рассчитан на несколько размеров шрифта |
| `Window` не `Send`/`Sync` | Требование SDL: окно и рендерер живут в потоке инициализации |
| Одна очередь событий | `poll()` фильтрует по `window_id`, `Quit` — исключение |
| Текстуры по умолчанию заливаются каждый кадр | Для повторного рисования нужна фича `cached-textures` |
| `TileMap::draw` и `Animation` только с фичей | Без неё доступны `visible`, ручное рисование и `Image` |
| `Image::clone` может паниковать | Внутри `crop(...).expect(...)` |
| `frame`/`frame_with` могут паниковать | Внутри `sdl3` на `set_draw_color`/`clear` |
| `Color::FON` | Публичное имя константы; менять его — ломающее изменение |
| Смешанные языки | Код и rustdoc — английский, README и `docs/` — русский, часть комментариев в примерах — русская |

## Полезные ссылки внутри репозитория

- Пользовательское API и таблицы методов — `README.md`.
- Публичная точка входа — `src/lib.rs`.
- Сгенерированная rustdoc-документация — `cargo doc --open` (или `target/doc`).
- Примеры — `examples/`.
