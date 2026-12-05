//! `cargo frglib` -- scaffolds FRGLib projects and examples.
//!
//! The templates are plain directories under `templates/` in the repository.
//! They are embedded at build time, so the installed binary works from any
//! directory without a checkout. `cargo frglib add` is the counterpart for an
//! existing project: it drops a template into `examples/` instead of replacing
//! `src/main.rs`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;

use toml_edit::{DocumentMut, InlineTable, Item, Table, TableLike, Value};

/// A template embedded by `build.rs`.
pub struct EmbeddedTemplate {
    pub name: &'static str,
    pub files: &'static [(&'static str, &'static [u8])],
}

include!(concat!(env!("OUT_DIR"), "/templates_generated.rs"));

struct TemplateInfo {
    name: &'static str,
    description: &'static str,
}

/// Human-readable order and one-line descriptions for `cargo frglib list`.
///
/// The file trees themselves are discovered by `build.rs`; only the text lives
/// here. The `templates_are_described` test keeps the two lists in sync.
const TEMPLATE_INFO: &[TemplateInfo] = &[
    TemplateInfo {
        name: "basic",
        description: "чёрное окно, цикл событий и FrameClock (шаблон по умолчанию)",
    },
    TemplateInfo {
        name: "draw",
        description: "окно и рисование через frame_with: фигуры и поворот",
    },
    TemplateInfo {
        name: "particles",
        description: "частицы: фонтан за курсором и вспышка по клику",
    },
    TemplateInfo {
        name: "input",
        description: "движение WASD/стрелками, мышь и сброс по Space",
    },
    TemplateInfo {
        name: "tilemap",
        description: "TileMap, камера, видимые клетки и ходьба по карте",
    },
    TemplateInfo {
        name: "ui",
        description: "текст, кнопка и слайдер поверх окна",
    },
    TemplateInfo {
        name: "wgpu-2d",
        description: "WgpuWindow и Renderer2D: фигуры и текст",
    },
    TemplateInfo {
        name: "wgpu-3d",
        description: "WgpuWindow и Renderer3D: сетка, куб и орбитальная камера",
    },
    TemplateInfo {
        name: "platformer",
        description: "2D-платформер: TileMap, гравитация, прыжок, монеты и камера",
    },
    TemplateInfo {
        name: "clicker",
        description: "кликер: клик по кристаллу, магазин, частицы и растущий счёт",
    },
    TemplateInfo {
        name: "fps-3d",
        description: "3D от первого лица: ходьба, обзор мышью, стрельба и прицел",
    },
];

const DEFAULT_TEMPLATE: &str = "basic";

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();

    // `cargo frglib ...` runs `cargo-frglib frglib ...`; a direct
    // `cargo-frglib ...` call does not have the extra word.
    if args.first().map(String::as_str) == Some("frglib") {
        args.remove(0);
    }

    if args.is_empty() {
        print_help();
        return;
    }

    let command = args.remove(0);
    let result = match command.as_str() {
        "new" => command_new(args),
        "add" => command_add(args),
        "list" | "ls" => command_list(),
        "help" | "-h" | "--help" => {
            print_help();
            Ok(())
        }
        "-V" | "--version" | "version" => {
            println!("cargo-frglib {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        other => Err(format!(
            "unknown command `{other}`\n\nЗапусти `cargo frglib --help`."
        )),
    };

    if let Err(error) = result {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn print_help() {
    println!(
        "\
cargo-frglib {version} -- шаблоны FRGLib

Usage:
  cargo frglib list
  cargo frglib new <path> [-t <template>] [--force]
  cargo frglib add <template> [--force]

Commands:
  list                 Показать доступные шаблоны
  new <path>           Создать новый проект (по умолчанию шаблон `{default}`)
  add <template>       Добавить шаблон в текущий проект как examples/<name>.rs

Options:
  -t, --template <name>     Шаблон для `new`
      --frglib-path <path>  Использовать локальный checkout FRGLib как path-зависимость
      --frglib-version <v>  Версия frglib для нового Cargo.toml (по умолчанию {library_version})
  -f, --force               Перезаписать существующие файлы
  -h, --help                Эта справка

Examples:
  cargo frglib new my-game
  cargo frglib new my-game -t wgpu-3d
  cargo frglib add wgpu-3d
",
        version = env!("CARGO_PKG_VERSION"),
        library_version = env!("FRGLIB_VERSION"),
        default = DEFAULT_TEMPLATE,
    );
}

fn print_new_help() {
    println!(
        "\
cargo frglib new <path> [-t <template>] [--force]

  -t, --template <name>     Шаблон (по умолчанию `{default}`)
      --frglib-path <path>  Локальный checkout FRGLib вместо crates.io
      --frglib-version <v>  Версия frglib (по умолчанию {version})
  -f, --force               Разрешить непустой каталог и перезапись файлов
  -h, --help                Эта справка
",
        default = DEFAULT_TEMPLATE,
        version = env!("FRGLIB_VERSION"),
    );
}

fn print_add_help() {
    println!(
        "\
cargo frglib add <template> [--force]

  -t, --template <name>     Шаблон (можно передать позиционно)
      --frglib-path <path>  Локальный checkout FRGLib как path-зависимость
      --frglib-version <v>  Версия frglib для новой зависимости (по умолчанию {version})
  -f, --force               Перезаписать examples/<name>.rs и ассеты
  -h, --help                Эта справка
",
        version = env!("FRGLIB_VERSION"),
    );
}

fn command_list() -> Result<(), String> {
    println!("Шаблоны FRGLib:\n");

    for info in TEMPLATE_INFO {
        let Some(template) = find_template_silent(info.name) else {
            continue;
        };
        let features = embedded_file(template, "Cargo.toml")
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .and_then(|text| parse_manifest(text).ok())
            .map(|manifest| document_features(&manifest))
            .unwrap_or_default();

        if features.is_empty() {
            println!("  {:<10} {}", info.name, info.description);
        } else {
            println!(
                "  {:<10} {}  [features: {}]",
                info.name,
                info.description,
                features.join(", ")
            );
        }
    }

    println!(
        "\nСоздать проект:\n  cargo frglib new my-game\n  cargo frglib new my-game -t wgpu-3d\n\nДобавить в текущий проект:\n  cargo frglib add wgpu-3d"
    );
    Ok(())
}

#[derive(Debug, Default)]
struct NewOptions {
    path: Option<String>,
    template: Option<String>,
    force: bool,
    frglib_path: Option<PathBuf>,
    frglib_version: Option<String>,
}

fn command_new(args: Vec<String>) -> Result<(), String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print_new_help();
        return Ok(());
    }

    let options = parse_new_options(args)?;
    let raw_path = options
        .path
        .as_deref()
        .ok_or_else(|| "не хватает пути проекта\n\ncargo frglib new <path>".to_string())?;
    let target = PathBuf::from(raw_path);
    let package_name = package_name_from_path(raw_path)?;
    let template_name = options.template.as_deref().unwrap_or(DEFAULT_TEMPLATE);
    let template = find_template(template_name)?;
    let version = options
        .frglib_version
        .as_deref()
        .unwrap_or(env!("FRGLIB_VERSION"));

    prepare_target(&target, options.force)?;

    let crate_name = crate_name(&package_name);
    let context = Context {
        project_name: &package_name,
        crate_name: &crate_name,
        frglib_version: version,
        asset_dir: "assets",
    };

    for (relative, bytes) in template.files {
        // The cargo-generate configuration only matters while expanding the
        // template. It is not part of the generated project.
        if *relative == "cargo-generate.toml" {
            continue;
        }

        let rendered_path = render(relative, &context);
        write_file(&target.join(rendered_path), &render_bytes(bytes, &context))?;
    }

    if let Some(path) = options.frglib_path {
        let cargo_toml = target.join("Cargo.toml");
        let text = fs::read_to_string(&cargo_toml)
            .map_err(|error| format!("read {}: {error}", cargo_toml.display()))?;
        let mut manifest = parse_manifest(&text)?;
        let features = document_features(&manifest);
        ensure_frglib_dependency(&mut manifest, &features, version, Some(&path))?;
        write_file(&cargo_toml, manifest.to_string().as_bytes())?;
    }

    println!(
        "Создан проект «{package_name}» из шаблона `{template_name}` в {}.\n",
        target.display()
    );
    println!("  cd {}", target.display());
    println!("  cargo run");
    println!("\nЕсли системного SDL3 нет:\n  cargo run --features bundled");
    Ok(())
}

fn command_add(args: Vec<String>) -> Result<(), String> {
    if args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print_add_help();
        return Ok(());
    }

    let options = parse_add_options(args)?;
    let template_name = options
        .template
        .as_deref()
        .ok_or_else(|| "не хватает имени шаблона\n\ncargo frglib add <template>".to_string())?;
    let template = find_template(template_name)?;

    let cwd = env::current_dir().map_err(|error| format!("current directory: {error}"))?;
    let manifest_path = cwd.join("Cargo.toml");
    let manifest_text = fs::read_to_string(&manifest_path).map_err(|_| {
        format!(
            "не найден {}: `add` нужно запускать в корне Cargo-проекта",
            manifest_path.display()
        )
    })?;
    let mut manifest = parse_manifest(&manifest_text)?;

    let package_name = manifest
        .get("package")
        .and_then(|package| package.get("name"))
        .and_then(Item::as_str)
        .ok_or_else(|| "в Cargo.toml нет [package] name".to_string())?
        .to_string();
    let normalized = normalize_name(&package_name)?;
    let crate_name = crate_name(&normalized);
    let file_name = example_file_name(template_name);
    let assets_rel = format!("examples/{file_name}_assets");
    let version = options
        .frglib_version
        .as_deref()
        .unwrap_or(env!("FRGLIB_VERSION"));

    let context = Context {
        project_name: &normalized,
        crate_name: &crate_name,
        frglib_version: version,
        asset_dir: &assets_rel,
    };

    let source = embedded_file(template, "src/main.rs")
        .ok_or_else(|| format!("в шаблоне `{template_name}` нет src/main.rs"))?;
    let example_path = cwd.join(format!("examples/{file_name}.rs"));
    let assets_path = cwd.join(&assets_rel);

    if !options.force && (example_path.exists() || assets_path.exists()) {
        return Err(format!(
            "{} или {} уже существуют; добавь --force, чтобы перезаписать",
            example_path.display(),
            assets_path.display()
        ));
    }

    // Read and prepare the manifest before writing files, so a malformed
    // Cargo.toml fails without leaving half an example behind.
    let template_manifest = embedded_file(template, "Cargo.toml")
        .ok_or_else(|| format!("в шаблоне `{template_name}` нет Cargo.toml"))?;
    let template_manifest = String::from_utf8_lossy(template_manifest);
    let rendered_manifest = render(&template_manifest, &context);
    let features = document_features(&parse_manifest(&rendered_manifest)?);
    ensure_frglib_dependency(
        &mut manifest,
        &features,
        version,
        options.frglib_path.as_deref(),
    )?;

    write_file(&example_path, &render_bytes(source, &context))?;

    for (relative, bytes) in template.files {
        if let Some(asset) = relative.strip_prefix("assets/") {
            let rendered_asset = render(asset, &context);
            write_file(
                &assets_path.join(rendered_asset),
                &render_bytes(bytes, &context),
            )?;
        }
    }

    write_file(&manifest_path, manifest.to_string().as_bytes())?;

    println!(
        "Шаблон `{template_name}` добавлен как пример в {}.\n",
        example_path.display()
    );
    println!("  cargo run --example {file_name}");
    println!(
        "\nЕсли системного SDL3 нет:\n  cargo run --example {file_name} --features frglib/bundled"
    );
    Ok(())
}

#[derive(Debug, Default)]
struct AddOptions {
    template: Option<String>,
    force: bool,
    frglib_path: Option<PathBuf>,
    frglib_version: Option<String>,
}

fn parse_new_options(args: Vec<String>) -> Result<NewOptions, String> {
    let mut options = NewOptions::default();
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-t" | "--template" => options.template = Some(next_value(&mut args, &arg)?),
            "--frglib-path" => {
                options.frglib_path = Some(absolute_path(&next_value(&mut args, &arg)?)?)
            }
            "--frglib-version" => options.frglib_version = Some(next_value(&mut args, &arg)?),
            "-f" | "--force" => options.force = true,
            value if value.starts_with('-') && value != "-" => {
                return Err(format!("неизвестный флаг `{value}`"))
            }
            value => {
                if options.path.replace(value.to_string()).is_some() {
                    return Err("слишком много путей: укажи один каталог проекта".to_string());
                }
            }
        }
    }

    Ok(options)
}

fn parse_add_options(args: Vec<String>) -> Result<AddOptions, String> {
    let mut options = AddOptions::default();
    let mut args = args.into_iter();

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "-t" | "--template" => options.template = Some(next_value(&mut args, &arg)?),
            "--frglib-path" => {
                options.frglib_path = Some(absolute_path(&next_value(&mut args, &arg)?)?)
            }
            "--frglib-version" => options.frglib_version = Some(next_value(&mut args, &arg)?),
            "-f" | "--force" => options.force = true,
            value if value.starts_with('-') && value != "-" => {
                return Err(format!("неизвестный флаг `{value}`"))
            }
            value => {
                if options.template.replace(value.to_string()).is_some() {
                    return Err("слишком много шаблонов: укажи один".to_string());
                }
            }
        }
    }

    Ok(options)
}

fn next_value(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    args.next()
        .ok_or_else(|| format!("флагу `{flag}` нужно значение"))
}

fn absolute_path(path: &str) -> Result<PathBuf, String> {
    std::path::absolute(path).map_err(|error| format!("`{path}`: {error}"))
}

fn prepare_target(target: &Path, force: bool) -> Result<(), String> {
    if target.exists() {
        if !target.is_dir() {
            return Err(format!(
                "{} существует и не является каталогом",
                target.display()
            ));
        }

        let non_empty = fs::read_dir(target)
            .map_err(|error| format!("read {}: {error}", target.display()))?
            .next()
            .is_some();

        if non_empty && !force {
            return Err(format!(
                "{} не пуст; добавь --force, чтобы развернуть шаблон поверх",
                target.display()
            ));
        }
    } else {
        fs::create_dir_all(target)
            .map_err(|error| format!("create {}: {error}", target.display()))?;
    }

    Ok(())
}

fn find_template(name: &str) -> Result<&'static EmbeddedTemplate, String> {
    find_template_silent(name).ok_or_else(|| {
        let names = TEMPLATES
            .iter()
            .map(|template| template.name)
            .collect::<Vec<_>>()
            .join(", ");
        format!("неизвестный шаблон `{name}`; доступны: {names}")
    })
}

fn find_template_silent(name: &str) -> Option<&'static EmbeddedTemplate> {
    TEMPLATES.iter().find(|template| template.name == name)
}

fn embedded_file(template: &EmbeddedTemplate, path: &str) -> Option<&'static [u8]> {
    template
        .files
        .iter()
        .find(|(name, _)| *name == path)
        .map(|(_, bytes)| *bytes)
}

struct Context<'a> {
    project_name: &'a str,
    crate_name: &'a str,
    frglib_version: &'a str,
    asset_dir: &'a str,
}

fn render(text: &str, context: &Context<'_>) -> String {
    text.replace("{{project-name}}", context.project_name)
        .replace("{{crate_name}}", context.crate_name)
        .replace("{{frglib_version}}", context.frglib_version)
        .replace("{{asset_dir}}", context.asset_dir)
}

fn render_bytes(bytes: &[u8], context: &Context<'_>) -> Vec<u8> {
    match std::str::from_utf8(bytes) {
        Ok(text) => render(text, context).into_bytes(),
        Err(_) => bytes.to_vec(),
    }
}

fn package_name_from_path(raw: &str) -> Result<String, String> {
    let path = Path::new(raw);
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_string)
        .or_else(|| {
            env::current_dir().ok().and_then(|dir| {
                dir.file_name()
                    .map(|name| name.to_string_lossy().into_owned())
            })
        })
        .ok_or_else(|| format!("не удалось вывести имя пакета из `{raw}`"))?;

    normalize_name(&name)
}

fn normalize_name(raw: &str) -> Result<String, String> {
    let mut name = String::new();
    let mut separator = false;

    for character in raw.trim().chars() {
        if character.is_ascii_alphanumeric() {
            name.push(character.to_ascii_lowercase());
            separator = false;
        } else if character == '-' || character == '_' || character.is_whitespace() {
            if !name.is_empty() && !separator {
                name.push('-');
                separator = true;
            }
        }
    }

    while name.ends_with('-') {
        name.pop();
    }

    if name.is_empty() {
        return Err(format!("`{raw}` не превращается в имя пакета"));
    }

    if name
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit())
    {
        name.insert_str(0, "app-");
    }

    Ok(name)
}

fn crate_name(package_name: &str) -> String {
    let mut name = package_name.replace('-', "_");
    if name
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit())
    {
        name.insert(0, '_');
    }
    name
}

fn example_file_name(template_name: &str) -> String {
    let mut name = template_name.replace('-', "_");
    if name
        .chars()
        .next()
        .is_some_and(|character| character.is_ascii_digit())
    {
        name.insert_str(0, "frglib_");
    }
    name
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|error| format!("create {}: {error}", parent.display()))?;
    }

    fs::write(path, bytes).map_err(|error| format!("write {}: {error}", path.display()))
}

fn parse_manifest(text: &str) -> Result<DocumentMut, String> {
    text.parse()
        .map_err(|error| format!("invalid Cargo.toml: {error}"))
}

fn features_from_item(item: &Item) -> Vec<String> {
    item.as_table_like()
        .and_then(|table| table.get("features"))
        .and_then(Item::as_array)
        .map(|array| {
            array
                .iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn document_features(document: &DocumentMut) -> Vec<String> {
    document
        .get("dependencies")
        .and_then(|dependencies| dependencies.get("frglib"))
        .map(features_from_item)
        .unwrap_or_default()
}

fn dependencies_mut(document: &mut DocumentMut) -> &mut dyn TableLike {
    if !document.contains_key("dependencies") {
        document.insert("dependencies", Item::Table(Table::new()));
    }

    document
        .get_mut("dependencies")
        .and_then(Item::as_table_like_mut)
        .expect("the `dependencies` item was just made a table")
}

fn set_source(table: &mut dyn TableLike, version: &str, path: Option<&Path>) {
    if let Some(path) = path {
        for key in [
            "version",
            "git",
            "branch",
            "tag",
            "rev",
            "registry",
            "workspace",
        ] {
            table.remove(key);
        }
        table.insert(
            "path",
            Item::Value(Value::from(path.to_string_lossy().to_string())),
        );
    } else if !["version", "path", "git", "workspace"]
        .iter()
        .any(|key| table.contains_key(key))
    {
        table.insert("version", Item::Value(Value::from(version)));
    }
}

fn set_features(table: &mut dyn TableLike, features: &[String]) {
    let existing = table.get("features").and_then(Item::as_array).cloned();
    let mut array = existing.unwrap_or_default();

    for feature in features {
        if !array
            .iter()
            .any(|value| value.as_str() == Some(feature.as_str()))
        {
            array.push(feature.as_str());
        }
    }

    if !array.is_empty() || table.contains_key("features") {
        table.insert("features", Item::Value(Value::Array(array)));
    }
}

fn ensure_frglib_dependency(
    document: &mut DocumentMut,
    features: &[String],
    version: &str,
    path: Option<&Path>,
) -> Result<(), String> {
    let dependencies = dependencies_mut(document);

    match dependencies.get_mut("frglib") {
        None => {
            let mut table = InlineTable::new();
            set_source(&mut table, version, path);
            set_features(&mut table, features);
            table.fmt();
            dependencies.insert("frglib", Item::Value(Value::InlineTable(table)));
        }
        Some(item) => {
            if let Some(version_text) = item.as_value().and_then(Value::as_str) {
                // A plain `frglib = "0.6"` needs no rewrite when the template
                // asks for no features: leaving it alone keeps the user's
                // formatting and makes `add` a no-op on that line.
                if path.is_none() && features.is_empty() {
                    return Ok(());
                }

                let mut table = InlineTable::new();
                if path.is_some() {
                    set_source(&mut table, version, path);
                } else {
                    table.insert("version", Value::from(version_text));
                }
                set_features(&mut table, features);
                table.fmt();
                *item = Item::Value(Value::InlineTable(table));
                return Ok(());
            }

            {
                let table = item.as_table_like_mut().ok_or_else(|| {
                    "`frglib` в Cargo.toml имеет неподдерживаемый вид".to_string()
                })?;
                set_source(table, version, path);
                set_features(table, features);
            }

            // An inline table keeps the whitespace it had in the source. If a
            // middle field was removed or the last one changed, that space can
            // end up before a comma; `fmt` brings it back to `{ a = 1, b = 2 }`.
            if let Some(table) = item.as_value_mut().and_then(Value::as_inline_table_mut) {
                table.fmt();
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> Context<'static> {
        Context {
            project_name: "my-game",
            crate_name: "my_game",
            frglib_version: "0.6",
            asset_dir: "assets",
        }
    }

    #[test]
    fn normalizes_project_names() {
        assert_eq!(normalize_name("My Game").unwrap(), "my-game");
        assert_eq!(normalize_name("my_game").unwrap(), "my-game");
        assert_eq!(normalize_name("  Some   Name  ").unwrap(), "some-name");
        assert_eq!(normalize_name("2d-game").unwrap(), "app-2d-game");
        assert!(normalize_name("---").is_err());
    }

    #[test]
    fn renders_all_placeholders() {
        let rendered = render(
            "name = \"{{project-name}}\"\ncrate = \"{{crate_name}}\"\nversion = \"{{frglib_version}}\"\nassets = \"{{asset_dir}}\"",
            &context(),
        );
        assert!(!rendered.contains("{{"));
        assert!(rendered.contains("my-game"));
        assert!(rendered.contains("my_game"));
        assert!(rendered.contains("0.6"));
        assert!(rendered.contains("assets"));
    }

    #[test]
    fn templates_are_described() {
        for template in TEMPLATES {
            assert!(
                TEMPLATE_INFO.iter().any(|info| info.name == template.name),
                "template `{}` is not in TEMPLATE_INFO",
                template.name
            );
        }

        for info in TEMPLATE_INFO {
            assert!(
                find_template_silent(info.name).is_some(),
                "TEMPLATE_INFO names `{}`, but no such directory is embedded",
                info.name
            );
        }
    }

    #[test]
    fn every_template_has_a_manifest_and_cargo_generate_config() {
        for template in TEMPLATES {
            assert!(
                embedded_file(template, "Cargo.toml").is_some(),
                "{} has no Cargo.toml",
                template.name
            );
            assert!(
                embedded_file(template, "cargo-generate.toml").is_some(),
                "{} has no cargo-generate.toml",
                template.name
            );
        }
    }

    #[test]
    fn cargo_generate_defaults_match_the_library_version() {
        for template in TEMPLATES {
            let text = embedded_file(template, "cargo-generate.toml")
                .and_then(|bytes| std::str::from_utf8(bytes).ok())
                .unwrap();
            assert!(
                text.contains(&format!("default = \"{}\"", env!("FRGLIB_VERSION"))),
                "{} does not default frglib_version to {}",
                template.name,
                env!("FRGLIB_VERSION")
            );
        }
    }

    #[test]
    fn merges_features_into_an_inline_table() {
        let mut document = parse_manifest(
            "[dependencies]\nfrglib = { version = \"0.6\", features = [\"cached-textures\"] }\n",
        )
        .unwrap();
        ensure_frglib_dependency(
            &mut document,
            &["wgpu".to_string(), "cached-textures".to_string()],
            "0.6",
            None,
        )
        .unwrap();
        let text = document.to_string();
        assert!(text.contains("\"cached-textures\""));
        assert!(text.contains("\"wgpu\""));
        assert_eq!(text.matches("\"cached-textures\"").count(), 1);
    }

    #[test]
    fn keeps_a_version_string_and_adds_features() {
        let mut document = parse_manifest("[dependencies]\nfrglib = \"0.6\"\n").unwrap();
        ensure_frglib_dependency(&mut document, &["wgpu".to_string()], "0.6", None).unwrap();
        let text = document.to_string();
        assert!(text.contains("frglib"));
        assert!(text.contains("version = \"0.6\""));
        assert!(text.contains("features = [\"wgpu\"]"));
    }

    #[test]
    fn adds_features_to_a_dependency_table() {
        let mut document = parse_manifest(
            "[dependencies.frglib]\nversion = \"0.6\"\nfeatures = [\"cached-textures\"]\n",
        )
        .unwrap();
        ensure_frglib_dependency(&mut document, &["wgpu".to_string()], "0.6", None).unwrap();
        let text = document.to_string();
        assert!(text.contains("\"wgpu\""));
        assert!(text.contains("\"cached-textures\""));
    }

    #[test]
    fn path_replaces_the_registry_source() {
        let mut document = parse_manifest(
            "[dependencies]\nfrglib = { version = \"0.6\", features = [\"wgpu\"] }\n",
        )
        .unwrap();
        ensure_frglib_dependency(
            &mut document,
            &["wgpu".to_string()],
            "0.6",
            Some(Path::new("/tmp/FRGLib")),
        )
        .unwrap();
        let text = document.to_string();
        assert!(text.contains("path = \"/tmp/FRGLib\""));
        assert!(!text.contains("version = \"0.6\""));
        assert!(text.contains("\"wgpu\""));
    }

    #[test]
    fn creates_a_missing_frglib_dependency() {
        let mut document = parse_manifest("[dependencies]\nserde = \"1\"\n").unwrap();
        ensure_frglib_dependency(&mut document, &["wgpu".to_string()], "0.6", None).unwrap();
        let text = document.to_string();
        assert!(text.contains("frglib = { version = \"0.6\", features = [\"wgpu\"] }"));
        assert!(text.contains("serde"));
    }
}
