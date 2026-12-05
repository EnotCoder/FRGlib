## FRGLib


![Логотип библиотеки](logo.svg)

[![crates.io](https://img.shields.io/crates/v/frglib.svg)](https://crates.io/crates/frglib)
[![docs.rs](https://img.shields.io/docsrs/frglib/latest.svg)](https://docs.rs/frglib/latest)
[![license](https://img.shields.io/crates/l/frglib.svg)](https://github.com/EnotCoder/FRGlib/blob/main/LICENSE)
![Rust](https://img.shields.io/badge/rust-1.82%2B-blue)

Установка:

```bash
cargo add frglib
```

Rust-обвязка над SDL3: окно, рендерер и обработка событий. Под опциональной
фичей `wgpu` — второй тип окна с современным GPU-бэкендом (Vulkan, Metal,
DX12), 3D-сценой, 2D-примитивами, текстом, UI и тайлмапами.

Подробная документация по устройству проекта, модулям и внутренностям лежит в
[`docs/`](docs/README.md).

## Сборка и запуск

```bash
cargo build
cargo run --example basic-window
```

Android-сборка живёт в `android/`: `./android/build.sh --install` собирает
игру из `android/game.properties` в APK. Подробности —
[docs/11-android.md](docs/11-android.md).

## Шаблоны

В [`templates/`](templates/README.md) лежат готовые проекты. Генератор ставится
один раз и не тянет SDL3 — это отдельный лёгкий workspace-крейт:

```bash
cargo install --path tools/cargo-frglib
# или прямо из репозитория:
cargo install --git https://github.com/EnotCoder/FRGlib.git cargo-frglib
```

Создать минимальный проект с чёрным окном и запустить его:

```bash
cargo frglib new my-game
cd my-game
cargo run
```

Посмотреть список шаблонов и создать проект из конкретного:

```bash
cargo frglib list
cargo frglib new my-game -t wgpu-3d
```

Добавить шаблон в уже существующий проект как `examples/<имя>.rs`:

```bash
cd my-game
cargo frglib add ui
cargo run --example ui
```

| Шаблон | Что внутри |
|---|---|
| `basic` | Чёрное окно, события, `FrameClock`; шаблон по умолчанию |
| `draw` | `frame_with`, `Object`, заливка, обводка и поворот |
| `particles` | `ParticleSystem`: фонтан за курсором и вспышка по клику |
| `input` | Движение WASD/стрелками, мышь и обработка `FocusLost` |
| `tilemap` | `TileMap`, камера, видимые клетки и ходьба по карте |
| `ui` | Шрифт, текст, кнопка и слайдер |
| `wgpu-2d` | `WgpuWindow`, `Renderer2D`, фигуры и текст |
| `wgpu-3d` | `WgpuWindow`, `Renderer3D`, сетка, куб и камера |
| `platformer` | 2D-платформер: `TileMap`, гравитация, прыжок, монеты и камера |
| `clicker` | Кликер: клик по кристаллу, магазин, частицы и растущий счёт |
| `fps-3d` | 3D от первого лица: ходьба, обзор мышью, стрельба и прицел |

Если в системе нет SDL3, запускай с `--features bundled`. Шаблоны совместимы и
с [`cargo-generate`](https://cargo-generate.github.io/cargo-generate/):

```bash
cargo generate --git gh:EnotCoder/FRGlib templates/ui --name my-game --silent
```

Подробности, плейсхолдеры и добавление своего шаблона —
[docs/12-templates.md](docs/12-templates.md).

## Примеры

![Пример](img/cube_example.png)
![Пример](img/fgoty_run_example.png)
![Пример](img/space_example.png)

## Использование

```rust
use frglib::{Color, Event, Window};
use std::time::Duration;

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("FRGLib")
        .size(800, 600)
        .resizable(true)
        .vulkan(false)
        .background(Color::GREEN)
        .build()?;

    loop {
        for event in window.poll()? {
            match event {
                Event::Quit | Event::CloseRequested => return Ok(()),
                Event::Resized { width, height } => println!("{width}x{height}"),
                _ => {}
            }
        }

        window.frame()?;
        std::thread::sleep(Duration::from_millis(16));
    }
}
```

### GPU-окно и 2D-текст

Фича `wgpu` добавляет `WgpuWindow`. SDL3 по-прежнему создаёт окно и приносит
события, а кадром владеют `Renderer3D` и `Renderer2D`. Текст разбирает
`fontdue`, поэтому SDL3_ttf для GPU-окна не нужен.

```rust
use frglib::gpu::{Renderer2D, WgpuWindow};
use frglib::{Color, Rect};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut window = WgpuWindow::builder("FRGLib").build()?;
    let mut ui = Renderer2D::new(window.gpu());
    let font = ui.load_font(std::fs::read("font.otf")?)?;

    loop {
        let Some(mut frame) = window.begin_frame()? else { continue };

        ui.begin(&frame);
        ui.fill_rect(Rect::new(20.0, 20.0, 200.0, 60.0), Color::BLUE);
        ui.draw_text(font, "Hello", 28.0, 32.0, 24.0, Color::WHITE)?;
        ui.finish(&mut frame);

        window.present(frame)?;
    }
}
```

Подробнее: [docs/10-wgpu.md](docs/10-wgpu.md) — полное руководство по модулю
`src/gpu`: каждый файл, API, кадровый цикл, 3D, 2D, текст, UI и свои проходы.

## API

| Вызов | Описание |
|---|---|
| `Window::builder(title)` | Начинает сборку окна. Заголовок обязателен, остальное необязательно |
| `.size(w, h)` | Размер в пикселях. По умолчанию 800x600 |
| `.resizable(bool)` | Разрешить ресайз. По умолчанию `true` |
| `.vulkan(bool)` | Флаг `SDL_WINDOW_VULKAN`. По умолчанию `false` |
| `.background(Color)` | Цвет фона. По умолчанию `Color::GREEN` |
| `.touch_as_mouse(bool)` | Синтезировать клики мышью из касаний. По умолчанию `true` |
| `.high_pixel_density(bool)` | Флаг `SDL_WINDOW_HIGH_PIXEL_DENSITY`. По умолчанию `false` |
| `.build()` | Открывает окно, возвращает `Result<Window, Error>` |
| `poll() -> Result<Vec<Event>, Error>` | Разбирает очередь событий за кадр |
| `frame() -> Result<(), Error>` | Заливает окно текущим цветом и показывает кадр |
| `frame_with(impl FnOnce(&mut Draw) -> Result<(), Error>)` | То же, но позволяет рисовать поверх фона |
| `set_background(Color)` | Меняет цвет фона на лету |
| `background() -> Color` | Текущий цвет фона |
| `size() -> (u32, u32)` | Текущий размер окна |
| `pixel_density() -> f32` | Физических пикселей на единицу окна; на Android `1.0` |
| `display_scale() -> f32` | Плотность экрана/масштаб композитора для UI |
| `relative_mouse() -> Vec2` | Насколько мышь сдвинулась за кадр, в пикселях |
| `vulkan_instance_extensions() -> Result<Vec<String>, Error>` | Расширения Vulkan, нужные этому окну |

`Event::should_close()` отвечает на вопрос, стоит ли продолжать цикл.

### Рисование

`frame_with` очищает окно фоном, зовёт твой код, показывает кадр:

```rust
window.frame_with(|d| {
    let square = Object::from_xywh(200.0, 200.0, 200.0, 200.0);
    d.fill_object(&square, Color::rgb(220, 60, 60))?;
    Ok(())
})?;
```

| Вызов | Описание |
|---|---|
| `fill_object(&Object, Color)` | Заливает прямоугольник объекта, с поворотом |
| `draw_object(&Object, Color)` | Обводит тот же прямоугольник |
| `fill_textured_object(&Object, &Image)` | Рисует объект текстурой, с поворотом и отражением |
| `fill_object_polygon(&Object, points, indices, Color)` | Заливает многоугольник, повёрнутый вокруг центра объекта |
| `draw_object_polygon(&Object, points, Color)` | Обводит тот же повёрнутый многоугольник |
| `fill_textured_object_polygon(&Object, points, indices, &Image)` | Заливает повёрнутый многоугольник текстурой |
| `upload(&Image) → Texture` | Заливает текстуру один раз (фича `cached-textures`) |
| `fill_object_texture(&Object, Texture)` | Рисует залитую текстуру (фича `cached-textures`) |
| `fill_object_texture_polygon(&Object, points, indices, Texture)` | То же для многоугольника (фича `cached-textures`) |
| `set_camera(Camera)` | Задаёт камеру на текущий кадр |
| `size()` | Размер окна, полезно для центрирования |
| `FrameClock::new(hz)` | Таймер кадров: `dt()` и `tick()` в цикле |
| `lerp(from, to, t, Ease)` | Интерполяция `f32`, `Vec2` и `Color`, как в Godot |
| `pixel_art(bool)` | Флаг окна: текстуры без сглаживания |
| `Window::pixel_art()` | Что выбрано при создании окна |
| `screen_space(f)` | Рисует в координатах экрана, камеру временно снимает |
| `Button::new(Rect)` | Кнопка с тремя состояниями, клик по отпусканию |
| `Button::with_colors(idle, hover, pressed)` | Своя палитра кнопки |
| `Button::update(&[Event]) -> bool` | Кормит события, `true` в кадре клика |
| `Button::draw(d, &Text)` | Рисует кнопку с подписью поверх камеры |
| `Font::from_file(path)` / `from_bytes` | Разбирает TTF/OTF один раз; дальше падать нечему |
| `Text::new(&font, text, size)` | Одной функцией делает строку готовой к рисованию |
| `Text::at(x, y)` | Ставит выбранную точку текста на `(x, y)` |
| `Text::anchored(Anchor)` | Какой точкой текст стоит на позиции: `TopRight`, `Bottom`, `Center`… |
| `Text::color(Color)` | Красит текст, не растеризуя его заново |
| `Text::draw(d)` | Рисует текст поверх камеры, сам снимает её |
| `Rect::contains(x, y)` | Точка внутри прямоугольника, края не входят |
| `TileMap::from_ascii(rows, cell, parse)` | Карта из строк текста; символ решает `parse` |
| `TileMap::from_rows(rows, cell)` | Карта из уже собранных клеток |
| `TileMap::get(col, row)` / `get_at(world)` | Клетка по индексу или по точке мира |
| `TileMap::cell_rect(col, row)` / `cell_center` | Прямоугольник и центр клетки в мире |
| `TileMap::origin(x, y)` | Куда в мире встаёт клетка `(0, 0)` |
| `TileMap::visible(camera, view)` | Только клетки в кадре, с запасом в одну |
| `TileMap::clamp_camera(&mut cam, view)` | Держит камеру в границах карты |
| `TileMap::draw(d, camera, texture_of)` | Рисует видимые клетки (фича `cached-textures`) |
| `MapError` | Что не так с картой: рваные строки, лишний символ |

У методов объекта:

| Вызов | Описание |
|---|---|
| `corners()` | Четыре повёрнутых угла объекта |
| `turn(point)` | Поворачивает точку вокруг центра объекта |
| `update(dt)` | Двигает объект вдоль `velocity`, `dt` в секундах |

У `Camera` — `position`, `zoom`, `to_world(screen, size)` для мыши и
`with_zoom`.

### Текстуры

```rust
let logo = Image::from_file("assets/logo.png")?;
let sprite = Object::from_xywh(200.0, 200.0, 200.0, 200.0);

window.frame_with(|d| {
    d.fill_textured_object(&sprite, &logo)?;
    Ok(())
})?;
```

`Image` держит пиксели в памяти CPU и ничего не занимает у окна, так что может
жить дольше него. SDL сам определяет PNG и BMP; остальные форматы требуют
сборки SDL с соответствующей библиотекой.

Атлас с несколькими кадрами или тайлами режется на части через `crop`:

```rust
let sheet = Image::from_file("assets/tilemap_forest.png")?;
let grass = sheet.crop(0, 0, 16, 16)?;   // копия пикселей, не ссылка
```

### Постоянные текстуры

Фича `cached-textures` убирает загрузку текстуры на каждом кадре:

```toml
[dependencies]
frglib = { version = "0.7", features = ["cached-textures"] }
```

```rust
let logo = window.upload(&logo_image)?;      // один раз за жизнь окна

window.frame_with(|d| {
    d.fill_object_texture(&sprite, logo)?;    // а это каждый кадр
    Ok(())
})?;
```

### Пиксель-арт против гладкой графики

По умолчанию SDL сглаживает текстуры: между соседними точками подставляет
промежуточные цвета. Для фотографий и векторов это правильно, а мелкий
пиксель-арт от этого превращается в мыло. Лечится флагом при создании окна:

```rust
let window = Window::builder("game")
    .pixel_art(true)   // каждая точка либо остаётся, либо пропадает целиком
    .build()?;
```

### Объекты

`Object` — это положение, размер, поворот, скорость и отражение. Текстуру он не
хранит: картинка передаётся отдельно, поэтому один объект можно рисовать разными
картинками — так работают наборы спрайтов по направлениям.

```rust
use frglib::{Object, Vec2};

let mut frog = Object::from_xywh(400.0, 300.0, 64.0, 64.0)
    .with_velocity(Vec2::new(120.0, 0.0))
    .with_rotation(15.0);

frog.update(dt);  // dt в секундах, двигает вдоль velocity

window.frame_with(|d| {
    d.fill_textured_object(&frog, &sprite)?;
    Ok(())
})?;
```

Поворот идёт вокруг `position` — это центр объекта, — в градусах, положительный
знак означает поворот по часовой стрелке. `flip_horizontal` и `flip_vertical`
имеют смысл только для текстур, у заливки цветом они игнорируются.

У полигонов объект задаёт только точку, вокруг которой они поворачиваются;
`size` на них не действует.

### Камера

Рисование идёт в координатах мира, а `Camera` решает, какая часть мира попадёт
на экран. Ставится один раз в начале кадра:

```rust
let mut camera = Camera::new(Vec2::new(100.0, 200.0)).with_zoom(1.5);

window.frame_with(|d| {
    d.set_camera(camera);       // первым делом: всё дальше идёт через неё
    d.fill_object(&frog, Color::WHITE)?;
    Ok(())
})?;
```

Позиции и `Object::size` теперь в единицах мира — при зуме 2 объект 64×64
нарисуется 128×128. Границ у камеры нет, она ездит куда угодно.

Обратное преобразование — для мыши. Координаты из `MouseMotion` приходят в
экранных, а игроку нужен мир:

```rust
Event::MouseMotion { x, y } => {
    let at = camera.to_world(Vec2::new(x, y), window.size());
    // at — точка мира под курсором
}
```

### Кадры и время

`FrameClock` держит цикл на заданной частоте и отдаёт, сколько длился прошлый
кадр:

```rust
let mut clock = FrameClock::new(60.0);

loop {
    let dt = clock.dt();
    for event in window.poll()? { ... }
    // ... движение со скоростью на dt, отрисовка ...
    clock.tick();
}
```

Спать фиксированные 16 мс после каждого кадра.

`dt` ограничен сверху: после паузы или сворачивания окна без ограничения
`update` получил бы на несколько секунд за раз и унёс всё за экран.

### Интерполяция

`lerp` ведёт значение от одного к другому, как в Godot. Четвёртый аргумент —
тип интерполяции, пока это только `Ease::Linear`:

```rust
use frglib::{lerp, Ease, Lerp, Vec2};

let from = Vec2::new(10.0, 20.0);
let to = Vec2::new(30.0, 60.0);

// Середина пути: то же самое двумя способами.
let halfway = lerp(from, to, 0.5, Ease::Linear);
let halfway = from.lerp(to, 0.5, Ease::Linear);
```

Работает с `f32`, `Vec2` и `Color`. Методу нужен `use frglib::Lerp;`, потому
что это функция из трейта, а не метод структуры.

Вес не зажимается: за пределами `0..=1` значение продолжает движение мимо
цели — как в Godot, и `Ease::Linear` в этом не мешает. Исключение — `Color`:
его каналы останавливаются на `0` и `255`, так как `u8` большего не вмещает.

Когда-нибудь здесь появятся `Ease::In`, `Ease::Out` и остальные — сигнатура
не изменится, добавится только новый вариант enum.

### Частицы

`ParticleSystem` — пул частиц с настройкой рождения через `Emitter`. Система
не зависит от окна: один и тот же набор частиц рисуется и в SDL-окне, и на GPU.

```rust
use frglib::{Color, Emitter, ParticleShape, ParticleSystem, Vec2};

let mut sparks = ParticleSystem::with_emitter(512, Emitter::new()
    .rate(40.0)                                    // частиц в секунду
    .at(Vec2::new(400.0, 300.0))                   // точка рождения
    .direction(-std::f32::consts::FRAC_PI_2)       // вверх по экрану
    .spread(0.7)                                   // ширина конуса, радианы
    .speed(80.0, 200.0)
    .lifetime(0.4, 0.9)
    .colors(Color::WHITE, Color::rgba(255, 80, 40, 0))
    .shape(ParticleShape::Circle));

// В цикле кадра:
sparks.update(dt);
window.frame_with(|d| { sparks.draw(d)?; Ok(()) })?;
// В GPU-окне вместо этого: sparks.draw_gpu(&mut ui);
```

`gravity`, `drag`, `size` и `end_scale` задают движение и затухание. `emit(n)`
выдаёт пачку сразу в точке эмиттера, `emit_at(n, pos)` — в своей точке, а
`clear()` опустошает пул. Когда пул полон, новые частицы вытесняют самые старые,
поэтому долго работающий эмиттер не растёт бесконечно. Позиции — в единицах
мира: если у окна стоит камера, частицы рисуются через неё вместе со всем
остальным.

Примеры: `cargo run --example basic-particles` и
`cargo run --features wgpu --example wgpu-particles`.

### Кнопки

```rust
use frglib::{Button, Rect};

let mut play = Button::new(Rect::new(40.0, 200.0, 180.0, 44.0))
    .with_colors(idle, hover, pressed);

// ...в цикле кадра:
window.frame_with(|d| {
    d.set_camera(camera);
    play.draw(d, &label)?;        // кнопка сама снимает камеру
    Ok(())
})?;

if play.update(&events) {
    // клик состоялся именно в этом кадре
}
```

Состояния — `Idle`, `Hover`, `Pressed`, цвет берётся из палитры. Клик случается
**по отпусканию** и только если курсор всё ещё над кнопкой: нажал, увёл вбок,
отпустил — клика не будет. Реагирует только левая кнопка мыши, а потеря фокуса
окна сбрасывает наведение и зажатость, чтобы после alt-tab кнопка не осталась
залитой.

Подпись — это `Text`: одна строка, уже растеризованная из `Font`. Кнопка только
центрирует её в своём прямоугольнике, поэтому клик можно проверять без окна и
без графики.

### Текст и шрифты

Шрифт разбирает `fontdue` внутри библиотеки, поэтому SDL3_ttf не нужен ни ей,
ни примеру. Загрузка — единственный шаг, который может упасть; после неё
`Text::new` собирает строку без `Result`:

```rust
use frglib::{Color, Font, Text};

let font = Font::from_file("assets/font.otf")?;
let play = Text::new(&font, "Играть", 28.0).color(Color::WHITE);
```

`Font` держит разобранный файл и кеш растеризованных глифов по `(символ, кегль)`.
`Text` хранит готовые пиксели, поэтому его клон дешёвый: одна и та же строка
рисуется в разных местах без повторного разбора шрифта. Цвет применяется при
рисовании, так что `.color()` не запускает растеризацию заново.

Пиксели рисуются белыми с покрытием в альфе. Это позволяет одной текстурой
обойтись для любого цвета и сохраняет сглаживание краёв.

### Тайлмапы

Карта — это сетка клеток одинакового размера. `TileMap<T>` держит три вещи и
не лезет в четвёртую: где клетки, какие из них в кадре, и как одна рисуется.
Чем клетка *является* — вода это или шип — решает вызывающий: тип `T`
вообще ничем не ограничен, ни `Copy`, ни трейтом.

```rust
#[derive(Debug)]
enum Cell { Floor, Water }

let map = frglib::TileMap::from_ascii(
    &["......", "..~~..", "......"],
    32.0,                          // сторона клетки в мире
    |c| Some(match c {
        '~' => Cell::Water,
        _ => Cell::Floor,
    }),
)?;

// Карта стоит в мире не в нуле, если уровень привязан к земле:
let map = map.origin(0.0, 400.0 - map.height());

// Мир -> клетка и обратно:
let (col, row) = map.cell_at(world).unwrap();
let tile = map.get_at(world);       // или сразу содержимое
let rect = map.cell_rect(col, row); // и центр: cell_center
```

Строки разной длины — [`MapError::RaggedRow`], неизвестный символ —
[`MapError::UnknownChar`]. Опечатка в карте останавливает программу, а не
тихо превращается в пустую клетку, сквозь которую игрок провалится.

Карта, собранная кодом, принимается тем же типом через `TileMap::from_rows` —
так делает пример `2d_games-fgoty`, где карта генерируется, а не пишется рукой.

В кадре рисуется только то, что видно, и камера не выходит за край карты:

```rust
map.clamp_camera(&mut camera, window.size());

window.frame_with(|d| {
    d.set_camera(camera);
    map.draw(d, camera, |cell| match cell {
        Cell::Water => Some(water_tex),
        Cell::Floor => Some(grass_tex),
    })?;
    Ok(())
})?;
```

`draw` стоит под фичей `cached-textures`: без неё каждый тайл заливался бы на
GPU заново каждый кадр. `visible(camera, view)` остаётся открытым — им
пользуются, когда клетки рисуются не текстурой, а цветом.

### Текст поверх сцены

`Text::draw` сам снимает камеру, как `Button`, поэтому подпись остаётся на
экране, пока мир едет под ней:

```rust
let hello = Text::new(&font, "Привет", 32.0).at(360.0, 240.0); // центр
let score = Text::new(&font, "Очки: 120", 24.0)
    .color(Color::WHITE)
    .anchored(Anchor::TopRight)                                 // правый верх
    .at(700.0, 20.0);

window.frame_with(|d| {
    hello.draw(d)?;
    score.draw(d)
})?;
```

`Anchor` выбирает, какой точкой текст стоит на позиции: `Center` по умолчанию,
плюс восемь краёв и углов. Без него пришлось бы каждый раз измерять текст и
самому вычитать половину ширины.

Строки, которые меняются, просто собираются заново: `Text::new` раскладывает
глифы, но не разбирает шрифт, а сами глифы уже в кеше `Font`. Если строка
неизменна, её можно собрать один раз и клонировать -- это дешевле.

### События

`poll()` возвращает `Vec<Event>`: `Quit`, `CloseRequested`, `Resized`, `Moved`,
`FocusGained`/`FocusLost`, `Minimized`/`Maximized`/`Restored`, `KeyDown`,
`KeyUp`, `TextInput`, `MouseMotion`, `MouseButtonDown`, `MouseButtonUp`,
`MouseWheel`, `FingerDown`/`FingerMotion`/`FingerUp`/`FingerCanceled`.

У SDL одна очередь событий на весь процесс, поэтому события фильтруются по
идентификатору окна: чужое окно не получит твои события мыши и клавиатуры.
Исключение — `Event::Quit`, он не привязан к окну.

## SDL3 без зависимости от системы

По умолчанию линкуется системная SDL3. Фича `bundled` собирает её из исходников
и линкует статически — полезно, если итоговый бинарник должен таскать SDL3 с
собой:

```bash
cargo build --release --features bundled
```

Оговорка про `bundled`: в `sdl3-sys` флаг `build-from-source` сам по себе не
переключает линковку на статическую — за это отвечает отдельный `link-static`.
Нужен именно `build-from-source-static`, как и прописано в фиче.

### Примеры

| Пример | Что показывает |
|---|---|
| `cargo run --example basic-window` | Окно, ввод, события |
| `cargo run --example basic-draw` | Прямоугольники, квадраты, альфа |
| `cargo run --example basic-texture` | Логотип библиотеки как текстура |
| `cargo run --example basic-polygon` | Многоугольники: заливка, контур, текстура |
| `cargo run --example basic-mouse` | Состояние кнопок мыши: `Down`/`Up`, потеря фокуса |
| `cargo run --example basic-object` | Объекты: поворот заливки, текстуры и многоугольника |
| `cargo run --example basic-camera` | Камера: движение, зум, картинка на сцене |
| `cargo run --features cached-textures --example basic-cached` | Текстура, залитая один раз, против заливки на кадр |
| `cargo run --features cached-textures --example basic-animation` | Анимация из кадров: залитые текстуры, `advance(dt)`, пауза и скорость |
| `cargo run --example input-relative` | Абсолютная мышь против относительной: `relative_mouse()` |
| `cargo run --example math-lerp` | Интерполяция: `lerp` позиции, размера и цвета, `Ease::Linear` |
| `cargo run --example math-sin-cos` | Круговое движение с помощью `sin` и `cos` |
| `cargo run --example math-aabb` | AABB-коллизии: `Rect::overlaps`, цвет игрока при пересечении |
| `cargo run --example ui-text` | `Font` и `Text`: кириллица, кегли, якоря |
| `cargo run --example ui-button` | Кнопки: три состояния, клик по отпусканию, интерфейс поверх камеры |
| `cargo run --example ui-slider` | Слайдеры: диапазон, шаг, перетаскивание, раскладка от размера окна |
| `cargo run --features cached-textures --example 2d_games-fgoty` | RPG на тайловой карте: `TileMap`, нарезка атласа, камера, коллизии |
| `cargo run --features cached-textures --example 2d_games-fgoty-dash` | Dash: физика прыжка, вращение куба, уровень строкой |
| `cargo run --example 2d_games-gallery` | Листалка картинок: выбор по индексу, круговой проход |
| `cargo run --example 2d_games-space` | Солнечная система: наклонные орбиты, корона и тени, follow-камера, управление временем |
| `cargo run --features wgpu --example wgpu-cube` | 3D на `wgpu`: куб, сетка, орбитальная камера |
| `cargo run --features wgpu --example wgpu-model` | Модель из OBJ-файла с текстурой |
| `cargo run --features wgpu --example wgpu-gltf` | Модель из glTF (`.gltf`/`.glb`) с материалом и текстурой |
| `cargo run --features wgpu --example wgpu-skinned` | Костная анимация glTF: `JOINTS_0`/`WEIGHTS_0`, клип и матрицы костей |
| `cargo run --features wgpu --example wgpu-skybox` | Кубическое небо из процедурной панорамы и сцена с орбитальной камерой |
| `cargo run --features wgpu --example wgpu-shader-presets` | Готовые шейдеры: мультфильм, комикс, ретро, пиксель, голограмма, неон, кино, нормали |
| `cargo run --features wgpu --example wgpu-hud` | 3D + 2D на `wgpu`: текст, кнопка, слайдер, текстуры и тайлмап поверх сцены |
| `cargo run --features wgpu --example 3d_games-terrain` | Ландшафт из шума Перлина: кнопка перегенерации и свободная камера |
