<div align="center">

# FRGLib

![Логотип FRGLib](logo.svg)

**Лёгкая 2D-библиотека на Rust поверх SDL3 — с опциональным GPU-рендером на `wgpu`.**

[![crates.io](https://img.shields.io/crates/v/frglib.svg)](https://crates.io/crates/frglib)
[![docs.rs](https://img.shields.io/docsrs/frglib/latest.svg)](https://docs.rs/frglib/latest)
[![license](https://img.shields.io/crates/l/frglib.svg)](https://github.com/EnotCoder/FRGlib/blob/main/LICENSE)
![Rust](https://img.shields.io/badge/rust-1.82%2B-orange)
![SDL3](https://img.shields.io/badge/SDL-3-2ea44f)
![wgpu](https://img.shields.io/badge/wgpu-optional-blueviolet)

</div>

---

## Что это

**FRGLib** — небольшая Rust-обвязка над SDL3: окно, рендерер, события, рисование, камера, UI, тайлмапы, частицы и немного математики.  
Под фичей `wgpu` появляется второй тип окна с современным GPU-бэкендом (Vulkan / Metal / DX12): 3D-сцена, 2D-примитивы, текст, UI и тайлмапы.

- **Окно и события** — SDL3-окно, ввод, мышь/клавиатура/тач, цикл кадров
- **2D-рисование** — фигуры, текстуры, спрайты, камера, анимации
- **UI и игра** — текст/шрифты, кнопки, слайдеры, тайлмапы, частицы
- **GPU (`wgpu`)** — 3D/2D рендер, модели glTF/OBJ, шейдеры, скиннинг
- **Android** — сборка в APK через `android/build.sh`
- **Шаблоны** — генератор проектов `cargo frglib`

> Подробная документация по модулям и внутренностям: [`docs/`](docs/README.md)

## Примеры

<p align="center">
  <img src="img/cube_example.png" alt="3D cube example" width="32%">
  <img src="img/fgoty_run_example.png" alt="FGOTY run example" width="32%">
  <img src="img/space_example.png" alt="Space example" width="32%">
</p>

## Быстрый старт

```bash
cargo add frglib
```

```rust
use frglib::{Color, Event, Window};
use std::time::Duration;

fn main() -> Result<(), frglib::Error> {
    let mut window = Window::builder("FRGLib")
        .size(800, 600)
        .resizable(true)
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

Запустить встроенный пример:

```bash
cargo run --example basic-window
```

## GPU-окно (`wgpu`)

Фича `wgpu` добавляет `WgpuWindow`: SDL3 отвечает за окно и события, а кадр рисуют `Renderer3D` и `Renderer2D`. Текст рендерится через `fontdue` (SDL3_ttf не нужен).

```bash
cargo run --features wgpu --example wgpu-cube
```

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

Подробнее: [docs/10-wgpu.md](docs/10-wgpu.md)

## Шаблоны проектов

Генератор ставится отдельно (не тянет SDL3):

```bash
cargo install --path tools/cargo-frglib
# или из репозитория:
cargo install --git https://github.com/EnotCoder/FRGlib.git cargo-frglib
```

```bash
cargo frglib list                 # список шаблонов
cargo frglib new my-game          # новый проект (шаблон basic)
cargo frglib new my-game -t wgpu-3d
cd my-game && cargo frglib add ui # добавить шаблон как examples/ui.rs
```

| Шаблон | Что внутри |
|---|---|
| `basic` | Чёрное окно, события, `FrameClock` |
| `draw` | Примитивы, `Object`, поворот |
| `particles` | `ParticleSystem`: фонтан и вспышка |
| `input` | WASD/стрелки, мышь, `FocusLost` |
| `tilemap` | `TileMap`, камера, видимые клетки |
| `ui` | Шрифт, текст, кнопка, слайдер |
| `wgpu-2d` | `WgpuWindow` + `Renderer2D` |
| `wgpu-3d` | `WgpuWindow` + `Renderer3D` |
| `platformer` | 2D-платформер: карта, гравитация, монеты |
| `clicker` | Кликер: магазин, частицы, счёт |
| `fps-3d` | 3D от первого лица: ходьба, мышь, стрельба |

Подробнее: [docs/12-templates.md](docs/12-templates.md)

## Примеры запуска

```bash
cargo run --example basic-window
cargo run --example basic-draw
cargo run --features cached-textures --example 2d_games-fgoty
cargo run --features wgpu --example wgpu-model
```

<details>
<summary><b>Больше примеров (по категориям)</b></summary>

| Категория | Примеры |
|---|---|
| `basic` | `basic-window`, `basic-draw`, `basic-texture`, `basic-polygon`, `basic-mouse`, `basic-object`, `basic-camera`, `basic-cached`, `basic-animation`, `basic-particles` |
| `input/math/ui` | `input-relative`, `math-lerp`, `math-sin-cos`, `math-aabb`, `ui-text`, `ui-button`, `ui-slider` |
| `2D games` | `2d_games-fgoty`, `2d_games-fgoty-dash`, `2d_games-gallery`, `2d_games-space` |
| `wgpu / 3D` | `wgpu-cube`, `wgpu-model`, `wgpu-gltf`, `wgpu-skinned`, `wgpu-skybox`, `wgpu-shader-presets`, `wgpu-hud`, `3d_games-terrain` |

Полный каталог: [docs/08-examples.md](docs/08-examples.md)

</details>

## Сборка и заметки

- **Системный SDL3** используется по умолчанию. Если SDL3 не установлен, соберите со встроенной сборкой:
  ```bash
  cargo build --release --features bundled
  ```
- **Полезные фичи:** `wgpu` (GPU-окно/3D), `cached-textures` (переиспользование текстур), `bundled` (статическая сборка SDL3).
- **Android:** сборка живёт в `android/` — `./android/build.sh --install` (подробности в [docs/11-android.md](docs/11-android.md)).

## Документация

- [Оглавление документации](docs/README.md)
- [Архитектура](docs/01-architecture.md) · [Окно и рисование](docs/02-window.md) · [Графика](docs/03-graphics.md)
- [События и тайминг](docs/05-events-and-timing.md) · [UI](docs/06-ui.md) · [Тайлмапы](docs/07-tilemap.md)
- [wgpu / 3D](docs/10-wgpu.md) · [Android](docs/11-android.md) · [Шаблоны](docs/12-templates.md)

## Лицензия

[MIT](LICENSE)
