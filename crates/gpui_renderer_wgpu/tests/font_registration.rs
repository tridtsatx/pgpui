use anyhow::Result;
use bench_metrics::{CountingAllocator, allocation_stats};
use gpui::{FontRun, PlatformTextSystem, TextSystem};
use gpui_renderer_wgpu::CosmicTextSystem;
use std::{alloc::System, borrow::Cow, path::Path, sync::Arc};

// Keep this test alone in its binary: the allocator counts the entire process.
#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(System);

#[test]
fn registering_a_font_file_does_not_allocate_its_contents() -> Result<()> {
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../gpui/test_fonts/fonts");
    let noto = Path::new("/usr/share/fonts/noto/NotoColorEmoji.ttf");
    let lilex = fonts.join("lilex/Lilex-Regular.ttf");
    let path = if noto.is_file() { noto } else { &lilex };
    let size = path.metadata()?.len();
    let new_system = || {
        let platform = Arc::new(CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"));
        (TextSystem::new(platform.clone()), platform)
    };
    let (old, _) = new_system();
    let before = allocation_stats().unwrap();
    old.add_fonts(vec![Cow::Owned(std::fs::read(path)?)])?;
    let owned = allocation_stats().unwrap().live_bytes() - before.live_bytes();
    assert!(owned >= size as i64);

    let (text, platform) = new_system();
    let before = allocation_stats().unwrap();
    text.add_font_file(path)?;
    let after = allocation_stats().unwrap();
    let mapped = after.live_bytes() - before.live_bytes();
    eprintln!("{path:?}: {size} bytes, live heap: owned {owned}, file {mapped}");
    assert!(after.allocated_bytes - before.allocated_bytes < size);

    if path == noto {
        text.add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../../gpui/test_fonts/fonts/ibm-plex-sans/IBMPlexSans-Regular.ttf"
        ))])?;
        let emoji = "\u{1f600}";
        let run = FontRun {
            font_id: text.resolve_font(&gpui::font("IBM Plex Sans")),
            len: emoji.len(),
        };
        let layout = platform.layout_line(emoji, gpui::px(16.0), &[run]);
        let glyph = &layout.runs[0].glyphs[0];
        assert!(glyph.is_emoji && glyph.id.0 != 0);
    }
    Ok(())
}
