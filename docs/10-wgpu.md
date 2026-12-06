# 10. Wgpu: полное руководство

Фича `wgpu` добавляет в FRGLib второй тип окна — `WgpuWindow`. В нём SDL3
по-прежнему создаёт окно, приносит события и отдаёт нативный handle, но кадром
владеет `wgpu`: свопчейн, командный энкодер, пайплайны, буферы и текстуры.

Рендерить можно 3D и 2D, текст, интерфейс и тайлмапы. Для этого в модуле
`frglib::gpu` есть два независимых высокоуровневых рендерера — `Renderer3D` и
`Renderer2D` — плюс сырой слой из `Gpu` и `Frame`, в который можно вписать свои
`wgpu`-проходы.

Фича не включена по умолчанию. Без неё библиотека не тянет GPU-стек вообще.

```bash
cargo run --features wgpu --example wgpu-cube
cargo run --features wgpu --example wgpu-hud
cargo run --features wgpu --example wgpu-particles
```

`wgpu-cube` — только 3D: куб, сетка, орбитальная камера. `wgpu-hud` — оба
рендерера в одном кадре: 3D-сцена, а поверх неё панель, текст, кнопка,
слайдер и текстурированный тайлмап. `wgpu-particles` — общий `ParticleSystem`,
который здесь рисуется через `Renderer2D` методом `draw_gpu`.

## Что важно понять сразу

1. **`Window` и `WgpuWindow` — разные типы окна.** В одном окне нельзя
   одновременно держать `SDL_Renderer` и `wgpu`. `Draw`, `Window::frame` и
   SDL-методы `draw` к `WgpuWindow` не применяются.
2. **`Renderer2D` — это GPU-аналог `Draw`.** Он рисует в экранных пикселях или
   в мировых единицах через обычную 2D-камеру `frglib::Camera`.
3. **Шрифты разбирает `fontdue`.** Обычный SDL-слой использует `Font` и
   `Text` из `frglib`, а `Renderer2D` — свой атлас под фичей `wgpu`.
   SDL3_ttf не нужен ни там, ни там.
4. **Кадр явный:** `begin_frame` → рисование → `present`. Пропущенный кадр —
   норма, а не ошибка.
5. **3D и 2D делят один кадр, но не один проход.** `Renderer3D::finish`
   очищает вложения, поэтому 2D поверх 3D начинается с `begin_overlay`.

## Включение фичи

В `Cargo.toml` крейта:

```toml
[dependencies]
frglib = { version = "0.7", features = ["wgpu"] }
```

Фича включает зависимости:

| Крейт | Версия | Зачем |
|---|---|---|
| `wgpu` | 30 | Сам GPU-бэкенд: Vulkan, Metal, DX12, GLES |
| `pollster` | 1 | Блокирующее ожидание запросов адаптера и устройства |
| `bytemuck` | 1 | Вершины и юниформы как POD-структуры |
| `glam` | 0.34 | Математика 3D: `Vec3`, `Mat4` |
| `fontdue` | 0.9 | Разбор TTF/OTF и растрирование глифов |
| `gltf` | 1.4 | Загрузка моделей glTF 2.0 (`.gltf`/`.glb`), скины и анимации |

`wgpu` и `glam` реэкспортированы через модуль, поэтому свои версии в проект
добавлять не нужно и не стоит:

```rust
use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::wgpu;

let _ = wgpu::TextureFormat::Rgba8UnormSrgb;
```

Версии входят в публичный API: их повышение — ломающее изменение для тех, кто
пользуется фичей.

## Карта модуля

```text
src/gpu/
├── mod.rs            реэкспорты, DEPTH_FORMAT, конвертация цвета
├── builder.rs        WgpuWindowBuilder
├── window.rs         WgpuWindow, Gpu, Frame
├── camera.rs         Camera3D
├── mesh.rs           Vertex, Mesh, GpuMesh
├── light.rs          Light, LightKind, MAX_LIGHTS
├── skybox.rs         Skybox, SKYBOX_FACES
├── obj.rs            загрузка Wavefront OBJ
├── gltf.rs           загрузка glTF 2.0 (.gltf/.glb), скины и клипы
├── animation.rs      GltfAnimationPlayer: воспроизведение клипов
├── renderer.rs       Renderer3D, Material
├── renderer2d.rs     Renderer2D, GpuTexture
├── font.rs           FontId, TextAlign, атлас глифов, раскладка текста
├── error.rs          Error
└── shaders/
    ├── lit.wgsl      3D: освещённый и unlit-фрагмент
    ├── sprite.wgsl   2D: фигуры, спрайты и текст
    ├── presets/
    │   ├── common.wgsl   общий vs_main и хелперы для пресетов
    │   └── *.wgsl        готовые стили: toon, comic, retro, ...
    └── mod.rs        ShaderPreset: список и исходники пресетов
```

| Файл | Роль | Публичные имена |
|---|---|---|
| `mod.rs` | Точка входа модуля. Собирает дерево, реэкспортирует типы, хранит формат глубины и преобразование sRGB → linear | `gpu::*`, `gpu::wgpu`, `gpu::glam` |
| `builder.rs` | Настройка и создание окна | `WgpuWindowBuilder` |
| `window.rs` | Окно, GPU-ручки и один кадр | `WgpuWindow`, `Gpu`, `Frame` |
| `camera.rs` | Перспективная 3D-камера | `Camera3D` |
| `mesh.rs` | Геометрия на CPU и на GPU | `Vertex`, `Mesh`, `GpuMesh` |
| `light.rs` | Источники света (directional, sun, point, spot, area) | `Light`, `LightKind`, `MAX_LIGHTS` |
| `skybox.rs` | Кубическое небо из шести граней или панорамы | `Skybox`, `SKYBOX_FACES` |
| `Renderer3D` | 3D-рендерер с освещением, небом и кастомными шейдерами | `Renderer3D`, `Material` |
| `shaders/mod.rs` | Готовые стили шейдеров | `ShaderPreset` |
| `Renderer2D` | Батчевый 2D-рендерер | `Renderer2D`, `GpuTexture` |
| `texture.rs` | Текстуры для 3D и общие GPU-изображения | `Texture` |
| `obj.rs` | Загрузка моделей Wavefront OBJ | `ObjError` |
| `gltf.rs` | Загрузка сцен glTF 2.0 (`.gltf`/`.glb`), скины, клипы, материалы и текстуры | `GltfModel`, `GltfPrimitive`, `GltfInstance`, `GltfNode`, `GltfSkin`, `GltfAnimation`, `GltfAnimationChannel`, `GltfAnimationProperty`, `GltfInterpolation`, `GltfMaterial`, `GltfImage`, `GpuGltfModel`, `GpuGltfPrimitive`, `GltfError`, `MAX_JOINTS` |
| `animation.rs` | Проигрыватель анимаций: вычисление каналов и матриц костей | `GltfAnimationPlayer` |
| `font.rs` | Шрифты, глифы и раскладка строк | `FontId`, `TextAlign` |
| `error.rs` | Ошибки окна, GPU и рисования | `Error` |
| `shaders/lit.wgsl` | WGSL для 3D (lit, unlit, textured) | — |
| `shaders/sprite.wgsl` | WGSL для 2D | — |
| `shaders/presets/*.wgsl` | Готовые стили (мультфильм, комикс, ретро и др.) | — |

Дальше — каждый файл по порядку.

## mod.rs: точка входа

Файл объявляет подмодули и реэкспортирует публичные типы, поэтому всё
доступно как `frglib::gpu::Renderer2D`, а не по внутренним путям. Кроме того,
он держит три вещи, общие для всего слоя.

### `DEPTH_FORMAT`

```rust
pub(crate) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
```

Формат буфера глубины. Один и тот же у окна (`create_depth_view`) и у обоих
встроенных пайплайнов. Если писать свой пайплайн в тот же кадр, его
`depth_stencil` должен использовать этот формат, иначе `wgpu` откажется
привязывать проход к вложению.

### `color_to_linear`

```rust
pub(crate) fn color_to_linear(color: crate::graphics::Color) -> [f32; 4]
```

Превращает 8-битный sRGB-цвет библиотеки в линейный RGBA, с которым работают
шейдеры. Альфа не гамма-корректируется: она и так линейна. Функция приватная,
но именно она объясняет, почему `Color::rgb(128, 128, 128)` в шейдере — это
около `0.216`, а не `0.5`.

### `color_to_wgpu`

Тот же цвет в форме `wgpu::Color` — для `LoadOp::Clear`. При sRGB-таргете
`wgpu` сам переводит линейное значение обратно при записи в свопчейн.

## builder.rs: `WgpuWindowBuilder`

Сознательно меньше, чем `WindowBuilder`: опции SDL-рендерера (пиксель-арт,
флаги Vulkan) к свопчейну `wgpu` не применяются, а режим показа GPU выбирает
сам.

| Метод | По умолчанию | Что делает |
|---|---|---|
| `new(title)` | — | Начинает сборку |
| `size(width, height)` | `800 × 600` | Размер в логических пикселях; поверхность следует физическому размеру с учётом HiDPI |
| `resizable(bool)` | `true` | Можно ли менять размер; при изменении поверхность и глубина пересоздаются на следующем кадре |
| `background(Color)` | `Color::BLACK` | Цвет, которым очищается кадр |
| `build()` | — | Открывает окно и инициализирует GPU |

```rust
use frglib::Color;
use frglib::gpu::WgpuWindow;

let window = WgpuWindow::builder("FRGLib")
    .size(1280, 720)
    .resizable(true)
    .background(Color::rgb(16, 18, 26))
    .build()?;
```

`build` возвращает `Result<WgpuWindow, Error>`: ошибка здесь означает, что не
создалось окно, поверхность или не нашёлся подходящий адаптер.

## window.rs: `WgpuWindow`, `Gpu`, `Frame`

Самый важный файл для понимания жизненного цикла.

### Создание окна

`WgpuWindow::create` делает по шагам:

1. Ставит подсказку X11, чтобы композитор не отключался (окно сохраняет
   скругления и тень).
2. Инициализирует SDL и видео подсистему.
3. Создаёт окно SDL. На macOS вызывает `.metal_view()` — без этого `wgpu` не
   получит нативный handle; на других платформах вызов ничего не делает.
4. Создаёт `wgpu::Instance` и поверхность из нативного handle.
5. Просит адаптер с `PowerPreference::HighPerformance` и поддержкой этой
   поверхности.
6. Открывает устройство и очередь с лимитами по умолчанию.
7. Выбирает sRGB-формат свопчейна, если он есть; иначе первый доступный.
8. Настраивает поверхность: `PresentMode::AutoVsync`, максимальная задержка
   кадра 2.
9. Создаёт буфер глубины `Depth32Float`.

Порядок полей структуры — это порядок уничтожения. Поверхность объявлена
раньше окна, потому что она привязана к его нативному handle; SDL-окно в свою
очередь должно пережить видео подсистему.

### Методы окна

| Метод | Что делает |
|---|---|
| `builder(title)` | Возвращает `WgpuWindowBuilder` |
| `poll() -> Result<Vec<Event>, Error>` | Забирает события SDL за этот кадр. Работает как `Window::poll`, фильтруя очередь по id окна |
| `gpu() -> &Gpu` | GPU-ручки: instance, adapter, device, queue, конфигурация |
| `size() -> (u32, u32)` | Текущий физический размер окна |
| `render_size() -> (u32, u32)` | Размер, с которым будет рисоваться следующий кадр; на один шаг отстаёт от `size()` между ресайзом и `begin_frame` |
| `set_background(Color)` | Меняет цвет очистки |
| `background() -> Color` | Текущий цвет очистки |
| `begin_frame() -> Result<Option<Frame>, Error>` | Забирает изображение свопчейна и открывает кадр |
| `present(frame) -> Result<(), Error>` | Отправляет команды в очередь и показывает кадр |

`begin_frame` возвращает `Ok(None)`, когда кадр рисовать некуда:

| Состояние поверхности | Что делает окно |
|---|---|
| `Success`, `Suboptimal` | Отдаёт кадр |
| `Timeout`, `Occluded` | `Ok(None)`: окно свёрнуто или перекрыто |
| `Outdated`, `Lost` | Переконфигурирует поверхность и возвращает `Ok(None)` |
| `Validation` | `Err(Error::SurfaceValidation)`: это баг в коде рисования, а не повод повторять |

Пропускать `None` нужно через `continue`: рисовать в такой кадр не во что.

### `Gpu`

`Gpu` — это набор дешёвых reference-counted ручек. Клонировать `Device` и
`Queue` можно, чем и пользуются рендереры: они не borrow-ят окно.

| Метод | Возвращает |
|---|---|
| `instance()` | `&wgpu::Instance` — например, чтобы создать дополнительную поверхность |
| `adapter()` | `&wgpu::Adapter` — фичи и лимиты |
| `adapter_info()` | `&wgpu::AdapterInfo` — имя, бэкенд, версия драйвера |
| `device()` | `&wgpu::Device` — на нём создаются свои пайплайны |
| `queue()` | `&wgpu::Queue` — туда уходят свои проходы |
| `format()` | `wgpu::TextureFormat` свопчейна; встроенные пайплайны построены под него |
| `size()` | `(u32, u32)` — размер последней конфигурации |
| `config()` | `&wgpu::SurfaceConfiguration` |

### `Frame`

Один кадр: изображение свопчейна плюс энкодер.

| Поле | Тип | Что это |
|---|---|---|
| `encoder` | `wgpu::CommandEncoder` | Энкодер этого кадра |
| `color` | `wgpu::TextureView` | Изображение свопчейна как render target |
| `depth` | `wgpu::TextureView` | Буфер глубины, совпадает по размеру с `color` |
| `size` | `(u32, u32)` | Размер обоих вложений в физических пикселях |
| `background` | `Color` | Цвет, которым встроенные рендереры очищают кадр |

Метод `aspect()` возвращает `width / height` — готовое значение для
`Camera3D::view_projection`.

## camera.rs: `Camera3D`

Перспективная камера 3D-мира. В отличие от `crate::Camera` (центр и зум в 2D),
у неё есть позиция, цель и направление «вверх».

Система координат: правая, Y вверх, камера смотрит в `-Z` в view space.

| Поле | Смысл |
|---|---|
| `position: Vec3` | Где стоит камера |
| `target: Vec3` | Куда смотрит |
| `up: Vec3` | Что считается верхом; по умолчанию `Vec3::Y` |
| `fov_y: f32` | Вертикальный угол обзора в градусах |
| `z_near`, `z_far` | Плоскости отсечения |

| Метод | Что делает |
|---|---|
| `perspective(fov_y, z_near, z_far)` | Камера в начале координат, смотрит в `-Z` |
| `.position(v)`, `.target(v)`, `.up(v)`, `.fov_y(deg)`, `.clip(near, far)` | Билдеры, возвращают `Self` |
| `orbit(centre, radius, yaw, pitch)` | Ставит камеру на сферу вокруг `centre`; углы в радианах |
| `view()` | View-матрица |
| `projection(aspect)` | Проекция; нулевой или отрицательный aspect зажимается, чтобы матрица осталась конечной |
| `view_projection(aspect)` | `projection * view` — то, что умножает вершинный шейдер |

```rust
use frglib::gpu::Camera3D;
use frglib::gpu::glam::Vec3;

// Облёт начала координат.
let camera = Camera3D::orbit(Vec3::new(0.0, 1.0, 0.0), 6.0, 0.7, 0.35);

// Или вручную.
let camera = Camera3D::perspective(60.0, 0.1, 500.0)
    .position(Vec3::new(3.0, 2.0, 5.0))
    .target(Vec3::ZERO);
```

## mesh.rs: `Vertex`, `Mesh`, `GpuMesh`

### `Vertex`

Одна вершина: позиция, нормаль, цветовой множитель, UV и до четырёх влияний
костей для glTF-скиннинга.

```rust
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub color: [f32; 4],
    pub uv: [f32; 2],
    pub joints: [u16; 4],
    pub weights: [f32; 4],
}
```

Размер — 72 байта: шесть атрибутов с локациями 0…5. `Vertex::new` делает белую
вершину, `Vertex::with_color`, `Vertex::with_uv` и `Vertex::with_color_uv` —
варианты с цветом и/или UV. Встроенные примитивы белые, поэтому цвет
draw-вызова их и окрашивает; своя геометрия может запечь цвет в вершинах.

`Vertex::with_skin` добавляет индексы костей и веса. Сумма нулевых весов
означает «не скиннировать», поэтому все обычные меши, кубы и линии работают как
раньше: они получают те же нулевые `joints`/`weights`, что и загрузчик glTF для
нескинных примитивов.

### `Mesh`

Геометрия на CPU: вершины, индексы и топология.

| Поле | Тип |
|---|---|
| `vertices` | `Vec<Vertex>` |
| `indices` | `Vec<u32>` |
| `topology` | `wgpu::PrimitiveTopology` |

| Конструктор | Что создаёт |
|---|---|
| `cube(size)` | Куб с ребром `size` в начале координат, 24 вершины и 36 индексов: у каждой грани свои нормали |
| `plane(width, depth)` | Плоский quad в плоскости XZ, смотрит вверх |
| `grid(slices, spacing)` | Проволочная сетка в XZ; `slices` клеток на ось, `spacing` — ширина клетки |
| `from_vertices(vertices, indices)` | Треугольный меш из готовых данных |
| `from_line_list(vertices)` | Список независимых отрезков: каждая пара вершин — линия |
| `line(from, to, color)` | Один отрезок с уже линейным цветом |

Все примитивы возвращаются в локальном пространстве; место им задаёт
модельная матрица в draw-вызове.

### `GpuMesh`

Геометрия, загруженная на GPU. Создаётся через
`Renderer3D::create_mesh(&Mesh)` и передаётся в draw-вызовы. Клонирование
дешёвое: копируются только handle-ы буферов, память общая.

Поля `GpuMesh` приватные: снаружи это непрозрачный handle. Топология берётся
из исходного `Mesh`, поэтому линии и треугольники рисуются разными
пайплайнами автоматически.

## skybox.rs: `Skybox`

Кубическая текстура, которую [`Renderer3D`] рисует за сценой. Внутри — одна
`wgpu`-текстура с шестью слоями и cube-view: все грани лежат в одной
аллокации, а шейдер сэмплирует её как `texture_cube<f32>`.

### Создание

| Метод | Что делает |
|---|---|
| `from_equirectangular(&Gpu, &Image)` | Разворачивает панораму 2:1 в шесть граней на CPU |
| `from_equirectangular_rgba8(&Gpu, w, h, &[u8])` | То же из сырых RGBA8-пикселей |
| `from_faces(&Gpu, [&Image; 6])` | Берёт шесть готовых квадратных картинок |
| `from_rgba8_faces(&Gpu, w, h, [&[u8]; 6])` | То же из сырых RGBA8-граней |
| `face_size()` | Размер одной грани в пикселях |
| `texture()`, `view()` | Нижние `wgpu`-ручки для своих bind group |

Через рендерер удобнее, когда `Gpu` под рукой нет:

```rust
let panorama = Image::from_file("sky.png")?;
let skybox = renderer.create_skybox(&panorama)?;
renderer.set_skybox(skybox);
```

Напрямую, если панорама уже загружена или нарисована процедурно:

```rust
use frglib::gpu::Skybox;

let (width, height, pixels) = my_panorama();
let skybox = Skybox::from_equirectangular_rgba8(window.gpu(), width, height, &pixels)?;
renderer.set_skybox(skybox);
```

### Панорама и порядок граней

- Панорама трактуется как сферическая карта 2:1: `u = 0.5` смотрит вдоль
  `+Z`, `u = 0` — вдоль `-Z`, верхний край — `+Y`, нижний — `-Y`.
- Грани идут в порядке `+X`, `-X`, `+Y`, `-Y`, `+Z`, `-Z` (константа
  `SKYBOX_FACES`).
- Размер грани при развороте панорамы — четверть её ширины, зажатая в
  `16..=1024` пикселя. Пиксели сэмплируются билинейно, по горизонтали с
  заворотом, по вертикали с зажимом.
- Исходные данные и результат загружаются как sRGB RGBA8, поэтому шейдер
  получает уже линейный цвет.

```rust
// Готовые грани: размер и квадратность должны совпадать.
let skybox = Skybox::from_faces(
    window.gpu(),
    [&px, &nx, &py, &ny, &pz, &nz],
)?;
```

### Как это рисуется

- Отдельный пайплайн и bind group 3: кубическая текстура и sampler с
  `ClampToEdge`.
- `vs_skybox` рисует один треугольник на весь экран без вершинного буфера;
  `fs_skybox` восстанавливает направление луча из `inv_view_proj` и
  сэмплирует куб.
- Глубина: `LessEqual`, запись выключена. Небо стоит на дальней плоскости и
  не перекрывает геометрию.
- `Renderer3D::finish` рисует небо первым, сразу после очистки кадра.
- `set_skybox` сохраняет небо между кадрами; `clear_skybox` возвращает
  обычный `frame.background`.

### Ограничения

- Небо не вращается отдельно от камеры: учитывается только поворот, не
  позиция. Смещение камеры по миру на небо не влияет.
- Разворот панорамы происходит на CPU при создании и не обновляется каждый
  кадр. Для часто меняющегося неба создавайте `Skybox` заново.
- Mip-уровней нет: у грани одно разрешение. При сильном сжатии возможен
  алиасинг.
- Одновременно используется только один skybox.

[`Renderer3D`]: #rendererrs-renderer3d

## renderer.rs: `Renderer3D`

Высокоуровневый 3D-рендерер. Рисует меши, кубы, плоскости, сетки и
отладочные линии с набором источников света (directional, sun, point, spot, area)
или без освещения. Фоном может служить [`Skybox`](#skyboxrs-skybox).

### Свет

Поддерживаемые типы: `Directional`, `Sun`, `Point`, `Spot`, `Area` (plane).

```rust
use frglib::gpu::glam::{Vec2, Vec3};
use frglib::gpu::{Light, MAX_LIGHTS};
use frglib::Color;

renderer.clear_lights();
renderer.add_light(
    Light::sun(Vec3::new(-0.4, -1.0, -0.3), Color::WHITE)
        .with_intensity(1.0),
);
renderer.add_light(
    Light::point(Vec3::new(0.0, 2.0, 0.0), Color::rgb(255, 80, 80))
        .with_range(8.0)
        .with_intensity(0.6),
);
renderer.add_light(
    Light::spot(Vec3::new(-2.0, 3.0, 1.0), Vec3::new(0.0, -1.0, -0.2), Color::WHITE)
        .with_range(12.0)
        .with_cone(20.0_f32.to_radians(), 35.0_f32.to_radians()),
);
renderer.add_light(
    Light::area(Vec3::new(0.0, 3.0, 0.0), Vec3::new(0.0, -1.0, 0.0), Color::rgb(180, 220, 255))
        .with_size(Vec2::new(2.0, 1.0))
        .with_range(10.0),
);
renderer.set_ambient(Color::rgb(46, 46, 46));
```

- `Directional`/`Sun` — параллельные лучи (направление задаётся как направление распространения света).
- `Point` — позиционный источник с затуханием по `range`.
- `Spot` — позиционный конусный источник (`position`, `direction`, `range`, углы конуса).
- `Area` — плоскостной (rect/plane) источник с практичной soft-аппроксимацией (`position`, `direction` нормали излучения, `size` ширина/высота, `range`).

Встроенный шейдер обрабатывает до `MAX_LIGHTS` (8) источников за один draw.
По умолчанию включён один белый направленный свет и серый ambient (~0.18 linear);
`set_lights` заменяет весь набор, `clear_lights` убирает источники света,
но оставляет ambient. Света сохраняются между кадрами.

### `Material`

| Значение | Что делает |
|---|---|
| `Material::Lit` | Все источники света + ambient + блик Блинна-Фонга (степень 32, вклад 0.25 на источник). По умолчанию |
| `Material::Unlit` | Цвет или текстура уходят на экран без изменений. Для сеток, осей и ярких объектов |
| `Material::Custom(id)` | Свой шейдер, созданный через `Renderer3D::create_material` |

### Skybox

`Skybox` — кубическая текстура, которую рендерер рисует за сценой. Её можно
собрать из шести готовых граней или из одной панорамы 2:1:

```rust
use frglib::gpu::Skybox;
use frglib::Image;

// Панорама: u = 0.5 смотрит вдоль +Z, верхний край — +Y.
let panorama = Image::from_file("sky.png")?;
let skybox = Skybox::from_equirectangular(window.gpu(), &panorama)?;
renderer.set_skybox(skybox);
```

```rust
// Шесть граней: +X, -X, +Y, -Y, +Z, -Z. Размер должен совпадать.
let faces = [
    &px, &nx, &py, &ny, &pz, &nz,
];
let skybox = Skybox::from_faces(window.gpu(), faces)?;
```

Небо рисуется первым в `finish` и не пишет глубину, поэтому геометрия всегда
оказывается поверх него. `clear_skybox` возвращает обычный фон кадра.

### Методы

| Метод | Что делает |
|---|---|
| `new(&Gpu)` | Создаёт пайплайны, буферы юниформ и встроенные куб с плоскостью |
| `create_material(source) -> Material` | Компилирует WGSL-код в новый материал. Автоматически подставляет структуры `Camera`, `Draw`, `VertexInput` и `VertexOutput`, а также `skin_vertex` и storage-буфер костей |
| `create_mesh(&Mesh) -> GpuMesh` | Загружает свою геометрию; handle можно хранить между кадрами |
| `create_texture(&Image) -> Texture` | Загружает изображение на GPU для использования в 3D |
| `create_skybox(&Image) -> Skybox` | Собирает кубическое небо из панорамы 2:1 |
| `set_skybox(Skybox)` | Ставит небо за сценой |
| `clear_skybox()` | Убирает небо, оставляя фон кадра |
| `skybox() -> Option<&Skybox>` | Текущее небо |
| `begin(&Camera3D)` | Начинает кадр с камерой и сбрасывает очередь |
| `set_lights(impl IntoIterator<Item = Light>)` | Заменяет все источники света; лишние сверх `MAX_LIGHTS` отбрасываются |
| `add_light(Light)` | Добавляет один источник к текущему набору |
| `clear_lights()` | Убирает весь свет, оставляя только ambient |
| `lights() -> &[Light]` | Текущий набор источников |
| `set_ambient(Color)` | Устанавливает цвет глобального фонового освещения |
| `ambient() -> Color` | Текущий цвет фонового освещения |
| `set_wireframe(bool)` | Рисует треугольники каркасом вместо заливки (отладка); требует `POLYGON_MODE_LINE` у устройства, иначе no-op |
| `wireframe() -> bool` | Включён ли каркас |
| `wireframe_supported() -> bool` | Поддерживает ли устройство каркас |
| `set_show_collision(bool)` | Отладочный флаг «показывать коллизии» (как консольная `show collision`): хранится между кадрами, сцену рисует вызывающий код через `draw_circle`/`draw_sphere`/`draw_box` |
| `show_collision() -> bool` | Включён ли показ коллизий |
| `draw_mesh(&GpuMesh, Mat4, Color)` | Ставит lit-меш модельной матрицей |
| `draw_mesh_textured(&GpuMesh, &Texture, Mat4, Color)` | Рисует меш с текстурой и освещением |
| `draw_mesh_with(&GpuMesh, Mat4, Material, Color)` | То же с явным материалом |
| `draw_mesh_textured_with(...)` | Текстурированный меш с кастомным материалом |
| `draw_gltf(&GpuGltfModel, Mat4)` | Все инстансы glTF; lit/unlit берётся из материалов модели. Скинные меши рисуются в bind pose |
| `draw_gltf_with(&GpuGltfModel, Mat4, Material)` | Все инстансы glTF с принудительным материалом |
| `draw_gltf_animated(&GpuGltfModel, &GltfAnimationPlayer, Mat4)` | glTF в текущей позе игрока; скинные меши деформируются матрицами костей |
| `draw_gltf_animated_with(...)` | То же с принудительным материалом |
| `draw_cube(center, size, Color)` | Куб, сдвинутый и растянутый; внутри `translation * scale` |
| `draw_cube_with(center, size, Material, Color)` | Куб с явным материалом |
| `draw_cube_textured(center, size, &Texture, Color)` | Текстурированный куб |
| `draw_cube_model(Mat4, Color)` | Единичный куб с произвольной матрицей — для поворотов |
| `draw_cube_model_with(Mat4, Material, Color)` | То же с явным материалом |
| `draw_plane(center, size, Color)` | Плоский quad в XZ |
| `draw_grid(slices, spacing, Color)` | Проволочная сетка; меш кешируется по `(slices, spacing)` |
| `draw_line(from, to, Color)` | Один отрезок; копится в общий буфер кадра |
| `draw_lines(&[Vec3], Color) ` | Связная ломаная через точки |
| `draw_circle(center, radius, Color)` | Проволочная окружность в XZ — контур сферической коллизии на земле |
| `draw_sphere(center, radius, Color)` | Проволочная сфера из трёх ортогональных колец |
| `draw_box(center, size, Color)` | 12 рёбер AABB — контур коробчатой коллизии |
| `finish(&mut Frame)` | Записывает все накопленные draw в один render pass и очищает очередь |

### Как это устроено внутри

- **Bind group-ы.** Group 0 — камера: `view_proj`, обратная матрица для неба,
  позиция камеры и массивы источников света (до `MAX_LIGHTS`). Group 1 —
  конкретный draw: модельная матрица, цвет и read-only storage-буфер с матрицами
  костей. Group 2 — альбедо-текстура, а group 3 — кубическая текстура неба (её
  использует только skybox-пайплайн).
- **Динамические offset-ы.** В group 1 два offset-а: один на per-draw юниформ,
  второй на слот скелета. Все юниформы лежат в одном буфере, шаг выравнивается
  по `min_uniform_buffer_offset_alignment` устройства. Слот 0 storage-буфера
  всегда содержит единичные матрицы и используется обычными draw-вызовами;
  скинный draw получает слот `index + 1`. Один слот занимает
  `MAX_JOINTS * 64 = 4096` байт (`MAX_JOINTS = 64`). Буферы стартуют с 256
  записей и 16 слотов соответственно и растут вдвое, когда их не хватает.
- **Пайплайны.** Lit- и unlit-треугольники (оба с отсечением задних граней),
  их текстурированные варианты, unlit-линии без отсечения и отдельный
  skybox-пайплайн, который пишет только цвет и не трогает глубину.
- **Каркас.** Если устройство поддерживает `POLYGON_MODE_LINE` (Vulkan,
  Metal, DX12; запрашивается при создании устройства в `WgpuWindow`),
  строятся line-варианты всех треугольных пайплайнов без отсечения граней.
  `set_wireframe(true)` переключает выбор на них; линии и небо не меняются.
- **Кеш сетки.** `draw_grid` с теми же `slices` и `spacing` переиспользует
  буферы; биты `f32` сравниваются напрямую.
- **Линии.** `draw_line`/`draw_lines` не создают буфер на каждый вызов: за
  кадр они собираются в один `LineList`-меш.

`finish` записывает **один** проход и очищает цвет и глубину цветом
`frame.background`. Это главное правило порядка: всё, что должно оказаться
под 3D-сценой, рисуйте до `finish`; всё, что поверх, — после, через
`Renderer2D::begin_overlay`.

## renderer2d.rs: `Renderer2D` и `GpuTexture`

Батчевый 2D-рендерер: фигуры, спрайты, интерфейс и текст. Это GPU-аналог
`Draw`.

### Как устроен один кадр

```
begin / begin_overlay
  ├── fill_rect, draw_line, fill_circle   → 1×1 белая текстура
  ├── draw_texture, draw_texture_region   → своя текстура
  ├── draw_text*                          → атлас глифов
  └── ...
finish  → один render pass, по одному draw на каждую смену текстуры
```

Все draw-вызовы только складывают вершины в `Vec`. `finish` заливает их в
вершинный буфер и записывает проход.

- **Один пайплайн на всё.** Фигуры, спрайты и текст отличаются только
  текстурой. Смена текстуры — это новый bind group, а не новый пайплайн.
- **Флаг пространства.** У каждой вершины есть `space`: `1.0` — экранные
  пиксели, `0.0` — мировые единицы. Поэтому в одном кадре можно смешивать
  мировую карту и экранный HUD.
- **Белая текстура 1×1.** Заливка фигур — это текстура, умноженная на цвет;
  отдельного шейдера для фигур нет.
- **Батчи.** Соседние квады с одной текстурой сливаются в один `draw`.
  Порядок рисования сохраняется, так что прозрачность ведёт себя как в SDL.
- **Вершинный буфер** стартует с 64 КиБ и растёт вдвое, когда не хватает.
- **Глубина** всегда проходит тест и не пишется: 2D — это overlay.
- **Смешивание** — обычное альфа-смешивание, отсечения граней нет.

### Начало и конец кадра

| Метод | Загрузка вложений | Когда использовать |
|---|---|---|
| `begin(&Frame)` | `Clear` цветом `frame.background`, глубина в 1.0 | Чисто 2D-кадр |
| `begin_overlay(&Frame)` | `Load` | Поверх уже записанной 3D-сцены |
| `finish(&mut Frame)` | Записывает накопленное и очищает очередь | Всегда в конце |

`begin` также сбрасывает камеру в центр экрана с зумом 1 и включает экранное
пространство, чтобы координаты совпадали с пикселями, пока вызывающий не
поставил свою камеру.

`finish` с пустой очередью в режиме overlay не создаёт проход вообще — пустой
HUD ничего не стоит. В режиме `begin` проход создаётся всегда: кадр обязан
быть очищен, даже если ничего не нарисовано.

### Пространство и камера

| Метод | Что делает |
|---|---|
| `set_screen_space()` | Экранные пиксели, начало координат — левый верхний угол |
| `set_camera(Camera)` | Мировые единицы через 2D-камеру |
| `camera() -> Camera` | Текущая камера |
| `is_screen_space() -> bool` | Текущий режим |
| `size() -> (u32, u32)` | Размер кадра, который дали `begin`/`begin_overlay` |
| `screen_space(\|r\| ...)` | Выполняет замыкание в экранном режиме и восстанавливает прежний |

```rust
// Мир: камера смотрит в (400, 300) с зумом 2.
renderer.set_camera(Camera::new(Vec2::new(400.0, 300.0)).with_zoom(2.0));
renderer.fill_rect(Rect::new(-20.0, -20.0, 40.0, 40.0), Color::RED);

// Экранный HUD, не зависящий от камеры.
renderer.set_screen_space();
renderer.fill_rect(Rect::new(8.0, 8.0, 120.0, 32.0), Color::BLACK);
```

**Текст всегда экранный.** `draw_text*` игнорирует текущую камеру: подпись —
это элемент интерфейса, а не объект сцены.

### Примитивы

| Метод | Что рисует |
|---|---|
| `fill_rect(Rect, Color)` | Залитый прямоугольник; `x`, `y` — левый верхний угол |
| `draw_rect(Rect, thickness, Color)` | Рамку толщиной `thickness` внутри прямоугольника |
| `draw_line(Vec2, Vec2, thickness, Color)` | Отрезок заданной толщины |
| `fill_circle(Vec2, radius, Color)` | Круг из треугольника-веера; 12–64 сегмента в зависимости от радиуса |

```rust
renderer.fill_rect(Rect::new(10.0, 10.0, 120.0, 40.0), Color::RED);
renderer.draw_rect(Rect::new(10.0, 10.0, 120.0, 40.0), 2.0, Color::WHITE);
renderer.draw_line(Vec2::new(10.0, 80.0), Vec2::new(130.0, 80.0), 3.0, Color::WHITE);
renderer.fill_circle(Vec2::new(80.0, 160.0), 24.0, Color::BLUE);
```

### Частицы

Симуляция частиц живёт вне GPU-модуля: `frglib::ParticleSystem` работает и с
обычным окном, и с GPU-окном. В GPU-кадре её достаточно обновить и отрисовать через
`draw_gpu`, который сам вызовет нужные примитивы:

```rust
sparks.update(dt);
sparks.draw_gpu(&mut renderer);
```

Метод использует текущее пространство рендерера — экранные пиксели или камеру,
установленную через `set_camera`.

### Текстуры

```rust
// Из Image: любой формат, который умеет читать SDL.
let texture = renderer.create_texture(&Image::from_file("sprite.png")?)?;

// Или из сырых RGBA8-байтов.
let pixels = [
    255, 0, 0, 255,   0, 255, 0, 255,
    0, 0, 255, 255,   255, 255, 255, 255,
];
let raw = renderer.create_texture_rgba8(2, 2, &pixels)?;

renderer.draw_texture(&texture, Rect::new(40.0, 40.0, 128.0, 128.0), Color::WHITE);
renderer.draw_texture_region(
    &texture,
    Rect::new(0.0, 0.0, 32.0, 32.0),   // кусок в пикселях исходника
    Rect::new(200.0, 40.0, 64.0, 64.0),
    Color::rgba(255, 255, 255, 180),    // подкраска и прозрачность
);
```

| Метод | Что делает |
|---|---|
| `create_texture(&Image)` | Конвертирует поверхность в RGBA32, перепаковывает строки по `pitch` и заливает текстуру |
| `create_texture_rgba8(w, h, &[u8])` | Заливает плотно упакованные RGBA8; длина обязана быть `w * h * 4` |
| `draw_texture(&GpuTexture, dest, tint)` | Вся текстура, растянутая на `dest` |
| `draw_texture_region(&GpuTexture, source, dest, tint)` | Часть текстуры; `source` зажимается по границам, чтобы не залезть в соседний кадр спрайт-листа |

`GpuTexture` — дешёвый handle: `Clone` копирует только ссылки на GPU-память.
У него есть `size()`, `width()`, `height()`, `texture()` и `view()` — последние
два нужны, если строишь свой bind group.

Текстура принадлежит рендереру, который её создал: внутри неё лежит bind
group, собранный под layout и сэмплер этого рендерера. Переносить
`GpuTexture` в другой `Renderer2D` нельзя.

**Сэмплер всегда линейный.** Пиксель-арт на GPU будет сглаживаться; для
пиксель-арта пока лучше подходит SDL-окно с `pixel_art(true)`.

### Текст

```rust
let font = renderer.load_font(std::fs::read("font.otf")?)?;

renderer.draw_text(font, "Слева", 40.0, 40.0, 24.0, Color::WHITE)?;
renderer.draw_text_aligned(
    font, "По центру", 400.0, 40.0, 24.0, Color::WHITE, TextAlign::Center,
)?;
renderer.draw_text_centered(font, "В кнопке", 400.0, 200.0, 20.0, Color::WHITE)?;

let size = renderer.measure_text(font, "Строка\nв две строки", 20.0)?;
println!("{} × {}", size.x, size.y);
```

| Метод | Что делает |
|---|---|
| `load_font(bytes) -> Result<FontId, Error>` | Разбирает TTF/OTF и запоминает шрифт |
| `draw_text(font, text, x, y, size, color)` | Левый верх текстового блока в `(x, y)` |
| `draw_text_aligned(font, text, x, y, size, color, align)` | `x` — левый край, центр или правый край каждой строки |
| `draw_text_centered(font, text, x, y, size, color)` | Блок центрируется по `(x, y)` и по горизонтали, и по вертикали |
| `measure_text(font, text, size) -> Result<Vec2, Error>` | Ширина самой длинной строки и высота всего блока |

Правила:

- `size` — размер em в пикселях. Глифы растрируются именно в этом размере, а
  не масштабируются из одного базового.
- `\n` начинает новую строку. Автоматического переноса по ширине нет:
  сначала `measure_text`, потом своя разбивка.
- При `Center` и `Right` каждая строка выравнивается независимо.
- `measure_text` возвращает ширину самой длинной строки, а не сумму.
- Пробелы и другие пустые глифы пропускаются при рисовании, но участвуют в
  раскладке.
- Кириллица и любые другие символы работают, если они есть в шрифте.

`FontId` — маленький `Copy`-handle, но, как и текстура, он имеет смысл только
в том рендерере, который его выдал.

## font.rs: шрифты и атлас

Внутренний файл: публично видны только `FontId` и `TextAlign`, но понимать,
что происходит, полезно.

### Разбор и раскладка

`FontData::new` читает шрифт через `fontdue`. Дальше `layout`:

1. Режет текст по `\n`.
2. Считает ширину каждой строки с учётом кернинга.
3. Берёт метрики строки из шрифта; если таблицы нет — подставляет
   `ascent = 0.8 * size`, `descent = -0.2 * size`, `line_height = size`.
4. Ставит baseline первой строки в `y + ascent`, каждой следующей — плюс
   высота строки.
5. Раскладывает глифы по pen-позиции, прибавляя кернинг и advance.

### Атлас глифов

- Квадрат **2048×2048**, формат `Rgba8UnormSrgb`.
- Глифы пакуются полками (shelf packing): слева направо, при переполнении
  полки — на следующую строку.
- Вокруг каждого глифа 1 пиксель прозрачного поля, чтобы линейная фильтрация
  не подтягивала соседа.
- В атласе лежит **белый RGB и покрытие в альфе** — поэтому тот же шейдер,
  что рисует спрайт, умеет тонировать текст.
- Ключ кеша — `(символ, биты размера)`. Размер входит в ключ, поэтому
  анимировать размер каждый кадр нельзя: атлас забьётся, и вызов вернёт
  `Error::AtlasFull`.
- Глифы не вытесняются. Это рассчитано на несколько фиксированных размеров
  шрифта в интерфейсе.

## error.rs: `Error`

Ошибка всего GPU-слоя. Отдельная от `frglib::Error`, потому что у двух типов
окон разные точки отказа.

| Вариант | Когда возникает |
|---|---|
| `Sdl(sdl3::Error)` | SDL или видео подсистема не стартовали |
| `WindowBuild(WindowBuildError)` | Не создалось окно |
| `Window(WindowError)` | Ошибка насоса событий в `poll` |
| `Surface(CreateSurfaceError)` | Из нативного handle не создалась поверхность |
| `NoAdapter(RequestAdapterError)` | Нет адаптера с поддержкой поверхности |
| `Device(RequestDeviceError)` | Адаптер не дал устройство |
| `NoSurfaceFormat` | Поверхность не сообщила ни одного формата |
| `SurfaceValidation` | `get_current_texture` поймал validation error — баг в коде рисования |
| `Font(String)` | `fontdue` не разобрал байты шрифта |
| `UnknownFont` | `FontId` не из этого рендерера |
| `AtlasFull` | В атласе глифов кончилось место |
| `EmptyTexture` | Текстуру просят с нулевой шириной или высотой |
| `PixelData { expected, actual }` | Длина RGBA-среза не равна `width * height * 4` |
| `SkyboxFaceSize { face, expected, actual }` | Грани skybox имеют разный размер |
| `SkyboxNotSquare { width, height }` | Грань skybox не квадратная |

`Display` даёт человекочитаемое сообщение, `source()` возвращает вложенную
ошибку там, где она есть. `frglib::GpuError` — тот же тип под коротким
именем.

## shaders/: WGSL

### `lit.wgsl`

Один шейдер на все встроенные 3D-пайплайны, включая небо.

- Group 0 — камера: `view_proj`, `inv_view_proj`, `camera_pos`,
  `light_count` и массивы `light_position`/`light_color`/`light_params` для
  `MAX_LIGHTS` источников.
- Group 1 — draw: `model`, `color`; с dynamic offset.
- Group 3 — небо: кубическая текстура и sampler. `vs_skybox` рисует один
  треугольник на весь экран, а `fs_skybox` восстанавливает направление луча
  через `inv_view_proj` и сэмплирует куб.
- `vs_main` умножает позицию на `model`, затем на `view_proj`; нормаль
  поворачивается модельной матрицей. Это предполагает равномерный масштаб —
  при растяжении нормали нужно было бы трансформировать обратной
  транспонированной матрицей.
- `fs_lit` считает diffuse и блик Блинна-Фонга, добавляет ambient и
  возвращает цвет с исходной альфой.
- `fs_unlit` возвращает цвет как есть.

Цвета приходят уже линейными. При sRGB-таргете `wgpu` конвертирует их при
записи, поэтому в шейдере нет гамма-кода.

### `sprite.wgsl`

Один шейдер на все 2D-вызовы.

- Group 0 — view: центр камеры, размер экрана и зум.
- Group 1 — текстура и сэмплер.
- Если `space < 0.5`, позиция мировая и переводится в пиксели:
  `(p - camera) * zoom + screen / 2`.
- Затем пиксели переводятся в clip space с переворотом Y (экран растёт вниз,
  clip — вверх).
- Фрагмент возвращает `texel * color`. Для фигур текстура белая, для текста
  в альфе лежит покрытие, для спрайтов — свой цвет.

## Как этим пользоваться

Примеры ниже возвращают `Result<(), frglib::gpu::Error>`, когда в них только
GPU-вызовы. Если в игре смешаны `std::fs`, `Image` и `TileMap`, удобнее
`main() -> Result<(), Box<dyn std::error::Error>>`: так устроен `wgpu-hud`, и
тогда `?` работает для всех ошибок сразу.

### Минимальное 2D-приложение

```rust
use frglib::gpu::{Renderer2D, WgpuWindow};
use frglib::{Color, Event, Rect};

const FONT: &[u8] = include_bytes!("font.otf");

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("2D on wgpu")
        .size(960, 540)
        .background(Color::rgb(18, 20, 28))
        .build()?;

    let mut ui = Renderer2D::new(window.gpu());
    let font = ui.load_font(FONT.to_vec())?;

    loop {
        for event in window.poll()? {
            if matches!(event, Event::Quit | Event::CloseRequested) {
                return Ok(());
            }
        }

        let Some(mut frame) = window.begin_frame()? else {
            continue;
        };

        ui.begin(&frame);
        ui.fill_rect(Rect::new(40.0, 40.0, 240.0, 64.0), Color::rgb(52, 86, 140));
        ui.draw_text(font, "Hello, wgpu", 56.0, 58.0, 24.0, Color::WHITE)?;
        ui.finish(&mut frame);

        window.present(frame)?;
    }
}
```

### 3D-сцена

```rust
use frglib::gpu::glam::{Mat4, Vec3};
use frglib::gpu::{Camera3D, Renderer3D, WgpuWindow};
use frglib::{Color, Event};

fn main() -> Result<(), frglib::gpu::Error> {
    let mut window = WgpuWindow::builder("3D on wgpu").build()?;
    let mut scene = Renderer3D::new(window.gpu());
    let mut angle = 0.0f32;

    loop {
        for event in window.poll()? {
            if matches!(event, Event::Quit | Event::CloseRequested) {
                return Ok(());
            }
        }

        let Some(mut frame) = window.begin_frame()? else {
            continue;
        };

        let camera = Camera3D::orbit(Vec3::new(0.0, 1.0, 0.0), 6.0, angle, 0.35);

        scene.begin(&camera);
        scene.draw_grid(20, 1.0, Color::rgb(60, 70, 88));
        scene.draw_cube_model(
            Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0))
                * Mat4::from_rotation_y(angle)
                * Mat4::from_scale(Vec3::splat(1.5)),
            Color::GREEN,
        );
        scene.finish(&mut frame);

        window.present(frame)?;
        angle += 0.01;
    }
}
```

Небо ставится один раз и переживает кадры:

```rust
use frglib::Image;

let panorama = Image::from_file("sky.png")?;
scene.set_skybox(scene.create_skybox(&panorama)?);
```

Подробнее — в разделе [`skybox.rs`](#skyboxrs-skybox).

### 3D-сцена и 2D-HUD в одном кадре

Порядок обязателен: сначала 3D (он очищает кадр), потом 2D в режиме overlay.

```rust
scene.begin(&camera3d);
scene.draw_grid(20, 1.0, Color::rgb(60, 70, 88));
scene.draw_cube(Vec3::ZERO, Vec3::ONE, Color::GREEN);
scene.finish(&mut frame);          // Clear: 3D-сцена записана

ui.begin_overlay(&frame);          // Load: ничего не стираем
ui.fill_rect(Rect::new(16.0, 16.0, 260.0, 96.0), Color::rgba(0, 0, 0, 160));
ui.draw_text(font, "HUD", 28.0, 24.0, 22.0, Color::WHITE)?;
ui.finish(&mut frame);

window.present(frame)?;
```

Если перепутать и вызвать `begin` после 3D, сцена исчезнет: `begin` очищает
цвет и глубину.

### Своя текстура и спрайт-лист

```rust
let sheet = ui.create_texture(&Image::from_file("tiles.png")?)?;

// Кадр 32×32 в левом верхнем углу листа.
ui.draw_texture_region(
    &sheet,
    Rect::new(0.0, 0.0, 32.0, 32.0),
    Rect::new(100.0, 100.0, 64.0, 64.0),
    Color::WHITE,
);
```

Одна текстура может рисоваться сколько угодно раз за кадр: каждая копия —
шесть вершин в общем буфере.

### Кнопка и слайдер

```rust
use frglib::{Button, Rect, Slider};

let mut play = Button::new(Rect::new(40.0, 200.0, 180.0, 44.0));
let mut volume = Slider::new(Rect::new(40.0, 150.0, 240.0, 24.0))
    .with_range(0.0, 1.0, 0.05);

// События приходят из window.poll().
let events = window.poll()?;
if play.update(&events) {
    // клик
}
volume.update(&events);

ui.begin(&frame);
volume.draw_gpu(&mut ui);
play.draw_gpu(&mut ui, font, "Play", 22.0)?;
ui.finish(&mut frame);
```

`draw_gpu` временно включает экранное пространство и возвращает прежнюю
камеру. `Button::draw_gpu` рисует фон и центрированную подпись; `Slider` —
дорожку, заполненную часть и ручку. SDL-методы `draw` у этих типов не
изменились.

### `TileMap` на GPU

```rust
use frglib::{Camera, Image, TileMap, Vec2};

let tiles = vec![
    ui.create_texture(&Image::from_file("water.png")?)?,
    ui.create_texture(&Image::from_file("sand.png")?)?,
];

let map = TileMap::from_rows(
    vec![
        vec![0usize, 1, 0, 1],
        vec![1, 0, 1, 0],
    ],
    32.0,
)
.map_err(|err| format!("bad map: {err}"))?
.origin(100.0, 100.0);

let camera = Camera::new(Vec2::new(480.0, 270.0));

map.draw_gpu(&mut ui, camera, |tile| tiles.get(*tile).cloned());
```

`draw_gpu` рисует только видимые клетки, в мировых координатах, и
восстанавливает камеру после вызова. `texture_of` возвращает
`Option<GpuTexture>` — `None` пропускает клетку. Камера одновременно решает,
что видно, и как клетки проецируются.

`Option<GpuTexture>` вместо ссылки выбран намеренно: замыкание, возвращающее
`&GpuTexture`, не даёт нормально жить массиву текстур рядом с вызовом, а
`GpuTexture` — дешёвый clone.

### Свой проход `wgpu` в том же кадре

`Frame` отдаёт энкодер и оба вложения. Свои проходы после встроенных должны
использовать `LoadOp::Load`, иначе они затрут сцену.

```rust
use frglib::gpu::wgpu;

let Some(mut frame) = window.begin_frame()? else {
    continue;
};

// Сначала встроенные проходы: они очищают вложения и задают глубину.
scene.begin(&camera3d);
scene.draw_grid(20, 1.0, Color::rgb(60, 70, 88));
scene.finish(&mut frame);

{
    let mut pass = frame.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("my pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &frame.color,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    // pass.set_pipeline(&my_pipeline);
    // pass.draw(0..3, 0..1);
}

window.present(frame)?;
```

Проход нужно закрыть (отпустить `pass`) до `present`: энкодер нельзя
финализировать, пока на него есть заимствование.

Если свой проход идёт **первым**, он сам отвечает за очистку: используйте
`LoadOp::Clear(wgpu::Color::BLACK)` или любой другой цвет в линейном
пространстве. Публичного конвертера `Color → wgpu::Color` нет — встроенные
рендереры делают это приватно.

### Ресайз, свёрнутое окно и vsync

- `begin_frame` сам пересоздаёт поверхность и буфер глубины, когда меняется
  физический размер окна.
- Свёрнутое или перекрытое окно даёт `Ok(None)` — просто пропустите кадр и
  не считайте это ошибкой.
- Режим показа — `AutoVsync`: драйвер сам выбирает поддерживаемый
  vsync-режим. Своего переключателя нет.
- `render_size()` отстаёт от `size()` на один кадр: между событием ресайза и
  следующим `begin_frame` они могут отличаться.

### Готовые шейдеры (ShaderPreset)

`ShaderPreset` — набор готовых стилей, которые компилируются через тот же
`create_material`, что и пользовательские шейдеры. Их можно передавать в любые
`*_with`-методы, они работают с текстурами и используют свет сцены.

| Пресет | Эффект |
|---|---|
| `ShaderPreset::Toon` | Мультяшный: жёсткие ступени света, резкий блик и тёмный контур по краю |
| `ShaderPreset::Comic` | Комикс: постерованные цвета, растровые точки и обводка по излому нормалей |
| `ShaderPreset::Retro` | Ретро: палитра из 8 уровней, крупные пиксели текстуры, скан-линии и цветовые ореолы |
| `ShaderPreset::Pixel` | Пиксель-арт: упорядоченный дизеринг и маленькая палитра, текстура привязывается к сетке |
| `ShaderPreset::Hologram` | Голограмма: свечение по Френелю, мерцающие полосы и частичная прозрачность |
| `ShaderPreset::Neon` | Неон: тёмная сердцевина, насыщенный ореол и светящиеся кольца |
| `ShaderPreset::Film` | Старое кино: сепия, зерно, царапина и затемнение углов |
| `ShaderPreset::Normals` | Отладка: нормали в мировом пространстве в виде RGB |

```rust
use frglib::gpu::{Material, Renderer3D, ShaderPreset};

let toon = renderer.create_preset_material(ShaderPreset::Toon);
let retro = renderer.create_preset_material(ShaderPreset::Retro);
renderer.draw_cube_with(center, size, toon, Color::RED);
renderer.draw_mesh_textured_with(&mesh, &texture, transform, retro, Color::WHITE);

// Список для меню: ShaderPreset::ALL / preset.name().
```

Компиляция WGSL стоит денег, поэтому материалы создают один раз до цикла
кадров и переиспользуют. `ShaderPreset::source()` возвращает тело шейдера
(общий `vs_main` и два фрагментных входа) для `create_material`, если нужно
доработать эффект вручную.

Ограничения: пресет берёт только первый источник света; движение ретро- и
голографических эффектов привязано к координатам, потому что в юниформе камеры
нет времени. `Hologram` возвращает альфу, но рисуется в очереди непрозрачных
материалов с записью глубины — для настоящего свечения поверх сцены используйте
`Material::Transparent` со своим шейдером.

Все пресеты проверяются тестом: `cargo test --features wgpu gpu::shaders`
парсит и валидирует их WGSL (включая `fs_main` и `fs_main_textured`), а
`cargo test --features wgpu --test preset_pipeline_smoke` собирает из них
настоящие пайплайны `wgpu` (если есть адаптер).

### Кастомные шейдеры (Renderer3D)

`create_material` позволяет вставить свою логику отрисовки. В код автоматически добавляется «хедер» с определениями `Camera`, `Draw`, `VertexInput`, `VertexOutput`, `SkinnedVertex`, функцией `skin_vertex` и storage-буфером `joint_matrices`. Кастомный шейдер должен использовать те же шесть атрибутов вершины и тот же layout group 1, что и встроенный `lit.wgsl`; готовые пресеты уже делают это через общий `vs_main`.

Вам нужно реализовать как минимум:
- `fs_main(input: VertexOutput) -> @location(0) vec4<f32>` (для обычных мешей)
- `fs_main_textured(input: VertexOutput) -> @location(0) vec4<f32>` (для текстурированных)

Вы можете переопределить и `vs_main`, если хотите менять геометрию (например, для колыхания травы).

```rust
let my_material = renderer.create_material(r#"
    @fragment
    fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
        return vec4<f32>(input.normal * 0.5 + 0.5, 1.0); // Визуализация нормалей
    }
    
    @fragment
    fn fs_main_textured(input: VertexOutput) -> @location(0) vec4<f32> {
        let texel = textureSample(albedo, albedo_sampler, input.uv);
        return vec4<f32>(texel.rgb * input.color.rgb, texel.a);
    }
"#);

renderer.draw_mesh_with(&gpu_mesh, transform, my_material, Color::WHITE);
```

### Текстуры и OBJ-модели

```rust
// Модель из файла (поддерживаются треугольники и полигоны)
let mesh = Mesh::from_obj_file("model.obj")?;
let gpu_mesh = renderer.create_mesh(&mesh);

// Текстура для 3D
let texture = renderer.create_texture(&Image::from_file("diffuse.png")?)?;

// Отрисовка
renderer.draw_mesh_textured(&gpu_mesh, &texture, transform, Color::WHITE);
```

### glTF-модели

`GltfModel` читает `.gltf` и `.glb` целиком: буферы, иерархию узлов, скины,
анимационные клипы, материалы и встроенные или внешние изображения. Сцена
«сплющивается» в список уникальных примитивов и экземпляров с мировыми
матрицами, поэтому один меш, использованный в нескольких узлах, загружается на
GPU один раз. При этом узлы, скины и клипы сохраняются в модели, чтобы можно
было вычислить позу в любой момент времени.

Обычная отрисовка не отличалась от прежней: скинные меши при этом показываются
в bind pose, которую `create_gltf` сохраняет в `GpuGltfModel`.

```rust
use frglib::gpu::glam::Mat4;
use frglib::gpu::{GltfModel, Renderer3D};

let model = GltfModel::from_file("model.glb")?;
let gpu_model = renderer.create_gltf(&model)?;

// Внутри кадра:
renderer.begin(&camera);
renderer.draw_gltf(&gpu_model, Mat4::IDENTITY);
renderer.finish(&mut frame);
```

Для анимации создайте `GltfAnimationPlayer` из той же `GltfModel` и передавайте
его в `draw_gltf_animated`. Плеер сам выбирает первый клип, зацикливает его и
пересчитывает матрицы костей:

```rust
use frglib::gpu::glam::Mat4;
use frglib::gpu::{GltfAnimationPlayer, GltfModel};

let model = GltfModel::from_file("model.glb")?;
let gpu_model = renderer.create_gltf(&model)?;
let mut player = GltfAnimationPlayer::new(&model);

// В цикле кадра, до finish:
player.update(clock.dt().min(0.05)); // шаг ограничивают, чтобы не было рывков
renderer.begin(&camera);
renderer.draw_gltf_animated(&gpu_model, &player, Mat4::IDENTITY);
renderer.finish(&mut frame);
```

- Читаются `POSITION`, `NORMAL`, `TEXCOORD_0`…`TEXCOORD_n`, `COLOR_0`,
  `JOINTS_0`, `WEIGHTS_0`, индексы, режимы `TRIANGLES`/`TRIANGLE_STRIP`/
  `TRIANGLE_FAN`/`LINES`/`LINE_STRIP`/`LINE_LOOP`, base color factor и base color
  texture, а также `KHR_materials_unlit` и `KHR_texture_transform`.
- Матрица кости считается как `world(joint) * inverseBindMatrix`. Вершинный
  шейдер смешивает до четырёх влияний и делит результат на сумму весов, поэтому
  веса не обязаны быть нормализованными. Один скелет может содержать не более
  `MAX_JOINTS = 64` костей; иначе загрузка вернёт `GltfError::TooManyJoints`.
- Поддерживаются каналы `translation`, `rotation` и `scale` с интерполяцией
  `LINEAR` и `STEP`; вращения интерполируются через slerp. Для `CUBICSPLINE`
  берётся среднее значение каждой тройки, а тангенсы игнорируются. Клип
  зацикливается; `set_clip`, `with_clip`, `set_speed` и `set_time` управляют
  воспроизведением.
- `draw_gltf_animated` использует текущие матрицы костей и игнорирует
  transform у mesh-узла, потому что в glTF скинным мешем управляют только кости.
  Обычные узлы следуют анимированной мировой матрице. Внешний `transform`
  по-прежнему размещает всю модель.
- Текстуры декодируются из GLB, из `data:`-URI и из внешних PNG/JPEG рядом с
  моделью. Набор UV выбирается по `baseColorTexture.texCoord`; если такого
  набора в меше нет, используется `TEXCOORD_0`.
- Без нормалей геометрия затеняется плоскими нормалями; без UV все вершины
  получают `(0, 0)`.
- UV в glTF уже отсчитываются от верхнего левого угла, поэтому V не
  переворачивается, в отличие от OBJ.
- Морф-таргеты, камеры, источники света и остальные PBR-каналы пока не
  загружаются. Сэмплеры текстур игнорируются: рендерер использует свой обычный
  sampler.
- `GltfModel::from_slice` принимает GLB или JSON из памяти, включая
  встроенные изображения; для JSON внешние файлы ищутся относительно текущего
  каталога.

## Порядок вызовов в кадре

```text
window.poll()
      │
      ▼
player.update(dt)             готовит матрицы костей
      │
      ▼
window.begin_frame() ── None ──► continue
      │ Some(frame)
      ▼
scene.begin(&camera3d)        2D: ui.begin(&frame)
scene.draw_*                  ui.fill_rect / draw_texture / draw_text
scene.finish(&mut frame)      ui.finish(&mut frame)
      │                            │
      └──────────┬─────────────────┘
                 ▼
      свои проходы через frame.encoder (LoadOp::Load)
                 ▼
      window.present(frame)
```

| Этап | Что делает с цветом | Что делает с глубиной |
|---|---|---|
| `Renderer3D::begin` | ничего | ничего |
| `Renderer3D::finish` | `Clear(background)` | `Clear(1.0)` |
| `Renderer2D::begin` | `Clear(background)` | `Clear(1.0)` |
| `Renderer2D::begin_overlay` | `Load` | `Load` |
| `Renderer2D::finish` | рисует, не меняя load-op | тест всегда проходит, запись выключена |

## Координаты и цвет

| Что | Правило |
|---|---|
| 2D, экран | Y вниз, `(0, 0)` — левый верхний угол, единица — физический пиксель |
| 2D, мир | Ось Y вниз, `Camera::position` — центр вида, `zoom` — пикселей на мировую единицу |
| Текст | Всегда экранные пиксели, даже в мировом режиме |
| 3D | Правая система, Y вверх, камера смотрит в `-Z`; `glam` 0.34 |
| Цвет на входе | `Color` — 8-битный sRGB |
| Цвет в шейдере | Линейный RGBA; альфа не гамма-корректируется |
| Цвет на выходе | sRGB-таргет свопчейна, `wgpu` конвертирует сам |
| Глубина | `Depth32Float`; 2D её не пишет |

## Ограничения и подводные камни

- **Фильтрация.** Сэмплер всегда линейный. Пиксель-арт на GPU сглаживается;
  для него пока лучше SDL-окно с `pixel_art(true)`.
- **Атлас шрифтов.** 2048×2048, без вытеснения. Несколько фиксированных
  размеров — нормально; анимация размера каждый кадр забьёт атлас и вернёт
  `Error::AtlasFull`.
- **Сглаживание.** MSAA не включён. Круги и текст сглаживаются
  растеризацией и линейной фильтрацией.
- **Один бэкенд на окно.** `Window` и `WgpuWindow` не смешиваются: в одном
  окне нельзя одновременно `SDL_Renderer` и `wgpu`.
- **Владение ресурсами.** `FontId` и `GpuTexture` принадлежат создавшему их
  рендереру. Чужой `FontId` даёт `UnknownFont`; чужую текстуру рисовать не
  следует.
- **Нет переноса текста.** Только `\n`; ширину считайте сами через
  `measure_text`.
- **Нормали 3D.** `lit.wgsl` поворачивает нормаль модельной матрицей, что
  верно для равномерного масштаба. При растяжении освещение будет неточным.
- **Скелетная анимация.** На скелет отводится `MAX_JOINTS = 64` кости;
  тангенсы `CUBICSPLINE` не используются. Морф-таргеты пока не загружаются,
  а transform скинного mesh-узла в glTF намеренно игнорируется.
- **Skybox не вращается сам.** Небо следует за поворотом камеры, но не за её
  позицией, и не имеет отдельного угла поворота. Один skybox на рендерер.
- **Грани skybox.** Все шесть граней должны быть одинакового квадратного
  размера; порядок — `+X, -X, +Y, -Y, +Z, -Z`. Иначе `SkyboxFaceSize` или
  `SkyboxNotSquare`.
- **Панорама разворачивается на CPU.** `from_equirectangular` делает шесть
  граней при создании, поэтому для больших панорам это разовая, но заметная
  работа.
- **`Renderer3D::finish` очищает кадр.** Всё, что должно быть под сценой,
  рисуйте до него; 2D поверх — только через `begin_overlay`.
- **Пустой overlay бесплатен, пустой `begin` — нет.** `begin` обязан
  очистить кадр, поэтому создаёт проход даже без draw-вызовов.
- **macOS.** `WgpuWindowBuilder` всегда вызывает `.metal_view()`; без этого
  `wgpu` не получит нативный handle.
- **Версии `wgpu` и `glam` — часть API.** Обновление любого из них меняет
  публичные типы в сигнатурах.

## Тесты и проверка

```bash
cargo fmt --check
cargo check --all-targets --features wgpu

# Библиотека с GPU-слоем и без него.
cargo test --lib --features wgpu
cargo test --lib

# Примеры документации.
cargo test --doc --features wgpu

# Живые примеры.
cargo run --features wgpu --example wgpu-cube
cargo run --features wgpu --example wgpu-hud
cargo run --features wgpu --example wgpu-gltf
cargo run --features wgpu --example wgpu-skinned
cargo run --features wgpu --example wgpu-skybox
```

Юнит-тесты GPU-слоя не требуют видеокарты: они проверяют раскладку текста,
аллокатор атласа, размеры вершин и юниформ, математику камеры, конвертацию
цвета, загрузку glTF и скинов, а также направления граней skybox и разворот
панорамы. Исключение — `tests/preset_pipeline_smoke.rs`: он компилирует все
пресеты в настоящие пайплайны `wgpu`, если адаптер доступен, и молча
пропускается без него.

## Шпаргалка по API

### Окно и кадр

```rust
WgpuWindow::builder(title) -> WgpuWindowBuilder
WgpuWindowBuilder::{size, resizable, background, build}
WgpuWindow::{poll, gpu, size, render_size, set_background, background, begin_frame, present}
Gpu::{instance, adapter, adapter_info, device, queue, format, size, config}
Frame::{encoder, color, depth, size, background} + Frame::aspect
```

### 3D

```rust
Camera3D::{perspective, position, target, up, fov_y, clip, orbit, view, projection, view_projection}
Mesh::{cube, plane, grid, from_vertices, from_line_list, line, from_obj_str, from_obj_file}
Vertex::{new, with_color, with_uv, with_color_uv, with_skin}
GltfModel::{from_file, from_slice, bind_pose}
GltfNode::local_matrix
GltfSkin, GltfAnimation, GltfAnimationChannel, GltfAnimationProperty, GltfInterpolation
GltfAnimationPlayer::{new, with_clip, clip, clip_count, set_clip,
                      duration, time, speed, set_speed, set_time, update,
                      node_transform, joint_matrices}
Renderer3D::{new, create_mesh, create_gltf, create_skybox, create_material,
             create_preset_material, begin,
             set_skybox, clear_skybox, skybox,
             set_lights, add_light, clear_lights, lights, set_ambient, ambient,
             set_wireframe, wireframe, wireframe_supported,
             set_show_collision, show_collision,
             draw_mesh, draw_mesh_with, draw_gltf, draw_gltf_with,
             draw_gltf_animated, draw_gltf_animated_with,
             draw_cube, draw_cube_model, draw_plane,
             draw_grid, draw_line, draw_lines,
             draw_circle, draw_sphere, draw_box, finish}
Material::{Lit, Unlit, Transparent, Custom}
ShaderPreset::{Toon, Comic, Retro, Pixel, Hologram, Neon, Film, Normals, ALL, name, source}
Light::{directional, sun, point, spot, area, with_intensity, with_range, with_cone, with_size, direction, position, cone_angles, area_size}
LightKind::{Directional, Sun, Point, Spot, Area}
Skybox::{from_equirectangular, from_equirectangular_rgba8, from_faces, from_rgba8_faces,
         face_size, texture, view}
MAX_JOINTS
MAX_LIGHTS
SKYBOX_FACES
```

### 2D

```rust
Renderer2D::{new, load_font, create_texture, create_texture_rgba8,
             begin, begin_overlay, finish, size, camera, set_camera,
             set_screen_space, is_screen_space, screen_space,
             fill_rect, draw_rect, draw_line, fill_circle,
             draw_texture, draw_texture_region,
             draw_text, draw_text_aligned, draw_text_centered, measure_text}
GpuTexture::{size, width, height, texture, view}
FontId
TextAlign::{Left, Center, Right}
```

### UI и TileMap

```rust
Button::{new, with_colors, update, state, rect, draw, draw_gpu}
Slider::{new, with_range, with_colors, update, state, rect, value, set_value,
         fraction, knob_side, draw, draw_gpu}
TileMap::{from_rows, origin, visible, draw, draw_gpu}
```

### Ошибки

```rust
use frglib::GpuError; // то же, что frglib::gpu::Error
```
