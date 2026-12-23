use image::GenericImageView;
use nuframe_comic_optimizer::{
    archive::{is_in_subfolder, is_os_junk_entry, read_comic_entries},
    pipeline::process_comic,
    types::{ArchiveFormat, OutputFormat, Settings},
};
use std::{
    fs,
    path::{Path, PathBuf},
};
use tempfile::TempDir;

fn corpus_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/corpus")
}

const EXPECTED_CBZ: &[&str] = &[
    "harbor_nested_junk.cbz",
    "foghorn_alpha_png.cbz",
    "lighthouse_mixed_formats.cbz",
    "already_flat_small.cbz",
    "empty_no_images.cbz",
];

const EXPECTED_CBR: &[&str] = &["atlantic_zip_disguised.cbr"];

#[test]
fn corpus_inventory_and_license_docs_exist() {
    let root = corpus_root();
    assert!(
        root.join("LICENSE-CORPUS.md").is_file(),
        "missing LICENSE-CORPUS.md"
    );
    assert!(root.join("CORPUS.md").is_file(), "missing CORPUS.md");

    for name in EXPECTED_CBZ {
        assert!(
            root.join("cbz").join(name).is_file(),
            "missing cbz fixture: {name}"
        );
    }
    for name in EXPECTED_CBR {
        assert!(
            root.join("cbr").join(name).is_file(),
            "missing cbr fixture: {name}"
        );
    }
}

#[test]
fn corpus_nested_junk_cbz_flattens_collides_and_scrubs() {
    let src = corpus_root().join("cbz/harbor_nested_junk.cbz");
    let out_dir = TempDir::new().unwrap();
    let settings = Settings {
        format: OutputFormat::Jpeg,
        archive_format: ArchiveFormat::Cbz,
        quality: 80.0,
        lossless: false,
        limits: Some((800, 1280)),
        remove_os_junk: true,
        flatten_to_root: true,
        grayscale: false,
    };

    let res = process_comic(&src, Some(out_dir.path()), settings, false).unwrap();
    assert_eq!(res.stats.images, 3);
    assert_eq!(
        res.stats.resized, 2,
        "only the 2 oversized images should resize"
    );
    assert_eq!(res.stats.flattened, 4);
    assert_eq!(res.stats.os_junk_removed, 2);
    assert_eq!(res.stats.non_images_removed, 0);
    assert_eq!(res.stats.comicinfo_preserved, 1);

    let out_path = res.output_path.expect("convert must return output path");
    let entries = read_comic_entries(&out_path).unwrap();
    assert_eq!(entries.len(), 4);
    assert!(entries.iter().all(|(n, _, _)| !is_in_subfolder(n)));
    assert!(entries.iter().all(|(n, _, _)| !is_os_junk_entry(n)));
    let names: Vec<&str> = entries.iter().map(|(n, _, _)| n.as_str()).collect();
    assert_eq!(
        names,
        vec!["001.jpg", "001_1.jpg", "002.jpg", "ComicInfo.xml"]
    );
}

#[test]
fn corpus_alpha_and_eink_grayscale_preserve_levels_with_png_and_lossless_webp() {
    let src = corpus_root().join("cbz/foghorn_alpha_png.cbz");
    let out_dir = TempDir::new().unwrap();

    // PNG + 4-level E-Ink grayscale preserves exact {0, 85, 170, 255} levels
    let png_res = process_comic(
        &src,
        Some(out_dir.path()),
        Settings {
            format: OutputFormat::Png,
            grayscale: true,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    assert_eq!(png_res.stats.grayscale, 2);
    assert_eq!(png_res.stats.os_junk_removed, 2);
    let png_path = png_res.output_path.expect("PNG output path");
    let png_entries = read_comic_entries(&png_path).unwrap();
    let png_cover = image::load_from_memory(&png_entries[0].1)
        .unwrap()
        .to_rgba8();
    assert_eq!(
        png_cover.get_pixel(0, 0)[3],
        0,
        "PNG grayscale must preserve transparent alpha"
    );
    let grad = image::load_from_memory(&png_entries[1].1).unwrap();
    for px in grad.to_rgba8().pixels() {
        assert!(
            [0u8, 85, 170, 255].contains(&px[0]),
            "unexpected gray level: {}",
            px[0]
        );
        assert_eq!(px[0], px[1]);
        assert_eq!(px[1], px[2]);
    }

    // Lossless WebP also preserves exact 4-level grayscale values and alpha
    let webp_res = process_comic(
        &src,
        Some(out_dir.path()),
        Settings {
            format: OutputFormat::Webp,
            lossless: true,
            grayscale: true,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    let webp_path = webp_res.output_path.expect("WebP output path");
    assert_ne!(webp_path, png_path);
    assert_eq!(webp_res.stats.images, 2);
    let webp_entries = read_comic_entries(&webp_path).unwrap();
    let webp_cover = image::load_from_memory(&webp_entries[0].1)
        .unwrap()
        .to_rgba8();
    assert_eq!(
        webp_cover.get_pixel(0, 0)[3],
        0,
        "lossless WebP grayscale must preserve transparent alpha"
    );
    let webp_grad = image::load_from_memory(&webp_entries[1].1)
        .unwrap()
        .to_rgba8();
    for px in webp_grad.pixels() {
        assert!(
            [0u8, 85, 170, 255].contains(&px[0]),
            "unexpected lossless WebP gray level: {}",
            px[0]
        );
        assert_eq!(px[0], px[1]);
        assert_eq!(px[1], px[2]);
    }

    // JPEG composites transparent alpha pixels onto pure white
    let jpg_res = process_comic(
        &src,
        Some(out_dir.path()),
        Settings {
            format: OutputFormat::Jpeg,
            quality: 90.0,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    let jpg_path = jpg_res.output_path.expect("JPEG output path");
    let jpg_entries = read_comic_entries(&jpg_path).unwrap();
    let jpg_cover = image::load_from_memory(&jpg_entries[0].1)
        .unwrap()
        .to_rgb8();
    let corner = jpg_cover.get_pixel(0, 0);
    assert!(
        corner[0] > 240 && corner[1] > 240 && corner[2] > 240,
        "JPEG corner should composite onto white, got {:?}",
        corner.0
    );
}

#[test]
fn corpus_mixed_formats_flat_small_empty_and_cbr_fixture() {
    let out_dir = TempDir::new().unwrap();

    // Mixed .jpg/.png/.gif/.webp
    let mixed = process_comic(
        &corpus_root().join("cbz/lighthouse_mixed_formats.cbz"),
        Some(out_dir.path()),
        Settings {
            format: OutputFormat::Webp,
            quality: 80.0,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    assert_eq!(mixed.stats.images, 4);
    assert_eq!(mixed.stats.non_images_removed, 1);
    assert_eq!(mixed.stats.flattened, 4);
    let mixed_path = mixed.output_path.expect("mixed output path");
    let mixed_entries = read_comic_entries(&mixed_path).unwrap();
    assert_eq!(mixed_entries.len(), 4);
    for (name, bytes, _) in &mixed_entries {
        assert!(
            name.ends_with(".webp"),
            "expected .webp output entry, got {name}"
        );
        assert!(image::load_from_memory(bytes).is_ok(), "decode {name}");
    }

    // Already flat and smaller than 800x1280
    let flat = process_comic(
        &corpus_root().join("cbz/already_flat_small.cbz"),
        Some(out_dir.path()),
        Settings::default(),
        true,
    )
    .unwrap();
    assert!(flat.output_path.is_none());
    assert_eq!(flat.stats.images, 2);
    assert_eq!(flat.stats.resized, 0);
    assert_eq!(flat.stats.flattened, 0);
    assert_eq!(flat.stats.total_scrubbed(), 0);

    // NR-02: zero-page archive fails and writes no output.
    let empty = process_comic(
        &corpus_root().join("cbz/empty_no_images.cbz"),
        Some(out_dir.path()),
        Settings::default(),
        false,
    );
    assert!(empty.is_err());
    assert!(!out_dir.path().join("empty_no_images.cbz").exists());

    // ZIP-disguised .cbr fixture reads cleanly and writes non-destructive .cbr output
    let cbr = process_comic(
        &corpus_root().join("cbr/atlantic_zip_disguised.cbr"),
        Some(out_dir.path()),
        Settings {
            archive_format: ArchiveFormat::Cbr,
            ..Settings::default()
        },
        false,
    )
    .unwrap();
    assert_eq!(cbr.stats.images, 2);
    assert_eq!(cbr.stats.flattened, 2);
    assert_eq!(cbr.stats.os_junk_removed, 1);
    let cbr_path = cbr.output_path.expect("cbr output path");
    assert_eq!(cbr_path.extension().and_then(|e| e.to_str()), Some("cbr"));
    let cbr_entries = read_comic_entries(&cbr_path).unwrap();
    let img = image::load_from_memory(&cbr_entries[0].1).unwrap();
    let (w, h) = img.dimensions();
    assert!(w <= 800 && h <= 1280);
}

#[test]
#[ignore = "set NUFRAME_CORPUS_DIR to run against external comics"]
fn optional_external_corpus_dir_dry_run() {
    let dir = std::env::var("NUFRAME_CORPUS_DIR")
        .expect("NUFRAME_CORPUS_DIR must be set when running ignored external corpus test");
    let path = Path::new(&dir);
    assert!(
        path.is_dir(),
        "NUFRAME_CORPUS_DIR is not a directory: {dir}"
    );
    for entry in fs::read_dir(path).unwrap().filter_map(|e| e.ok()) {
        let p = entry.path();
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "cbz" || ext == "cbr" {
            let res = process_comic(&p, None, Settings::default(), true)
                .unwrap_or_else(|e| panic!("failed on {}: {e}", p.display()));
            assert!(res.output_path.is_none());
            println!(
                "OK {} ({} -> {} bytes, {} images)",
                p.display(),
                res.orig_bytes,
                res.new_bytes,
                res.stats.images
            );
        }
    }
}
