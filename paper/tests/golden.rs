//! Pages whose PDFs must stay as they are.
//!
//! Each page in tests/golden has the sum of its PDF beside it. A change to
//! the paper that changes what a page looks like changes its sum, and this
//! fails: so that no such change is made without being meant. When it is
//! meant, look at the new PDFs (they are written to target/golden), and
//! then keep the new sums:
//!
//!   UPDATE_GOLDEN=1 cargo test --release --test golden
use std::path::Path;

/// (FNV-1a, 64 bits: enough to tell two files apart)
fn sum(bytes: &[u8]) -> String {
    let mut sum: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        sum = (sum ^ *byte as u64).wrapping_mul(0x100000001b3);
    }
    format!("{sum:016x} {} bytes", bytes.len())
}

#[test]
fn pages_are_as_they_were() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let made = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/golden");
    std::fs::create_dir_all(&made).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(&folder).unwrap().filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(".md").map(str::to_string)).collect();
    names.sort();
    assert!(!names.is_empty());
    let mut changed = Vec::new();
    for name in names {
        let markdown = std::fs::read_to_string(folder.join(format!("{name}.md"))).unwrap();
        let mut page = infinity_paper::Page::read(&markdown);
        if let Ok(answer) = std::fs::read_to_string(folder.join(format!("{name}.answer.json"))) {
            page.take_answer(&answer).unwrap();
        }
        for picture in page.pictures() {
            let file = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../www/emoji/{picture}.png"))).unwrap();
            page.give_picture(&picture, &file);
        }
        let pdf = page.pdf(&name);
        std::fs::write(made.join(format!("{name}.pdf")), &pdf).unwrap();
        let now = sum(&pdf);
        let kept = folder.join(format!("{name}.sum"));
        if std::env::var("UPDATE_GOLDEN").is_ok() {
            std::fs::write(&kept, format!("{now}\n")).unwrap();
        } else if std::fs::read_to_string(&kept).map(|before| before.trim() != now).unwrap_or(true) {
            changed.push(format!("{name}: now {now}"));
        }
    }
    assert!(changed.is_empty(), "these pages' PDFs are not as they were (see the top of tests/golden.rs):\n{}", changed.join("\n"));
}
