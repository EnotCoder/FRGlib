use std::error::Error as StdError;
use std::fmt;

/// What failed inside the library.
///
/// The SDL error type is kept instead of being flattened into a string, so the
/// caller can tell an SDL failure from a window that would not build, and can
/// reach SDL's own message through [`StdError::source`].
#[derive(Debug)]
pub enum Error {
    /// SDL itself refused or failed: initialisation, the video subsystem, or a
    /// query made against an existing window.
    Sdl(sdl3::Error),
    /// The window would not build. Carries the reason, e.g. a title containing
    /// a nul byte or a size that does not fit SDL's integer range.
    WindowBuild(sdl3::video::WindowBuildError),
    /// A renderer would not attach to the window.
    Renderer(sdl3::IntegerOrSdlError),
    /// A texture could not be created from an image.
    Texture(sdl3::render::TextureValueError),
    /// Pixels could not be uploaded into an existing texture.
    UpdateTexture(sdl3::render::UpdateTextureError),
    /// The font file could not be read.
    Io(std::io::Error),
    /// The font parser rejected the data.
    Font(String),
    /// The index list did not describe a whole number of triangles.
    ///
    /// Every three consecutive indices make one triangle, so the count has to
    /// divide by three.
    IndicesNotTriples { count: usize },
    /// An index pointed outside the points it was used with.
    IndexOutOfBounds { index: i32, len: usize },
    /// Presenting the frame failed. SDL reports this as a plain flag rather
    /// than a dedicated error type, so it borrows [`Error::Sdl`]'s payload.
    Present(sdl3::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Sdl(err) => write!(f, "SDL error: {err}"),
            Error::WindowBuild(err) => write!(f, "could not create the window: {err}"),
            Error::Renderer(err) => write!(f, "could not create the renderer: {err}"),
            Error::Texture(err) => write!(f, "could not create the texture: {err}"),
            Error::UpdateTexture(err) => write!(f, "could not update the texture: {err}"),
            Error::Io(err) => write!(f, "could not read the font: {err}"),
            Error::Font(message) => write!(f, "could not parse the font: {message}"),
            Error::IndicesNotTriples { count } => write!(
                f,
                "{count} indices do not make a whole number of triangles, expected a multiple of 3"
            ),
            Error::IndexOutOfBounds { index, len } => {
                write!(f, "vertex index {index} is outside the {len} given points")
            }
            Error::Present(err) => write!(f, "could not present the frame: {err}"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Error::Sdl(err) | Error::Present(err) => Some(err),
            Error::WindowBuild(err) => Some(err),
            Error::Renderer(err) => Some(err),
            Error::Texture(err) => Some(err),
            Error::UpdateTexture(err) => Some(err),
            Error::Io(err) => Some(err),
            // The polygon failures and the font parse message are our own, with
            // no error from underneath to point at.
            Error::Font(_) | Error::IndicesNotTriples { .. } | Error::IndexOutOfBounds { .. } => {
                None
            }
        }
    }
}

impl From<sdl3::Error> for Error {
    fn from(err: sdl3::Error) -> Self {
        Error::Sdl(err)
    }
}

/// Lets `builder.build()?` convert on its own, instead of every call site
/// wrapping the error by hand.
impl From<sdl3::video::WindowBuildError> for Error {
    fn from(err: sdl3::video::WindowBuildError) -> Self {
        Error::WindowBuild(err)
    }
}

/// Same for `sdl3::render::create_renderer`.
impl From<sdl3::IntegerOrSdlError> for Error {
    fn from(err: sdl3::IntegerOrSdlError) -> Self {
        Error::Renderer(err)
    }
}

/// Same for `TextureCreator::create_texture_from_surface`.
impl From<sdl3::render::TextureValueError> for Error {
    fn from(err: sdl3::render::TextureValueError) -> Self {
        Error::Texture(err)
    }
}

/// Same for `Texture::update`.
impl From<sdl3::render::UpdateTextureError> for Error {
    fn from(err: sdl3::render::UpdateTextureError) -> Self {
        Error::UpdateTexture(err)
    }
}
