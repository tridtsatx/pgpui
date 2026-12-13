use super::*;
use cosmic_text::fontdb::Source;
use std::path::Path;

#[test]
fn color_font_stays_file_backed_when_it_replaces_a_cached_fallback() -> Result<()> {
    let platform = Arc::new(CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"));
    let text = gpui::TextSystem::new(platform.clone());
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../gpui/test_fonts");
    text.add_fonts(vec![Cow::Borrowed(include_bytes!(
        "../../gpui/test_fonts/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf"
    ))])?;
    let color = gpui::font("GpuiTestColor");
    let fallback = text.resolve_font(&color);
    assert!(text.add_font_file(&fonts.join("missing.ttf")).is_err());

    let path = fonts.join("GpuiTestColor.ttf");
    text.add_font_file(&path)?;
    let id = {
        let state = platform.0.read();
        let face = state
            .font_system
            .db()
            .faces()
            .find(|face| matches!(&face.source, Source::File(file) if file == &path))
            .expect("registered color font should point at the file");
        face.id
    };
    let resolved = text.resolve_font(&color);
    assert_ne!(resolved, fallback);
    let state = platform.0.read();
    let loaded = state.loaded_font(resolved);
    assert_eq!(loaded.font.id(), id);
    assert!(loaded.has_color_glyphs);
    assert!(matches!(
        &state.font_system.db().face(id).unwrap().source,
        Source::SharedFile(file, _) if file == &path
    ));
    Ok(())
}
